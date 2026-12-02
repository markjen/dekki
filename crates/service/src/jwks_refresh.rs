//! In-process JWKS refresh for the Identity Platform and Cloud Tasks
//! verifiers (`#291`).
//!
//! Both verifiers keep their signing keys in memory and never do I/O
//! themselves. This module owns the network: one [`JwksRefresher`] per
//! key set fetches Google's JWKS, respects `Cache-Control: max-age`,
//! and swaps the keys atomically through the verifier's `refresh`
//! method. Verification never blocks on I/O — it reads the cached
//! keys under a lock — and a failed fetch keeps the last good keys.
//!
//! Two refresh paths share one fetch, serialized by a lock so a
//! background tick and a forced refresh never fetch twice at once:
//!
//! * The background loop ([`JwksRefresher::run`]) refetches when the
//!   set is stale, then sleeps until the next expiry (or a forced
//!   wakeup). On failure it logs a warning and retries after
//!   [`REFRESH_RETRY_DELAY`].
//! * A forced refresh ([`JwksRefresher::refresh_now`]) runs when a
//!   request fails with `UnknownKey`: at most one per
//!   [`KeyCache::allow_forced_refresh`] spacing window, then the
//!   request retries once. The caller, not the verifier, drives it,
//!   because the verifier is synchronous and never does I/O.
//!
//! The fetch itself is injectable ([`FetchFn`]) so tests can serve a
//! rotated key set without a network. Production passes
//! [`http_fetch`], a blocking HTTPS GET run on the blocking thread
//! pool so it never stalls the current-thread runtime.
//!
//! Modelled in `spec/KeyRefresh.tla`: verify is one atomic step on
//! the cached keys, a successful fetch swaps the whole set, a failed
//! fetch keeps the last good keys, forced refreshes are spaced, and
//! readiness is exactly "keys have ever loaded".
//!
//! [`KeyCache::allow_forced_refresh`]: dekki_auth::KeyCache::allow_forced_refresh

use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use dekki_auth::{AuthError, IdentityPlatformVerifier};
use serde_json::json;
use tokio::sync::{Mutex, Notify};

use crate::logging::{emit, emit_warn, scrub_text};

/// Identity Platform signing keys, published as a JWK set.
pub const IDP_JWKS_URL: &str =
    "https://www.googleapis.com/service_accounts/v1/jwk/securetoken@system.gserviceaccount.com";

/// Google's OIDC signing keys, for Cloud Tasks delivery tokens.
pub const TASK_JWKS_URL: &str = "https://www.googleapis.com/oauth2/v3/certs";

/// Delay before retrying a failed refresh.
pub const REFRESH_RETRY_DELAY: Duration = Duration::from_secs(60);

/// Longest the background loop sleeps without re-checking staleness,
/// so a missed wakeup or a clock jump cannot stall refreshes for
/// longer than this.
const MAX_SLEEP: Duration = Duration::from_secs(3_600);

/// A fetched JWKS document with its `Cache-Control` header, if any.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FetchedJwks {
    /// The JWKS JSON body.
    pub body: String,
    /// The response's `Cache-Control` header, if present.
    pub cache_control: Option<String>,
}

/// A JWKS fetch: the URL in, the document (or an error string) out.
/// The error is logged, never returned to a caller, so it must carry
/// no key material — only the URL and the transport failure.
pub type FetchFn = Arc<dyn Fn(&str) -> Result<FetchedJwks, String> + Send + Sync>;

/// The production fetch: a blocking HTTPS GET with a 30-second total
/// timeout. Run it on the blocking thread pool (see
/// [`JwksRefresher::refresh_once`]); never on the async runtime.
pub fn http_fetch(client: &reqwest::blocking::Client, url: &str) -> Result<FetchedJwks, String> {
    let response = client
        .get(url)
        .send()
        .map_err(|error| format!("GET {url} failed: {error}"))?;
    if !response.status().is_success() {
        return Err(format!("GET {url} returned HTTP {}", response.status()));
    }
    let cache_control = response
        .headers()
        .get(reqwest::header::CACHE_CONTROL)
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned);
    let body = response
        .text()
        .map_err(|error| format!("GET {url} body unreadable: {error}"))?;
    Ok(FetchedJwks {
        body,
        cache_control,
    })
}

