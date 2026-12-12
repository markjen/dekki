//! The transactional storage interface every Dekki deployment implements,
//! and the loop that runs the pure command processor against it.
//!
//! [`Store`] is the minimal contract the architecture asks of SQLite and
//! Firestore (`docs/architecture.md`, portable backend and Google Cloud):
//!
//! * one head per table, written only by a **version-conditioned commit**
//!   that stores the new head, its sequenced events and the request receipt
//!   together, or nothing;
//! * receipts looked up by principal-scoped request key;
//! * bounded, ordered event pages after a cursor, and a reset to a fresh
//!   snapshot when the cursor has fallen out of the hot log.
//!
//! [`execute`] is the transaction loop around
//! [`dekki_table::command::process`]: read the head and the receipt, decide,
//! commit conditioned on the head version read, and on a version conflict
//! re-read and decide again with the **same** pre-drawn
//! [`Context`](dekki_table::command::Context), so a retried transaction cannot
//! produce a different result. A lost response is recovered by the client
//! retrying the exact request, which then replays its receipt.
//!
//! [`MemoryStore`] passes the shared contract suite in [`contract`] (feature
//! `contract`), which the SQLite and Firestore adapters run too (#72, #74).
//!
//! **Secondary indexes** (#175, `spec/StoreIndexes.tla`) commit in the same
//! atomic step as a head: the invite HMAC index, the rate-limit counters and
//! the account table index. Each table has its own head, so the head CAS
//! orders commits within a table but not across tables, while these indexes
//! are shared. [`Store::commit_indexed`] therefore checks uniqueness and
//! counter limits against the live index inside the commit, and writes the
//! head, its events, its receipt and every [`IndexOp`] together, or nothing.
//! [`execute_indexed`] derives the operations from each decided commit, so a
//! retry after a conflict recomputes them with no side effects.
//!
//! [`Store::list_entries`] scans one keyed index by key prefix, bounded
//! and paged, so `ListMySessions` (#86) can enumerate a principal's
//! tables from the account table index (#257). The scan is a
//! point-in-time read of the index; the caller verifies each entry
//! against its table's head, so a stale entry cannot grant access.

#[cfg(feature = "contract")]
pub mod contract;
mod memory;

use dekki_table::command::{
    Commit, Context, Decision, Head, Machine, Receipt, ReceiptKey, Request, Sequenced, process,
};

pub use memory::{Fault, MemoryStore};

/// Default number of events per page.
pub const DEFAULT_PAGE_LIMIT: u32 = 100;
/// Largest number of events per page; larger requests are clamped.
pub const MAX_PAGE_LIMIT: u32 = 500;
/// How many times [`execute`] re-reads after a version conflict before giving up.
pub const MAX_CONFLICT_RETRIES: u32 = 8;

/// An opaque table identifier.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TableId(pub String);

/// Clamp a requested page size to `1..=MAX_PAGE_LIMIT`, defaulting to
/// [`DEFAULT_PAGE_LIMIT`] when absent or zero.
#[must_use]
pub fn clamp_limit(requested: Option<u32>) -> u32 {
    match requested {
        None | Some(0) => DEFAULT_PAGE_LIMIT,
        Some(n) => n.min(MAX_PAGE_LIMIT),
    }
}

/// A page of a keyed-index prefix scan ([`Store::list_entries`]): the
/// entries in key order, and the key to pass as `after` for the next page,
/// or `None` when the scan is complete.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IndexPage {
    /// `(key, value)` pairs in ascending key order, at most the clamped limit.
    pub entries: Vec<(String, Vec<u8>)>,
    /// The last key returned, to resume after; `None` when no entries remain.
    pub next_after: Option<String>,
}

/// The exclusive upper bound of a prefix scan: the smallest string
/// strictly greater than every string starting with `prefix`, or `None`
/// when no such bound exists (an empty prefix, or one of all maximum
/// scalars). Incrementing the last scalar, carrying past the maximum
/// scalar and skipping the surrogate block, which has no scalar values.
/// String order here is code-point order, which is UTF-8 byte order —
/// the order every adapter scans in.
#[must_use]
pub fn prefix_end(prefix: &str) -> Option<String> {
    let mut chars: Vec<char> = prefix.chars().collect();
    loop {
        let last = chars.last_mut()?;
        let next = (*last as u32) + 1;
        match char::from_u32(next) {
            Some(next) => {
                *last = next;
                return Some(chars.into_iter().collect());
            }
            // The increment landed in the surrogate block
            // (`0xD800..=0xDFFF`), which holds no scalar values: the
            // next scalar is `0xE000`.
            None if (0xD800..=0xDFFF).contains(&next) => {
                *last = '\u{E000}';
                return Some(chars.into_iter().collect());
            }
            // Past the maximum scalar: drop this char and carry.
            None => {
                chars.pop();
            }
        }
    }
}

