//! Binary entrypoint for `dekki-server`.
//!
//! Configuration via environment:
//!
//! * `DEKKI_INTEROP_ADDR` — bind address. When unset, the server binds
//!   `0.0.0.0:${PORT:-8080}`: Cloud Run injects `PORT`, so a deployed
//!   revision passes its startup probe with no extra config; local runs
//!   default to port 8080.
//! * `DEKKI_INTEROP_ORIGIN` — the one allowed browser origin for CORS.
//!   Required in `identity-platform` mode (Terraform sets it per
//!   environment); in `test` mode it defaults to `http://localhost:8081`.
//! * `DEKKI_AUTH_MODE` — `identity-platform` (default) or `test`.
//!   `test` needs the `test-principal` cargo feature and must never be
//!   enabled in a production build: it accepts any well-formed test token.
//! * `DEKKI_IDENTITY_PLATFORM_PROJECT` — the Identity Platform project ID.
//!   Required in `identity-platform` mode (Terraform sets it to the
//!   environment's project); there is no default, so a misconfigured
//!   deployment refuses to start instead of verifying tokens against
//!   the wrong project. Account deletion (#97) deletes users from
//!   this same project through the Identity Toolkit admin API,
//!   authorized as the runtime identity (needs
//!   `firebaseauth.users.delete`, #787; without it deletions stay
//!   `Retired` and retry-safe).
//! * `DEKKI_IDP_JWKS_PATH` or `DEKKI_IDP_JWKS_JSON` — an override signing-key
//!   set for the Identity Platform verifier, for tests and local runs.
//!   In production the refresher fetches Google's JWKS itself
//!   (`#291`); either value may be given, and the file wins when both
//!   are set. Without keys the server starts unready and every
//!   credential fails until the first fetch lands.
//! * `DEKKI_REPORTS_FIRESTORE_PROJECT` — the Firestore project holding
//!   the durable name-report queue (#71). When set, reports go to
//!   Firestore (`name_reports` / `name_report_rate_limits`); when unset
//!   they stay in process memory. A set-but-unreachable project fails
//!   startup rather than silently losing reports.
//! * `DEKKI_TIMER_PROJECT_ID`, `DEKKI_TIMER_LOCATION`, `DEKKI_TIMER_QUEUE`,
//!   `DEKKI_TIMER_CALLBACK_URL`, `DEKKI_TIMER_INVOKER_EMAIL` — the Cloud
//!   Tasks timer config (#94), set by Terraform on Cloud Run. When any
//!   is unset the timer callback is not served.
//! * `DEKKI_TASK_JWKS_PATH` or `DEKKI_TASK_JWKS_JSON` — an override OIDC
//!   signing-key set for timer deliveries, for tests and local runs.
//!   In production the refresher fetches Google's OIDC certs itself
//!   (`#291`). Without keys the timer callback is not served: an
//!   endpoint that cannot verify its callers must not accept deliveries.
//! * `DEKKI_INVITE_INDEX_KEYS` — the invite index keys (#73): a
//!   comma-separated list of `version:hex32` pairs, e.g.
//!   `1:aa…aa,2:bb…bb`. The highest version is current; the
//!   next-highest is the previous version, kept for the rotation grace
//!   window. Required in `identity-platform` mode (Terraform sets it
//!   per environment); in `test` mode the server falls back to
//!   ephemeral per-process keys with a warning.
//! * `DEKKI_INVITE_WRAP_KEY` — the invite envelope wrapping key (#73):
//!   one hex32 key. Required alongside `DEKKI_INVITE_INDEX_KEYS` in
//!   `identity-platform` mode; the two must be set together.
//! * `DEKKI_STORE` — where table state lives: `firestore:<project>`,
//!   the `(default)` Firestore database in that project (Terraform sets
//!   it on Cloud Run, #290); `sqlite:<path>`, a durable SQLite database
//!   for dev and test runs (#276); or `memory`, lost on restart. Values
//!   cross the JSON codec in `dekki_service::storage`. Required in
//!   `identity-platform` mode, which refuses `memory`: an in-memory
//!   store loses every table on scale-to-zero and splits state across
//!   instances. In `test` mode it defaults to `memory`.
//!
//! Both key sets refresh in process (`#291`): a background task
//! fetches each JWKS, respects `Cache-Control: max-age`, and swaps
//! the keys atomically, and a request whose token carries an unknown
//! `kid` triggers one forced refresh and a single retry. A failed
//! refresh keeps the last good keys. Verification itself never does
//! I/O.
//!
//! The server keeps the `#54` interop catalog fixture on
//! `GetRuleCatalog`, serves the table-service RPCs, and answers liveness
//! probes on `/health` and `/healthz` and a store-backed readiness probe
//! on `/readyz` (which also requires the signing keys to have loaded).
//! Deployed on Cloud Run, `/healthz` is unreachable (the frontend
//! reserves it), so external probes use `/health` and `/readyz`.

