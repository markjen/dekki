//! The durable [`ReportStore`] (#71): name reports in Firestore.
//!
//! [`FirestoreReportStore`] implements the same [`ReportStore`] trait as
//! the in-memory queue, so the `ReportName` RPC and the runbook's triage
//! flow do not change. The server uses it when
//! `DEKKI_REPORTS_FIRESTORE_PROJECT` is set; otherwise reports stay in
//! process memory (see `crates/service/src/bin/dekki-server.rs`).
//!
//! ## Document layout
//!
//! | Collection | Document | Contents |
//! | --- | --- | --- |
//! | `name_reports` | `{report_id}` | One [`ReportDoc`]: the report as filed. |
//! | `name_report_rate_limits` | `{sha256(issuer, subject)}` | One [`RateDoc`]: the reporter's filing timestamps in the rolling window. |
//!
//! A submit is one Firestore transaction: read the report document (a hit
//! means this reporter already filed `request_id`, so the retry is
//! idempotent), read the reporter's rate document, prune it to the
//! rolling window, and — only when quota remains — write the report and
//! the updated rate document together, or nothing. The rate check and the
//! write are atomic, so two racing submits from one reporter cannot both
//! slip under the cap.
//!
//! The reporter identity is the canonical `(issuer, subject)` pair
//! ([`dekki_auth::Principal`]): the issuer is the Identity Platform
//! project, so the same user keeps the same quota and idempotency scope
//! however they sign in, while two issuers sharing a report store stay
//! separate. The rate document ID hashes that pair, never the subject
//! alone.
//!
//! `created_ms` is stored as a zero-padded twenty-digit string, like the
//! cursors in `dekki-store-firestore`: Firestore orders strings
//! lexicographically, so the padding makes that order numeric order over
//! the full `u64` range, and `list` can order by it with the automatic
//! single-field index — no composite index or Terraform change is needed.
//! The reporter issuer and subject are stored in full, as the in-memory
//! queue does: together they are the abuse-handling key, and these
//! collections are ops-only (see `docs/runbooks/reports.md`).
//!
//! ## Client choice
//!
//! There is no official Google Firestore Rust SDK, so this adapter uses
//! the same community `firestore` crate (`firestore-rs`, pinned to
//! exactly `0.67.0`) as `dekki-store-firestore`, including its
//! `FIRESTORE_EMULATOR_HOST` support. The [`ReportStore`] trait is
//! synchronous and the Firestore client is async, so each call is driven
//! on one process-wide Tokio runtime owned by a dedicated thread, the
//! same bridge `dekki-store-firestore` uses.
//!
//! ## Failures
//!
//! A Firestore failure surfaces as [`ReportStoreError::Unavailable`]:
//! the write may or may not have committed, so the caller retries the
//! exact request and the duplicate check makes the retry safe. `list`
//! has no error channel in the trait, so a backend failure there yields
//! an empty list; the queue of record is the Firestore console query in
//! the runbook, not this read.

use std::sync::OnceLock;
use std::time::Duration;

use dekki_proto::v1::ReportReason;
use firestore::{FirestoreDb, FirestoreDbOptions, errors::FirestoreError};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::reports::{
    MAX_REPORTS_PER_HOUR, REPORT_WINDOW_MS, Report, ReportStore, ReportStoreError, SubmitOutcome,
};

/// The reports collection.
const REPORTS: &str = "name_reports";
/// The per-reporter rate-limit collection.
const RATES: &str = "name_report_rate_limits";

/// One process-wide Tokio runtime, owned by a dedicated thread, shared by
/// every report store in the process. Created lazily on first use.
fn runtime_handle() -> tokio::runtime::Handle {
    static HANDLE: OnceLock<tokio::runtime::Handle> = OnceLock::new();
    HANDLE
        .get_or_init(|| {
            let (sender, receiver) = std::sync::mpsc::channel();
            std::thread::Builder::new()
                .name("dekki-reports-firestore-runtime".to_string())
                .spawn(move || {
                    let runtime = tokio::runtime::Builder::new_multi_thread()
                        .enable_all()
                        .build()
                        .expect("Firestore reports runtime");
                    let handle = runtime.handle().clone();
                    if sender.send(handle).is_err() {
                        return;
                    }
                    // Keep the runtime alive for the process: its workers
                    // serve every store call through the handle.
                    loop {
                        std::thread::park();
                    }
                })
                .expect("Firestore reports runtime thread");
            receiver.recv().expect("Firestore reports runtime handle")
        })
        .clone()
}

