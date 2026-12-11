//! Safety for user-provided names (#71): server-side name validation,
//! the append-only report queue, and member blocking.
//!
//! Name filtering lives in [`names`]; the report queue in [`reports`]
//! (in-memory) and `firestore` (durable, when configured; behind the
//! default `firestore` feature); the word
//! lists in [`blocklist`]; the per-account blocked relation in
//! [`blocks`]. None of this touches game state: validation is a
//! precondition on names the service already stores, reports carry
//! identifiers and the reported name only, and blocking lives outside
//! every table head (see `spec/Membership.tla`).

pub mod blocklist;
pub mod blocks;
#[cfg(feature = "firestore")]
pub mod firestore;
pub mod names;
pub mod reports;

#[cfg(feature = "firestore")]
pub use firestore::FirestoreReportStore;
pub use names::{NameKind, NameRejection, validate_name};
pub use reports::{MemoryReportStore, Report, ReportStore, SubmitOutcome};
