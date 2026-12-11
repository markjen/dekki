//! The local host daemon (#95).
//!
//! One [`Host`] is one authority for local tables, following #43
//! (`spec/LocalAuthority.tla`): the shared `dekki-service` handlers
//! over a store, served as HTTPS on the LAN, advertised over mDNS, with
//! local principals issued by the host key and turn deadlines delivered
//! by the in-process timer loop.
//!
//! The store is generic. The binary and the mobile embedding run on the
//! SQLite store (`dekki-store-sqlite`, #72) in `<data_dir>/dekki.db`
//! through [`sqlite_host`], so a killed or restarted daemon resumes
//! from committed state (#43). [`memory_host`] keeps the memory store
//! for tests that need no disk.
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
use dekki_store_sqlite::SqliteStore;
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
            TableMachine::default(),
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
    /// endpoint plus fingerprint plus local code. `addr` is the bound
    /// address — the OS-assigned port when the config bound port `0` —
    /// so the QR carries a port clients can reach. A port-`0` address
    /// cannot build a payload: the caller must pass the bound address.
    #[must_use]
    pub fn pairing_qr(&self, addr: SocketAddr) -> String {
        let host = crate::pairing::qr_host(addr);
        self.pairing
            .qr_payload(&host)
            .expect("the bound address, fingerprint and code build a payload")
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
    /// This is [`Self::bind`] followed by [`BoundHost::run_until`] with
    /// a shutdown signal driven by Ctrl-C / SIGTERM. Embedders use
    /// `bind` + `run_until` directly so they can stop the host
    /// programmatically and learn the bound port.
    ///
    /// # Errors
    ///
    /// [`HostError`] when the TLS config, the listener, or serving fails.
    pub async fn run(self) -> Result<(), HostError> {
        let bound = self.bind().await?;
        let shutdown = Arc::new(Notify::new());
        let signal_shutdown = Arc::clone(&shutdown);
        tokio::spawn(async move {
            wait_shutdown_signal().await;
            // `notify_one`, not `notify_waiters`: `run_until` is the
            // single waiter on this `Notify`, and a signal arriving
            // before its first poll is stored as a permit instead of
            // being lost.
            signal_shutdown.notify_one();
        });
        bound.run_until(shutdown).await
    }

    /// Bind the HTTPS listener and register the mDNS advertisement,
    /// without serving yet. The bound address — including the OS-assigned
    /// port when the config binds port `0` — is available from the
    /// returned [`BoundHost::addr`] before any client connects, which is
    /// what an embedder needs to publish the port to its UI.
    ///
    /// Binding is eager: a listener failure surfaces here as
    /// [`HostError::Serve`], before the advertisement is registered or
    /// the startup line is printed, exactly as the daemon's `run`
    /// reported it from the serve task.
    ///
    /// # Errors
    ///
    /// [`HostError::Tls`] when the TLS config cannot be built,
    /// [`HostError::Serve`] when the listener cannot bind.
    pub async fn bind(self) -> Result<BoundHost<St>, HostError> {
        let rustls_config = self.tls.rustls_config().await?;
        let listener = std::net::TcpListener::bind(self.config.addr)
            .map_err(|error| HostError::Serve(error.to_string()))?;
        listener
            .set_nonblocking(true)
            .map_err(|error| HostError::Serve(error.to_string()))?;
        let bound_addr = listener
            .local_addr()
            .map_err(|error| HostError::Serve(error.to_string()))?;
        let port = bound_addr.port();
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
        print_startup(&self, bound_addr);
        Ok(BoundHost {
            host: self,
            listener,
            rustls_config,
            advertisement,
        })
    }
}

/// A host bound to its HTTPS listener: [`Host::bind`] has opened the
/// socket and registered the mDNS advertisement, and
/// [`BoundHost::run_until`] serves until the caller signals shutdown.
/// The embedder (the mobile FFI, #104) owns the shutdown signal, so the
/// host can be stopped without process signals.
pub struct BoundHost<St> {
    host: Host<St>,
    listener: std::net::TcpListener,
    rustls_config: axum_server::tls_rustls::RustlsConfig,
    advertisement: Option<Advertisement>,
}