/// Drive `future` on `handle`, from any calling context. Blocking a
/// runtime worker would stall its executor and `Handle::block_on`
/// refuses it, so a call made from inside a runtime runs on a plain
/// thread instead.
fn block_on<F>(handle: &tokio::runtime::Handle, future: F) -> F::Output
where
    F: std::future::Future + Send,
    F::Output: Send,
{
    if tokio::runtime::Handle::try_current().is_ok() {
        std::thread::scope(|scope| {
            let joined = scope.spawn(|| handle.block_on(future)).join();
            match joined {
                Ok(output) => output,
                Err(_) => panic!("Firestore reports worker thread failed"),
            }
        })
    } else {
        handle.block_on(future)
    }
}

/// Zero-pad a `u64` to twenty digits, so Firestore's lexicographic
/// string order is numeric order over the full range.
fn enc_u64(value: u64) -> String {
    format!("{value:020}")
}

fn dec_u64(value: &str) -> Option<u64> {
    value.parse().ok()
}

/// The rate document for a reporter: the first 32 hex characters of the
/// SHA-256 of a domain-separated canonical `(issuer, subject)` identity,
/// so the document ID carries no identity in the clear. The issuer is
/// part of the hash: two issuers sharing a report store never share one
/// quota, and the `v2` domain keeps these keys distinct from the
/// subject-only keys the previous version wrote.
fn rate_doc_id(reporter_issuer: &str, reporter_subject: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(b"dekki:report-rate:v2");
    hasher.update([0]);
    hasher.update(reporter_issuer.as_bytes());
    hasher.update([0]);
    hasher.update(reporter_subject.as_bytes());
    let digest = hasher.finalize();
    let mut id = String::with_capacity(32);
    for byte in digest.iter().take(16) {
        id.push_str(&format!("{byte:02x}"));
    }
    id
}

/// Filing timestamps inside the rolling window, oldest first.
/// Unparseable entries are dropped rather than failing the submit.
fn prune_attempts(raw: &[String], now_ms: u64) -> Vec<u64> {
    let window_start = now_ms.saturating_sub(REPORT_WINDOW_MS);
    raw.iter()
        .filter_map(|entry| dec_u64(entry))
        .filter(|at| *at > window_start)
        .collect()
}

/// What one submit transaction decided.
enum SubmitTxn {
    /// A new report was appended.
    Stored(Report),
    /// This reporter already filed `request_id`; the original report ID.
    Duplicate { report_id: String },
    /// The reporter is over quota; nothing was written.
    RateLimited,
}

/// One filed report, as stored in `name_reports`.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
struct ReportDoc {
    report_id: String,
    /// The reporting principal's issuer. Stored in full with the
    /// subject: together they are the abuse-handling key. `#[serde(default)]`
    /// so records written before the issuer was stored still decode.
    #[serde(default)]
    reporter_issuer: String,
    reporter_subject: String,
    session_id: String,
    #[serde(default)]
    reported_member_id: Option<String>,
    reported_name: String,
    /// The proto name, e.g. `REPORT_REASON_OFFENSIVE_NAME`.
    reason: String,
    detail: String,
    /// Zero-padded twenty digits (see the module docs).
    created_ms: String,
}

impl ReportDoc {
    fn from_report(report: &Report) -> Self {
        Self {
            report_id: report.report_id.clone(),
            reporter_issuer: report.reporter_issuer.clone(),
            reporter_subject: report.reporter_subject.clone(),
            session_id: report.session_id.clone(),
            reported_member_id: report.reported_member_id.clone(),
            reported_name: report.reported_name.clone(),
            reason: report.reason.as_str_name().to_owned(),
            detail: report.detail.clone(),
            created_ms: enc_u64(report.created_ms),
        }
    }

