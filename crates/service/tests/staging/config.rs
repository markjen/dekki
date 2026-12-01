//! Environment configuration for the staging suite.
//!
//! Everything is opt-in through environment variables so the suite is a
//! no-op on PR runs and only activates where the scheduled workflow (or a
//! developer) configures it. No secrets are ever read from files: tokens
//! and keys arrive through the environment, which in CI means GitHub
//! environment secrets.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

/// Which credential the suite presents to the endpoint.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AuthMode {
    /// The local server's test verifier (`DEKKI_AUTH_MODE=test`).
    Test,
    /// Identity Platform ID tokens.
    Idp,
}

/// Which half of a two-phase scenario this invocation runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RestartPhase {
    /// Record the table before the restart.
    Before,
    /// Verify recovery after the restart.
    After,
}

#[derive(Clone, Debug)]
pub struct Config {
    /// Base URL of the service, e.g. `https://api.staging.dekki.games`.
    pub base_url: String,
    /// Credential mode.
    pub auth_mode: AuthMode,
    /// Static test tokens (test mode only).
    pub test_owner_token: String,
    /// A second, non-member test principal (test mode only).
    pub test_stranger_token: String,
    /// A guest test principal (test mode only).
    pub test_guest_token: String,
    /// Identity Platform web API key for anonymous sign-up (idp mode).
    pub idp_api_key: Option<String>,
    /// Pre-provisioned ID tokens (idp mode; override anonymous sign-up).
    pub id_token_owner: Option<String>,
    /// Pre-provisioned ID token for the non-member principal.
    pub id_token_stranger: Option<String>,
    /// Pre-provisioned ID token for the guest principal.
    pub id_token_guest: Option<String>,
    /// Email/password test user for the owner (idp mode). Password sign-in
    /// is the only way the receipt-expiry recheck can re-authenticate the
    /// same principal a day later: anonymous tokens expire after an hour.
    pub idp_test_email_owner: Option<String>,
    /// Password for the email test user. Never logged.
    pub idp_test_password_owner: Option<String>,
    /// Where the JSONL report goes.
    pub report_path: PathBuf,
    /// Where the receipt-expiry probe lives.
    pub receipt_probe_path: PathBuf,
    /// Where the restart state lives.
    pub restart_state_path: PathBuf,
    /// Which restart phase this invocation runs.
    pub restart_phase: RestartPhase,
    /// Whether the service has been restarted since the `before` phase.
    pub restarted: bool,
    /// Cloud Monitoring deltas for the cost measurement, if supplied.
    pub cost_metrics_path: Option<PathBuf>,
    /// Where the measured workload (commands/polls/elapsed) is written
    /// for the workflow to merge into the cost metrics file.
    pub cost_workload_path: PathBuf,
    /// Idle poll window for the cost measurement, in seconds.
    pub idle_seconds: u64,
}

fn env(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|v| !v.is_empty())
}

fn env_or(name: &str, default: &str) -> String {
    env(name).unwrap_or_else(|| default.to_owned())
}

fn env_u64(name: &str, default: u64) -> u64 {
    env(name).and_then(|v| v.parse().ok()).unwrap_or(default)
}

impl Config {
    /// `None` when no endpoint is configured: the caller skips.
    #[must_use]
    pub fn from_env() -> Option<Self> {
        let base_url = env("DEKKI_STAGING_URL")?;
        let auth_mode = match env("DEKKI_AUTH_MODE").as_deref() {
            Some("idp") => AuthMode::Idp,
            _ => AuthMode::Test,
        };
        let restart_phase = match env("DEKKI_STAGING_RESTART_PHASE").as_deref() {
            Some("after") => RestartPhase::After,
            _ => RestartPhase::Before,
        };
        Some(Self {
            base_url: base_url.trim_end_matches('/').to_owned(),
            auth_mode,
            test_owner_token: env_or("DEKKI_TEST_OWNER_TOKEN", "test:staging-owner"),
            test_stranger_token: env_or("DEKKI_TEST_STRANGER_TOKEN", "test:staging-stranger"),
            test_guest_token: env_or("DEKKI_TEST_GUEST_TOKEN", "test-guest:staging-guest"),
            idp_api_key: env("DEKKI_IDP_API_KEY"),
            id_token_owner: env("DEKKI_ID_TOKEN_OWNER"),
            id_token_stranger: env("DEKKI_ID_TOKEN_STRANGER"),
            id_token_guest: env("DEKKI_ID_TOKEN_GUEST"),
            idp_test_email_owner: env("DEKKI_IDP_TEST_EMAIL_OWNER"),
            idp_test_password_owner: env("DEKKI_IDP_TEST_PASSWORD_OWNER"),
            report_path: env("DEKKI_STAGING_REPORT")
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from("target/staging-report.jsonl")),
            receipt_probe_path: env("DEKKI_STAGING_RECEIPT_PROBE")
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from("target/staging-receipt-probe.json")),
            restart_state_path: env("DEKKI_STAGING_RESTART_STATE")
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from("target/staging-restart-state.json")),
            restart_phase,
            restarted: env("DEKKI_STAGING_RESTARTED").is_some_and(|v| v == "1"),
            cost_metrics_path: env("DEKKI_STAGING_COST_METRICS").map(PathBuf::from),
            cost_workload_path: env("DEKKI_STAGING_COST_WORKLOAD")
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from("target/staging-cost-workload.json")),
            idle_seconds: env_u64("DEKKI_STAGING_IDLE_SECONDS", 60),
        })
    }
}

/// Milliseconds since the Unix epoch.
#[must_use]
pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

static REQUEST_COUNTER: AtomicU64 = AtomicU64::new(0);

/// A fresh UUID request ID, unique per call in this process and distinct
/// across runs (wall clock + pid + counter). Request IDs are scoped to a
/// principal, so uniqueness here is what makes each scenario's tables and
/// commands independent.
#[must_use]
pub fn new_request_id() -> String {
    let counter = REQUEST_COUNTER.fetch_add(1, Ordering::Relaxed);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u128)
        .unwrap_or(0);
    let mixed = nanos ^ (u128::from(std::process::id()) << 64) ^ u128::from(counter);
    format!(
        "{:08x}-{:04x}-4{:03x}-{:04x}-{:012x}",
        (mixed >> 96) as u32 & 0xffff_ffff,
        (mixed >> 80) as u16 & 0xffff,
        (mixed >> 68) as u16 & 0x0fff,
        (mixed >> 52) as u16 & 0x0fff | 0x8000,
        mixed & 0xffff_ffff_ffff,
    )
}