use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use axum::http::{HeaderName, HeaderValue};
use dekki_auth::{AuthError, IdentityPlatformVerifier, Principal, Verifier};
use dekki_invite::{Kms, LocalKms};
use dekki_service::{
    Service,
    account::IdentityToolkitDeleter,
    http::{catalog_router, health_router, service_router},
    jwks_refresh::{IDP_JWKS_URL, JwksRefresher, TASK_JWKS_URL, http_fetch},
    logging::{emit_warn, install_panic_hook, log_reported_error, scrub_text},
    safety::FirestoreReportStore,
    storage::SharedStore,
    timer_gcp::{ComputerMoveTaskScheduler, TaskOidcVerifier, TimerConfig, timer_router},
};
use dekki_store::MemoryStore;
use dekki_store_firestore::FirestoreStore;
use dekki_store_sqlite::SqliteStore;
use tower_http::set_header::SetResponseHeaderLayer;
use zeroize::Zeroizing;

/// The verifier the binary runs with: Identity Platform in the cloud, the
/// test verifier for local development (feature-gated, never in production).
enum AnyVerifier {
    #[cfg(feature = "test-principal")]
    Test(dekki_auth::TestVerifier),
    IdentityPlatform(IdentityPlatformVerifier),
}

impl Verifier for AnyVerifier {
    fn verify(&self, credential: &str, now_s: u64) -> Result<Principal, AuthError> {
        match self {
            #[cfg(feature = "test-principal")]
            Self::Test(verifier) => verifier.verify(credential, now_s),
            Self::IdentityPlatform(verifier) => verifier.verify(credential, now_s),
        }
    }

    fn keys_ready(&self) -> bool {
        match self {
            #[cfg(feature = "test-principal")]
            Self::Test(verifier) => verifier.keys_ready(),
            Self::IdentityPlatform(verifier) => verifier.keys_ready(),
        }
    }
}

fn main() {
    // First, before anything that can panic: panics and fatal errors
    // are scrubbed reported errors for Cloud Error Reporting, never
    // the runtime's unscrubbed stderr print (#101).
    install_panic_hook();
    if let Err(error) = serve() {
        log_reported_error("fatal", &format!("{error:?}"), &[]);
        std::process::exit(1);
    }
}

fn serve() -> Result<(), Box<dyn std::error::Error>> {
    // Build the blocking JWKS client before entering the runtime:
    // reqwest documents that blocking `ClientBuilder::build()` panics
    // when called from within an async runtime, and in debug builds
    // its internal wait builds a throwaway runtime and drops it while
    // the outer runtime is active — the server died at startup on
    // every debug run (#306). The fetches themselves run on the
    // blocking thread pool, so they never stall the async workers.
    let http_client = reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(30))
        .build()?;
    tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?
        .block_on(run(http_client))
}