/// A page of events after a cursor.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Page<E> {
    /// Events in cursor order, and the cursor to read after next time.
    Events {
        /// The events, contiguous and ascending.
        events: Vec<Sequenced<E>>,
        /// The last cursor delivered (or the requested cursor if none).
        next_cursor: u64,
        /// Whether more committed events exist after `next_cursor`.
        more: bool,
    },
    /// The cursor is older than the retained log: fetch a fresh snapshot
    /// and continue from its cursor.
    Reset {
        /// The oldest cursor still retained.
        oldest_retained: u64,
    },
}

/// Why a store operation failed.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum StoreError {
    /// The table does not exist.
    #[error("table not found")]
    NotFound,
    /// A table with this ID already exists.
    #[error("table already exists")]
    AlreadyExists,
    /// The head moved since it was read; nothing was written.
    #[error("version conflict")]
    Conflict,
    /// The adapter is unavailable or the write's outcome is unknown. The
    /// write may or may not have committed; the client retries the exact
    /// request to find out.
    #[error("storage unavailable: {0}")]
    Unavailable(String),
    /// A unique index key (or one of its aliases) is held by another
    /// table; nothing was written.
    #[error("index {index} key {key} is held by another table")]
    IndexConflict {
        /// The unique index.
        index: String,
        /// The key that clashed.
        key: String,
    },
    /// A counter's window is already at its limit; nothing was written.
    #[error("counter {counter} is at its limit")]
    LimitExceeded {
        /// The counter.
        counter: String,
    },
}

/// One secondary-index operation, applied atomically with a head commit
/// (#175). Operations in one commit apply in order, so a reindex is a
/// [`IndexOp::Release`] followed by an [`IndexOp::Reserve`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum IndexOp {
    /// Hold `key` in unique index `index` for `owner`. Refused with
    /// [`StoreError::IndexConflict`] if `key` or any of `aliases` is held by
    /// another table. Use `aliases` for the same invite code under the other
    /// HMAC key version during rotation. Re-reserving one's own key is allowed.
    Reserve {
        /// The unique index.
        index: String,
        /// The key to hold.
        key: String,
        /// Keys that must also be free or already held by `owner`.
        aliases: Vec<String>,
        /// The holding table.
        owner: TableId,
    },
    /// Release `key` if `owner` holds it (otherwise a no-op).
    Release {
        /// The unique index.
        index: String,
        /// The key to release.
        key: String,
        /// The table releasing it.
        owner: TableId,
    },
    /// Count one occurrence in `counter` for the window `window`. Refused with
    /// [`StoreError::LimitExceeded`] if that window already holds `limit`.
    Count {
        /// The counter (for example, failed guesses for one code or one IP).
        counter: String,
        /// The window identifier (for example, the window's start hour).
        window: u64,
        /// The most occurrences the window may hold.
        limit: u32,
    },
    /// Set `key` in keyed index `index` (for example, the account table index).
    Put {
        /// The keyed index.
        index: String,
        /// The key.
        key: String,
        /// The value.
        value: Vec<u8>,
    },
    /// Delete `key` from keyed index `index` (a no-op if absent).
    Delete {
        /// The keyed index.
        index: String,
        /// The key.
        key: String,
    },
}

/// The storage contract. All methods are atomic per call.
pub trait Store<S, E, P> {
    /// Create a table with its initial head.
    ///
    /// # Errors
    ///
    /// [`StoreError::AlreadyExists`] or [`StoreError::Unavailable`].
    fn create(&self, table: &TableId, head: Head<S>) -> Result<(), StoreError> {
        self.create_indexed(table, head, &[])
    }

    /// [`Store::create`] plus `ops`, all in one atomic step: the head and
    /// every [`IndexOp`] land together, or nothing does. A refused
    /// operation (for example, reserving a key another table holds)
    /// refuses the whole create, so the table does not exist afterwards.
    ///
    /// # Errors
    ///
    /// As [`Store::create`], plus [`StoreError::IndexConflict`] and
    /// [`StoreError::LimitExceeded`] (both create nothing).
    fn create_indexed(
        &self,
        table: &TableId,
        head: Head<S>,
        ops: &[IndexOp],
    ) -> Result<(), StoreError>;

    /// Read the current head.
    ///
    /// # Errors
    ///
    /// [`StoreError::NotFound`] or [`StoreError::Unavailable`].
    fn head(&self, table: &TableId) -> Result<Head<S>, StoreError>;

