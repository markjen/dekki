//! The append-only report queue for reported names (#71).
//!
//! A report carries no game state: session and member identifiers, the
//! reported name as it read at report time, the reason and the reporter's
//! free-text detail. No cards, hands, stacks, invite codes or tokens are
//! ever stored here, and the access log hashes table IDs (see
//! [`crate::service::log_rpc`]).
//!
//! [`ReportStore`] is the seam for the durable adapter: the MVP queue is
//! [`MemoryReportStore`], held in process memory by the service, and
//! `super::firestore::FirestoreReportStore` (the `firestore` feature) is
//! the Firestore-backed
//! implementation the server uses when `DEKKI_REPORTS_FIRESTORE_PROJECT`
//! is set (see `docs/runbooks/reports.md`). Either store answers the same
//! RPC; the in-memory queue is what tests and local runs use. Each filed
//! report is also written as a structured `report_filed` log line
//! carrying the full report: Cloud Logging stays the alertable signal,
//! and Firestore is the queue of record once the adapter is configured.
//!
//! Abuse controls, all inside [`MemoryReportStore::submit`]:
//!
//! * **Idempotency** — retrying with the same reporter and `request_id`
//!   returns the original `report_id` and stores nothing new.
//! * **Rate limiting** — at most [`MAX_REPORTS_PER_HOUR`] reports per
//!   reporter in a rolling [`REPORT_WINDOW_MS`] window; further reports
//!   are refused with `resource_exhausted` until the window drains.
//! * **Size** — detail is capped by the service before it reaches the
//!   store ([`MAX_REPORT_DETAIL_CHARS`]).

use std::collections::{HashMap, VecDeque};
use std::sync::RwLock;

use dekki_proto::v1::ReportReason;

/// Longest report detail, in characters.
pub const MAX_REPORT_DETAIL_CHARS: usize = 500;
/// Most reports one reporter may file in a rolling window.
pub const MAX_REPORTS_PER_HOUR: usize = 10;
/// The rate-limit window, in milliseconds.
pub const REPORT_WINDOW_MS: u64 = 3_600_000;

/// One filed report. Append-only: reports are never edited or deleted in
/// place; ops record the outcome in the runbook, not in the queue.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report {
    /// Deterministic from reporter + request ID, so retries are idempotent.
    pub report_id: String,
    /// The reporting principal's issuer. A reporter's identity is the
    /// canonical `(issuer, subject)` pair ([`dekki_auth::Principal`]):
    /// the issuer is the Identity Platform project, so the same user
    /// keeps the same identity however they sign in, while two issuers
    /// sharing a store stay separate. Ops-only.
    pub reporter_issuer: String,
    /// The reporting principal's subject, for abuse handling. Ops-only.
    pub reporter_subject: String,
    /// The reported table.
    pub session_id: String,
    /// The reported member, or `None` when the table title was reported.
    pub reported_member_id: Option<String>,
    /// The reported name as it read when the report was filed.
    pub reported_name: String,
    /// Why it was reported.
    pub reason: ReportReason,
    /// The reporter's free text, at most [`MAX_REPORT_DETAIL_CHARS`]
    /// characters.
    pub detail: String,
    /// Wall-clock milliseconds at filing.
    pub created_ms: u64,
}

/// What [`ReportStore::submit`] did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SubmitOutcome {
    /// A new report was appended.
    Stored(Report),
    /// This reporter already filed `request_id`; the original report ID.
    Duplicate {
        /// The original report's ID.
        report_id: String,
    },
}

/// Why a report could not be stored.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum ReportStoreError {
    /// The reporter is over [`MAX_REPORTS_PER_HOUR`] in the window.
    #[error("reporter is over the report rate limit")]
    RateLimited,
    /// The durable backend could not be reached, or a stored record is
    /// corrupt. The caller retries the exact request: the outcome is
    /// unknown, so a retry is idempotent by `request_id`.
    #[error("report store unavailable: {0}")]
    Unavailable(String),
}

/// The append-only report queue.
pub trait ReportStore: Send + Sync {
    /// Append `report` unless this reporter already filed `request_id`.
    ///
    /// The duplicate check runs before the rate-limit check, so a retry
    /// never consumes quota.
    ///
    /// # Errors
    ///
    /// [`ReportStoreError::RateLimited`] when the reporter is over quota,
    /// [`ReportStoreError::Unavailable`] when the backend cannot be
    /// reached or a stored record is corrupt.
    fn submit(
        &self,
        report: Report,
        request_id: &str,
        now_ms: u64,
    ) -> Result<SubmitOutcome, ReportStoreError>;

    /// The most recent reports, newest first, at most `limit`.
    fn list(&self, limit: usize) -> Vec<Report>;
}

/// In-memory [`ReportStore`]: the MVP queue. State lives behind one
/// lock; the queue is small (rate-limited input) and ops drain it, so a
/// single lock is enough.
#[derive(Debug, Default)]
pub struct MemoryReportStore {
    state: RwLock<MemoryState>,
}

#[derive(Debug, Default)]
struct MemoryState {
    /// Reports in filing order.
    reports: Vec<Report>,
    /// (reporter issuer, reporter subject, request ID) -> report ID, for
    /// idempotency. Keyed by the canonical reporter identity, so two
    /// issuers sharing a store never collide on one request ID.
    by_request: HashMap<(String, String, String), String>,
    /// Filing timestamps per reporter, for the rolling rate-limit window.
    /// Keyed by the canonical `(issuer, subject)` identity.
    attempts: HashMap<(String, String), VecDeque<u64>>,
}