async fn run(http_client: reqwest::blocking::Client) -> Result<(), Box<dyn std::error::Error>> {
    let address = bind_address()?;
    let auth_mode = std::env::var("DEKKI_AUTH_MODE").unwrap_or_else(|_| "identity-platform".into());

    // In identity-platform mode the project and origin are required:
    // silently defaulting the project to dekki-prod would verify staging
    // tokens against production, and a default origin would let a
    // misconfigured deployment serve CORS for localhost. Refusing to
    // start makes the misconfiguration visible instead. Test mode keeps
    // the local default origin (see #290).
    let origin = match auth_mode.as_str() {
        "identity-platform" => required_env("DEKKI_INTEROP_ORIGIN")?,
        _ => {
            std::env::var("DEKKI_INTEROP_ORIGIN").unwrap_or_else(|_| "http://localhost:8081".into())
        }
    };
    let origin: HeaderValue = origin.parse()?;

    let (verifier, idp_refresher, identity_deleter) = match auth_mode.as_str() {
        "test" => {
            #[cfg(feature = "test-principal")]
            {
                emit_warn(
                    "test_verifier_enabled",
                    &[(
                        "detail",
                        serde_json::json!(
                            "dekki-server is running with the test verifier; never use this in production"
                        ),
                    )],
                );
                (AnyVerifier::Test(dekki_auth::TestVerifier), None, None)
            }
            #[cfg(not(feature = "test-principal"))]
            {
                return Err("DEKKI_AUTH_MODE=test needs the test-principal cargo feature".into());
            }
        }
        "identity-platform" => {
            let project = required_env("DEKKI_IDENTITY_PLATFORM_PROJECT")?;
            let verifier = IdentityPlatformVerifier::new(&project);
            load_env_keys(&verifier)?;
            let refresher = Arc::new(JwksRefresher::new(
                IDP_JWKS_URL,
                Arc::new(verifier.clone()),
                Arc::new({
                    let client = http_client.clone();
                    move |url| http_fetch(&client, url)
                }),
            ));
            tokio::spawn(Arc::clone(&refresher).run());
            // Account deletion (#97): the Identity Toolkit admin
            // deleter for the same project, authorized as the runtime
            // identity. It needs `firebaseauth.users.delete` on that
            // identity (#787); until the grant lands its calls answer
            // 403 and deletions stay `Retired` and retry-safe.
            // Reuse the blocking client built before the runtime
            // started (#306): building one here would panic.
            let deleter = IdentityToolkitDeleter::identity_platform(http_client.clone(), &project);
            (
                AnyVerifier::IdentityPlatform(verifier),
                Some(refresher),
                Some(deleter),
            )
        }
        other => {
            return Err(format!("unknown DEKKI_AUTH_MODE: {other}").into());
        }
    };
    let service = reports_service(table_store(&auth_mode)?, verifier)?;
    let service = match idp_refresher {
        Some(refresher) => service.with_key_refresher(refresher),
        None => service,
    };
    let service = match identity_deleter {
        Some(deleter) => service.with_identity_deleter(Arc::new(deleter)),
        None => service,
    };
    // The invite KMS: configured keys in identity-platform mode,
    // ephemeral per-process keys (with a warning) in test mode.
    let service = match invite_kms_from_env(&auth_mode)? {
        Some((kms, current, previous)) => service.with_invite_kms(kms, current, previous),
        None => service,
    };

    // The timer setup decides both halves together (#1564): the
    // callback router and the computer-move scheduler attach only
    // when the config and OIDC keys are present, so a scheduled
    // computer move always has a delivery endpoint, and the service
    // clones in every router share the one scheduler.
    let timer = timer_setup(&http_client).await;
    let service = match &timer {
        Some((config, _, _)) => match ComputerMoveTaskScheduler::cloud_tasks(config.clone()) {
            Ok(scheduler) => service.with_computer_move_scheduler(Arc::new(scheduler)),
            Err(error) => {
                emit_warn(
                    "computer_move_scheduler_disabled",
                    &[(
                        "reason",
                        serde_json::json!(scrub_text(&format!(
                            "could not build the Cloud Tasks client: {error}"
                        ))),
                    )],
                );
                service
            }
        },
        None => service,
    };
    let mut app = catalog_router(origin.clone())
        .merge(service_router(service.clone(), origin))
        .merge(health_router(service.clone()));
    if let Some((_, verifier, refresher)) = timer {
        app = app.merge(timer_router(service, verifier, Some(refresher)));
    }
    if let Ok(revision) = std::env::var("K_REVISION") {
        app = app.layer(SetResponseHeaderLayer::overriding(
            HeaderName::from_static("x-dekki-revision"),
            HeaderValue::from_str(&revision)?,
        ));
    }
    let listener = tokio::net::TcpListener::bind(address).await?;
    axum::serve(listener, app).await?;
    Ok(())
}

