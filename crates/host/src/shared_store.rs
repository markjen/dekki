//! A shareable store handle: one store, two owners.
//!
//! The table service takes its store by value and the in-process timer
//! loop needs the same store to deliver deadlines, so the daemon holds
//! the store behind one `Arc` and hands both owners the same handle.
//! This is pure delegation — every method forwards to the inner store —
//! not a second adapter: the SQLite and memory adapters stay the only
//! implementations of [`dekki_store::Store`].

use std::sync::Arc;

use dekki_store::{IndexOp, IndexPage, Page, Store, StoreError, TableId};
use dekki_table::command::{Commit, Head, Receipt, ReceiptKey};

/// `Arc<St>` as a [`Store`]: clones share the one inner store.
pub struct SharedStore<St> {
    inner: Arc<St>,
}

impl<St> Clone for SharedStore<St> {
    fn clone(&self) -> Self {
        Self {
            inner: Arc::clone(&self.inner),
        }
    }
}

impl<St> std::fmt::Debug for SharedStore<St> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SharedStore").finish_non_exhaustive()
    }
}

impl<St> SharedStore<St> {
    /// Share `store` between the service and the timer loop.
    #[must_use]
    pub fn new(store: St) -> Self {
        Self {
            inner: Arc::new(store),
        }
    }
}

impl<S, E, P, St> Store<S, E, P> for SharedStore<St>
where
    St: Store<S, E, P>,
{
    fn create(&self, table: &TableId, head: Head<S>) -> Result<(), StoreError> {
        self.inner.create(table, head)
    }

    fn create_indexed(
        &self,
        table: &TableId,
        head: Head<S>,
        ops: &[IndexOp],
    ) -> Result<(), StoreError> {
        self.inner.create_indexed(table, head, ops)
    }

    fn head(&self, table: &TableId) -> Result<Head<S>, StoreError> {
        self.inner.head(table)
    }

    fn receipt(
        &self,
        table: &TableId,
        key: &ReceiptKey<P>,
    ) -> Result<Option<Receipt<P>>, StoreError> {
        self.inner.receipt(table, key)
    }

    fn commit_indexed(
        &self,
        table: &TableId,
        read_version: u64,
        commit: &Commit<S, E, P>,
        ops: &[IndexOp],
    ) -> Result<(), StoreError> {
        self.inner.commit_indexed(table, read_version, commit, ops)
    }

    fn index_owner(&self, index: &str, key: &str) -> Result<Option<TableId>, StoreError> {
        self.inner.index_owner(index, key)
    }

    fn count(&self, counter: &str, window: u64) -> Result<u32, StoreError> {
        self.inner.count(counter, window)
    }

    fn entry(&self, index: &str, key: &str) -> Result<Option<Vec<u8>>, StoreError> {
        self.inner.entry(index, key)
    }

    fn put_entry(&self, index: &str, key: &str, value: &[u8]) -> Result<(), StoreError> {
        self.inner.put_entry(index, key, value)
    }

    fn delete_entry(&self, index: &str, key: &str) -> Result<(), StoreError> {
        self.inner.delete_entry(index, key)
    }

    fn list_entries(
        &self,
        index: &str,
        prefix: &str,
        after: Option<&str>,
        limit: u32,
    ) -> Result<IndexPage, StoreError> {
        self.inner.list_entries(index, prefix, after, limit)
    }

    fn events_after(&self, table: &TableId, after: u64, limit: u32) -> Result<Page<E>, StoreError> {
        self.inner.events_after(table, after, limit)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dekki_store::MemoryStore;

    #[test]
    fn shared_handles_see_the_same_tables() {
        let shared = SharedStore::new(MemoryStore::<u64, u8, u8>::default());
        let other = shared.clone();
        let table = TableId("table-1".to_owned());
        shared
            .create(&table, Head::new(1, 0))
            .expect("create through one handle");
        assert_eq!(other.head(&table).expect("read through the other").state, 1);
    }
}
