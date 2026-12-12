//! Firestore storage adapter.
//!
//! [`FirestoreStore`] implements [`dekki_store::Store`] on a regional
//! Firestore database, with the document layout in `docs/architecture.md`
//! (Google Cloud storage table):
//!
//! | Firestore document | Contents |
//! | --- | --- |
//! | `tables/{table}` | One transactional head per table: version, next cursor, oldest retained cursor, authority epoch and the compact state snapshot. |
//! | `tables/{table}/events/{cursor}` | Ordered, bounded event batches: the denormalized table ID (for the `events_by_cursor` collection-group index), the cursor, the version the event committed at (#387) and the payload. |
//! | `tables/{table}/receipts/{principal}.{request}` | Deduplication receipts, with an `expiresAt` timestamp: TTL applies to receipts only, as Terraform declares. |
//! | `unique_indexes/{index}.{key}` | The invite HMAC index: which table holds a code (and its rotation aliases, checked under the same key). |
//! | `counters/{counter}.{window}` | Rate-limit counters: occurrences of one counter in one window. |
//! | `keyed_entries/{index}.{key}` | The account table index: keyed membership references. |
//!
//! Hand and chip history are the event log: the `hands` and `ledger`
//! collection-group indexes Terraform declares (`#52`) are for the
//! projection writers that build hand summaries and ledger entries from
//! these events, not for this adapter, which has no projection methods on
//! the [`dekki_store::Store`] trait.
//!
//! A commit is one Firestore transaction: the head, its events, its
//! receipt and every [`dekki_store::IndexOp`] are written together, or
//! nothing is. The head version is checked inside the transaction, so a
//! moved head refuses with [`dekki_store::StoreError::Conflict`] and the
//! transaction is not retried for it; a Firestore `ABORTED` commit is
//! retried by the client (up to four retries), re-reading the head each
//! time. Document IDs are base64url encodings of the raw keys, so keys
//! containing `/` (for example account keys) stay valid IDs.
//!
//! Numbers that Firestore cannot order as integers are stored as
//! zero-padded twenty-digit decimal strings, so lexicographic order is
//! numeric order over the full `u64` range and the `cursor` field keeps
//! the ordering the `events_by_cursor` index declares. Payloads are
//! JSON bytes in Firestore `bytes` fields; the `payload` field is
//! exempt from indexing in Terraform, as is the head's `state` field.
//!
//! ## Client choice
//!
//! There is no official Google Firestore Rust SDK: Google publishes only
//! the Admin API client (`google-cloud-firestore-admin-v1`). This adapter
//! uses the community `firestore` crate (`firestore-rs`, pinned to
//! exactly `0.67.0`), the maintained client built on the official gRPC
//! API, with its own serde serializer for Firestore values. It supports
//! transactions with automatic retry and the Firestore emulator through
//! the `FIRESTORE_EMULATOR_HOST` environment variable, which the contract
//! suite (feature `emulator`) runs against.
//!
//! ## Sync trait, async client
//!
//! The [`dekki_store::Store`] trait is synchronous and the Firestore
//! client is async, so each call is driven on one process-wide Tokio
//! runtime owned by a dedicated thread. A call made from inside another
//! runtime runs on a plain thread instead, so it never blocks a runtime
//! worker. Callers therefore need no runtime of their own.

use std::marker::PhantomData;
#[cfg(test)]
use std::sync::Mutex;
use std::time::{Duration, SystemTime};

use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use bytes::Bytes;
use dekki_store::{IndexOp, IndexPage, Page, Store, StoreError, TableId, clamp_limit, prefix_end};
use dekki_table::command::{
    Commit, Head, PayloadDigest, RECEIPT_RETENTION_MS, Receipt, ReceiptKey, Sequenced,
};
use firestore::{
    FirestoreDb, FirestoreDbOptions, FirestoreTimestamp, FirestoreTransaction,
    errors::{FirestoreError, FirestoreSerializationError},
};
use futures::FutureExt;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

/// The Firestore collections this adapter reads and writes.
const HEADS: &str = "tables";
const EVENTS: &str = "events";
const RECEIPTS: &str = "receipts";
const UNIQUE: &str = "unique_indexes";
const COUNTERS: &str = "counters";
const KEYED: &str = "keyed_entries";

/// Largest number of documents one transaction may write (Firestore allows
/// 500). A commit is one head, one receipt, its events and its index
/// operations; a command never produces that many events, but refuse
/// clearly rather than failing the transaction midway.
const MAX_COMMIT_WRITES: usize = 500;

/// How many old events one trim pass deletes. A pass is one transaction,
/// so it stays well under the write limit.
const TRIM_BATCH: u32 = 400;

mod resend;

use resend::{Attempt, FIRST_DELAY, RESENDS, resend_after_unknown};

