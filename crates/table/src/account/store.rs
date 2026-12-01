//! Durable link records behind [`Link`].
//!
//! The store is the seam between the pure link machine and the service's
//! persistence: the service reads the current memberships, drives the
//! [`Link`] transitions, and saves the link back. Every method is one
//! atomic step for the caller, matching the model's single writer: a
//! transaction that reads the link, applies one transition and writes it
//! back under the link ID. The request-ID index makes `begin` idempotent
//! across retries and lost responses — an exact retry replays the stored
//! link instead of creating a second one — and the link record itself never
//! holds a credential, only the verified identity bindings.
//!
//! [`MemoryLinkStore`] is the in-memory implementation for tests and local
//! hosts. A durable adapter (SQLite, Firestore) implements the same trait
//! and runs the same contract: insert refuses a duplicate link ID or a
//! `request_id` already bound to another link, save refuses an unknown link,
//! and [`LinkStore::begin_idempotent`] replays a repeated `request_id`.

use std::collections::HashMap;

use super::link::Link;

/// Why a link record could not be stored.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum LinkStoreError {
    /// A link with this ID already exists.
    #[error("a link with this ID already exists")]
    DuplicateLinkId,
    /// A link with this `request_id` already exists under another ID.
    #[error("a link with this request_id already exists under another ID")]
    DuplicateRequestId,
    /// No link with this ID exists.
    #[error("no link with this ID exists")]
    UnknownLink,
}

/// The link record store. `S` is the session key and `P` the principal type
/// of the [`Link`]s it holds.
pub trait LinkStore<S: Ord + Clone, P: Clone> {
    /// Store a new link. Refuses a duplicate link ID, and a `request_id`
    /// already bound to another link ID, so a second link can never
    /// silently rebind the idempotency index.
    ///
    /// # Errors
    ///
    /// [`LinkStoreError::DuplicateLinkId`] when the ID is already stored.
    /// [`LinkStoreError::DuplicateRequestId`] when the `request_id` is
    /// already bound to another link ID.
    fn insert(&mut self, link: Link<S, P>) -> Result<(), LinkStoreError>;

    /// The link with this ID, if stored.
    fn get(&self, id: &str) -> Option<Link<S, P>>;

    /// The link begun with this `request_id`, if stored.
    fn get_by_request_id(&self, request_id: &str) -> Option<Link<S, P>>;

    /// Replace a stored link with its next state. Refuses an unknown ID so
    /// a transition can never invent a link.
    ///
    /// # Errors
    ///
    /// [`LinkStoreError::UnknownLink`] when the ID is not stored.
    fn save(&mut self, link: Link<S, P>) -> Result<(), LinkStoreError>;

    /// Begin a link idempotently: an exact retry of `request_id` returns
    /// the stored link unchanged, otherwise the new link is stored and
    /// returned.
    ///
    /// # Errors
    ///
    /// [`LinkStoreError::DuplicateLinkId`] when the link ID is already
    /// stored under a different `request_id`.
    fn begin_idempotent(&mut self, link: Link<S, P>) -> Result<Link<S, P>, LinkStoreError> {
        if let Some(existing) = self.get_by_request_id(link.request_id()) {
            return Ok(existing);
        }
        self.insert(link.clone())?;
        Ok(link)
    }
}

/// An in-memory [`LinkStore`], for tests and local hosts. Single-threaded:
/// the caller serializes access per link, matching the model's single
/// writer.
#[derive(Clone, Debug, Default)]
pub struct MemoryLinkStore<S, P> {
    links: HashMap<String, Link<S, P>>,
    by_request_id: HashMap<String, String>,
}

impl<S, P> MemoryLinkStore<S, P> {
    /// An empty store.
    #[must_use]
    pub fn new() -> Self {
        Self {
            links: HashMap::new(),
            by_request_id: HashMap::new(),
        }
    }

    /// How many links are stored.
    #[must_use]
    pub fn len(&self) -> usize {
        self.links.len()
    }

