//! Local principal issuance: the pairing endpoint (#95).
//!
//! A client that discovers the host over mDNS pairs with it by
//! presenting the local code its owner shows. The daemon checks the
//! code (constant-time, against the persisted code) and issues a
//! signed reconnect credential: an ES256 JWT (`iss =
//! dekki-host:<fingerprint>`, `aud = dekki-local`, `sub = <local
//! principal ID>`) from [`dekki_auth::LocalCredentialIssuer`]. The
//! client keeps it in secure storage and presents it as a bearer
//! token on reconnect; the service verifies it with
//! [`dekki_auth::LocalHostVerifier`].
//!
//! The code is the pairing secret, so wrong guesses are rate-limited
//! in memory, per source: ten failures from one peer address in a
//! rolling hour lock pairing for that address for an hour, and a
//! hundred failures across all sources in a rolling hour lock pairing
//! globally for an hour, mirroring the invite limits in
//! `docs/architecture.md`. One noisy device can therefore lock itself
//! out but not everyone else; the global ceiling still bounds an
//! online guessing run against one daemon lifetime (the code has 40
//! bits of entropy). The limits are per-process and reset on restart.
//!
//! The subject of a paired credential is minted by the host, never
//! chosen by the client (#295): a client that could pick its own
//! subject could mint a credential for another player's subject.
//! Each successful pair returns a fresh random 128-bit subject
//! (`lp-<32 hex>`), so two pairings never share a subject. The
//! operator CLI (`dekki-host issue-credential`) still takes a subject:
//! the operator holds the data directory, so that path is trusted.
//!
//! The pairing routes live on the same HTTPS listener as the table
//! service, behind the same CORS origin. They are not part of the
//! Connect API: `POST /local/v1/pair` takes JSON and answers JSON.
//!
//! Pairing trust (#103) has two paths, both documented in
//! `docs/local-host.md`: the QR payload ([`qr::QrPayload`], endpoint
//! plus fingerprint plus code) and the short authentication string
//! ([`sas::short_auth_string`], compared on both screens). The local
//! code alone never authenticates the host.

pub mod qr;
pub mod sas;

pub use qr::{QrPayload, lan_endpoint, qr_host};
pub use sas::{sas_matches, short_auth_string};