/// One process-wide Tokio runtime, owned by a dedicated thread, shared by
/// every store in the process. Created lazily on first use.
fn runtime_handle() -> tokio::runtime::Handle {
    static HANDLE: std::sync::OnceLock<tokio::runtime::Handle> = std::sync::OnceLock::new();
    HANDLE
        .get_or_init(|| {
            let (sender, receiver) = std::sync::mpsc::channel();
            std::thread::Builder::new()
                .name("dekki-firestore-runtime".to_string())
                .spawn(move || {
                    let runtime = tokio::runtime::Builder::new_multi_thread()
                        .enable_all()
                        .build()
                        .expect("Firestore runtime");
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
                .expect("Firestore runtime thread");
            receiver.recv().expect("Firestore runtime handle")
        })
        .clone()
}

/// Drive `future` on `handle`, from any calling context, without
/// spawning a thread per call (#297).
///
/// The future is polled on the calling thread by a minimal park/unpark
/// loop, inside `handle`'s runtime context: its I/O, timers and spawned
/// tasks belong to the store runtime, whose own workers drive them, so
/// the caller only parks until woken. Unlike `Handle::block_on`,
/// `block_in_place` or `futures::executor::block_on`, the loop needs
/// nothing from the caller's executor, so it works the same on a
/// `spawn_blocking` thread (where the server runs every service call),
/// a runtime worker, a `LocalSet` task, a current-thread runtime or
/// inside a `futures` executor. A call from an async task still blocks
/// that task's thread for the round trip, as before; async callers
/// should use `spawn_blocking`.
fn block_on<F>(handle: &tokio::runtime::Handle, future: F) -> F::Output
where
    F: std::future::Future + Send,
    F::Output: Send,
{
    /// Wakes the calling thread out of `park`.
    struct Unpark(std::thread::Thread);

    impl std::task::Wake for Unpark {
        fn wake(self: std::sync::Arc<Self>) {
            self.0.unpark();
        }

        fn wake_by_ref(self: &std::sync::Arc<Self>) {
            self.0.unpark();
        }
    }

    let _store_runtime = handle.enter();
    let waker = std::task::Waker::from(std::sync::Arc::new(Unpark(std::thread::current())));
    let mut context = std::task::Context::from_waker(&waker);
    // A Tokio caller's cooperative budget is thread-local and cannot be
    // replenished while this loop blocks, so a store future that ran
    // under it would see its timers and I/O stay Pending forever once
    // the caller had spent the budget. Run the store future unbudgeted.
    let mut future = std::pin::pin!(tokio::task::unconstrained(future));
    loop {
        if let std::task::Poll::Ready(output) = future.as_mut().poll(&mut context) {
            return output;
        }
        // A wake between the poll and here leaves the unpark token set,
        // so `park` returns at once; spurious returns just poll again.
        std::thread::park();
    }
}

#[cfg(test)]
mod block_on_tests {
    use std::thread::{self, ThreadId};
    use std::time::Duration;

    use super::{block_on, runtime_handle};

    /// The thread that ran the future's body. The body needs the store
    /// runtime's timer and spawns onto it, so a bridge that only polled
    /// the future without that runtime's drivers would hang or panic.
    fn ran_on() -> ThreadId {
        block_on(&runtime_handle(), async {
            tokio::time::sleep(Duration::from_millis(2)).await;
            tokio::spawn(async { 7 }).await.unwrap();
            thread::current().id()
        })
    }

    fn multi_thread() -> tokio::runtime::Runtime {
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .unwrap()
    }

    #[test]
    fn outside_a_runtime_the_caller_drives_the_future() {
        assert_eq!(ran_on(), thread::current().id());
    }

    #[test]
    fn a_blocking_pool_thread_drives_the_future_itself() {
        let (caller, ran) = multi_thread().block_on(async {
            tokio::task::spawn_blocking(|| (thread::current().id(), ran_on()))
                .await
                .unwrap()
        });
        assert_eq!(caller, ran, "no thread is spawned per store call");
    }

    #[test]
    fn a_multi_thread_worker_drives_the_future_in_place() {
        let (caller, ran) = multi_thread().block_on(async {
            tokio::spawn(async { (thread::current().id(), ran_on()) })
                .await
                .unwrap()
        });
        assert_eq!(caller, ran, "no thread is spawned per store call");
    }

    #[test]
    fn a_local_set_task_on_a_multi_thread_runtime_works() {
        let local = tokio::task::LocalSet::new();
        let (caller, ran) = local.block_on(&multi_thread(), async {
            tokio::task::spawn_local(async { (thread::current().id(), ran_on()) })
                .await
                .unwrap()
        });
        assert_eq!(caller, ran, "no thread is spawned per store call");
    }

    #[test]
    fn a_worker_that_spent_its_coop_budget_still_completes() {
        // Without the fix this case hangs, so bound it rather than let a
        // regression stall the test run.
        let (sender, receiver) = std::sync::mpsc::channel();
        thread::spawn(move || {
            let pair = multi_thread().block_on(async {
                tokio::spawn(async {
                    while tokio::task::coop::has_budget_remaining() {
                        tokio::task::coop::consume_budget().await;
                    }
                    (thread::current().id(), ran_on())
                })
                .await
                .unwrap()
            });
            let _ = sender.send(pair);
        });
        let (caller, ran) = receiver
            .recv_timeout(Duration::from_secs(10))
            .expect("a store call after the caller spent its coop budget completes");
        assert_eq!(caller, ran, "no thread is spawned per store call");
    }

    #[test]
    fn a_futures_executor_caller_works() {
        let (caller, ran) =
            futures::executor::block_on(async { (thread::current().id(), ran_on()) });
        assert_eq!(caller, ran, "no thread is spawned per store call");
    }

    #[test]
    fn a_current_thread_runtime_works() {
        let server = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let (caller, ran) = server.block_on(async { (thread::current().id(), ran_on()) });
        assert_eq!(caller, ran, "no thread is spawned per store call");
    }
}

/// A Firestore error is an unknown outcome for the caller: the write may
/// or may not have committed, so the client retries the exact request.
fn unavailable(error: FirestoreError) -> StoreError {
    StoreError::Unavailable(format!("Firestore operation failed: {error}"))
}

/// Whether a Firestore failure is a transient `UNAVAILABLE`: the backend
/// could not be reached or dropped the call, so the same transaction may
/// go through if sent again (#758). The outcome of a commit that failed
/// this way is still unknown, which `resend_after_unknown` accounts for.
///
/// `DEADLINE_EXCEEDED` is deliberately not transient here. The adapter
/// sets no client request timeout, so that code only comes from the
/// server's own deadline. By then the call has already spent the
/// request's latency budget, and re-sending it would multiply the wait
/// before the client sees its 503 and retries the exact request itself.
fn is_transient_unavailable(error: &FirestoreError) -> bool {
    matches!(error, FirestoreError::DatabaseError(error) if error.public.code == "Unavailable")
}

/// Classify one write transaction's result for `resend_after_unknown`.
fn write_attempt(
    result: Result<Option<StoreError>, FirestoreError>,
) -> Attempt<(), FirestoreError> {
    match result {
        Ok(None) => Attempt::Answered(Ok(())),
        Ok(Some(refusal)) => Attempt::Answered(Err(refusal)),
        Err(error) if is_transient_unavailable(&error) => Attempt::Transient(error),
        Err(error) => Attempt::Failed(error),
    }
}

/// Classify one trim pass's result for `resend_after_unknown`: whether
/// it deleted events (`true`) or is done (`false`).
fn trim_attempt(result: Result<TrimOutcome, FirestoreError>) -> Attempt<bool, FirestoreError> {
    match result {
        Ok(TrimOutcome::Deleted) => Attempt::Answered(Ok(true)),
        Ok(TrimOutcome::Done) => Attempt::Answered(Ok(false)),
        Ok(TrimOutcome::Missing) => Attempt::Answered(Err(StoreError::NotFound)),
        Ok(TrimOutcome::Corrupt(error)) => Attempt::Answered(Err(error)),
        Err(error) if is_transient_unavailable(&error) => Attempt::Transient(error),
        Err(error) => Attempt::Failed(error),
    }
}

/// A stored record is corrupt or not what this adapter wrote.
fn corrupt(message: &str) -> FirestoreError {
    FirestoreError::DeserializeError(FirestoreSerializationError::from_message(message))
}

/// Zero-pad a `u64` to twenty digits, so Firestore's lexicographic
/// string order is numeric order over the full range.
fn enc_u64(value: u64) -> String {
    format!("{value:020}")
}

fn dec_u64(value: &str) -> Result<u64, FirestoreError> {
    value
        .parse()
        .map_err(|_| corrupt("corrupt Firestore record: bad integer"))
}

/// Encode raw key bytes into a Firestore document ID. Document IDs may
/// not contain `/`, which account keys and principals do.
fn encode_id(raw: &[u8]) -> String {
    URL_SAFE_NO_PAD.encode(raw)
}

fn table_doc(table: &TableId) -> String {
    encode_id(table.0.as_bytes())
}

/// The parent path of a table's `events` and `receipts` subcollections.
/// The full documents path of a table's head document: the parent every
/// `events` / `receipts` sub-collection call resolves against. The fluent
/// builders use the parent verbatim as the documents-path prefix, so it
/// must be the full `projects/{project}/databases/{db}/documents/...`
/// path — a relative `tables/{id}` is rejected by the server as a
/// document name that "lacks `projects` at index 0".
fn table_parent(db: &FirestoreDb, table: &TableId) -> String {
    format!("{}/tables/{}", db.get_documents_path(), table_doc(table))
}

/// JSON-encode a state, event or principal value into Firestore bytes.
fn encode(value: &impl Serialize) -> Result<Bytes, StoreError> {
    serde_json::to_vec(value)
        .map(Bytes::from)
        .map_err(|_| StoreError::Unavailable("Firestore record encoding failed".into()))
}

/// JSON-decode a value stored by [`encode`].
fn decode<T: DeserializeOwned>(bytes: &Bytes) -> Result<T, StoreError> {
    serde_json::from_slice(bytes)
        .map_err(|_| StoreError::Unavailable("Firestore record decoding failed".into()))
}

/// The head document: `tables/{table}`.
#[derive(Clone, Serialize, Deserialize)]
struct HeadDoc {
    version: String,
    next_cursor: String,
    oldest_retained: String,
    authority_epoch: String,
    state: Bytes,
}

impl HeadDoc {
    /// A new head document. The retained boundary starts at the initial
    /// cursor: a fresh table retains its whole (empty) log. A commit
    /// carries the stored boundary over instead; see
    /// [`FirestoreStore::commit_transaction`].
    fn from_head<S: Serialize>(head: &Head<S>) -> Result<Self, StoreError> {
        Ok(Self {
            version: enc_u64(head.version),
            next_cursor: enc_u64(head.next_cursor),
            oldest_retained: enc_u64(head.next_cursor),
            authority_epoch: enc_u64(head.authority_epoch),
            state: encode(&head.state)?,
        })
    }

    fn into_head<S: DeserializeOwned>(self) -> Result<Head<S>, StoreError> {
        Ok(Head {
            state: decode(&self.state)?,
            version: dec_u64(&self.version).map_err(unavailable)?,
            next_cursor: dec_u64(&self.next_cursor).map_err(unavailable)?,
            authority_epoch: dec_u64(&self.authority_epoch).map_err(unavailable)?,
        })
    }
}

/// An event document: `tables/{table}/events/{cursor}`. `table_id` is
/// denormalized so the `events_by_cursor` collection-group index Terraform
/// declares can order events across tables. `version` is the head version
/// after the commit that produced the event (#387).
#[derive(Clone, Serialize, Deserialize)]
struct EventDoc {
    // Terraform's `events_by_cursor` index names this field `tableId`
    // (#52); the alias keeps documents written before the rename
    // readable.
    #[serde(rename = "tableId", alias = "table_id")]
    table_id: String,
    cursor: String,
    version: String,
    payload: Bytes,
}

/// A receipt document: `tables/{table}/receipts/{principal}.{request}`.
/// `expires_at` is the TTL field: a receipt expires
/// [`RECEIPT_RETENTION_MS`] after it commits, and no other collection
/// carries a TTL.
#[derive(Clone, Serialize, Deserialize)]
struct ReceiptDoc {
    digest: Bytes,
    expected_version: String,
    expected_turn_token: String,
    authority_epoch: String,
    committed_version: String,
    first_cursor: String,
    end_cursor: String,
    committed_at_ms: String,
    // Terraform's receipt TTL policy names this field `expiresAt`
    // (#52); the alias keeps documents written before the rename
    // readable.
    #[serde(rename = "expiresAt", alias = "expires_at")]
    expires_at: FirestoreTimestamp,
}

impl ReceiptDoc {
    fn from_receipt<P: Serialize>(receipt: &Receipt<P>) -> Result<Self, StoreError> {
        let expires = SystemTime::UNIX_EPOCH
            + Duration::from_millis(receipt.committed_at_ms.saturating_add(RECEIPT_RETENTION_MS));
        Ok(Self {
            digest: Bytes::copy_from_slice(&receipt.digest.0),
            expected_version: enc_u64(receipt.expected_version),
            expected_turn_token: enc_u64(receipt.expected_turn_token),
            authority_epoch: enc_u64(receipt.authority_epoch),
            committed_version: enc_u64(receipt.committed_version),
            first_cursor: enc_u64(receipt.first_cursor),
            end_cursor: enc_u64(receipt.end_cursor),
            committed_at_ms: enc_u64(receipt.committed_at_ms),
            expires_at: FirestoreTimestamp::try_from(expires)
                .map_err(|_| StoreError::Unavailable("receipt expiry out of range".into()))?,
        })
    }

    fn into_receipt<P>(self, key: ReceiptKey<P>) -> Result<Receipt<P>, StoreError> {
        let digest: [u8; 32] = self
            .digest
            .as_ref()
            .try_into()
            .map_err(|_| StoreError::Unavailable("corrupt Firestore receipt".into()))?;
        Ok(Receipt {
            key,
            digest: PayloadDigest(digest),
            expected_version: dec_u64(&self.expected_version).map_err(unavailable)?,
            expected_turn_token: dec_u64(&self.expected_turn_token).map_err(unavailable)?,
            authority_epoch: dec_u64(&self.authority_epoch).map_err(unavailable)?,
            committed_version: dec_u64(&self.committed_version).map_err(unavailable)?,
            first_cursor: dec_u64(&self.first_cursor).map_err(unavailable)?,
            end_cursor: dec_u64(&self.end_cursor).map_err(unavailable)?,
            committed_at_ms: dec_u64(&self.committed_at_ms).map_err(unavailable)?,
        })
    }
}

/// A unique-index entry: `unique_indexes/{index}.{key}`.
#[derive(Serialize, Deserialize)]
struct UniqueDoc {
    index: String,
    key: String,
    owner: String,
}

/// A rate-limit counter: `counters/{counter}.{window}`.
#[derive(Serialize, Deserialize)]
struct CounterDoc {
    counter: String,
    window: String,
    count: i64,
}

/// A keyed-index entry: `keyed_entries/{index}.{key}`.
#[derive(Serialize, Deserialize)]
struct KeyedDoc {
    index: String,
    key: String,
    value: Bytes,
}

fn unique_doc(index: &str, key: &str) -> String {
    format!(
        "{}.{}",
        encode_id(index.as_bytes()),
        encode_id(key.as_bytes())
    )
}

fn counter_doc(counter: &str, window: u64) -> String {
    format!("{}.{}", encode_id(counter.as_bytes()), enc_u64(window))
}

fn keyed_doc(index: &str, key: &str) -> String {
    format!(
        "{}.{}",
        encode_id(index.as_bytes()),
        encode_id(key.as_bytes())
    )
}

fn receipt_doc_id<P: Serialize>(key: &ReceiptKey<P>) -> Result<String, StoreError> {
    let principal = encode(&key.principal)?;
    Ok(format!(
        "{}.{:032x}",
        encode_id(&principal),
        key.request_id.0
    ))
}

async fn read_head(db: &FirestoreDb, table: &TableId) -> Result<Option<HeadDoc>, FirestoreError> {
    db.fluent()
        .select()
        .by_id_in(HEADS)
        .obj()
        .one(table_doc(table))
        .await
}

async fn read_receipt(
    db: &FirestoreDb,
    table: &TableId,
    id: &str,
) -> Result<Option<ReceiptDoc>, FirestoreError> {
    db.fluent()
        .select()
        .by_id_in(RECEIPTS)
        .parent(table_parent(db, table))
        .obj()
        .one(id)
        .await
}

async fn read_unique(
    db: &FirestoreDb,
    index: &str,
    key: &str,
) -> Result<Option<UniqueDoc>, FirestoreError> {
    db.fluent()
        .select()
        .by_id_in(UNIQUE)
        .obj()
        .one(unique_doc(index, key))
        .await
}

async fn read_counter(
    db: &FirestoreDb,
    counter: &str,
    window: u64,
) -> Result<Option<CounterDoc>, FirestoreError> {
    db.fluent()
        .select()
        .by_id_in(COUNTERS)
        .obj()
        .one(counter_doc(counter, window))
        .await
}

async fn read_entry(
    db: &FirestoreDb,
    index: &str,
    key: &str,
) -> Result<Option<KeyedDoc>, FirestoreError> {
    db.fluent()
        .select()
        .by_id_in(KEYED)
        .obj()
        .one(keyed_doc(index, key))
        .await
}

/// Check every index operation against the live indexes inside this
/// transaction, then queue the index writes. The caller's head, event
/// and receipt writes are queued separately, so a refusal here writes
/// nothing at all. A counter named twice in one commit increments
/// twice: the running total is the check's baseline. Returns the
/// refusal, if any; the index writes land only when the transaction
/// commits, together with the caller's writes.
async fn apply_index_ops(
    tx_db: &FirestoreDb,
    txn: &mut FirestoreTransaction<'_>,
    ops: &[IndexOp],
) -> Result<Option<StoreError>, FirestoreError> {
    let mut increments: Vec<(String, u64, i64)> = Vec::new();
    for op in ops {
        match op {
            IndexOp::Reserve {
                index,
                key,
                aliases,
                owner,
            } => {
                for candidate in std::iter::once(key).chain(aliases) {
                    if let Some(doc) = read_unique(tx_db, index, candidate).await?
                        && doc.owner != owner.0
                    {
                        return Ok(Some(StoreError::IndexConflict {
                            index: index.clone(),
                            key: candidate.clone(),
                        }));
                    }
                }
            }
            IndexOp::Release { .. } => {}
            IndexOp::Count {
                counter,
                window,
                limit,
            } => {
                let stored = read_counter(tx_db, counter, *window)
                    .await?
                    .map_or(0, |doc| doc.count);
                let current = increments
                    .iter()
                    .find(|(held, held_window, _)| held == counter && *held_window == *window)
                    .map_or(stored, |(_, _, n)| *n);
                if current >= i64::from(*limit) {
                    return Ok(Some(StoreError::LimitExceeded {
                        counter: counter.clone(),
                    }));
                }
                match increments
                    .iter_mut()
                    .find(|(held, held_window, _)| held == counter && *held_window == *window)
                {
                    Some((_, _, n)) => *n = current + 1,
                    None => increments.push(((*counter).clone(), *window, current + 1)),
                }
            }
            IndexOp::Put { .. } | IndexOp::Delete { .. } => {}
        }
    }
    for op in ops {
        match op {
            IndexOp::Reserve {
                index, key, owner, ..
            } => {
                tx_db
                    .fluent()
                    .update()
                    .in_col(UNIQUE)
                    .document_id(unique_doc(index, key))
                    .object(&UniqueDoc {
                        index: index.clone(),
                        key: key.clone(),
                        owner: owner.0.clone(),
                    })
                    .add_to_transaction(txn)?;
            }
            IndexOp::Release { index, key, .. } => {
                tx_db
                    .fluent()
                    .delete()
                    .from(UNIQUE)
                    .document_id(unique_doc(index, key))
                    .add_to_transaction(txn)?;
            }
            IndexOp::Count { .. } => {
                // Queued below from `increments`, once per counter and
                // window, so a counter named twice in one commit
                // increments twice.
            }
            IndexOp::Put { index, key, value } => {
                tx_db
                    .fluent()
                    .update()
                    .in_col(KEYED)
                    .document_id(keyed_doc(index, key))
                    .object(&KeyedDoc {
                        index: index.clone(),
                        key: key.clone(),
                        value: Bytes::copy_from_slice(value),
                    })
                    .add_to_transaction(txn)?;
            }
            IndexOp::Delete { index, key } => {
                tx_db
                    .fluent()
                    .delete()
                    .from(KEYED)
                    .document_id(keyed_doc(index, key))
                    .add_to_transaction(txn)?;
            }
        }
    }
    for (counter, window, count) in &increments {
        tx_db
            .fluent()
            .update()
            .in_col(COUNTERS)
            .document_id(counter_doc(counter, *window))
            .object(&CounterDoc {
                counter: counter.clone(),
                window: enc_u64(*window),
                count: *count,
            })
            .add_to_transaction(txn)?;
    }
    Ok(None)
}

/// What one [`FirestoreStore::trim_pass`] transaction decided.
enum TrimOutcome {
    /// It deleted events; another pass may still be needed.
    Deleted,
    /// Nothing is left below the boundary.
    Done,
    /// The table does not exist.
    Missing,
    /// A stored record is corrupt.
    Corrupt(StoreError),
}

/// Stores serializable state, event and principal values in Firestore.
/// The principal encoding must be canonical so its bytes remain a stable
/// receipt key.
pub struct FirestoreStore<S, E, P> {
    db: FirestoreDb,
    handle: tokio::runtime::Handle,
    types: PhantomData<(S, E, P)>,
    #[cfg(test)]
    faults: Mutex<std::collections::VecDeque<dekki_store::Fault>>,
}

impl<S, E, P> FirestoreStore<S, E, P> {
    /// Open the `(default)` database in `project_id`. Against the
    /// emulator, `FIRESTORE_EMULATOR_HOST` must name it and no credentials
    /// are looked up; otherwise Application Default Credentials are used.
    ///
    /// # Errors
    ///
    /// The client cannot be built (no credentials, emulator unreachable).
    pub fn open(project_id: impl Into<String>) -> Result<Self, StoreError> {
        let handle = runtime_handle();
        let options = FirestoreDbOptions::new(project_id.into());
        let db = block_on(&handle, FirestoreDb::with_options(options)).map_err(unavailable)?;
        Ok(Self {
            db,
            handle,
            types: PhantomData,
            #[cfg(test)]
            faults: Mutex::default(),
        })
    }
}

// The async helpers move table data into `run_transaction` futures,
// which must be `Send` and own `'static` data, so this block carries
// the full bounds; `open` above stays usable without them.
impl<S, E, P> FirestoreStore<S, E, P>
where
    S: Serialize + DeserializeOwned + Clone + Send + Sync + 'static,
    E: Serialize + DeserializeOwned + Clone + Send + Sync + 'static,
    P: Serialize + Clone + Send + Sync + 'static,
{
    /// Remove hot events before a cursor without moving the retention
    /// boundary past the current head.
    ///
    /// # Errors
    ///
    /// The table is unknown or the database is unavailable.
    pub fn trim_before(&self, table: &TableId, requested: u64) -> Result<(), StoreError> {
        loop {
            let deleted = block_on(&self.handle, self.trim_pass(table, requested))?;
            if !deleted {
                return Ok(());
            }
        }
    }

    /// One trim pass: delete up to [`TRIM_BATCH`] events below the
    /// boundary and advance the retained boundary past them, in one
    /// transaction. Returns whether it deleted anything.
    ///
    /// A pass whose commit failed with a transient `UNAVAILABLE` is sent
    /// again (#758). Trimming is idempotent by construction: each pass
    /// reads the head and recomputes the boundary, so a re-send that
    /// commits is right whether or not the first attempt applied.
    async fn trim_pass(&self, table: &TableId, requested: u64) -> Result<bool, StoreError> {
        let db = &self.db;
        resend_after_unknown(
            move || async move { trim_attempt(Self::trim_transaction(db, table, requested).await) },
            FIRST_DELAY,
            RESENDS,
            unavailable,
        )
        .await
    }

    /// One trim pass as a Firestore transaction.
    async fn trim_transaction(
        db: &FirestoreDb,
        table: &TableId,
        requested: u64,
    ) -> Result<TrimOutcome, FirestoreError> {
        db.run_transaction(|tx_db, txn| {
            // `run_transaction` may call this closure again on retry,
            // so the future it returns must own its data: clone the
            // table in instead of borrowing it.
            let table = table.clone();
            async move {
                let Some(head) = read_head(&tx_db, &table).await? else {
                    return Ok(TrimOutcome::Missing);
                };
                let next = match dec_u64(&head.next_cursor) {
                    Ok(next) => next,
                    Err(error) => return Ok(TrimOutcome::Corrupt(unavailable(error))),
                };
                let oldest = match dec_u64(&head.oldest_retained) {
                    Ok(oldest) => oldest,
                    Err(error) => return Ok(TrimOutcome::Corrupt(unavailable(error))),
                };
                let boundary = requested.min(next).max(oldest);
                if boundary == oldest {
                    return Ok(TrimOutcome::Done);
                }
                let docs: Vec<EventDoc> = tx_db
                    .fluent()
                    .select()
                    .from(EVENTS)
                    .parent(table_parent(&tx_db, &table))
                    .filter(|f| f.field("cursor").less_than(enc_u64(boundary)))
                    .order(|o| o.fields([o.field("cursor").asc()]))
                    .limit(TRIM_BATCH)
                    .obj()
                    .query()
                    .await?;
                let mut head = head;
                if docs.is_empty() {
                    // No events below the boundary remain: advance the
                    // retained boundary to it and stop.
                    head.oldest_retained = enc_u64(boundary);
                    tx_db
                        .fluent()
                        .update()
                        .in_col(HEADS)
                        .document_id(table_doc(&table))
                        .object(&head)
                        .add_to_transaction(txn)?;
                    return Ok(TrimOutcome::Done);
                }
                for doc in &docs {
                    tx_db
                        .fluent()
                        .delete()
                        .from(EVENTS)
                        .parent(table_parent(&tx_db, &table))
                        .document_id(doc.cursor.clone())
                        .add_to_transaction(txn)?;
                }
                let last = match dec_u64(&docs.last().expect("non-empty").cursor) {
                    Ok(last) => last,
                    Err(error) => return Ok(TrimOutcome::Corrupt(unavailable(error))),
                };
                head.oldest_retained = enc_u64(boundary.min(last.saturating_add(1)));
                tx_db
                    .fluent()
                    .update()
                    .in_col(HEADS)
                    .document_id(table_doc(&table))
                    .object(&head)
                    .add_to_transaction(txn)?;
                Ok(TrimOutcome::Deleted)
            }
            .boxed()
        })
        .await
    }
}

impl<S, E, P> Store<S, E, P> for FirestoreStore<S, E, P>
where
    S: Serialize + DeserializeOwned + Clone + Send + Sync + 'static,
    E: Serialize + DeserializeOwned + Clone + Send + Sync + 'static,
    P: Serialize + Clone + Send + Sync + 'static,
{
    fn create_indexed(
        &self,
        table: &TableId,
        head: Head<S>,
        ops: &[IndexOp],
    ) -> Result<(), StoreError> {
        if ops.len() + 1 > MAX_COMMIT_WRITES {
            return Err(StoreError::Unavailable(
                "create exceeds the Firestore transaction write limit".into(),
            ));
        }
        let doc = HeadDoc::from_head(&head)?;
        block_on(&self.handle, self.create_transaction(table, doc, ops))
    }

    fn head(&self, table: &TableId) -> Result<Head<S>, StoreError> {
        block_on(&self.handle, async {
            read_head(&self.db, table)
                .await
                .map_err(unavailable)?
                .ok_or(StoreError::NotFound)?
                .into_head()
        })
    }

    fn receipt(
        &self,
        table: &TableId,
        key: &ReceiptKey<P>,
    ) -> Result<Option<Receipt<P>>, StoreError> {
        let id = receipt_doc_id(key)?;
        let key = key.clone();
        block_on(&self.handle, async {
            match read_receipt(&self.db, table, &id)
                .await
                .map_err(unavailable)?
            {
                None => Ok(None),
                Some(doc) => doc.into_receipt(key).map(Some),
            }
        })
    }

    fn commit_indexed(
        &self,
        table: &TableId,
        read_version: u64,
        commit: &Commit<S, E, P>,
        ops: &[IndexOp],
    ) -> Result<(), StoreError> {
        if commit.events.len() + ops.len() + 2 > MAX_COMMIT_WRITES {
            return Err(StoreError::Unavailable(
                "commit exceeds the Firestore transaction write limit".into(),
            ));
        }
        #[cfg(test)]
        let fault = self.faults.lock().unwrap().pop_front();
        #[cfg(test)]
        match fault {
            Some(dekki_store::Fault::BeforeCommit) => {
                return Err(StoreError::Unavailable("injected: before commit".into()));
            }
            Some(dekki_store::Fault::Contend) => {
                self.contend(table)?;
                return Err(StoreError::Conflict);
            }
            _ => {}
        }
        let result = block_on(
            &self.handle,
            self.commit_transaction(table, read_version, commit, ops),
        );
        #[cfg(test)]
        if fault == Some(dekki_store::Fault::AfterCommit) && result.is_ok() {
            return Err(StoreError::Unavailable("injected: after commit".into()));
        }
        result
    }

    fn index_owner(&self, index: &str, key: &str) -> Result<Option<TableId>, StoreError> {
        block_on(&self.handle, async {
            Ok(read_unique(&self.db, index, key)
                .await
                .map_err(unavailable)?
                .map(|doc| TableId(doc.owner)))
        })
    }

    fn count(&self, counter: &str, window: u64) -> Result<u32, StoreError> {
        block_on(&self.handle, async {
            let count = read_counter(&self.db, counter, window)
                .await
                .map_err(unavailable)?
                .map_or(0, |doc| doc.count);
            u32::try_from(count).map_err(|_| StoreError::Unavailable("corrupt counter".into()))
        })
    }

    fn entry(&self, index: &str, key: &str) -> Result<Option<Vec<u8>>, StoreError> {
        block_on(&self.handle, async {
            Ok(read_entry(&self.db, index, key)
                .await
                .map_err(unavailable)?
                .map(|doc| doc.value.to_vec()))
        })
    }

    fn put_entry(&self, index: &str, key: &str, value: &[u8]) -> Result<(), StoreError> {
        let index = index.to_owned();
        let key = key.to_owned();
        let value = Bytes::copy_from_slice(value);
        // An upsert: re-sending it is safe whatever the first outcome.
        let (db, index, key, value) = (&self.db, &index, &key, &value);
        block_on(
            &self.handle,
            resend_after_unknown(
                move || async move {
                    write_attempt(
                        db.run_transaction(|tx_db, txn| {
                            let index = index.clone();
                            let key = key.clone();
                            let value = value.clone();
                            async move {
                                tx_db
                                    .fluent()
                                    .update()
                                    .in_col(KEYED)
                                    .document_id(keyed_doc(&index, &key))
                                    .object(&KeyedDoc { index, key, value })
                                    .add_to_transaction(txn)?;
                                Ok(None)
                            }
                            .boxed()
                        })
                        .await,
                    )
                },
                FIRST_DELAY,
                RESENDS,
                unavailable,
            ),
        )
    }

    fn delete_entry(&self, index: &str, key: &str) -> Result<(), StoreError> {
        let index = index.to_owned();
        let key = key.to_owned();
        // Deleting an absent document succeeds, so re-sending it is
        // safe whatever the first outcome, like the upsert above.
        let (db, index, key) = (&self.db, &index, &key);
        block_on(
            &self.handle,
            resend_after_unknown(
                move || async move {
                    write_attempt(
                        db.run_transaction(|tx_db, txn| {
                            let index = index.clone();
                            let key = key.clone();
                            async move {
                                tx_db
                                    .fluent()
                                    .delete()
                                    .from(KEYED)
                                    .document_id(keyed_doc(&index, &key))
                                    .add_to_transaction(txn)?;
                                Ok(None)
                            }
                            .boxed()
                        })
                        .await,
                    )
                },
                FIRST_DELAY,
                RESENDS,
                unavailable,
            ),
        )
    }

    fn list_entries(
        &self,
        index: &str,
        prefix: &str,
        after: Option<&str>,
        limit: u32,
    ) -> Result<IndexPage, StoreError> {
        let limit = clamp_limit(Some(limit));
        let upper = prefix_end(prefix);
        let index = index.to_owned();
        let prefix = prefix.to_owned();
        let after = after.map(str::to_owned);
        block_on(&self.handle, async {
            // The query is scoped to the named index before the page
            // limit applies: an equality filter on `index` plus the
            // range and order on `key`, served by the
            // `keyed_entries_by_index_key` composite index Terraform
            // declares. Without the index filter, rows in another
            // index could fill the `limit + 1` window and end the scan
            // with an empty page while matching rows exist later in
            // the named index (#356). The `index` match is still
            // checked in Rust below, as defense in depth.
            let docs: Vec<KeyedDoc> = self
                .db
                .fluent()
                .select()
                .from(KEYED)
                .filter(|f| {
                    let index = f.field("index").equal(index.clone());
                    let lower = match after.as_deref() {
                        Some(cursor) => f.field("key").greater_than(cursor.to_owned()),
                        None => f.field("key").greater_than_or_equal(prefix.clone()),
                    };
                    let upper = upper
                        .as_deref()
                        .and_then(|bound| f.field("key").less_than(bound.to_owned()));
                    // The scan never goes below the prefix, so a cursor
                    // from another scan cannot widen it.
                    let floor = f.field("key").greater_than_or_equal(prefix.clone());
                    f.for_all([index, lower, upper, floor])
                })
                .order(|o| o.fields([o.field("key").asc()]))
                .limit(limit + 1)
                .obj()
                .query()
                .await
                .map_err(unavailable)?;
            let more = docs.len() > limit as usize;
            let entries: Vec<(String, Vec<u8>)> = docs
                .into_iter()
                .filter(|doc| doc.index == index)
                .take(limit as usize)
                .map(|doc| (doc.key, doc.value.to_vec()))
                .collect();
            let next_after = if more {
                entries.last().map(|(key, _)| key.clone())
            } else {
                None
            };
            Ok(IndexPage {
                entries,
                next_after,
            })
        })
    }

    fn events_after(&self, table: &TableId, after: u64, limit: u32) -> Result<Page<E>, StoreError> {
        block_on(&self.handle, async {
            let head = read_head(&self.db, table)
                .await
                .map_err(unavailable)?
                .ok_or(StoreError::NotFound)?;
            let oldest_retained = dec_u64(&head.oldest_retained).map_err(unavailable)?;
            if after.saturating_add(1) < oldest_retained {
                return Ok(Page::Reset { oldest_retained });
            }
            let limit = clamp_limit(Some(limit));
            let docs: Vec<EventDoc> = self
                .db
                .fluent()
                .select()
                .from(EVENTS)
                .parent(table_parent(&self.db, table))
                .filter(|f| f.field("cursor").greater_than(enc_u64(after)))
                .order(|o| o.fields([o.field("cursor").asc()]))
                .limit(limit + 1)
                .obj()
                .query()
                .await
                .map_err(unavailable)?;
            let mut events = Vec::new();
            for doc in docs.iter().take(limit as usize) {
                events.push(Sequenced {
                    cursor: dec_u64(&doc.cursor).map_err(unavailable)?,
                    version: dec_u64(&doc.version).map_err(unavailable)?,
                    event: decode(&doc.payload)?,
                });
            }
            let more = docs.len() > limit as usize;
            let next_cursor = events.last().map_or(after, |event| event.cursor);
            Ok(Page::Events {
                events,
                next_cursor,
                more,
            })
        })
    }
}

impl<S, E, P> FirestoreStore<S, E, P>
where
    S: Serialize + DeserializeOwned + Clone + Send + Sync + 'static,
    E: Serialize + DeserializeOwned + Clone + Send + Sync + 'static,
    P: Serialize + Clone + Send + Sync + 'static,
{
    /// Bump the head version outside any transaction, as the
    /// [`dekki_store::Fault::Contend`] injection. The bump is one
    /// transaction of its own, so a racing commit aborts it and the
    /// caller still sees a conflict.
    #[cfg(test)]
    fn contend(&self, table: &TableId) -> Result<(), StoreError> {
        block_on(&self.handle, async {
            let outcome = self
                .db
                .run_transaction(|tx_db, txn| {
                    // See `trim_pass`: the returned future must own its data.
                    let table = table.clone();
                    async move {
                        let Some(mut head) = read_head(&tx_db, &table).await? else {
                            return Ok(Some(StoreError::NotFound));
                        };
                        let version = match dec_u64(&head.version) {
                            Ok(version) => version,
                            Err(error) => return Ok(Some(unavailable(error))),
                        };
                        head.version = enc_u64(version.saturating_add(1));
                        tx_db
                            .fluent()
                            .update()
                            .in_col(HEADS)
                            .document_id(table_doc(&table))
                            .object(&head)
                            .add_to_transaction(txn)?;
                        Ok(None)
                    }
                    .boxed()
                })
                .await
                .map_err(unavailable)?;
            match outcome {
                Some(error) => Err(error),
                None => Ok(()),
            }
        })
    }

    /// One create as a Firestore transaction: refuse when the table
    /// already exists, else write the head and every index operation
    /// together, or nothing.
    async fn create_transaction(
        &self,
        table: &TableId,
        doc: HeadDoc,
        ops: &[IndexOp],
    ) -> Result<(), StoreError> {
        let (db, doc) = (&self.db, &doc);
        resend_after_unknown(
            move || async move {
                write_attempt(
                    db.run_transaction(|tx_db, txn| {
                        // See `trim_pass`: the returned future must own its data.
                        let table = table.clone();
                        let doc = doc.clone();
                        let ops = ops.to_vec();
                        async move {
                            if read_head(&tx_db, &table).await?.is_some() {
                                return Ok(Some(StoreError::AlreadyExists));
                            }
                            if let Some(refusal) = apply_index_ops(&tx_db, txn, &ops).await? {
                                return Ok(Some(refusal));
                            }
                            tx_db
                                .fluent()
                                .update()
                                .in_col(HEADS)
                                .document_id(table_doc(&table))
                                .object(&doc)
                                .add_to_transaction(txn)?;
                            Ok(None)
                        }
                        .boxed()
                    })
                    .await,
                )
            },
            FIRST_DELAY,
            RESENDS,
            unavailable,
        )
        .await
    }

    /// One commit as a Firestore transaction: check the head version and
    /// every index operation against the live state, then write the head,
    /// its events, its receipt and every index operation together.
    async fn commit_transaction(
        &self,
        table: &TableId,
        read_version: u64,
        commit: &Commit<S, E, P>,
        ops: &[IndexOp],
    ) -> Result<(), StoreError> {
        let mut event_docs = Vec::with_capacity(commit.events.len());
        for event in &commit.events {
            event_docs.push((
                enc_u64(event.cursor),
                EventDoc {
                    table_id: table.0.clone(),
                    cursor: enc_u64(event.cursor),
                    version: enc_u64(event.version),
                    payload: encode(&event.event)?,
                },
            ));
        }
        let receipt_doc = ReceiptDoc::from_receipt(&commit.receipt)?;
        let receipt_id = receipt_doc_id(&commit.receipt.key)?;
        // Owned copies are rebuilt from these per attempt and re-send.
        let (db, event_docs, receipt_doc, receipt_id) =
            (&self.db, &event_docs, &receipt_doc, &receipt_id);
        resend_after_unknown(
            move || async move {
                write_attempt(
                    db.run_transaction(|tx_db, txn| {
                        // See `trim_pass`: the returned future must own its data.
                        // Cloning is cheap here — payloads are `Bytes`, and the
                        // head/events/receipt are rebuilt from `commit` per attempt.
                        let table = table.clone();
                        let commit = commit.clone();
                        let ops = ops.to_vec();
                        let event_docs = event_docs.clone();
                        let receipt_doc = receipt_doc.clone();
                        let receipt_id = receipt_id.clone();
                        async move {
                            let Some(head) = read_head(&tx_db, &table).await? else {
                                return Ok(Some(StoreError::NotFound));
                            };
                            let version = match dec_u64(&head.version) {
                                Ok(version) => version,
                                Err(error) => return Ok(Some(unavailable(error))),
                            };
                            if version != read_version {
                                return Ok(Some(StoreError::Conflict));
                            }
                            // The new head keeps the stored retention boundary:
                            // trimming is a separate pass, not part of a commit.
                            let mut head_doc = match HeadDoc::from_head(&commit.head) {
                                Ok(doc) => doc,
                                Err(error) => return Ok(Some(error)),
                            };
                            head_doc.oldest_retained = head.oldest_retained;
                            // Check every index operation against the live indexes
                            // before writing anything, and queue the index writes
                            // with them. A refusal writes nothing at all.
                            if let Some(refusal) = apply_index_ops(&tx_db, txn, &ops).await? {
                                return Ok(Some(refusal));
                            }
                            tx_db
                                .fluent()
                                .update()
                                .in_col(HEADS)
                                .document_id(table_doc(&table))
                                .object(&head_doc)
                                .add_to_transaction(txn)?;
                            for (id, doc) in &event_docs {
                                tx_db
                                    .fluent()
                                    .update()
                                    .in_col(EVENTS)
                                    .document_id(id)
                                    .parent(table_parent(&tx_db, &table))
                                    .object(doc)
                                    .add_to_transaction(txn)?;
                            }
                            tx_db
                                .fluent()
                                .update()
                                .in_col(RECEIPTS)
                                .document_id(&receipt_id)
                                .parent(table_parent(&tx_db, &table))
                                .object(&receipt_doc)
                                .add_to_transaction(txn)?;
                            Ok(None)
                        }
                        .boxed()
                    })
                    .await,
                )
            },
            FIRST_DELAY,
            RESENDS,
            unavailable,
        )
        .await
    }
}

/// Returns the crate identifier for smoke verification.
///
/// ```
/// assert_eq!(dekki_store_firestore::crate_name(), "dekki-store-firestore");
/// ```
#[must_use]
pub const fn crate_name() -> &'static str {
    "dekki-store-firestore"
}

#[cfg(test)]
mod field_name_tests {
    use std::collections::BTreeSet;

    use super::*;

    /// The serialized Firestore field names of one document struct.
    fn field_names<T: Serialize>(doc: &T) -> BTreeSet<String> {
        firestore::firestore_document_from_serializable(
            "projects/p/databases/(default)/documents/x/y",
            doc,
        )
        .expect("serialize document")
        .fields
        .into_keys()
        .collect()
    }

    /// Terraform (`infra/modules/app/main.tf`, #52) declares the receipt
    /// TTL on the `expiresAt` field and the `events_by_cursor`
    /// collection-group index on `tableId` + `cursor`. The adapter must
    /// write those exact field names or the TTL never fires and the
    /// index never matches a document (#74). The emulator suite reads
    /// documents back through the same structs, so it cannot catch a
    /// name drift; this hermetic check can.
    #[test]
    fn receipt_and_event_fields_match_terraform() {
        let receipt = ReceiptDoc {
            digest: Bytes::from(vec![0_u8; 32]),
            expected_version: enc_u64(0),
            expected_turn_token: enc_u64(0),
            authority_epoch: enc_u64(0),
            committed_version: enc_u64(1),
            first_cursor: enc_u64(0),
            end_cursor: enc_u64(1),
            committed_at_ms: enc_u64(1_000),
            expires_at: FirestoreTimestamp::try_from(
                SystemTime::UNIX_EPOCH + Duration::from_millis(1_000),
            )
            .unwrap(),
        };
        let fields = field_names(&receipt);
        assert!(
            fields.contains("expiresAt"),
            "receipt TTL field must be expiresAt, got {fields:?}"
        );
        assert!(!fields.contains("expires_at"), "got {fields:?}");

        let event = EventDoc {
            table_id: "t".into(),
            cursor: enc_u64(0),
            version: enc_u64(1),
            payload: Bytes::from_static(b"[]"),
        };
        let fields = field_names(&event);
        assert!(
            fields.contains("tableId"),
            "event index field must be tableId, got {fields:?}"
        );
        assert!(fields.contains("cursor"), "got {fields:?}");
        assert!(fields.contains("payload"), "got {fields:?}");
        assert!(!fields.contains("table_id"), "got {fields:?}");
    }

    /// The single-field index exemptions Terraform declares
    /// (`infra/modules/app/firestore.tf`, #74) name `tables.state` and
    /// `keyed_entries.value`; those fields must keep those names.
    #[test]
    fn exempt_fields_match_terraform() {
        let head = HeadDoc {
            version: enc_u64(0),
            next_cursor: enc_u64(0),
            oldest_retained: enc_u64(0),
            authority_epoch: enc_u64(0),
            state: Bytes::from_static(b"0"),
        };
        assert!(field_names(&head).contains("state"));

        let keyed = KeyedDoc {
            index: "i".into(),
            key: "k".into(),
            value: Bytes::from_static(b"v"),
        };
        let fields = field_names(&keyed);
        assert!(fields.contains("index"), "got {fields:?}");
        assert!(fields.contains("key"), "got {fields:?}");
        assert!(fields.contains("value"), "got {fields:?}");
    }
}

#[cfg(all(test, feature = "emulator"))]
mod tests;

#[cfg(test)]
mod transient_tests {
    use dekki_store::StoreError;
    use firestore::errors::{
        FirestoreDatabaseError, FirestoreError, FirestoreErrorPublicGenericDetails,
    };

    use super::{Attempt, TrimOutcome, is_transient_unavailable, trim_attempt, write_attempt};

    fn database_error(code: &str, retry_possible: bool) -> FirestoreError {
        FirestoreError::DatabaseError(FirestoreDatabaseError {
            public: FirestoreErrorPublicGenericDetails { code: code.into() },
            details: "test".into(),
            retry_possible,
        })
    }

    #[test]
    fn only_unavailable_is_transient() {
        // A commit's UNAVAILABLE arrives with `retry_possible` cleared
        // (its outcome is unknown); it is still the blip #758 re-sends.
        assert!(is_transient_unavailable(&database_error(
            "Unavailable",
            false
        )));
        assert!(is_transient_unavailable(&database_error(
            "Unavailable",
            true
        )));
        for code in [
            "PermissionDenied",
            "InvalidArgument",
            "FailedPrecondition",
            "DeadlineExceeded",
        ] {
            assert!(
                !is_transient_unavailable(&database_error(code, true)),
                "{code}"
            );
        }
    }

    #[test]
    fn write_attempts_classify_answers_and_failures() {
        assert!(matches!(write_attempt(Ok(None)), Attempt::Answered(Ok(()))));
        assert!(matches!(
            write_attempt(Ok(Some(StoreError::Conflict))),
            Attempt::Answered(Err(StoreError::Conflict))
        ));
        assert!(matches!(
            write_attempt(Err(database_error("Unavailable", false))),
            Attempt::Transient(_)
        ));
        assert!(matches!(
            write_attempt(Err(database_error("PermissionDenied", false))),
            Attempt::Failed(_)
        ));
    }

    #[test]
    fn trim_attempts_classify_answers_and_failures() {
        assert!(matches!(
            trim_attempt(Ok(TrimOutcome::Deleted)),
            Attempt::Answered(Ok(true))
        ));
        assert!(matches!(
            trim_attempt(Ok(TrimOutcome::Done)),
            Attempt::Answered(Ok(false))
        ));
        assert!(matches!(
            trim_attempt(Ok(TrimOutcome::Missing)),
            Attempt::Answered(Err(StoreError::NotFound))
        ));
        assert!(matches!(
            trim_attempt(Ok(TrimOutcome::Corrupt(StoreError::Unavailable(
                "x".into()
            )))),
            Attempt::Answered(Err(StoreError::Unavailable(_)))
        ));
        assert!(matches!(
            trim_attempt(Err(database_error("Unavailable", false))),
            Attempt::Transient(_)
        ));
        assert!(matches!(
            trim_attempt(Err(database_error("DeadlineExceeded", false))),
            Attempt::Failed(_)
        ));
    }
}