    /// The receipt stored under `key`, if any.
    ///
    /// # Errors
    ///
    /// [`StoreError::Unavailable`].
    fn receipt(
        &self,
        table: &TableId,
        key: &ReceiptKey<P>,
    ) -> Result<Option<Receipt<P>>, StoreError>;

    /// Atomically write `commit.head`, `commit.events` and `commit.receipt`
    /// **only if** the stored head is still at `read_version`.
    ///
    /// # Errors
    ///
    /// [`StoreError::Conflict`] when the head moved (nothing written),
    /// [`StoreError::NotFound`], or [`StoreError::Unavailable`] when the
    /// outcome is unknown.
    fn commit(
        &self,
        table: &TableId,
        read_version: u64,
        commit: &Commit<S, E, P>,
    ) -> Result<(), StoreError> {
        self.commit_indexed(table, read_version, commit, &[])
    }

    /// [`Store::commit`] plus `ops`, all in one atomic step. Uniqueness and
    /// counter limits are checked against the live indexes at commit, in
    /// order. If the head moved or any operation is refused, nothing is
    /// written: not the head, its events, its receipt, nor any index.
    ///
    /// # Errors
    ///
    /// As [`Store::commit`], plus [`StoreError::IndexConflict`] and
    /// [`StoreError::LimitExceeded`] (both write nothing).
    fn commit_indexed(
        &self,
        table: &TableId,
        read_version: u64,
        commit: &Commit<S, E, P>,
        ops: &[IndexOp],
    ) -> Result<(), StoreError>;

    /// The table holding `key` in unique index `index`, if any.
    ///
    /// # Errors
    ///
    /// [`StoreError::Unavailable`].
    fn index_owner(&self, index: &str, key: &str) -> Result<Option<TableId>, StoreError>;

    /// How many occurrences `counter` holds for `window`.
    ///
    /// # Errors
    ///
    /// [`StoreError::Unavailable`].
    fn count(&self, counter: &str, window: u64) -> Result<u32, StoreError>;

    /// The value of `key` in keyed index `index`, if any.
    ///
    /// # Errors
    ///
    /// [`StoreError::Unavailable`].
    fn entry(&self, index: &str, key: &str) -> Result<Option<Vec<u8>>, StoreError>;

    /// Write `value` for `key` in keyed index `index`, creating the
    /// entry when it holds nothing yet and overwriting it when it does.
    /// This is the only index write that lands without a table head: a
    /// deletion with no tables to retire has no commit to ride on, so
    /// its record is written this way. Like every other method it is
    /// atomic per call.
    ///
    /// # Errors
    ///
    /// [`StoreError::Unavailable`].
    fn put_entry(&self, index: &str, key: &str, value: &[u8]) -> Result<(), StoreError>;

    /// Delete `key` from keyed index `index`, without a table head.
    /// Deleting a key that holds nothing succeeds, so a retry after a
    /// crash that may or may not have landed the delete is safe: the
    /// account-deletion drive uses this to remove per-table account
    /// index entries when every retirement was only observed and no
    /// table commit exists to carry the deletes (#97). Like every
    /// other method it is atomic per call.
    ///
    /// # Errors
    ///
    /// [`StoreError::Unavailable`].
    fn delete_entry(&self, index: &str, key: &str) -> Result<(), StoreError>;

    /// Up to `limit` entries of keyed index `index` whose keys start with
    /// `prefix`, in ascending key order, resuming after `after` (an
    /// exclusive cursor: the `next_after` of the previous page). The
    /// limit is clamped by [`clamp_limit`]. The scan is a point-in-time
    /// read of the index, not a snapshot across tables: a caller that
    /// needs a consistent view verifies each entry against its table's
    /// head, as `ListMySessions` does (#86).
    ///
    /// The scan is scoped to the named index before the page limit
    /// applies, so rows in another index never fill the page window:
    /// an empty-prefix scan with a small limit still reaches matching
    /// rows that sort after another index's rows (#356).
    ///
    /// # Errors
    ///
    /// [`StoreError::Unavailable`].
    fn list_entries(
        &self,
        index: &str,
        prefix: &str,
        after: Option<&str>,
        limit: u32,
    ) -> Result<IndexPage, StoreError>;

    /// Up to `limit` events with cursors greater than `after`.
    ///
    /// # Errors
    ///
    /// [`StoreError::NotFound`] or [`StoreError::Unavailable`].
    fn events_after(&self, table: &TableId, after: u64, limit: u32) -> Result<Page<E>, StoreError>;
}

