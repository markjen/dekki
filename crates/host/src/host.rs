//! The local host daemon (#95).
//!
//! One [`Host`] is one authority for local tables, following #43
//! (`spec/LocalAuthority.tla`): the shared `dekki-service` handlers
//! over a store, served as HTTPS on the LAN, advertised over mDNS, with
//! local principals issued by the host key and turn deadlines delivered
//! by the in-process timer loop.
//!
//! The store is generic: the binary wires the memory store today. The
//! SQLite store (`dekki-store-sqlite`) is the intended store — the
//! daemon's kill/restart resume depends on it — but it cannot serve the
//! service yet: `SessionState`, `TableEvent` and `Principal` have no
//! serde implementations, so `SqliteStore<SessionState, TableEvent,
//! Principal>` does not implement `Store` (verified by the compiler;
//! see the remainder note on #95). Switching stores is one line in the
//! binary once #72 lands those implementations.
//!
//! What the daemon serves, on one HTTPS listener:
//!
//! * the `CardTableService` Connect routes and the rules catalog, from
//!   `dekki-service` (`service_router`, `catalog_router`);
//! * health probes on `/health` and `/healthz`;
//! * local pairing on `/local/v1/pair` and `/local/v1/info`.
//!
//! Sessions created here are reported with `Authority::Cloud` and
//! `Mode::Cloud` until the service learns to mark local tables
//! (`SessionState::create` and `Service::view` hardcode cloud); that is
//! a service change owned by the #73 remainder, recorded on #95.

use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use axum::http::HeaderValue;
use dekki_auth::{AuthError, LocalHostVerifier, Principal};
use dekki_service::Service;
use dekki_service::http::{catalog_router, health_router, service_router};
use dekki_service::machine::{SessionState, TableEvent, TableMachine};
use dekki_service::timer_gcp::system_principal;
use dekki_store::{MemoryStore, Store};
use tokio::sync::Notify;

use crate::code::LocalCode;
use crate::error::HostError;
use crate::key::{HostKey, data_dir};
use crate::mdns::Advertisement;
use crate::pairing::{Pairing, pairing_router};
use crate::shared_store::SharedStore;
use crate::timer::{DEFAULT_TIMER_INTERVAL, TimerLoop};
use crate::tls::TlsIdentity;

/// The default bind address: all interfaces, so LAN clients can reach
/// the daemon. Override with `DEKKI_HOST_ADDR` or `--addr`.
pub const DEFAULT_ADDR: &str = "0.0.0.0:8443";

/// The default allowed browser origin, matching `dekki-server`.
pub const DEFAULT_ORIGIN: &str = "http://localhost:8081";

/// The daemon's configuration: data directory, bind address, CORS
/// origin and timer poll interval.
#[derive(Clone, Debug)]
pub struct HostConfig {
    /// Where the host key, local code and (later) the SQLite file live.
    pub data_dir: PathBuf,
    /// The HTTPS bind address.
    pub addr: SocketAddr,
    /// The one allowed browser origin for CORS.
    pub origin: HeaderValue,
    /// How often the timer loop drains due deadlines.
    pub timer_interval: Duration,
}

impl HostConfig {
    /// Build the config from the environment: `DEKKI_HOST_DATA_DIR`,
    /// `DEKKI_HOST_ADDR`, `DEKKI_HOST_ORIGIN`. Defaults fill the rest.
    ///
    /// # Errors
    ///
    /// [`HostError::DataDir`], [`HostError::BindAddress`] or
    /// [`HostError::Origin`] for an unusable value.
    pub fn from_env() -> Result<Self, HostError> {
        let data_dir = data_dir()?;
        let addr = std::env::var("DEKKI_HOST_ADDR").unwrap_or_else(|_| DEFAULT_ADDR.to_owned());
        let addr: SocketAddr = addr
            .parse::<SocketAddr>()
            .map_err(|error| HostError::BindAddress(addr.clone(), error.to_string()))?;
        let origin =
            std::env::var("DEKKI_HOST_ORIGIN").unwrap_or_else(|_| DEFAULT_ORIGIN.to_owned());
        let origin: HeaderValue = origin
            .parse::<HeaderValue>()
            .map_err(|error| HostError::Origin(origin.clone(), error.to_string()))?;
        Ok(Self {
            data_dir,
            addr,
            origin,
            timer_interval: DEFAULT_TIMER_INTERVAL,
        })
    }
}

/// One local host authority: the service, the timer loop, the pairing
/// state and the TLS identity, over store `St`.
pub struct Host<St> {
    config: HostConfig,
    key: HostKey,
    code: LocalCode,
    pairing: Pairing,
    service: Service<SharedStore<St>, LocalHostVerifier>,
    timer: TimerLoop<SharedStore<St>, TableMachine>,
    tls: TlsIdentity,
}

