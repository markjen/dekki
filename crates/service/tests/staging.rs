//! Staging verification for the Cloud private alpha exit (#118).
//!
//! These tests run against a live table-service endpoint — staging with
//! real Firestore and Identity Platform, or a local `dekki-server` for
//! development — over the same Connect unary calls the clients use. They
//! do NOT use the #85 CLI (blocked) and they do not touch the service
//! implementation: everything here goes over HTTP.
//!
//! Every test is gated on `DEKKI_STAGING_URL`. Without it the test
//! records a skip and passes, so `cargo test` stays green on PRs and the
//! scheduled workflow (`staging-verify.yml`) is the runner that sets the
//! URL. Each test writes one JSON line per scenario to the report file
//! (`DEKKI_STAGING_REPORT`, default `target/staging-report.jsonl`) and
//! prints `STAGING_RESULT <scenario> <status> <detail>` for the log.
//!
//! Scenarios map to the #118 outcome list:
//!
//! * `smoke_endpoint_is_service` — the endpoint is the real service, not
//!   the pre-#93 hello skeleton: `/health` answers and `GetRuleCatalog`
//!   returns the interop fixture.
//! * `competing_writes_exactly_one_commit` — two concurrent applies at
//!   the same expected version: exactly one commits, the other is refused
//!   `aborted`, and the event log holds exactly one new event.
//! * `lost_response_retry_recovers_receipt` — replaying an apply returns
//!   the original receipt with no new version; reusing the request ID
//!   with a different command is refused `already_exists`; retrying a
//!   create returns the same session.
//! * `receipt_expiry_clients_reconcile` — two-phase: `plant` commits a
//!   command and writes a probe file; `recheck` (probe older than the
//!   24-hour `RECEIPT_RETENTION_MS`) replays it, expects the
//!   `failed_precondition` refusal, and reconciles with a fresh request
//!   ID. Without an expired probe the test records `pending`, never a
//!   pass it did not earn.
//! * `invite_expiry_rotation_rate_limit` — the `dekki-invite` admission
//!   decision staging will run once `ResolveInvite`/`JoinSession` land
//!   (#60/#175): expired and rotated codes are inactive without charge,
//!   10 bad guesses lock the code bucket and 50 lock the IP bucket for an
//!   hour; plus a live probe of `ResolveInvite`, recorded `blocked` while
//!   the RPC answers `unimplemented`.
//! * `authorization_members_only` — non-members and wrong principals
//!   get `permission_denied`; missing credentials get
//!   `unauthenticated`.
//! * `authorization_retired_member` — a retired member loses live views.
//!   Blocked while there is no live way to retire anyone: the owner
//!   cannot leave their own table and no second member can join until
//!   `JoinSession` lands (#60/#175); if the owner leave ever succeeds
//!   the denial is asserted instead of the block.
//! * `restart_recovery_two_clients` — two-phase: `before` records a
//!   table's version and cursor; the workflow restarts Cloud Run; `after`
//!   (with `DEKKI_STAGING_RESTARTED=1`) requires both clients to read the
//!   same version and commit a new command on it. This fails honestly
//!   while `dekki-server` keeps tables in memory: restart recovery needs
//!   the Firestore-backed store wired into the binary (follow-up to #74),
//!   and the failure names that cause.
//! * `cost_measurement` — runs a measured workload (30 commands, one
//!   hand's worth, plus a timed idle poll window) and, when the workflow
//!   supplies Cloud Monitoring deltas (`DEKKI_STAGING_COST_METRICS`),
//!   computes dollars per 1,000 hands and per idle table-hour against the
//!   `docs/architecture.md` estimate. Without metrics it records
//!   `pending`: the cost number is never invented.
//!
//! Auth modes (`DEKKI_AUTH_MODE`):
//!
//! * `test` (default) — the local server's test verifier; tokens come
//!   from `DEKKI_TEST_*_TOKEN` or default to `test:staging-owner` etc.
//! * `idp` — Identity Platform. Anonymous sign-up through the Identity
//!   Toolkit REST API with `DEKKI_IDP_API_KEY` mints fresh principals per
//!   run; pre-provisioned ID tokens (`DEKKI_ID_TOKEN_OWNER`, ...)
//!   override it; email/password test users
//!   (`DEKKI_IDP_TEST_EMAIL_OWNER` / `DEKKI_IDP_TEST_PASSWORD_OWNER`)
//!   are needed for the receipt-expiry recheck, because an anonymous
//!   principal cannot re-authenticate after its token expires.

#[path = "staging/auth.rs"]
mod auth;
#[path = "staging/client.rs"]
mod client;
#[path = "staging/config.rs"]
mod config;
#[path = "staging/cost.rs"]
mod cost;
#[path = "staging/invite_checks.rs"]
mod invite_checks;
#[path = "staging/report.rs"]
mod report;
#[path = "staging/scenarios.rs"]
mod scenarios;

use config::Config;

/// Record one scenario's outcome: only `Failed` turns the test red.
/// `Pending` and `Blocked` are honest records of work that could not run
/// yet, not false passes and not false alarms.
fn finish(name: &str, result: Result<String, report::Outcome>) {
    match result {
        Ok(detail) => report::record(name, "pass", &detail),
        Err(report::Outcome::Pending(detail)) => {
            report::record(name, "pending", &detail);
        }
        Err(report::Outcome::Blocked(detail)) => {
            report::record(name, "blocked", &detail);
        }
        Err(report::Outcome::Failed(detail)) => {
            report::record(name, "fail", &detail);
            panic!("staging scenario {name} failed: {detail}");
        }
    }
}

/// Skip (do not fail) when no endpoint is configured; otherwise run the
/// scenario and record its outcome.
macro_rules! live_test {
    ($name:expr, $run:expr) => {{
        let Some(cfg) = Config::from_env() else {
            report::record(
                $name,
                "skipped",
                "DEKKI_STAGING_URL is not set; the scheduled workflow sets it",
            );
            return;
        };
        finish($name, $run(&cfg).await);
    }};
}

#[tokio::test]
async fn smoke_endpoint_is_service() {
    live_test!("smoke_endpoint_is_service", scenarios::smoke);
}

#[tokio::test]
async fn competing_writes_exactly_one_commit() {
    live_test!(
        "competing_writes_exactly_one_commit",
        scenarios::competing_writes
    );
}

#[tokio::test]
async fn lost_response_retry_recovers_receipt() {
    live_test!(
        "lost_response_retry_recovers_receipt",
        scenarios::lost_response
    );
}

#[tokio::test]
async fn receipt_expiry_clients_reconcile() {
    live_test!(
        "receipt_expiry_clients_reconcile",
        scenarios::receipt_expiry
    );
}

#[tokio::test]
async fn invite_expiry_rotation_rate_limit() {
    // The crate-level decision checks need no endpoint; the live probe
    // inside records `blocked` while ResolveInvite is unimplemented.
    finish(
        "invite_expiry_rotation_rate_limit",
        invite_checks::run(&Config::from_env()).await,
    );
}

#[tokio::test]
async fn authorization_members_only() {
    live_test!("authorization_members_only", scenarios::authorization);
}

#[tokio::test]
async fn authorization_retired_member() {
    live_test!("authorization_retired_member", scenarios::retired_member);
}

#[tokio::test]
async fn restart_recovery_two_clients() {
    live_test!("restart_recovery_two_clients", scenarios::restart);
}

#[tokio::test]
async fn cost_measurement() {
    live_test!("cost_measurement", scenarios::cost);
}