    /// Decode a stored report. A record this adapter did not write is
    /// corrupt: the caller sees it as an unavailable backend.
    fn into_report(self) -> Result<Report, ReportStoreError> {
        let reason = ReportReason::from_str_name(&self.reason).ok_or_else(|| {
            ReportStoreError::Unavailable(format!(
                "corrupt Firestore report record: unknown reason {}",
                self.reason
            ))
        })?;
        let created_ms = dec_u64(&self.created_ms).ok_or_else(|| {
            ReportStoreError::Unavailable(
                "corrupt Firestore report record: bad created_ms".to_owned(),
            )
        })?;
        Ok(Report {
            report_id: self.report_id,
            reporter_issuer: self.reporter_issuer,
            reporter_subject: self.reporter_subject,
            session_id: self.session_id,
            reported_member_id: self.reported_member_id,
            reported_name: self.reported_name,
            reason,
            detail: self.detail,
            created_ms,
        })
    }
}

/// One reporter's filing timestamps, as stored in
/// `name_report_rate_limits`.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
struct RateDoc {
    /// Zero-padded filing timestamps, oldest first.
    #[serde(default)]
    attempts: Vec<String>,
}

/// The Firestore-backed [`ReportStore`].
pub struct FirestoreReportStore {
    db: FirestoreDb,
    handle: tokio::runtime::Handle,
    reports: String,
    rates: String,
}

/// How long the startup database probe may take. The probe is one
/// document read; thirty seconds bounds a hung endpoint without failing
/// a slow-but-healthy start — a loaded host can take seconds to answer
/// even a local emulator, so the bound is generous for one read while
/// still failing startup promptly on a dead database.
const STARTUP_PROBE_TIMEOUT: Duration = Duration::from_secs(30);

/// Prove the configured database answers, with one non-mutating read.
/// `FirestoreDb::with_options` only builds the client: the endpoint can
/// accept a connection while the configured database is missing or the
/// service account lacks access, and without this probe the server would
/// start normally and the first report would get a 503 despite the
/// startup guarantee in `reports_service`. [`FirestoreDb::ping`] reads a
/// document that is never written — `NOT_FOUND` means reachable and
/// authenticated — in a single attempt, deliberately not retried. The
/// probe runs on a clone with `timeout` so a hung endpoint cannot stall
/// startup past the bound.
fn probe_database(
    db: &FirestoreDb,
    handle: &tokio::runtime::Handle,
    timeout: Duration,
) -> Result<(), ReportStoreError> {
    block_on(handle, db.clone_with_request_timeout(Some(timeout)).ping()).map_err(|error| {
        ReportStoreError::Unavailable(format!("Firestore database probe failed: {error}"))
    })
}

impl FirestoreReportStore {
    /// Open the `(default)` database in `project_id`. Against the
    /// emulator, `FIRESTORE_EMULATOR_HOST` must name it and no credentials
    /// are looked up; otherwise Application Default Credentials are used.
    ///
    /// Opening proves the configured database answers (see
    /// [`probe_database`]): a missing database or a service account
    /// without access fails here, at startup, rather than on the first
    /// report.
    ///
    /// # Errors
    ///
    /// [`ReportStoreError::Unavailable`] when the client cannot be built
    /// (no credentials, emulator unreachable) or the database does not
    /// answer the startup probe.
    pub fn open(project_id: impl Into<String>) -> Result<Self, ReportStoreError> {
        Self::open_with_prefix(project_id, "")
    }

    /// As [`FirestoreReportStore::open`], with `prefix` prepended to both
    /// collection names. Tests use a unique prefix per test so parallel
    /// emulator runs do not see each other's reports.
    ///
    /// # Errors
    ///
    /// [`ReportStoreError::Unavailable`] when the client cannot be built
    /// or the database does not answer the startup probe.
    pub fn open_with_prefix(
        project_id: impl Into<String>,
        prefix: &str,
    ) -> Result<Self, ReportStoreError> {
        let handle = runtime_handle();
        let options = FirestoreDbOptions::new(project_id.into());
        let db = block_on(&handle, FirestoreDb::with_options(options)).map_err(|error| {
            ReportStoreError::Unavailable(format!("Firestore client failed: {error}"))
        })?;
        probe_database(&db, &handle, STARTUP_PROBE_TIMEOUT)?;
        Ok(Self {
            db,
            handle,
            reports: format!("{prefix}{REPORTS}"),
            rates: format!("{prefix}{RATES}"),
        })
    }
}