/// The bind address: `DEKKI_INTEROP_ADDR` when set, otherwise
/// `0.0.0.0:${PORT:-8080}`. Cloud Run injects `PORT` and requires the
/// service to listen on all interfaces; binding loopback would fail
/// the startup probe (see #290).
fn bind_address() -> Result<String, Box<dyn std::error::Error>> {
    if let Ok(address) = std::env::var("DEKKI_INTEROP_ADDR") {
        return Ok(address);
    }
    let port = match std::env::var("PORT") {
        Ok(port) => {
            let port = port
                .parse::<u16>()
                .map_err(|_| format!("invalid PORT value {port:?}: expected a TCP port number"))?;
            if port == 0 {
                return Err("invalid PORT value \"0\": expected a TCP port number".into());
            }
            port
        }
        Err(_) => 8080,
    };
    Ok(format!("0.0.0.0:{port}"))
}

/// One required env var: an unset or empty value is a startup error,
/// not a silent default.
fn required_env(name: &str) -> Result<String, Box<dyn std::error::Error>> {
    match std::env::var(name) {
        Ok(value) if !value.is_empty() => Ok(value),
        _ => Err(format!("{name} is required in identity-platform mode; set it (Terraform sets it per environment)").into()),
    }
}

/// The service this binary serves: the configured table store with the
/// configured verifier. Naming it keeps the `reports_service` return
/// type under clippy's complexity limit.
type DekkiService = Service<SharedStore, AnyVerifier>;

/// Open the table store named by `DEKKI_STORE` (see the module docs).
/// In `identity-platform` mode the setting is required and must name a
/// durable store.
fn table_store(auth_mode: &str) -> Result<SharedStore, Box<dyn std::error::Error>> {
    let setting = std::env::var("DEKKI_STORE").unwrap_or_default();
    let setting = setting.trim();
    let cloud = auth_mode == "identity-platform";
    if cloud && matches!(setting, "" | "memory") {
        return Err(
            "DEKKI_STORE must name a durable store (firestore:<project> or sqlite:<path>) \
             in identity-platform mode; refusing to start on the in-memory store"
                .into(),
        );
    }
    if matches!(setting, "" | "memory") {
        return Ok(SharedStore::new(MemoryStore::default()));
    }
    if let Some(project) = setting.strip_prefix("firestore:")
        && !project.is_empty()
    {
        let store = FirestoreStore::open(project)
            .map_err(|error| format!("Firestore table store unavailable in {project}: {error}"))?;
        return Ok(SharedStore::new(store));
    }
    if let Some(path) = setting.strip_prefix("sqlite:")
        && !path.is_empty()
    {
        let store = SqliteStore::open(path)
            .map_err(|error| format!("SQLite table store unavailable at {path}: {error}"))?;
        return Ok(SharedStore::new(store));
    }
    Err(format!(
        "unknown DEKKI_STORE value {setting:?}: expected firestore:<project>, sqlite:<path> or memory"
    )
    .into())
}

/// Build the service: reports go to Firestore when
/// `DEKKI_REPORTS_FIRESTORE_PROJECT` names a project, and stay in process
/// memory otherwise (#71). A configured-but-unreachable project fails
/// startup rather than silently losing reports.
fn reports_service(
    store: SharedStore,
    verifier: AnyVerifier,
) -> Result<DekkiService, Box<dyn std::error::Error>> {
    match std::env::var("DEKKI_REPORTS_FIRESTORE_PROJECT") {
        Ok(project) if !project.trim().is_empty() => {
            let reports = FirestoreReportStore::open(project.trim())
                .map_err(|error| format!("report store unavailable: {error}"))?;
            Ok(Service::with_report_store(
                store,
                verifier,
                Arc::new(reports),
            ))
        }
        _ => Ok(Service::new(store, verifier)),
    }
}