impl<St> Host<St>
where
    St: Store<SessionState, TableEvent, Principal> + Send + Sync + 'static,
{
    /// Open a host over `store`: load or create the host key and local
    /// code in the data directory, build the service over the shared
    /// store, and build the TLS identity from the host key.
    ///
    /// # Errors
    ///
    /// [`HostError`] when the data directory, key, code or TLS identity
    /// cannot be established.
    pub fn open(config: HostConfig, store: St) -> Result<Self, HostError> {
        let key = HostKey::load_or_create(&config.data_dir)?;
        let code = LocalCode::load_or_create(&config.data_dir)?;
        let tls = TlsIdentity::from_host_key(&key)?;
        tls.write_cert_pem(&config.data_dir)?;
        let shared = SharedStore::new(store);
        let verifier = key.verifier();
        let service = Service::new(shared.clone(), verifier);
        let (timer, _scheduler) = TimerLoop::new(
            Arc::new(shared),
            TableMachine,
            system_principal(),
            config.timer_interval,
        );
        let pairing = Pairing::new(key.clone(), code);
        Ok(Self {
            config,
            key,
            code,
            pairing,
            service,
            timer,
            tls,
        })
    }

    /// The host fingerprint: the SHA-256 of the host public key.
    #[must_use]
    pub fn fingerprint(&self) -> String {
        self.key.fingerprint()
    }

    /// The local code as shown to the host owner.
    #[must_use]
    pub fn local_code(&self) -> String {
        self.code.for_sharing()
    }

    /// The short authentication string for this host (#103): what the
    /// host owner shows and a pairing client compares on its screen.
    #[must_use]
    pub fn sas(&self) -> String {
        self.pairing.sas()
    }

    /// The QR payload for this host on its bind address (#103):
    /// endpoint plus fingerprint plus local code. A daemon bound to
    /// `0.0.0.0` advertises its LAN address, never `0.0.0.0`.
    #[must_use]
    pub fn pairing_qr(&self) -> String {
        let host = crate::pairing::qr_host(self.config.addr);
        self.pairing
            .qr_payload(&host)
            .expect("the bind address, fingerprint and code build a payload")
            .encode()
    }

    /// The bind address the daemon serves on.
    #[must_use]
    pub const fn addr(&self) -> SocketAddr {
        self.config.addr
    }

    /// Issue a reconnect credential for local principal `subject`, the
    /// operator path around the pairing endpoint.
    ///
    /// # Errors
    ///
    /// [`AuthError::InvalidSubject`] for an empty or oversized subject,
    /// or [`AuthError::InvalidKey`] when signing fails.
    pub fn issue_credential(&self, subject: &str, ttl_s: u64) -> Result<String, AuthError> {
        self.pairing.issue_credential(subject, ttl_s)
    }

    /// The axum router: catalog, table service, pairing and health.
    /// Stateless except for the service state, so tests can serve it
    /// over plain HTTP.
    pub fn router(&self) -> Router {
        catalog_router(self.config.origin.clone())
            .merge(service_router(
                self.service.clone(),
                self.config.origin.clone(),
            ))
            .merge(pairing_router(
                self.pairing.clone(),
                self.config.origin.clone(),
            ))
            .merge(health_router(self.service.clone()))
    }

    /// Serve until Ctrl-C or SIGTERM: HTTPS on the bind address, the
    /// mDNS advertisement, and the timer loop. On shutdown the
    /// advertisement is withdrawn and the listener drains for up to five
    /// seconds. The advertisement is best-effort: a failed register
    /// warns on stderr and serving continues, so a host without
    /// multicast still serves its tables.
    ///
    /// # Errors
    ///
    /// [`HostError`] when the TLS config or the listener fails.
    pub async fn run(self) -> Result<(), HostError> {
        let rustls_config = self.tls.rustls_config().await?;
        let port = self.config.addr.port();
        // Discovery is best-effort: a host on a network without
        // multicast (or in a sandbox that blocks UDP sends) still serves
        // its tables — clients connect by address and local code — so a
        // failed advertisement is a loud warning, not a startup failure.
        let advertisement = match Advertisement::register(&self.key, &self.code, port) {
            Ok(advertisement) => Some(advertisement),
            Err(error) => {
                eprintln!(
                    "warning: mDNS advertisement failed ({error}); serving without discovery"
                );
                None
            }
        };
        print_startup(&self);
        let addr = self.config.addr;
        let router = self.router();
        let timer = self.timer;
        let shutdown = Arc::new(Notify::new());
        let timer_shutdown = Arc::clone(&shutdown);
        let timer_task = tokio::spawn(async move {
            timer.run_until(timer_shutdown).await;
        });
        let handle = axum_server::Handle::new();
        let serve = axum_server::bind_rustls(addr, rustls_config)
            .handle(handle.clone())
            .serve(router.into_make_service_with_connect_info::<SocketAddr>());
        let mut serve_task = tokio::spawn(serve);
        // A listener failure fails the daemon instead of hanging until
        // the shutdown signal and then exiting 0: the serve task is
        // awaited alongside the signal, and its error surfaces as
        // `HostError::Serve`.
        let serve_outcome = tokio::select! {
            result = &mut serve_task => result,
            () = wait_shutdown_signal() => {
                handle.graceful_shutdown(Some(Duration::from_secs(5)));
                shutdown.notify_waiters();
                serve_task.await
            }
        };
        timer_task.abort();
        if let Some(advertisement) = advertisement
            && let Err(error) = advertisement.unregister()
        {
            eprintln!("warning: mDNS unregister failed: {error}");
        }
        match serve_outcome {
            Ok(Ok(())) => Ok(()),
            Ok(Err(error)) => Err(HostError::Serve(error.to_string())),
            Err(error) => Err(HostError::Serve(error.to_string())),
        }
    }
}