impl ReportStore for FirestoreReportStore {
    fn submit(
        &self,
        report: Report,
        _request_id: &str,
        now_ms: u64,
    ) -> Result<SubmitOutcome, ReportStoreError> {
        // Idempotency is by `report_id`, which the service already
        // derives deterministically from reporter + `request_id`.
        let reports = self.reports.clone();
        let rates = self.rates.clone();
        let outcome = block_on(
            &self.handle,
            self.db.run_transaction(|tx_db, txn| {
                let reports = reports.clone();
                let rates = rates.clone();
                let report = report.clone();
                // `run_transaction` takes a boxed future, not a bare `async`
                // block (see its doc example).
                Box::pin(async move {
                    let existing: Option<ReportDoc> = tx_db
                        .fluent()
                        .select()
                        .by_id_in(&reports)
                        .obj()
                        .one(report.report_id.clone())
                        .await?;
                    if existing.is_some() {
                        return Ok(SubmitTxn::Duplicate {
                            report_id: report.report_id.clone(),
                        });
                    }
                    let rate_id = rate_doc_id(&report.reporter_issuer, &report.reporter_subject);
                    let rate: Option<RateDoc> = tx_db
                        .fluent()
                        .select()
                        .by_id_in(&rates)
                        .obj()
                        .one(rate_id.clone())
                        .await?;
                    let mut attempts = rate
                        .as_ref()
                        .map_or(Vec::new(), |rate| prune_attempts(&rate.attempts, now_ms));
                    if attempts.len() >= MAX_REPORTS_PER_HOUR {
                        return Ok(SubmitTxn::RateLimited);
                    }
                    attempts.push(now_ms);
                    tx_db
                        .fluent()
                        .update()
                        .in_col(&reports)
                        .document_id(report.report_id.clone())
                        .object(&ReportDoc::from_report(&report))
                        .add_to_transaction(txn)?;
                    tx_db
                        .fluent()
                        .update()
                        .in_col(&rates)
                        .document_id(rate_id)
                        .object(&RateDoc {
                            attempts: attempts.iter().map(|at| enc_u64(*at)).collect(),
                        })
                        .add_to_transaction(txn)?;
                    Ok(SubmitTxn::Stored(report))
                })
            }),
        )
        .map_err(|error: FirestoreError| {
            ReportStoreError::Unavailable(format!("Firestore operation failed: {error}"))
        })?;
        match outcome {
            SubmitTxn::Stored(report) => Ok(SubmitOutcome::Stored(report)),
            SubmitTxn::Duplicate { report_id } => Ok(SubmitOutcome::Duplicate { report_id }),
            SubmitTxn::RateLimited => Err(ReportStoreError::RateLimited),
        }
    }

    fn list(&self, limit: usize) -> Vec<Report> {
        if limit == 0 {
            return Vec::new();
        }
        let limit = u32::try_from(limit).unwrap_or(u32::MAX);
        let reports = self.reports.clone();
        let docs: Vec<ReportDoc> = match block_on(
            &self.handle,
            self.db
                .fluent()
                .select()
                .from(reports.as_str())
                .order(|o| o.fields([o.field("created_ms").desc()]))
                .limit(limit)
                .obj()
                .query(),
        ) {
            // No error channel in the trait: a backend failure yields an
            // empty list, and the queue of record is the Firestore
            // console query in the runbook.
            Ok(docs) => docs,
            Err(_) => return Vec::new(),
        };
        docs.into_iter()
            .filter_map(|doc| doc.into_report().ok())
            .collect()
    }
}

/// The issuer every test report files under, unless the test is about
/// issuer separation.
#[cfg(test)]
const ISSUER: &str = "https://securetoken.google.com/dekki-test";
/// A second issuer, for tests that two issuers stay separate.
#[cfg(test)]
const OTHER_ISSUER: &str = "https://securetoken.google.com/dekki-staging";

