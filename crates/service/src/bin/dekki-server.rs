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
//!   the wrong project.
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

use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use axum::http::{HeaderName, HeaderValue};
use dekki_auth::{AuthError, IdentityPlatformVerifier, Principal, Verifier};
use dekki_service::{
    Service,
    http::{catalog_router, health_router, service_router},
    jwks_refresh::{IDP_JWKS_URL, JwksRefresher, TASK_JWKS_URL, http_fetch},
    logging::{emit_warn, scrub_text},
    machine::{SessionState, TableEvent},
    safety::FirestoreReportStore,
    timer_gcp::{TaskOidcVerifier, TimerConfig, timer_router},
};
use dekki_store::MemoryStore;
use tower_http::set_header::SetResponseHeaderLayer;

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

fn main() -> Result<(), Box<dyn std::error::Error>> {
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

    let (verifier, idp_refresher) = match auth_mode.as_str() {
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
                (AnyVerifier::Test(dekki_auth::TestVerifier), None)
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
            (AnyVerifier::IdentityPlatform(verifier), Some(refresher))
        }
        other => {
            return Err(format!("unknown DEKKI_AUTH_MODE: {other}").into());
        }
    };
    let service = reports_service(verifier)?;
    let service = match idp_refresher {
        Some(refresher) => service.with_key_refresher(refresher),
        None => service,
    };

    let mut app = catalog_router(origin.clone())
        .merge(service_router(service.clone(), origin))
        .merge(health_router(service.clone()));
    if let Some(timer) = timer_app(&service, &http_client).await {
        app = app.merge(timer);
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

/// The service this binary serves: in-memory tables with the configured
/// verifier. Naming it keeps the `reports_service` return type under
/// clippy's complexity limit.
type DekkiService = Service<MemoryStore<SessionState, TableEvent, Principal>, AnyVerifier>;

/// Build the service: reports go to Firestore when
/// `DEKKI_REPORTS_FIRESTORE_PROJECT` names a project, and stay in process
/// memory otherwise (#71). A configured-but-unreachable project fails
/// startup rather than silently losing reports.
fn reports_service(verifier: AnyVerifier) -> Result<DekkiService, Box<dyn std::error::Error>> {
    match std::env::var("DEKKI_REPORTS_FIRESTORE_PROJECT") {
        Ok(project) if !project.trim().is_empty() => {
            let reports = FirestoreReportStore::open(project.trim())
                .map_err(|error| format!("report store unavailable: {error}"))?;
            Ok(Service::with_report_store(
                MemoryStore::default(),
                verifier,
                Arc::new(reports),
            ))
        }
        _ => Ok(Service::new(MemoryStore::default(), verifier)),
    }
}

/// The timer callback router, when the timer config and the OIDC keys
/// are both present. Missing config or keys means the callback is not
/// served: without keys the endpoint could not verify its callers, so
/// failing closed is the only safe option. The deploy pipeline (#93)
/// supplies the config on Cloud Run; local runs without it simply
/// have no timers. Keys come from the environment (test/local
/// override) or from one initial fetch of Google's OIDC certs; the
/// background refresh keeps them current after that.
async fn timer_app(
    service: &Service<MemoryStore<SessionState, TableEvent, Principal>, AnyVerifier>,
    http_client: &reqwest::blocking::Client,
) -> Option<axum::Router> {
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
    Some(timer_router(service.clone(), verifier, Some(refresher)))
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