/// The configured invite KMS plus its current and previous index versions.
type InviteKmsConfig = (Arc<dyn Kms + Send + Sync>, u32, Option<u32>);

/// The parsed `DEKKI_INVITE_INDEX_KEYS` value: index-key versions with
/// their keys.
type InviteIndexKeys = Vec<(u32, Zeroizing<[u8; 32]>)>;

/// The invite KMS from the environment (#73): `DEKKI_INVITE_INDEX_KEYS`
/// and `DEKKI_INVITE_WRAP_KEY` together, or neither. In
/// identity-platform mode both are required — without the keys the
/// server cannot open invite envelopes, so a misconfigured deployment
/// refuses to start instead of minting codes it can never resolve. In
/// test mode an unset pair falls back to the ephemeral per-process keys
/// in `Service::new`, with a warning; a set-but-malformed pair still
/// fails loudly. Returns the KMS plus the current and previous index
/// versions, or `None` for the ephemeral fallback.
fn invite_kms_from_env(
    auth_mode: &str,
) -> Result<Option<InviteKmsConfig>, Box<dyn std::error::Error>> {
    let index_keys = std::env::var("DEKKI_INVITE_INDEX_KEYS")
        .ok()
        .filter(|value| !value.is_empty());
    let wrap_key = std::env::var("DEKKI_INVITE_WRAP_KEY")
        .ok()
        .filter(|value| !value.is_empty());
    match (index_keys, wrap_key) {
        (Some(_), None) | (None, Some(_)) => {
            Err("DEKKI_INVITE_INDEX_KEYS and DEKKI_INVITE_WRAP_KEY must be set together".into())
        }
        (None, None) if auth_mode == "identity-platform" => Err(
            "DEKKI_INVITE_INDEX_KEYS and DEKKI_INVITE_WRAP_KEY are required in identity-platform mode; set them (Terraform sets them per environment)".into(),
        ),
        (None, None) => {
            emit_warn(
                "ephemeral_invite_kms",
                &[(
                    "detail",
                    serde_json::json!(
                        "no invite keys configured; envelopes cannot be opened after a restart"
                    ),
                )],
            );
            Ok(None)
        }
        (Some(index_keys), Some(wrap_key)) => {
            let keys = parse_invite_index_keys(&index_keys)?;
            let wrapping = hex32(&wrap_key, "DEKKI_INVITE_WRAP_KEY")?;
            let (current, previous) = invite_versions(&keys);
            let kms = LocalKms::new(keys, wrapping)?;
            Ok(Some((Arc::new(kms), current, previous)))
        }
    }
}

/// The current and previous index versions from parsed keys: the
/// highest version is current, the next-highest is previous (kept for
/// the rotation grace window), or `None` with a single version.
fn invite_versions(keys: &[(u32, Zeroizing<[u8; 32]>)]) -> (u32, Option<u32>) {
    let mut versions: Vec<u32> = keys.iter().map(|(version, _)| *version).collect();
    versions.sort_unstable();
    let current = *versions.last().expect("at least one index key");
    let previous = versions.iter().rev().nth(1).copied();
    (current, previous)
}

/// Parse `DEKKI_INVITE_INDEX_KEYS`: a comma-separated list of
/// `version:hex32` pairs. Blank entries are skipped; an empty value
/// lists no keys.
fn parse_invite_index_keys(value: &str) -> Result<InviteIndexKeys, Box<dyn std::error::Error>> {
    let mut keys = Vec::new();
    for (index, pair) in value.split(',').enumerate() {
        let pair = pair.trim();
        if pair.is_empty() {
            continue;
        }
        let entry = format!("DEKKI_INVITE_INDEX_KEYS entry {}", index + 1);
        let (version, hex) = pair
            .split_once(':')
            .ok_or_else(|| format!("invalid {entry}: expected version:hex32"))?;
        let version: u32 = version
            .trim()
            .parse()
            .map_err(|_| format!("invalid {entry}: expected a numeric version"))?;
        keys.push((version, hex32(hex, &entry)?));
    }
    if keys.is_empty() {
        return Err("DEKKI_INVITE_INDEX_KEYS must list at least one version:hex32 pair".into());
    }
    Ok(keys)
}