/// One filed report, for the unit and emulator tests below.
#[cfg(test)]
fn report(issuer: &str, subject: &str, id: &str, now_ms: u64) -> Report {
    Report {
        report_id: id.to_owned(),
        reporter_issuer: issuer.to_owned(),
        reporter_subject: subject.to_owned(),
        session_id: "session".to_owned(),
        reported_member_id: Some("2".to_owned()),
        reported_name: "Bad Name".to_owned(),
        reason: ReportReason::OffensiveName,
        detail: "rude".to_owned(),
        created_ms: now_ms,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn report_doc_round_trips() {
        let filed = report(ISSUER, "alice", "r1", 1_000);
        let doc = ReportDoc::from_report(&filed);
        // The reason is the proto name, and the timestamp is zero-padded.
        assert_eq!(doc.reason, "REPORT_REASON_OFFENSIVE_NAME");
        assert_eq!(doc.created_ms, "00000000000000001000");
        assert_eq!(doc.into_report().expect("round trip"), filed);
    }

    #[test]
    fn report_doc_rejects_unknown_reason_and_timestamp() {
        let mut doc = ReportDoc::from_report(&report(ISSUER, "alice", "r1", 1_000));
        doc.reason = "REPORT_REASON_NOPE".to_owned();
        assert!(matches!(
            doc.into_report(),
            Err(ReportStoreError::Unavailable(_))
        ));
        let mut doc = ReportDoc::from_report(&report(ISSUER, "alice", "r1", 1_000));
        doc.created_ms = "not-a-number".to_owned();
        assert!(matches!(
            doc.into_report(),
            Err(ReportStoreError::Unavailable(_))
        ));
    }

    #[test]
    fn zero_padded_timestamps_sort_numerically() {
        let mut stamps = vec![enc_u64(9), enc_u64(1_000_000), enc_u64(42)];
        stamps.sort();
        assert_eq!(stamps, vec![enc_u64(9), enc_u64(42), enc_u64(1_000_000)]);
    }

    #[test]
    fn prune_keeps_only_the_rolling_window() {
        let raw = vec![
            enc_u64(1_000),
            "junk".to_owned(),
            // Exactly at the window start (now - window = 1_001): the
            // boundary is strict, so this attempt falls out too.
            enc_u64(1_001),
            enc_u64(1_000 + REPORT_WINDOW_MS + 1),
        ];
        // One millisecond past the hour, the stale attempt, the attempt
        // at the window start and the corrupt entry are all dropped.
        assert_eq!(
            prune_attempts(&raw, 1_000 + REPORT_WINDOW_MS + 1),
            vec![1_000 + REPORT_WINDOW_MS + 1]
        );
    }

    #[test]
    fn rate_doc_id_is_stable_and_per_canonical_identity() {
        assert_eq!(rate_doc_id(ISSUER, "alice"), rate_doc_id(ISSUER, "alice"));
        assert_ne!(rate_doc_id(ISSUER, "alice"), rate_doc_id(ISSUER, "bob"));
        // The same subject under another issuer gets another key, so
        // two issuers sharing a report store never share one quota.
        assert_ne!(
            rate_doc_id(ISSUER, "alice"),
            rate_doc_id(OTHER_ISSUER, "alice")
        );
        assert_eq!(rate_doc_id(ISSUER, "alice").len(), 32);
    }
}

#[cfg(all(test, feature = "emulator"))]
mod emulator_tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    /// A unique collection prefix per test, so parallel emulator runs do
    /// not see each other's reports.
    fn unique_prefix() -> String {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("wall clock")
            .as_nanos();
        format!("t{now:x}-{n}-")
    }

    fn store() -> FirestoreReportStore {
        FirestoreReportStore::open_with_prefix("dekki-test", &unique_prefix())
            .expect("emulator-backed report store")
    }

    #[test]
    fn emulator_submit_stores_and_lists_newest_first() {
        let store = store();
        for i in 0..3 {
            let outcome = store
                .submit(
                    report(ISSUER, "alice", &format!("r{i}"), 1_000 + i as u64),
                    &format!("q{i}"),
                    1_000,
                )
                .expect("submit");
            assert!(matches!(outcome, SubmitOutcome::Stored(_)), "report {i}");
        }
        let listed = store.list(10);
        assert_eq!(listed.len(), 3);
        assert_eq!(listed[0].report_id, "r2");
        assert_eq!(listed[1].report_id, "r1");
        assert_eq!(listed[2].report_id, "r0");
        assert_eq!(store.list(2).len(), 2);
        assert_eq!(store.list(2)[0].report_id, "r2");
        assert!(store.list(0).is_empty());
    }

    #[test]
    fn emulator_retry_is_idempotent_and_free() {
        let store = store();
        let first = store
            .submit(report(ISSUER, "alice", "r1", 1_000), "req-1", 1_000)
            .expect("first submit");
        assert!(matches!(first, SubmitOutcome::Stored(_)));
        let retry = store
            .submit(report(ISSUER, "alice", "r1", 2_000), "req-1", 2_000)
            .expect("retry answers");
        assert_eq!(
            retry,
            SubmitOutcome::Duplicate {
                report_id: "r1".to_owned()
            }
        );
        assert_eq!(store.list(10).len(), 1);
    }

    #[test]
    fn emulator_rate_limit_is_per_reporter_and_retry_is_free() {
        let store = store();
        for i in 0..MAX_REPORTS_PER_HOUR {
            let outcome = store.submit(
                report(ISSUER, "alice", &format!("r{i}"), 1_000),
                &format!("req-{i}"),
                1_000,
            );
            assert!(
                matches!(outcome, Ok(SubmitOutcome::Stored(_))),
                "report {i}"
            );
        }
        let over = store.submit(report(ISSUER, "alice", "r-over", 1_001), "req-over", 1_001);
        assert_eq!(over, Err(ReportStoreError::RateLimited));
        // Another reporter is unaffected.
        let other = store.submit(report(ISSUER, "bob", "r-bob", 1_001), "req-bob", 1_001);
        assert!(matches!(other, Ok(SubmitOutcome::Stored(_))));
        // Retrying an earlier request still answers Duplicate, not
        // RateLimited: a retry never consumes quota.
        let retry = store.submit(report(ISSUER, "alice", "r0", 1_002), "req-0", 1_002);
        assert_eq!(
            retry,
            Ok(SubmitOutcome::Duplicate {
                report_id: "r0".to_owned()
            })
        );
        assert_eq!(store.list(100).len(), MAX_REPORTS_PER_HOUR + 1);
    }

    #[test]
    fn emulator_rate_limit_is_per_canonical_identity() {
        let store = store();
        // The same subject under the first issuer files up to the cap.
        for i in 0..MAX_REPORTS_PER_HOUR {
            let outcome = store.submit(
                report(ISSUER, "alice", &format!("r{i}"), 1_000),
                &format!("req-{i}"),
                1_000,
            );
            assert!(
                matches!(outcome, Ok(SubmitOutcome::Stored(_))),
                "report {i}"
            );
        }
        let over = store.submit(report(ISSUER, "alice", "r-over", 1_001), "req-over", 1_001);
        assert_eq!(over, Err(ReportStoreError::RateLimited));
        // The same subject under another issuer is another reporter:
        // its own quota, unaffected by the first issuer's exhaustion.
        let other_issuer = store.submit(
            report(OTHER_ISSUER, "alice", "r-other", 1_001),
            "req-other",
            1_001,
        );
        assert!(matches!(other_issuer, Ok(SubmitOutcome::Stored(_))));
    }

    #[test]
    fn startup_probe_maps_a_ping_failure_to_unavailable() {
        // An already-expired timeout: the ping cannot complete, so the
        // probe must report the database unavailable. This pins the
        // failure mapping — and that the timeout is actually applied —
        // without needing a dead database; the success path is covered
        // by every emulator test, which opens a store against the
        // emulator through this same probe.
        let handle = runtime_handle();
        let options = FirestoreDbOptions::new("dekki-test".to_owned());
        let db =
            block_on(&handle, FirestoreDb::with_options(options)).expect("emulator-backed client");
        assert!(matches!(
            probe_database(&db, &handle, Duration::from_nanos(1)),
            Err(ReportStoreError::Unavailable(_))
        ));
    }
}