impl MemoryReportStore {
    /// An empty queue.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

impl ReportStore for MemoryReportStore {
    fn submit(
        &self,
        report: Report,
        request_id: &str,
        now_ms: u64,
    ) -> Result<SubmitOutcome, ReportStoreError> {
        let mut state = self.state.write().expect("report store lock");
        let reporter = (
            report.reporter_issuer.clone(),
            report.reporter_subject.clone(),
        );
        let key = (
            reporter.0.clone(),
            reporter.1.clone(),
            request_id.to_owned(),
        );
        if let Some(report_id) = state.by_request.get(&key) {
            return Ok(SubmitOutcome::Duplicate {
                report_id: report_id.clone(),
            });
        }
        let attempts = state.attempts.entry(reporter).or_default();
        let window_start = now_ms.saturating_sub(REPORT_WINDOW_MS);
        while attempts.front().is_some_and(|old| *old <= window_start) {
            attempts.pop_front();
        }
        if attempts.len() >= MAX_REPORTS_PER_HOUR {
            return Err(ReportStoreError::RateLimited);
        }
        attempts.push_back(now_ms);
        state.by_request.insert(key, report.report_id.clone());
        state.reports.push(report.clone());
        Ok(SubmitOutcome::Stored(report))
    }

    fn list(&self, limit: usize) -> Vec<Report> {
        let state = self.state.read().expect("report store lock");
        state.reports.iter().rev().take(limit).cloned().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The issuer every test report files under, unless the test is
    /// about issuer separation.
    const ISSUER: &str = "https://securetoken.google.com/dekki-test";
    /// A second issuer, for tests that two issuers stay separate.
    const OTHER_ISSUER: &str = "https://securetoken.google.com/dekki-staging";

    fn report(issuer: &str, subject: &str, id: &str, now_ms: u64) -> Report {
        Report {
            report_id: id.to_owned(),
            reporter_issuer: issuer.to_owned(),
            reporter_subject: subject.to_owned(),
            session_id: "session".to_owned(),
            reported_member_id: Some("2".to_owned()),
            reported_name: "Bad Name".to_owned(),
            reason: ReportReason::OffensiveName,
            detail: String::new(),
            created_ms: now_ms,
        }
    }

    #[test]
    fn retry_with_the_same_request_id_is_idempotent() {
        let store = MemoryReportStore::new();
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
        // A different request ID from the same reporter is a new report.
        let second = store
            .submit(report(ISSUER, "alice", "r2", 3_000), "req-2", 3_000)
            .expect("second submit");
        assert!(matches!(second, SubmitOutcome::Stored(_)));
        assert_eq!(store.list(10).len(), 2);
    }

    #[test]
    fn rate_limit_is_per_reporter_and_rolls() {
        let store = MemoryReportStore::new();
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
        // The window drains: one millisecond past the hour, the oldest
        // attempt falls out and one more report fits.
        let later = store.submit(
            report(ISSUER, "alice", "r-later", 1_000 + REPORT_WINDOW_MS + 1),
            "req-later",
            1_000 + REPORT_WINDOW_MS + 1,
        );
        assert!(matches!(later, Ok(SubmitOutcome::Stored(_))));
    }

    #[test]
    fn list_is_newest_first_and_bounded() {
        let store = MemoryReportStore::new();
        for i in 0..3 {
            store
                .submit(
                    report(ISSUER, "alice", &format!("r{i}"), 1_000 + i as u64),
                    &format!("q{i}"),
                    1_000,
                )
                .expect("submit");
        }
        let listed = store.list(2);
        assert_eq!(listed.len(), 2);
        assert_eq!(listed[0].report_id, "r2");
        assert_eq!(listed[1].report_id, "r1");
    }

    #[test]
    fn idempotency_and_rate_limit_are_per_canonical_identity() {
        let store = MemoryReportStore::new();
        // The same subject under two issuers is two reporters: the same
        // request ID files twice, and each issuer has its own quota.
        let first = store
            .submit(report(ISSUER, "alice", "r1", 1_000), "req-1", 1_000)
            .expect("first submit");
        assert!(matches!(first, SubmitOutcome::Stored(_)));
        let same_request_other_issuer = store
            .submit(
                report(OTHER_ISSUER, "alice", "r1-other", 1_000),
                "req-1",
                1_000,
            )
            .expect("same request under another issuer is a new report");
        assert!(matches!(
            same_request_other_issuer,
            SubmitOutcome::Stored(_)
        ));
        // But the same identity retrying is still idempotent.
        let retry = store
            .submit(report(ISSUER, "alice", "r1", 2_000), "req-1", 2_000)
            .expect("retry answers");
        assert_eq!(
            retry,
            SubmitOutcome::Duplicate {
                report_id: "r1".to_owned()
            }
        );
        // Exhaust the first issuer's quota; the second issuer is
        // unaffected.
        for i in 1..MAX_REPORTS_PER_HOUR {
            store
                .submit(
                    report(ISSUER, "alice", &format!("rx{i}"), 1_000),
                    &format!("req-x{i}"),
                    1_000,
                )
                .expect("within quota");
        }
        let over = store.submit(report(ISSUER, "alice", "r-over", 1_001), "req-over", 1_001);
        assert_eq!(over, Err(ReportStoreError::RateLimited));
        let other_issuer = store.submit(
            report(OTHER_ISSUER, "alice", "r-other", 1_001),
            "req-other",
            1_001,
        );
        assert!(matches!(other_issuer, Ok(SubmitOutcome::Stored(_))));
    }
}