/// Wait for Ctrl-C, or SIGTERM on Unix.
async fn wait_shutdown_signal() {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{SignalKind, signal};
        let mut terminate = signal(SignalKind::terminate()).expect("SIGTERM handler");
        tokio::select! {
            _ = tokio::signal::ctrl_c() => {},
            _ = terminate.recv() => {},
        }
    }
    #[cfg(not(unix))]
    {
        let _ = tokio::signal::ctrl_c().await;
    }
}

/// The startup line: fingerprint, address and local code. The code is
/// the operator's own pairing secret — the UI shows it by design — so
/// it is printed here for the operator, and never in request logs. The
/// SAS and the QR payload are printed alongside: both are
/// host-authentication values the operator shows to a pairing client,
/// not secrets.
fn print_startup<St>(host: &Host<St>)
where
    St: Store<SessionState, TableEvent, Principal> + Send + Sync + 'static,
{
    let line = serde_json::json!({
        "event": "host_started",
        "fingerprint": host.fingerprint(),
        "address": host.config.addr.to_string(),
        "local_code": host.local_code(),
        "sas": host.sas(),
        "pairing_qr": host.pairing_qr(),
        "data_dir": host.config.data_dir.to_string_lossy(),
    });
    println!("{line}");
}

/// A memory-store host, for the binary and for tests: the store until
/// the SQLite wiring lands (see the module docs).
pub fn memory_host(
    config: HostConfig,
) -> Result<Host<MemoryStore<SessionState, TableEvent, Principal>>, HostError> {
    Host::open(config, MemoryStore::default())
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::{Method, Request};
    use tower::ServiceExt;

    use std::path::Path;

    fn test_config(dir: &Path) -> HostConfig {
        HostConfig {
            data_dir: dir.to_path_buf(),
            addr: "127.0.0.1:0".parse().unwrap(),
            origin: HeaderValue::from_static("http://localhost:8081"),
            timer_interval: Duration::from_secs(1),
        }
    }

    #[tokio::test]
    async fn router_answers_health_without_auth() {
        let dir = tempfile::tempdir().expect("temp dir");
        let host = memory_host(test_config(dir.path())).expect("host opens");
        let response = host
            .router()
            .oneshot(
                Request::builder()
                    .method(Method::GET)
                    .uri("/health")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), axum::http::StatusCode::OK);
    }

    #[tokio::test]
    async fn router_rejects_unauthenticated_service_calls() {
        let dir = tempfile::tempdir().expect("temp dir");
        let host = memory_host(test_config(dir.path())).expect("host opens");
        let response = host
            .router()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/dekki.card.v1.CardTableService/GetSession")
                    .header("content-type", "application/proto")
                    .body(Body::from(vec![]))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), axum::http::StatusCode::UNAUTHORIZED);
    }

    #[test]
    fn open_is_idempotent_for_identity() {
        let dir = tempfile::tempdir().expect("temp dir");
        let path = dir.path().to_path_buf();
        let first = memory_host(test_config(&path)).expect("first open");
        let second = memory_host(test_config(&path)).expect("second open");
        assert_eq!(first.fingerprint(), second.fingerprint());
        assert_eq!(first.local_code(), second.local_code());
        assert!(path.join("host-key.der").exists());
        assert!(path.join("host.json").exists());
        assert!(path.join("host-cert.pem").exists());
    }
}