/// One 32-byte key as 64 hex characters (no `hex` dependency for a
/// single decode site).
fn hex32(value: &str, var: &str) -> Result<Zeroizing<[u8; 32]>, Box<dyn std::error::Error>> {
    let bytes = value.trim().as_bytes();
    if bytes.len() != 64 {
        return Err(format!("invalid {var}: expected 64 hex characters").into());
    }
    let mut key = [0u8; 32];
    for (index, chunk) in bytes.as_chunks::<2>().0.iter().enumerate() {
        key[index] = (hex_nibble(chunk[0], var)? << 4) | hex_nibble(chunk[1], var)?;
    }
    Ok(Zeroizing::new(key))
}

fn hex_nibble(byte: u8, var: &str) -> Result<u8, Box<dyn std::error::Error>> {
    match byte {
        b'0'..=b'9' => Ok(byte - b'0'),
        b'a'..=b'f' => Ok(byte - b'a' + 10),
        b'A'..=b'F' => Ok(byte - b'A' + 10),
        _ => Err(format!("invalid {var}: expected 64 hex characters").into()),
    }
}

/// The timer config, delivery verifier and key refresher, when the
/// config and the OIDC keys are both present. Missing config or keys
/// means the callback is not served and no computer move is
/// scheduled: without keys the endpoint could not verify its
/// callers, so failing closed is the only safe option. The deploy
/// pipeline (#93) supplies the config on Cloud Run; local runs
/// without it simply have no timers. Keys come from the environment
/// (test/local override) or from one initial fetch of Google's OIDC
/// certs; the background refresh keeps them current after that.
async fn timer_setup(
    http_client: &reqwest::blocking::Client,
) -> Option<(TimerConfig, TaskOidcVerifier, Arc<JwksRefresher>)> {
    let config = match TimerConfig::from_env() {
        Ok(config) => config,
        Err(error) => {
            emit_warn(
                "timer_disabled",
                &[(
                    "reason",
                    serde_json::json!(scrub_text(&format!(
                        "{error}; set the DEKKI_TIMER_* env vars to enable it"
                    ))),
                )],
            );
            return None;
        }
    };
    let verifier = TaskOidcVerifier::new(
        config.callback_url.clone(),
        config.invoker_service_account.clone(),
    );
    let from_env = match env_jwks("DEKKI_TASK_JWKS_PATH", "DEKKI_TASK_JWKS_JSON") {
        Ok(Some(jwks)) => match verifier.replace_keys(&jwks, None) {
            Ok(()) => true,
            Err(error) => {
                emit_warn(
                    "timer_disabled",
                    &[(
                        "reason",
                        serde_json::json!(scrub_text(&format!("bad task OIDC keys: {error}"))),
                    )],
                );
                return None;
            }
        },
        Ok(None) => false,
        Err(error) => {
            emit_warn(
                "timer_disabled",
                &[(
                    "reason",
                    serde_json::json!(scrub_text(&format!(
                        "could not read task OIDC keys: {error}"
                    ))),
                )],
            );
            return None;
        }
    };
    let refresher = Arc::new(JwksRefresher::new(
        TASK_JWKS_URL,
        Arc::new(verifier.clone()),
        Arc::new({
            let client = http_client.clone();
            move |url| http_fetch(&client, url)
        }),
    ));
    if !from_env {
        // No override keys: one initial fetch now. If it fails the
        // callback stays unserved rather than accepting deliveries
        // it cannot verify; the next deploy retries.
        if let Err(error) = refresher.refresh_once().await {
            emit_warn(
                "timer_disabled",
                &[(
                    "reason",
                    serde_json::json!(scrub_text(&format!(
                        "could not fetch task OIDC keys: {error}"
                    ))),
                )],
            );
            return None;
        }
    }
    tokio::spawn(Arc::clone(&refresher).run());
    Some((config, verifier, refresher))
}