/// The result of [`execute`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome<S, E, P, Err> {
    /// Committed: the new head, its events and receipt.
    Committed(Commit<S, E, P>),
    /// A retry of a committed request: its original receipt.
    Replayed(Receipt<P>),
    /// Refused by the processor; nothing written.
    Refused(dekki_table::command::CommandError<Err>),
}

/// What [`execute`] returns for machine `M`.
pub type ExecuteResult<M> = Result<
    Outcome<
        <M as Machine>::State,
        <M as Machine>::Event,
        <M as Machine>::Principal,
        <M as Machine>::Error,
    >,
    StoreError,
>;

/// Run one request through [`process`] against `store`, as one logical
/// transaction. See the crate docs for the retry rules.
///
/// # Errors
///
/// [`StoreError::NotFound`], [`StoreError::Unavailable`] (outcome unknown:
/// the client retries the exact request), or [`StoreError::Conflict`] after
/// [`MAX_CONFLICT_RETRIES`] contended attempts.
pub fn execute<M, St>(
    store: &St,
    machine: &M,
    table: &TableId,
    request: &Request<M::Principal, M::Command>,
    ctx: &Context,
) -> ExecuteResult<M>
where
    M: Machine,
    M::Principal: Clone + PartialEq,
    St: Store<M::State, M::Event, M::Principal>,
{
    execute_indexed(store, machine, table, request, ctx, |_| Vec::new())
}

/// [`execute`] with secondary-index operations derived from each decided
/// commit by `ops`. `ops` must be pure: it runs again on every conflict
/// retry, and a replayed request commits nothing, so it applies no ops.
///
/// # Errors
///
/// As [`execute`], plus [`StoreError::IndexConflict`] and
/// [`StoreError::LimitExceeded`], which write nothing.
pub fn execute_indexed<M, St, F>(
    store: &St,
    machine: &M,
    table: &TableId,
    request: &Request<M::Principal, M::Command>,
    ctx: &Context,
    ops: F,
) -> ExecuteResult<M>
where
    M: Machine,
    M::Principal: Clone + PartialEq,
    St: Store<M::State, M::Event, M::Principal>,
    F: Fn(&Commit<M::State, M::Event, M::Principal>) -> Vec<IndexOp>,
{
    for _ in 0..=MAX_CONFLICT_RETRIES {
        let head = store.head(table)?;
        let existing = store.receipt(table, &request.key)?;
        match process(machine, &head, existing.as_ref(), request, ctx) {
            Decision::Replay(receipt) => return Ok(Outcome::Replayed(receipt)),
            Decision::Refused(error) => return Ok(Outcome::Refused(error)),
            Decision::Commit(commit) => {
                match store.commit_indexed(table, head.version, &commit, &ops(&commit)) {
                    Ok(()) => return Ok(Outcome::Committed(commit)),
                    Err(StoreError::Conflict) => {}
                    Err(other) => return Err(other),
                }
            }
        }
    }
    Err(StoreError::Conflict)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_limits_default_and_clamp() {
        assert_eq!(clamp_limit(None), 100);
        assert_eq!(clamp_limit(Some(0)), 100);
        assert_eq!(clamp_limit(Some(7)), 7);
        assert_eq!(clamp_limit(Some(10_000)), 500);
    }

    #[test]
    fn prefix_bounds_are_the_smallest_greater_string() {
        assert_eq!(prefix_end("abc"), Some("abd".to_owned()));
        assert_eq!(prefix_end("abz"), Some("ab{".to_owned()));
        assert_eq!(prefix_end("a"), Some("b".to_owned()));
        assert_eq!(prefix_end(""), None);
        // Trailing maximum scalars carry: "a\u{10FFFF}" is bounded by "b".
        assert_eq!(prefix_end("a\u{10FFFF}"), Some("b".to_owned()));
        assert_eq!(prefix_end("\u{10FFFF}"), None);
        // The surrogate block holds no scalars: "\u{D7FF}" is bounded
        // by "\u{E000}" (its successor lands in the block).
        assert_eq!(prefix_end("\u{D7FF}"), Some("\u{E000}".to_owned()));
        // Every string with the prefix sorts below the bound, and the
        // bound itself does not start with the prefix.
        for prefix in ["abc", "a/", "https://example.test/u1/", "é"] {
            let bound = prefix_end(prefix).expect("a bound exists");
            assert!(bound.as_str() > prefix, "{prefix} < {bound}");
            assert!(!bound.starts_with(prefix), "{bound} starts with {prefix}");
            assert!(format!("{prefix}anything").as_str() < bound.as_str());
            assert!(format!("{prefix}\u{10FFFF}").as_str() < bound.as_str());
        }
    }
}