impl<St> BoundHost<St>
where
    St: Store<SessionState, TableEvent, Principal> + Send + Sync + 'static,
{
    /// The address the listener is bound to: the config address with
    /// the OS-assigned port filled in when the config bound port `0`.
    #[must_use]
    pub fn addr(&self) -> SocketAddr {
        self.listener
            .local_addr()
            .expect("bound listener has an address")
    }

    /// Serve until `shutdown` is notified: the timer loop and the HTTPS
    /// listener run together, and on shutdown the advertisement is
    /// withdrawn and the listener drains for up to five seconds. A
    /// listener failure fails the host instead of hanging until the
    /// shutdown signal and then exiting 0: the serve task is awaited
    /// alongside the signal, and its error surfaces as
    /// [`HostError::Serve`].
    ///
    /// The `shutdown` notification is deliberately single-waiter: this
    /// select is the only waiter on it, and the timer loop waits on a
    /// separate `Notify` owned here. Notifiers must therefore call
    /// `notify_one`, not `notify_waiters`: `notify_one` stores a permit
    /// when the select has not polled yet (for example when the embedder
    /// stops the host immediately after starting it), so the shutdown
    /// cannot be lost in the gap between spawning the serve task and
    /// the select's first poll. `notify_waiters` has no such permit and
    /// would lose a notification sent in that gap.
    ///
    /// # Errors
    ///
    /// [`HostError::Serve`] when the listener fails.
    pub async fn run_until(self, shutdown: Arc<Notify>) -> Result<(), HostError> {
        let Self {
            host,
            listener,
            rustls_config,
            advertisement,
        } = self;
        let router = host.router();
        let timer = host.timer;
        let timer_shutdown = Arc::new(Notify::new());
        let timer_shutdown_notify = Arc::clone(&timer_shutdown);
        let timer_task = tokio::spawn(async move {
            timer.run_until(timer_shutdown).await;
        });
        let handle = axum_server::Handle::new();
        let serve = axum_server::from_tcp_rustls(listener, rustls_config)
            .handle(handle.clone())
            .serve(router.into_make_service_with_connect_info::<SocketAddr>());
        let mut serve_task = tokio::spawn(serve);
        let serve_outcome = tokio::select! {
            result = &mut serve_task => result,
            () = shutdown.notified() => {
                handle.graceful_shutdown(Some(Duration::from_secs(5)));
                timer_shutdown_notify.notify_waiters();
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
/// not secrets. `addr` is the bound address, so the line and the QR
/// carry the real port when the config bound port `0`.
fn print_startup<St>(host: &Host<St>, addr: SocketAddr)
where
    St: Store<SessionState, TableEvent, Principal> + Send + Sync + 'static,
{
    let line = serde_json::json!({
        "event": "host_started",
        "fingerprint": host.fingerprint(),
        "address": addr.to_string(),
        "local_code": host.local_code(),
        "sas": host.sas(),
        "pairing_qr": host.pairing_qr(addr),
        "data_dir": host.config.data_dir.to_string_lossy(),
    });
    println!("{line}");
}

/// The database file a [`sqlite_host`] keeps in its data directory.
pub const STORE_FILE: &str = "dekki.db";

/// A SQLite-store host: tables live in `<data_dir>/dekki.db` and survive
/// a kill or restart (#72, #43). What the binary and the mobile
/// embedding run.
///
/// # Errors
///
/// [`HostError::Store`] when the database cannot be opened or migrated,
/// and the errors of [`Host::open`].
pub fn sqlite_host(
    config: HostConfig,
) -> Result<Host<SqliteStore<SessionState, TableEvent, Principal>>, HostError> {
    let path = config.data_dir.join(STORE_FILE);
    let store = SqliteStore::open(&path)
        .map_err(|error| HostError::Store(format!("{}: {error}", path.display())))?;
    Host::open(config, store)
}

/// A memory-store host, for tests: every table is forgotten when it
/// stops. The binary and the mobile embedding use [`sqlite_host`].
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

    #[tokio::test]
    async fn bound_host_reports_its_port_and_serves_until_notified() {
        let dir = tempfile::tempdir().expect("temp dir");
        let host = memory_host(test_config(dir.path())).expect("host opens");
        let fingerprint = host.fingerprint();
        let bound = host.bind().await.expect("host binds");
        let port = bound.addr().port();
        assert_ne!(port, 0, "port 0 resolves to a real port");
        assert_eq!(bound.addr().ip().to_string(), "127.0.0.1");

        let shutdown = Arc::new(Notify::new());
        let serve_shutdown = Arc::clone(&shutdown);
        let serve = tokio::spawn(async move { bound.run_until(serve_shutdown).await });

        let client = reqwest::Client::builder()
            .danger_accept_invalid_certs(true)
            .build()
            .expect("test client");
        let base = format!("https://127.0.0.1:{port}");
        let mut healthy = false;
        for _ in 0..50 {
            if let Ok(response) = client.get(format!("{base}/health")).send().await
                && response.status().is_success()
            {
                healthy = true;
                break;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        assert!(healthy, "bound host answers /health");

        let info: serde_json::Value = client
            .get(format!("{base}/local/v1/info"))
            .send()
            .await
            .expect("info request")
            .json()
            .await
            .expect("info body");
        assert_eq!(info["fingerprint"], fingerprint);

        shutdown.notify_one();
        let outcome = serve.await.expect("serve task joins");
        assert!(outcome.is_ok(), "clean shutdown: {outcome:?}");
    }

    #[tokio::test]
    async fn bind_fails_eagerly_on_an_occupied_address() {
        let dir = tempfile::tempdir().expect("temp dir");
        let occupied = std::net::TcpListener::bind("127.0.0.1:0").expect("occupy a port");
        let port = occupied.local_addr().expect("port").port();
        let config = HostConfig {
            data_dir: dir.path().to_path_buf(),
            addr: format!("127.0.0.1:{port}").parse().unwrap(),
            origin: HeaderValue::from_static("http://localhost:8081"),
            timer_interval: Duration::from_secs(1),
        };
        let host = memory_host(config).expect("host opens");
        // `expect_err` needs `BoundHost: Debug`; match instead.
        let error = match host.bind().await {
            Ok(_) => panic!("an occupied address binds unexpectedly"),
            Err(error) => error,
        };
        assert!(
            matches!(&error, HostError::Serve(message) if message.contains("Address already in use")),
            "bind reports the listener failure before serving: {error:?}"
        );
    }
}