/// What a [`JwksRefresher`] refreshes: a verifier's shared key cache.
///
/// Implemented by [`IdentityPlatformVerifier`] and
/// [`TaskOidcVerifier`]; both delegate to [`KeyCache`].
///
/// [`IdentityPlatformVerifier`]: dekki_auth::IdentityPlatformVerifier
/// [`TaskOidcVerifier`]: crate::timer_gcp::TaskOidcVerifier
/// [`KeyCache`]: dekki_auth::KeyCache
pub trait RefreshableKeys: Send + Sync {
    /// Swap in a freshly fetched JWKS document. A bad set leaves the
    /// last good keys in place.
    ///
    /// # Errors
    ///
    /// [`AuthError::InvalidKey`] when the set does not parse or holds no key.
    fn refresh(
        &self,
        jwks_json: &str,
        cache_control: Option<&str>,
        now_s: u64,
    ) -> Result<(), AuthError>;

    /// Whether the cached set is past its `max-age`.
    fn is_stale(&self, now_s: u64) -> bool;

    /// The tick the cached set goes stale, for scheduling the next
    /// background refresh. `0` when nothing has ever loaded.
    fn expires_at_s(&self) -> u64;

    /// After `UnknownKey`: whether to force one refresh now.
    /// At most one per spacing window; records the attempt.
    fn allow_forced_refresh(&self, now_s: u64) -> bool;

    /// Whether any key set has ever loaded.
    fn ever_loaded(&self) -> bool;
}

impl RefreshableKeys for IdentityPlatformVerifier {
    fn refresh(
        &self,
        jwks_json: &str,
        cache_control: Option<&str>,
        now_s: u64,
    ) -> Result<(), AuthError> {
        IdentityPlatformVerifier::refresh(self, jwks_json, cache_control, now_s)
    }

    fn is_stale(&self, now_s: u64) -> bool {
        IdentityPlatformVerifier::is_stale(self, now_s)
    }

    fn expires_at_s(&self) -> u64 {
        IdentityPlatformVerifier::expires_at_s(self)
    }

    fn allow_forced_refresh(&self, now_s: u64) -> bool {
        IdentityPlatformVerifier::allow_forced_refresh(self, now_s)
    }

    fn ever_loaded(&self) -> bool {
        IdentityPlatformVerifier::ever_loaded(self)
    }
}

/// The current Unix time in seconds; `0` when the clock is unreadable.
fn now_s() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Refreshes one JWKS key set in process: a background loop plus
/// forced refreshes on `UnknownKey`.
///
/// Cloning shares the target, the fetch and the wakeup: the binary
/// holds one `Arc` per key set and hands it to the service (for the
/// forced path) and to the spawned background task.
pub struct JwksRefresher {
    target: Arc<dyn RefreshableKeys>,
    url: String,
    fetch: FetchFn,
    notify: Arc<Notify>,
    fetch_lock: Arc<Mutex<()>>,
}

impl JwksRefresher {
    /// A refresher for the key set at `url`, swapping keys into
    /// `target` with fetches from `fetch`.
    #[must_use]
    pub fn new(url: &str, target: Arc<dyn RefreshableKeys>, fetch: FetchFn) -> Self {
        Self {
            target,
            url: url.to_owned(),
            fetch,
            notify: Arc::new(Notify::new()),
            fetch_lock: Arc::new(Mutex::new(())),
        }
    }

    /// The URL this refresher fetches.
    #[must_use]
    pub fn url(&self) -> &str {
        &self.url
    }

    /// Wake the background loop for an immediate refresh.
    pub fn request_refresh(&self) {
        self.notify.notify_one();
    }

