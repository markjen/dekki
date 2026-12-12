//! An in-memory [`Store`] with fault injection, for tests and the contract
//! suite. Every method takes one lock, so each call is atomic.

use std::collections::{BTreeMap, VecDeque};
use std::sync::Mutex;

use dekki_table::command::{Commit, Head, Receipt, ReceiptKey, Sequenced};

use crate::{IndexOp, IndexPage, Page, Store, StoreError, TableId};

/// A fault to inject into the next matching [`Store::commit`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    /// Fail before writing: nothing commits, the caller sees `Unavailable`.
    BeforeCommit,
    /// Write, then fail: the commit is durable but the caller sees
    /// `Unavailable` (a lost response).
    AfterCommit,
    /// Another writer bumps the head just before this commit, so it
    /// conflicts. The bump is a no-op change to the version only.
    Contend,
}

struct Table<S, E, P> {
    head: Head<S>,
    events: Vec<Sequenced<E>>,
    receipts: BTreeMap<ReceiptKey<P>, Receipt<P>>,
    oldest_retained: u64,
}

/// The secondary indexes shared by every table (#175).
#[derive(Clone, Default)]
struct Indexes {
    /// Unique index entries: (index, key) -> holding table.
    unique: BTreeMap<(String, String), TableId>,
    /// Counters: (counter, window) -> occurrences.
    counts: BTreeMap<(String, u64), u32>,
    /// Keyed entries: (index, key) -> value.
    entries: BTreeMap<(String, String), Vec<u8>>,
}

impl Indexes {
    /// Apply `ops` in order to a copy, refusing on the first clash. The
    /// caller swaps the copy in only after the head CAS also succeeds.
    fn staged(&self, ops: &[IndexOp]) -> Result<Self, StoreError> {
        let mut next = self.clone();
        for op in ops {
            match op {
                IndexOp::Reserve {
                    index,
                    key,
                    aliases,
                    owner,
                } => {
                    for k in std::iter::once(key).chain(aliases) {
                        let held = next.unique.get(&(index.clone(), k.clone()));
                        if held.is_some_and(|holder| holder != owner) {
                            return Err(StoreError::IndexConflict {
                                index: index.clone(),
                                key: k.clone(),
                            });
                        }
                    }
                    next.unique
                        .insert((index.clone(), key.clone()), owner.clone());
                }
                IndexOp::Release { index, key, owner } => {
                    let slot = (index.clone(), key.clone());
                    if next.unique.get(&slot) == Some(owner) {
                        next.unique.remove(&slot);
                    }
                }
                IndexOp::Count {
                    counter,
                    window,
                    limit,
                } => {
                    let n = next.counts.entry((counter.clone(), *window)).or_default();
                    if *n >= *limit {
                        return Err(StoreError::LimitExceeded {
                            counter: counter.clone(),
                        });
                    }
                    *n += 1;
                }
                IndexOp::Put { index, key, value } => {
                    next.entries
                        .insert((index.clone(), key.clone()), value.clone());
                }
                IndexOp::Delete { index, key } => {
                    next.entries.remove(&(index.clone(), key.clone()));
                }
            }
        }
        Ok(next)
    }
}

struct Inner<S, E, P> {
    tables: BTreeMap<TableId, Table<S, E, P>>,
    faults: VecDeque<Fault>,
    indexes: Indexes,
}

/// A process-local store.
pub struct MemoryStore<S, E, P> {
    inner: Mutex<Inner<S, E, P>>,
}

impl<S, E, P> Default for MemoryStore<S, E, P> {
    fn default() -> Self {
        Self {
            inner: Mutex::new(Inner {
                tables: BTreeMap::new(),
                faults: VecDeque::new(),
                indexes: Indexes::default(),
            }),
        }
    }
}

impl<S, E, P: Ord> MemoryStore<S, E, P> {
    /// Queue a fault for the next commit (faults apply in order).
    pub fn inject(&self, fault: Fault) {
        self.lock().faults.push_back(fault);
    }

    /// Drop events with cursors below `cursor` from the hot log, as a
    /// retention job would. Readers behind it get [`Page::Reset`].
    ///
    /// The retained boundary never passes the head's `next_cursor`: a
    /// reader resuming from a fresh snapshot (after `next_cursor - 1`) must
    /// read the next page, not be reset again.
    pub fn trim_before(&self, table: &TableId, cursor: u64) {
        if let Some(t) = self.lock().tables.get_mut(table) {
            let boundary = cursor.min(t.head.next_cursor);
            t.events.retain(|e| e.cursor >= boundary);
            t.oldest_retained = t.oldest_retained.max(boundary);
        }
    }