use std::collections::HashMap;
use std::net::{IpAddr, SocketAddr};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use axum::{
    Json, Router,
    extract::{ConnectInfo, FromRequestParts},
    http::{HeaderValue, Method, StatusCode, header::AUTHORIZATION, request::Parts},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use dekki_auth::{AuthError, LocalCredentialIssuer};
use ring::rand::{SecureRandom, SystemRandom};
use serde::{Deserialize, Serialize};
use serde_json::json;
use tower_http::cors::CorsLayer;

use crate::code::LocalCode;
use crate::key::HostKey;

/// How long a reconnect credential stays valid: 30 days.
pub const CREDENTIAL_TTL_S: u64 = 30 * 24 * 60 * 60;

/// Failed pairing guesses from one source that lock that source, per
/// rolling hour.
pub const MAX_PAIR_FAILURES_PER_SOURCE: u32 = 10;

/// Failed pairing guesses across all sources that lock pairing
/// globally, per rolling hour. A distributed guessing run still hits
/// a ceiling; one source alone cannot reach it without first locking
/// itself out at [`MAX_PAIR_FAILURES_PER_SOURCE`].
pub const MAX_PAIR_FAILURES_GLOBAL: u32 = 100;

/// How long the pairing failure window lasts.
pub const PAIR_FAILURE_WINDOW: Duration = Duration::from_secs(60 * 60);

/// How long a pairing lockout lasts, per source or global.
pub const PAIR_LOCKOUT: Duration = Duration::from_secs(60 * 60);

/// Prefix for host-minted local principal subjects.
pub const SUBJECT_PREFIX: &str = "lp-";

/// State for the pairing routes: the host identity and the failure
/// guard. Cheap to clone: the key and code are small, the guard is one
/// mutex.
#[derive(Clone)]
pub struct Pairing {
    key: HostKey,
    code: LocalCode,
    guard: std::sync::Arc<Mutex<PairGuard>>,
}

impl Pairing {
    /// Build pairing state for `key` and `code`.
    #[must_use]
    pub fn new(key: HostKey, code: LocalCode) -> Self {
        Self {
            key,
            code,
            guard: std::sync::Arc::new(Mutex::new(PairGuard::new())),
        }
    }

    /// The host fingerprint, for the info endpoint.
    #[must_use]
    pub fn fingerprint(&self) -> String {
        self.key.fingerprint()
    }

    /// The short authentication string for this host: what the host
    /// owner shows and the client compares before pairing (#103).
    #[must_use]
    pub fn sas(&self) -> String {
        sas::short_auth_string(&self.key.fingerprint())
            .expect("the fingerprint is always 64 lowercase hex")
    }

    /// The QR payload for this host on `host:port` (#103).
    ///
    /// # Errors
    ///
    /// [`HostError`] when the payload cannot be built from the host
    /// identity (unreachable for a loaded key and code).
    pub fn qr_payload(&self, host: &str) -> Result<QrPayload, crate::error::HostError> {
        QrPayload::new(host, &self.key.fingerprint(), &self.code.for_sharing())
    }

    /// Issue a reconnect credential for local principal `subject`.
    /// The operator path: the caller holds the data directory, so a
    /// chosen subject is trusted here. The pairing endpoint never
    /// uses this — it mints the subject itself (see
    /// [`Self::issue_paired_credential`]).
    ///
    /// # Errors
    ///
    /// [`AuthError::InvalidSubject`] for an empty or oversized subject,
    /// or [`AuthError::InvalidKey`] when signing fails.
    pub fn issue_credential(&self, subject: &str, ttl_s: u64) -> Result<String, AuthError> {
        let now_s = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        self.key.issuer().issue(subject, now_s, ttl_s)
    }

    /// Issue a reconnect credential with a host-minted subject: 128
    /// random bits, so a client can never claim another principal's
    /// subject (#295). Returns the subject and the credential.
    ///
    /// # Errors
    ///
    /// [`AuthError::InvalidKey`] when randomness or signing fails.
    pub fn issue_paired_credential(&self, ttl_s: u64) -> Result<(String, String), AuthError> {
        let subject = generate_subject()?;
        let credential = self.issue_credential(&subject, ttl_s)?;
        Ok((subject, credential))
    }
}

/// Mint a fresh local principal subject: `lp-` plus 32 lowercase hex
/// characters (128 random bits from the OS RNG).
fn generate_subject() -> Result<String, AuthError> {
    let mut bytes = [0u8; 16];
    SystemRandom::new()
        .fill(&mut bytes)
        .map_err(|_| AuthError::InvalidKey)?;
    let mut subject = String::with_capacity(SUBJECT_PREFIX.len() + 32);
    subject.push_str(SUBJECT_PREFIX);
    for byte in bytes {
        subject.push_str(&format!("{byte:02x}"));
    }
    Ok(subject)
}

/// The pairing failure window, per source plus a global ceiling: a
/// source is a peer IP address (`None` when the peer address is
/// unavailable, e.g. in-process tests — those requests share one
/// bucket). All state is process-local.
#[derive(Debug)]
struct PairGuard {
    per_source: HashMap<Option<IpAddr>, SourceGuard>,
    global_failures: Vec<Instant>,
    global_locked_until: Option<Instant>,
}

/// The failure window for one source: timestamps of recent failures
/// plus the lockout deadline.
#[derive(Debug, Default)]
struct SourceGuard {
    failures: Vec<Instant>,
    locked_until: Option<Instant>,
}

impl PairGuard {
    fn new() -> Self {
        Self {
            per_source: HashMap::new(),
            global_failures: Vec::new(),
            global_locked_until: None,
        }
    }

    /// Drop stale failures and expired locks, and forget sources with
    /// nothing left to remember, so the map stays bounded.
    fn prune(&mut self, now: Instant) {
        self.global_failures
            .retain(|at| now.duration_since(*at) < PAIR_FAILURE_WINDOW);
        if self.global_locked_until.is_some_and(|until| now >= until) {
            self.global_locked_until = None;
        }
        self.per_source.retain(|_, guard| {
            guard
                .failures
                .retain(|at| now.duration_since(*at) < PAIR_FAILURE_WINDOW);
            if guard.locked_until.is_some_and(|until| now >= until) {
                guard.locked_until = None;
            }
            guard.locked_until.is_some() || !guard.failures.is_empty()
        });
    }

    /// Whether pairing is locked right now for `source`: the global
    /// ceiling, or this source's own lockout.
    fn locked(&mut self, source: Option<IpAddr>) -> bool {
        let now = Instant::now();
        self.prune(now);
        if self.global_locked_until.is_some_and(|until| now < until) {
            return true;
        }
        self.per_source
            .get(&source)
            .is_some_and(|guard| guard.locked_until.is_some_and(|until| now < until))
    }

    /// Record a failed guess from `source`: against that source's
    /// window and the global window, locking whichever fills first.
    fn record_failure(&mut self, source: Option<IpAddr>) {
        let now = Instant::now();
        self.prune(now);
        let guard = self.per_source.entry(source).or_default();
        guard.failures.push(now);
        if guard.failures.len() >= MAX_PAIR_FAILURES_PER_SOURCE as usize {
            guard.locked_until = Some(now + PAIR_LOCKOUT);
            guard.failures.clear();
        }
        self.global_failures.push(now);
        if self.global_failures.len() >= MAX_PAIR_FAILURES_GLOBAL as usize {
            self.global_locked_until = Some(now + PAIR_LOCKOUT);
            self.global_failures.clear();
        }
    }
}

/// The peer IP for per-source pairing throttling. `ConnectInfo`
/// does not implement axum's `OptionalFromRequestParts`, so
/// `Option<ConnectInfo<SocketAddr>>` is not a valid extractor; this
/// reads the extension directly and never rejects. `None` when the
/// router is not served with connect info (in-process requests share
/// one bucket).
struct PeerIp(Option<IpAddr>);

impl<S> FromRequestParts<S> for PeerIp
where
    S: Send + Sync,
{
    type Rejection = std::convert::Infallible;

    async fn from_request_parts(parts: &mut Parts, _state: &S) -> Result<Self, Self::Rejection> {
        Ok(Self(
            parts
                .extensions
                .get::<ConnectInfo<SocketAddr>>()
                .map(|ConnectInfo(addr)| addr.ip()),
        ))
    }
}

/// The pairing router: `POST /local/v1/pair` and `GET /local/v1/info`,
/// behind the same CORS origin as the table service. The handlers close
/// over the [`Pairing`] state instead of using axum `State`, so this
/// router stays stateless and merges with the service router.
pub fn pairing_router(pairing: Pairing, origin: HeaderValue) -> Router {
    let pair_state = pairing.clone();
    let info_state = pairing;
    Router::new()
        .route(
            "/local/v1/pair",
            post(|PeerIp(peer), Json(request): Json<PairRequest>| pair(pair_state, peer, request)),
        )
        .route("/local/v1/info", get(|| info(info_state)))
        .layer(
            CorsLayer::new()
                .allow_origin(origin)
                .allow_methods([Method::POST, Method::GET])
                .allow_headers([AUTHORIZATION, axum::http::header::CONTENT_TYPE]),
        )
}

/// The pairing request: just the local code. The subject is minted
/// by the host (#295); a `subject` field in the request, if sent by
/// an old client, is ignored.
#[derive(Deserialize)]
struct PairRequest {
    code: String,
}

/// The pairing response: the host-minted subject, the reconnect
/// credential for it, and its lifetime.
#[derive(Serialize)]
struct PairResponse {
    subject: String,
    credential: String,
    expires_in_s: u64,
}

/// The info response: the host fingerprint, for clients confirming the
/// host they paired with. The local code is never served.
#[derive(Serialize)]
struct InfoResponse {
    fingerprint: String,
    service: &'static str,
}

async fn pair(pairing: Pairing, source: Option<IpAddr>, request: PairRequest) -> Response {
    // Per-source throttling (#295): the peer IP is the source. The
    // router is served with `into_make_service_with_connect_info`, so
    // a live request always carries one; `None` only happens for
    // in-process requests, which share one bucket.
    let locked = pairing
        .guard
        .lock()
        .map(|mut guard| guard.locked(source))
        .unwrap_or(false);
    if locked {
        return (
            StatusCode::TOO_MANY_REQUESTS,
            Json(
                json!({"code": "resource_exhausted", "message": "pairing locked; try again later"}),
            ),
        )
            .into_response();
    }
    if !pairing.code.matches(&request.code) {
        if let Ok(mut guard) = pairing.guard.lock() {
            guard.record_failure(source);
        }
        return (
            StatusCode::UNAUTHORIZED,
            Json(json!({"code": "unauthenticated", "message": "wrong local code"})),
        )
            .into_response();
    }
    match pairing.issue_paired_credential(CREDENTIAL_TTL_S) {
        Ok((subject, credential)) => (
            StatusCode::OK,
            Json(PairResponse {
                subject,
                credential,
                expires_in_s: CREDENTIAL_TTL_S,
            }),
        )
            .into_response(),
        Err(_) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({"code": "internal", "message": "could not issue a credential"})),
        )
            .into_response(),
    }
}