    /// Fetch once and swap the keys. One fetch at a time per
    /// refresher: a background tick and a forced refresh serialize
    /// here instead of fetching twice. The fetch runs on the blocking
    /// thread pool, so the async runtime never stalls on network I/O.
    /// A failed fetch or a bad key set keeps the last good keys and
    /// is reported as an error for the caller to log.
    ///
    /// # Errors
    ///
    /// A string describing the fetch or key failure (no key material).
    pub async fn refresh_once(&self) -> Result<(), String> {
        let _guard = self.fetch_lock.lock().await;
        let url = self.url.clone();
        let fetch = Arc::clone(&self.fetch);
        let fetch_url = url.clone();
        let fetched = tokio::task::spawn_blocking(move || fetch(&fetch_url))
            .await
            .map_err(|error| format!("JWKS fetch task failed: {error}"))??;
        let now = now_s();
        self.target
            .refresh(&fetched.body, fetched.cache_control.as_deref(), now)
            .map_err(|error| format!("JWKS from {url} rejected: {error}"))?;
        emit(
            "jwks_refreshed",
            &[
                ("url", json!(self.url)),
                ("expires_at_s", json!(self.target.expires_at_s())),
            ],
        );
        Ok(())
    }

    /// The forced refresh after an `UnknownKey`: at most one per
    /// spacing window (see [`KeyCache::allow_forced_refresh`]), then
    /// the caller retries the request once. Returns `true` when a
    /// fetch ran and new keys landed; `false` when the spacing
    /// window refused it or the fetch failed — either way the caller
    /// retries once against whatever keys are cached.
    ///
    /// [`KeyCache::allow_forced_refresh`]: dekki_auth::KeyCache::allow_forced_refresh
    pub async fn refresh_now(&self) -> bool {
        if !self.target.allow_forced_refresh(now_s()) {
            return false;
        }
        match self.refresh_once().await {
            Ok(()) => true,
            Err(error) => {
                emit_warn(
                    "jwks_refresh_failed",
                    &[
                        ("url", json!(self.url)),
                        ("reason", json!(scrub_text(&error))),
                    ],
                );
                false
            }
        }
    }