    /// Expire receipts committed before `cutoff_ms`, as the TTL would.
    pub fn expire_receipts_before(&self, table: &TableId, cutoff_ms: u64) {
        if let Some(t) = self.lock().tables.get_mut(table) {
            t.receipts.retain(|_, r| r.committed_at_ms >= cutoff_ms);
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Inner<S, E, P>> {
        self.inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

impl<S: Clone, E: Clone, P: Ord + Clone> Store<S, E, P> for MemoryStore<S, E, P> {
    fn create_indexed(
        &self,
        table: &TableId,
        head: Head<S>,
        ops: &[IndexOp],
    ) -> Result<(), StoreError> {
        let mut inner = self.lock();
        if inner.tables.contains_key(table) {
            return Err(StoreError::AlreadyExists);
        }
        // Refuse the whole create when an operation is refused: the
        // staged copy is only swapped in with the new head.
        let staged = if ops.is_empty() {
            None
        } else {
            Some(inner.indexes.staged(ops)?)
        };
        let oldest_retained = head.next_cursor;
        inner.tables.insert(
            table.clone(),
            Table {
                head,
                events: Vec::new(),
                receipts: BTreeMap::new(),
                oldest_retained,
            },
        );
        if let Some(staged) = staged {
            inner.indexes = staged;
        }
        Ok(())
    }

    fn head(&self, table: &TableId) -> Result<Head<S>, StoreError> {
        self.lock()
            .tables
            .get(table)
            .map(|t| t.head.clone())
            .ok_or(StoreError::NotFound)
    }

    fn receipt(
        &self,
        table: &TableId,
        key: &ReceiptKey<P>,
    ) -> Result<Option<Receipt<P>>, StoreError> {
        Ok(self
            .lock()
            .tables
            .get(table)
            .and_then(|t| t.receipts.get(key).cloned()))
    }

    fn commit_indexed(
        &self,
        table: &TableId,
        read_version: u64,
        commit: &Commit<S, E, P>,
        ops: &[IndexOp],
    ) -> Result<(), StoreError> {
        let mut inner = self.lock();
        let Inner {
            tables,
            faults,
            indexes,
        } = &mut *inner;
        let fault = faults.pop_front();
        if fault == Some(Fault::BeforeCommit) {
            return Err(StoreError::Unavailable("injected: before commit".into()));
        }
        let t = tables.get_mut(table).ok_or(StoreError::NotFound)?;
        if fault == Some(Fault::Contend) {
            t.head.version += 1;
        }
        if t.head.version != read_version {
            return Err(StoreError::Conflict);
        }
        // Check every index operation against the live indexes before writing
        // anything: a refusal leaves the head, events, receipt and indexes as
        // they were (`spec/StoreIndexes.tla`, `Commit` with `CheckAtCommit`).
        // An ordinary commit with no index operations skips the staged copy.
        let staged = if ops.is_empty() {
            None
        } else {
            Some(indexes.staged(ops)?)
        };
        t.head = commit.head.clone();
        t.events.extend(commit.events.iter().cloned());
        t.receipts
            .insert(commit.receipt.key.clone(), commit.receipt.clone());
        if let Some(staged) = staged {
            *indexes = staged;
        }
        if fault == Some(Fault::AfterCommit) {
            return Err(StoreError::Unavailable("injected: after commit".into()));
        }
        Ok(())
    }

    fn index_owner(&self, index: &str, key: &str) -> Result<Option<TableId>, StoreError> {
        Ok(self
            .lock()
            .indexes
            .unique
            .get(&(index.to_owned(), key.to_owned()))
            .cloned())
    }

    fn count(&self, counter: &str, window: u64) -> Result<u32, StoreError> {
        Ok(self
            .lock()
            .indexes
            .counts
            .get(&(counter.to_owned(), window))
            .copied()
            .unwrap_or(0))
    }

    fn entry(&self, index: &str, key: &str) -> Result<Option<Vec<u8>>, StoreError> {
        Ok(self
            .lock()
            .indexes
            .entries
            .get(&(index.to_owned(), key.to_owned()))
            .cloned())
    }

    fn put_entry(&self, index: &str, key: &str, value: &[u8]) -> Result<(), StoreError> {
        self.lock()
            .indexes
            .entries
            .insert((index.to_owned(), key.to_owned()), value.to_vec());
        Ok(())
    }

    fn delete_entry(&self, index: &str, key: &str) -> Result<(), StoreError> {
        self.lock()
            .indexes
            .entries
            .remove(&(index.to_owned(), key.to_owned()));
        Ok(())
    }

    fn list_entries(
        &self,
        index: &str,
        prefix: &str,
        after: Option<&str>,
        limit: u32,
    ) -> Result<IndexPage, StoreError> {
        let limit = usize::try_from(crate::clamp_limit(Some(limit))).unwrap_or(usize::MAX);
        let inner = self.lock();
        // The map is keyed by (index, key), so the range starts at the
        // first entry of this index at or after the lower bound and
        // stops at the first key outside the prefix. The start is never
        // below the prefix, so a cursor from another scan cannot widen it.
        let start = match after {
            Some(after) if after >= prefix => (index.to_owned(), after.to_owned()),
            _ => (index.to_owned(), prefix.to_owned()),
        };
        let mut entries: Vec<(String, Vec<u8>)> = Vec::new();
        let mut more = false;
        for ((entry_index, key), value) in inner.indexes.entries.range(start..) {
            if entry_index != index || !key.starts_with(prefix) {
                break;
            }
            if let Some(after) = after
                && key.as_str() <= after
            {
                continue;
            }
            if entries.len() == limit {
                more = true;
                break;
            }
            entries.push((key.clone(), value.clone()));
        }
        let next_after = if more {
            entries.last().map(|(key, _)| key.clone())
        } else {
            None
        };
        Ok(IndexPage {
            entries,
            next_after,
        })
    }

    fn events_after(&self, table: &TableId, after: u64, limit: u32) -> Result<Page<E>, StoreError> {
        let inner = self.lock();
        let t = inner.tables.get(table).ok_or(StoreError::NotFound)?;
        if after.saturating_add(1) < t.oldest_retained {
            return Ok(Page::Reset {
                oldest_retained: t.oldest_retained,
            });
        }
        let limit = usize::try_from(crate::clamp_limit(Some(limit))).unwrap_or(usize::MAX);
        let mut after_cursor = t.events.iter().filter(|e| e.cursor > after);
        let events: Vec<_> = after_cursor.by_ref().take(limit).cloned().collect();
        let more = after_cursor.next().is_some();
        let next_cursor = events.last().map_or(after, |e| e.cursor);
        Ok(Page::Events {
            events,
            next_cursor,
            more,
        })
    }
}
