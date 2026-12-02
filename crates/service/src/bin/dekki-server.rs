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
//! * `DEKKI_IDP_JWKS_PATH` or `DEKKI_IDP_JWKS_JSON` — the signing-key set
//!   for the Identity Platform verifier. Without keys every verification
//!   fails; the in-process key refresh lands with the deploy pipeline
//!   (#93). Either value may be given; the file wins when both are set.
//! * `DEKKI_TIMER_PROJECT_ID`, `DEKKI_TIMER_LOCATION`, `DEKKI_TIMER_QUEUE`,
//!   `DEKKI_TIMER_CALLBACK_URL`, `DEKKI_TIMER_INVOKER_EMAIL` — the Cloud
//!   Tasks timer config (#94), set by Terraform on Cloud Run. When any
//!   is unset the timer callback is not served.
//! * `DEKKI_TASK_JWKS_PATH` or `DEKKI_TASK_JWKS_JSON` — Google's OIDC
//!   signing-key set for timer deliveries, same file-or-inline shape as
//!   the IDP keys. Without keys the timer callback is not served: an
//!   endpoint that cannot verify its callers must not accept deliveries.
//!   The key refresh loop lands with the deploy pipeline (#93).
//!
//! The server keeps the `#54` interop catalog fixture on
//! `GetRuleCatalog`, serves the table-service RPCs, and answers liveness
//! probes on `/health` and `/healthz` and a store-backed readiness probe
//! on `/readyz`.

use std::time::{SystemTime, UNIX_EPOCH};

use axum::http::HeaderValue;
use dekki_auth::{AuthError, IdentityPlatformVerifier, Principal, Verifier};
use dekki_service::{
    Service,
    http::{catalog_router, health_router, service_router},
    logging::{emit_warn, scrub_text},
    machine::{SessionState, TableEvent},
    timer_gcp::{TaskOidcVerifier, TimerConfig, timer_router},
};
use dekki_store::MemoryStore;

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
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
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

    let verifier = match auth_mode.as_str() {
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
                AnyVerifier::Test(dekki_auth::TestVerifier)
            }
            #[cfg(not(feature = "test-principal"))]
            {
                return Err("DEKKI_AUTH_MODE=test needs the test-principal cargo feature".into());
            }
        }
        "identity-platform" => {
            let project = required_env("DEKKI_IDENTITY_PLATFORM_PROJECT")?;
            let mut verifier = IdentityPlatformVerifier::new(&project);
            load_keys(&mut verifier)?;
            AnyVerifier::IdentityPlatform(verifier)
        }
        other => {
            return Err(format!("unknown DEKKI_AUTH_MODE: {other}").into());
        }
    };
    let service = Service::new(MemoryStore::default(), verifier);

    let mut app = catalog_router(origin.clone())
        .merge(service_router(service.clone(), origin))
        .merge(health_router(service.clone()));
    if let Some(timer) = timer_app(&service) {
        app = app.merge(timer);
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

/// The timer callback router, when the timer config and the OIDC keys
/// are both present. Missing config or keys means the callback is not
/// served: without keys the endpoint could not verify its callers, so
/// failing closed is the only safe option. The deploy pipeline (#93)
/// supplies both on Cloud Run; local runs without them simply have no
/// timers.
fn timer_app(
    service: &Service<MemoryStore<SessionState, TableEvent, Principal>, AnyVerifier>,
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
    let jwks = match std::env::var("DEKKI_TASK_JWKS_PATH") {
        Ok(path) => std::fs::read_to_string(path).ok(),
        Err(_) => std::env::var("DEKKI_TASK_JWKS_JSON").ok(),
    };
    let Some(jwks) = jwks else {
        emit_warn(
            "timer_disabled",
            &[(
                "reason",
                serde_json::json!(
                    "no task OIDC keys: set DEKKI_TASK_JWKS_PATH or DEKKI_TASK_JWKS_JSON"
                ),
            )],
        );
        return None;
    };
    let mut verifier = TaskOidcVerifier::new(
        config.callback_url.clone(),
        config.invoker_service_account.clone(),
    );
    if let Err(error) = verifier.replace_keys(&jwks) {
        emit_warn(
            "timer_disabled",
            &[(
                "reason",
                serde_json::json!(scrub_text(&format!("bad task OIDC keys: {error}"))),
            )],
        );
        return None;
    }
    Some(timer_router(service.clone(), verifier))
}

/// Load the Identity Platform signing keys from a JWKS file or inline JSON.
/// Without keys the verifier starts empty and every credential fails with
/// `UnknownKey`; the deploy pipeline (#93) will add the refresh loop.
fn load_keys(verifier: &mut IdentityPlatformVerifier) -> Result<(), Box<dyn std::error::Error>> {
    let now_s = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let jwks = match std::env::var("DEKKI_IDP_JWKS_PATH") {
        Ok(path) => Some(std::fs::read_to_string(path)?),
        Err(_) => std::env::var("DEKKI_IDP_JWKS_JSON").ok(),
    };
    match jwks {
        Some(json) => {
            verifier.keys_mut().replace(&json, None, now_s)?;
            Ok(())
        }
        None => {
            emit_warn(
                "idp_keys_missing",
                &[(
                    "reason",
                    serde_json::json!(
                        "no Identity Platform signing keys configured \
                         (DEKKI_IDP_JWKS_PATH or DEKKI_IDP_JWKS_JSON); all credentials will fail verification"
                    ),
                )],
            );
            Ok(())
        }
    }
}
