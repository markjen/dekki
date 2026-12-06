//! Safety for user-provided names (#71): server-side name validation and
//! the append-only report queue.
//!
//! Name filtering lives in [`names`]; the report queue in [`reports`]
//! (in-memory) and `firestore` (durable, when configured; behind the
//! default `firestore` feature); the word
//! lists in [`blocklist`]. None of this touches game state: validation
//! is a precondition on names the service already stores, and reports
//! carry identifiers and the reported name only.

pub mod blocklist;
#[cfg(feature = "firestore")]
pub mod firestore;
pub mod names;
pub mod reports;

#[cfg(feature = "firestore")]
pub use firestore::FirestoreReportStore;
pub use names::{NameKind, NameRejection, validate_name};
pub use reports::{MemoryReportStore, Report, ReportStore, SubmitOutcome};