    /// Whether no link is stored.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.links.is_empty()
    }
}

impl<S: Ord + Clone, P: Clone> LinkStore<S, P> for MemoryLinkStore<S, P> {
    fn insert(&mut self, link: Link<S, P>) -> Result<(), LinkStoreError> {
        if self.links.contains_key(link.id()) {
            return Err(LinkStoreError::DuplicateLinkId);
        }
        if let Some(bound) = self.by_request_id.get(link.request_id())
            && bound != link.id()
        {
            return Err(LinkStoreError::DuplicateRequestId);
        }
        self.by_request_id
            .insert(link.request_id().to_string(), link.id().to_string());
        self.links.insert(link.id().to_string(), link);
        Ok(())
    }

    fn get(&self, id: &str) -> Option<Link<S, P>> {
        self.links.get(id).cloned()
    }

    fn get_by_request_id(&self, request_id: &str) -> Option<Link<S, P>> {
        self.by_request_id
            .get(request_id)
            .and_then(|id| self.links.get(id))
            .cloned()
    }

    fn save(&mut self, link: Link<S, P>) -> Result<(), LinkStoreError> {
        if !self.links.contains_key(link.id()) {
            return Err(LinkStoreError::UnknownLink);
        }
        self.links.insert(link.id().to_string(), link);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::super::link::Link;
    use super::*;

    fn link(id: &str, request_id: &str) -> Link<u32, &'static str> {
        Link::begin(
            id.to_string(),
            request_id.to_string(),
            "guest",
            "account",
            [1, 2],
        )
    }

    #[test]
    fn exact_retry_replays_the_stored_link() {
        let mut store = MemoryLinkStore::new();
        let first = store.begin_idempotent(link("link-1", "req-1")).unwrap();
        let replay = store.begin_idempotent(link("link-2", "req-1")).unwrap();
        assert_eq!(replay.id(), "link-1", "same request_id, same link");
        assert_eq!(first, replay);
        assert_eq!(store.len(), 1, "no second link was created");
    }

    #[test]
    fn different_requests_create_different_links() {
        let mut store = MemoryLinkStore::new();
        store.begin_idempotent(link("link-1", "req-1")).unwrap();
        store.begin_idempotent(link("link-2", "req-2")).unwrap();
        assert_eq!(store.len(), 2);
    }

    #[test]
    fn insert_refuses_a_duplicate_link_id_and_save_refuses_unknown() {
        let mut store = MemoryLinkStore::new();
        store.insert(link("link-1", "req-1")).unwrap();
        assert_eq!(
            store.insert(link("link-1", "req-2")),
            Err(LinkStoreError::DuplicateLinkId)
        );
        assert_eq!(
            store.save(link("link-9", "req-9")),
            Err(LinkStoreError::UnknownLink)
        );
    }

    #[test]
    fn insert_refuses_a_request_id_bound_to_another_link() {
        let mut store = MemoryLinkStore::new();
        store.insert(link("link-1", "req-1")).unwrap();
        assert_eq!(
            store.insert(link("link-2", "req-1")),
            Err(LinkStoreError::DuplicateRequestId)
        );
        assert_eq!(
            store.get_by_request_id("req-1").map(|l| l.id().to_string()),
            Some("link-1".to_string()),
            "the index still points at the first link"
        );
        assert_eq!(store.len(), 1);
    }

    #[test]
    fn save_persists_the_next_link_state() {
        let mut store = MemoryLinkStore::new();
        let mut saved = link("link-1", "req-1");
        store.insert(saved.clone()).unwrap();
        saved
            .transfer(&1, None, None, false)
            .expect("empty table completes");
        store.save(saved.clone()).unwrap();
        assert_eq!(store.get("link-1"), Some(saved));
        assert_eq!(store.get("link-9"), None);
        assert_eq!(
            store.get_by_request_id("req-1").map(|l| l.id().to_string()),
            Some("link-1".to_string())
        );
    }
}