    /// The background loop: refresh while stale, then sleep until the
    /// set goes stale again (or a forced wakeup). A failed refresh
    /// logs a warning, keeps the last good keys, and retries after
    /// [`REFRESH_RETRY_DELAY`]. Runs forever; the binary spawns it
    /// once per key set.
    pub async fn run(self: Arc<Self>) {
        loop {
            let now = now_s();
            if self.target.is_stale(now) {
                if let Err(error) = self.refresh_once().await {
                    emit_warn(
                        "jwks_refresh_failed",
                        &[
                            ("url", json!(self.url)),
                            ("reason", json!(scrub_text(&error))),
                        ],
                    );
                    tokio::time::sleep(REFRESH_RETRY_DELAY).await;
                }
                continue;
            }
            let until_stale = self.target.expires_at_s().saturating_sub(now).max(1);
            let sleep_for = Duration::from_secs(until_stale).min(MAX_SLEEP);
            tokio::select! {
                () = self.notify.notified() => {}
                () = tokio::time::sleep(sleep_for) => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex as StdMutex;

    use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
    use rsa::traits::PublicKeyParts;
    use serde_json::json;

    /// A [`RefreshableKeys`] over a [`KeyCache`], for tests: the same
    /// swap semantics as the real verifiers, without tokens.
    struct TestKeys {
        cache: StdMutex<dekki_auth::KeyCache>,
    }

    impl TestKeys {
        fn new() -> Arc<Self> {
            Arc::new(Self {
                cache: StdMutex::new(dekki_auth::KeyCache::default()),
            })
        }

        fn has_keys(&self) -> bool {
            self.cache
                .lock()
                .map(|cache| !cache.is_empty())
                .unwrap_or(false)
        }
    }

    impl RefreshableKeys for TestKeys {
        fn refresh(
            &self,
            jwks_json: &str,
            cache_control: Option<&str>,
            now_s: u64,
        ) -> Result<(), AuthError> {
            self.cache
                .lock()
                .map_err(|_| AuthError::InvalidKey)?
                .replace(jwks_json, cache_control, now_s)
        }

        fn is_stale(&self, now_s: u64) -> bool {
            self.cache
                .lock()
                .map(|cache| cache.is_stale(now_s))
                .unwrap_or(true)
        }

        fn expires_at_s(&self) -> u64 {
            self.cache
                .lock()
                .map(|cache| cache.expires_at_s())
                .unwrap_or(0)
        }

        fn allow_forced_refresh(&self, now_s: u64) -> bool {
            self.cache
                .lock()
                .map(|mut cache| cache.allow_forced_refresh(now_s))
                .unwrap_or(false)
        }

        fn ever_loaded(&self) -> bool {
            self.cache
                .lock()
                .map(|cache| cache.ever_loaded())
                .unwrap_or(false)
        }
    }

    /// One 2048-bit RSA key and its JWKS document (keygen takes a few
    /// seconds; one per test is fine here).
    fn key_set() -> String {
        let private = rsa::RsaPrivateKey::new(&mut rand::thread_rng(), 2048).unwrap();
        let public = private.to_public_key();
        json!({"keys": [{
            "kty": "RSA", "alg": "RS256", "use": "sig", "kid": "test-kid-1",
            "n": URL_SAFE_NO_PAD.encode(public.n().to_bytes_be()),
            "e": URL_SAFE_NO_PAD.encode(public.e().to_bytes_be()),
        }]})
        .to_string()
    }

    fn refresher(fetch: FetchFn) -> (Arc<JwksRefresher>, Arc<TestKeys>) {
        let keys = TestKeys::new();
        let refresher = Arc::new(JwksRefresher::new(
            "https://example.com/jwks",
            Arc::clone(&keys) as Arc<dyn RefreshableKeys>,
            fetch,
        ));
        (refresher, keys)
    }

    #[tokio::test]
    async fn a_failed_refresh_keeps_the_last_good_keys() {
        let jwks = key_set();
        let fetch: FetchFn = Arc::new(move |_| {
            Ok(FetchedJwks {
                body: jwks.clone(),
                cache_control: Some("public, max-age=600".to_owned()),
            })
        });
        let (refresher, keys) = refresher(fetch);
        assert!(refresher.refresh_once().await.is_ok());
        assert!(keys.ever_loaded());
        assert!(keys.has_keys());

        // The next fetch fails: the cached keys stay put.
        let failing: FetchFn = Arc::new(|_| Err("network down".to_owned()));
        let (refresher, keys) = (
            Arc::new(JwksRefresher::new(
                "https://example.com/jwks",
                Arc::clone(&keys) as Arc<dyn RefreshableKeys>,
                failing,
            )),
            keys,
        );
        assert!(refresher.refresh_once().await.is_err());
        assert!(keys.ever_loaded());
        assert!(keys.has_keys(), "last good keys survive a failed fetch");

        // A bad document is rejected the same way.
        let bad: FetchFn = Arc::new(|_| {
            Ok(FetchedJwks {
                body: r#"{"keys":[]}"#.to_owned(),
                cache_control: None,
            })
        });
        let refresher = Arc::new(JwksRefresher::new(
            "https://example.com/jwks",
            Arc::clone(&keys) as Arc<dyn RefreshableKeys>,
            bad,
        ));
        assert!(refresher.refresh_once().await.is_err());
        assert!(keys.has_keys());
    }

    #[tokio::test]
    async fn forced_refreshes_are_spaced_by_the_cache() {
        let calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let seen = Arc::clone(&calls);
        let fetch: FetchFn = Arc::new(move |_| {
            seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            Err("network down".to_owned())
        });
        let (refresher, _) = refresher(fetch);
        assert!(!refresher.refresh_now().await, "fetch failed");
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
        // Within the spacing window the second forced refresh is refused
        // without fetching at all.
        assert!(!refresher.refresh_now().await);
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
    }
}