/// Load the Identity Platform signing keys from a JWKS file or inline
/// JSON, when the environment overrides them (tests and local runs).
/// Without an override the refresher fetches Google's JWKS itself;
/// the server starts unready until that first fetch lands.
fn load_env_keys(verifier: &IdentityPlatformVerifier) -> Result<(), Box<dyn std::error::Error>> {
    let Some(json) = env_jwks("DEKKI_IDP_JWKS_PATH", "DEKKI_IDP_JWKS_JSON")? else {
        return Ok(());
    };
    let now_s = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    verifier.refresh(&json, None, now_s)?;
    Ok(())
}

/// A JWKS override from the environment: the file wins when both the
/// file and the inline form are set. `None` when neither is set; a
/// file that cannot be read is an error, so a typo fails loudly
/// instead of silently starting with no keys.
fn env_jwks(path_var: &str, json_var: &str) -> Result<Option<String>, Box<dyn std::error::Error>> {
    match std::env::var(path_var) {
        Ok(path) => Ok(Some(std::fs::read_to_string(path)?)),
        Err(_) => Ok(std::env::var(json_var).ok()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(byte: u8) -> Zeroizing<[u8; 32]> {
        Zeroizing::new([byte; 32])
    }

    #[test]
    fn invite_index_keys_parse_versions_and_keys() {
        let keys = parse_invite_index_keys(&format!("1:{},2:{}", "aa".repeat(32), "bb".repeat(32)))
            .expect("two valid pairs parse");
        assert_eq!(keys.len(), 2);
        assert_eq!(keys[0].0, 1);
        assert_eq!(keys[0].1.as_ref(), &[0xaa; 32]);
        assert_eq!(keys[1].0, 2);
        assert_eq!(keys[1].1.as_ref(), &[0xbb; 32]);
    }

    #[test]
    fn invite_index_keys_reject_malformed_values() {
        assert!(parse_invite_index_keys("").is_err());
        assert!(parse_invite_index_keys("1").is_err());
        assert!(parse_invite_index_keys("x:aa").is_err());
        assert!(parse_invite_index_keys("1:aa").is_err());
        assert!(parse_invite_index_keys("1:zz").is_err());
    }

    #[test]
    fn invite_index_key_errors_include_the_position_without_the_value() {
        let valid = format!("1:{}", "aa".repeat(32));
        let sentinel = "test-only-key-material";
        for invalid in [
            sentinel.to_owned(),
            format!("{sentinel}:{}", "bb".repeat(32)),
            format!("2:{sentinel}"),
        ] {
            let error = parse_invite_index_keys(&format!("{valid},,{invalid}"))
                .expect_err("malformed key entry is refused")
                .to_string();
            assert!(error.contains("DEKKI_INVITE_INDEX_KEYS entry 3"));
            assert!(!error.contains(sentinel));
        }
    }

    #[test]
    fn invite_versions_pick_highest_and_next_highest() {
        assert_eq!(invite_versions(&[(1, key(0x11))]), (1, None));
        assert_eq!(
            invite_versions(&[(1, key(0x11)), (2, key(0x22))]),
            (2, Some(1))
        );
        assert_eq!(
            invite_versions(&[(3, key(0x33)), (1, key(0x11)), (2, key(0x22))]),
            (3, Some(2))
        );
    }

    #[test]
    fn hex32_decodes_both_cases() {
        assert_eq!(
            hex32(&"ab".repeat(32), "TEST")
                .expect("lowercase parses")
                .as_ref(),
            &[0xab; 32]
        );
        assert_eq!(
            hex32(&"AB".repeat(32), "TEST")
                .expect("uppercase parses")
                .as_ref(),
            &[0xab; 32]
        );
        assert!(hex32("ab", "TEST").is_err());
        assert!(hex32(&"zz".repeat(32), "TEST").is_err());
    }
}