async fn info(pairing: Pairing) -> Response {
    (
        StatusCode::OK,
        Json(InfoResponse {
            fingerprint: pairing.fingerprint(),
            service: "dekki-host",
        }),
    )
        .into_response()
}

/// Issue a credential directly from a host key, for the operator CLI:
/// the same issuer the pairing endpoint uses, without the code check.
/// The operator holds the data directory, so no code is needed.
///
/// # Errors
///
/// [`AuthError`] for an empty or oversized subject, or when signing fails.
pub fn issue_for_operator(
    key: &HostKey,
    subject: &str,
    now_s: u64,
    ttl_s: u64,
) -> Result<String, AuthError> {
    LocalCredentialIssuer::new(key.pkcs8_der(), key.public_key()).issue(subject, now_s, ttl_s)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    use axum::body::Body;
    use axum::http::Request;
    use dekki_auth::{LocalHostVerifier, Principal, Verifier};
    use tower::ServiceExt;

    fn pairing() -> Pairing {
        Pairing::new(
            HostKey::generate().expect("key generation"),
            LocalCode::generate().expect("code generation"),
        )
    }

    fn origin() -> HeaderValue {
        HeaderValue::from_static("http://localhost:8081")
    }

    fn peer(ip: &str) -> SocketAddr {
        format!("{ip}:12345").parse().expect("peer address")
    }

    /// A pair request from `peer` (`None` shares the in-process
    /// bucket, as a request without peer info does).
    fn pair_request(code: &str, peer: Option<SocketAddr>) -> Request<Body> {
        let mut request = Request::builder()
            .method(Method::POST)
            .uri("/local/v1/pair")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::to_vec(&json!({"code": code})).unwrap(),
            ))
            .unwrap();
        if let Some(addr) = peer {
            request.extensions_mut().insert(ConnectInfo(addr));
        }
        request
    }

    async fn body_json(response: Response) -> serde_json::Value {
        serde_json::from_slice(
            &axum::body::to_bytes(response.into_body(), usize::MAX)
                .await
                .unwrap(),
        )
        .unwrap()
    }

    fn verify_credential(state: &Pairing, credential: &str, now_s: u64) -> Principal {
        let verifier = LocalHostVerifier::new(state.key.public_key());
        verifier.verify(credential, now_s).expect("verify")
    }

    fn now_s() -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system time")
            .as_secs()
    }

    #[test]
    fn generated_subjects_are_unique_128_bit_hex() {
        let first = generate_subject().expect("subject");
        let second = generate_subject().expect("subject");
        assert_ne!(first, second);
        for subject in [first, second] {
            assert!(subject.starts_with(SUBJECT_PREFIX), "{subject}");
            let hex = &subject[SUBJECT_PREFIX.len()..];
            assert_eq!(hex.len(), 32, "{subject}");
            assert!(hex.chars().all(|c| c.is_ascii_hexdigit()), "{subject}");
        }
    }

    #[tokio::test]
    async fn pair_issues_a_host_generated_subject() {
        let state = pairing();
        let code = state.code.for_sharing();
        let app = pairing_router(state.clone(), origin());
        // An old client still sending a chosen subject gets a
        // host-minted one instead: the request field is ignored.
        let mut request = Request::builder()
            .method(Method::POST)
            .uri("/local/v1/pair")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::to_vec(&json!({"code": code, "subject": "alice"})).unwrap(),
            ))
            .unwrap();
        request
            .extensions_mut()
            .insert(ConnectInfo(peer("192.0.2.1")));
        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body = body_json(response).await;
        let subject = body["subject"].as_str().expect("subject");
        assert_ne!(subject, "alice", "the client cannot choose its subject");
        assert!(subject.starts_with(SUBJECT_PREFIX), "{subject}");
        assert_eq!(body["expires_in_s"], CREDENTIAL_TTL_S);
        let credential = body["credential"].as_str().expect("credential");
        let principal = verify_credential(&state, credential, now_s());
        assert_eq!(principal.subject, subject);
        assert_eq!(
            principal.issuer,
            format!("dekki-host:{}", state.key.fingerprint())
        );
    }

    #[tokio::test]
    async fn second_pairing_gets_a_different_subject() {
        let state = pairing();
        let code = state.code.for_sharing();
        let app = pairing_router(state.clone(), origin());
        let mut subjects = Vec::new();
        for _ in 0..2 {
            let response = app
                .clone()
                .oneshot(pair_request(&code, Some(peer("192.0.2.1"))))
                .await
                .unwrap();
            assert_eq!(response.status(), StatusCode::OK);
            let body = body_json(response).await;
            let subject = body["subject"].as_str().expect("subject").to_owned();
            let credential = body["credential"].as_str().expect("credential").to_owned();
            let principal = verify_credential(&state, &credential, now_s());
            assert_eq!(principal.subject, subject);
            subjects.push(subject);
        }
        assert_ne!(subjects[0], subjects[1], "no subject is ever reused");
    }

    #[tokio::test]
    async fn wrong_code_locks_only_its_source() {
        let state = pairing();
        let app = pairing_router(state.clone(), origin());
        let noisy = peer("192.0.2.1");
        let quiet = peer("192.0.2.2");
        for _ in 0..MAX_PAIR_FAILURES_PER_SOURCE {
            let response = app
                .clone()
                .oneshot(pair_request("0000-0000", Some(noisy)))
                .await
                .unwrap();
            assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
        }
        // The eleventh attempt from the noisy source — even with the
        // right code — is locked.
        let response = app
            .clone()
            .oneshot(pair_request(&state.code.for_sharing(), Some(noisy)))
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::TOO_MANY_REQUESTS);
        // Another source with the right code still pairs: one device
        // cannot lock everyone else out.
        let response = app
            .oneshot(pair_request(&state.code.for_sharing(), Some(quiet)))
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn global_ceiling_locks_every_source() {
        let state = pairing();
        let app = pairing_router(state.clone(), origin());
        // Ten failures each from ten sources: no single source locks
        // itself out, but the global ceiling (100) is reached.
        for source in 1..=MAX_PAIR_FAILURES_GLOBAL / MAX_PAIR_FAILURES_PER_SOURCE {
            let peer_addr = peer(&format!("192.0.2.{source}"));
            for _ in 0..MAX_PAIR_FAILURES_PER_SOURCE {
                let response = app
                    .clone()
                    .oneshot(pair_request("0000-0000", Some(peer_addr)))
                    .await
                    .unwrap();
                assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
            }
        }
        // A fresh source with the right code is now locked globally.
        let response = app
            .oneshot(pair_request(
                &state.code.for_sharing(),
                Some(peer("198.51.100.1")),
            ))
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::TOO_MANY_REQUESTS);
    }

    #[tokio::test]
    async fn info_serves_the_fingerprint_but_never_the_code() {
        let state = pairing();
        let code = state.code.for_sharing();
        let app = pairing_router(state.clone(), origin());
        let response = app
            .oneshot(
                Request::builder()
                    .method(Method::GET)
                    .uri("/local/v1/info")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body: serde_json::Value = serde_json::from_slice(
            &axum::body::to_bytes(response.into_body(), usize::MAX)
                .await
                .unwrap(),
        )
        .unwrap();
        assert_eq!(body["fingerprint"], state.key.fingerprint());
        assert!(
            !body.to_string().contains(&code),
            "the code is never served"
        );
    }
}
