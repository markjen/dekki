//! Member blocking (#71): the per-account blocked relation modeled in
//! `spec/Membership.tla` (`Block` / `Unblock` / `BlockingRefused`).
//!
//! Storage is one keyed-index entry per (blocker, blocked) pair in the
//! `"blocks"` index, written through the store's standalone keyed-entry
//! write ([`dekki_store::Store::put_entry`]) so it is durable on every
//! backend (Firestore, SQLite, memory) with no new backend to wire.
//! The key is the SHA-256 of each principal's `(issuer, subject)`
//! identity, hex-encoded as `{blocker_hash}/{blocked_hash}`: the
//! blocker's hash is a prefix, so one bounded prefix scan lists a
//! principal's whole block list, and no subject appears in a key. The
//! value is a small JSON record naming both principals and the current
//! state; unblocking rewrites the entry with `blocked: false` (a
//! tombstone — the store has no standalone delete), so a pair entry
//! exists for every pair ever blocked and the value decides.
//!
//! The relation lives outside every table head, exactly as the model
//! pins: blocking changes no game state, never removes anyone already
//! seated, and bites only on the next join (both directions) and in
//! the blocker's Recent tables (`ListMySessions`). Account deletion
//! clears the deleted principal's own list
//! ([`clear_blocks`], called by the deletion driver); entries naming
//! a deleted principal in other principals' lists are left alone —
//! they are inert, since a deleted principal can never join.

use dekki_auth::{Principal, PrincipalKind};
use dekki_store::{MAX_PAGE_LIMIT, Store, StoreError};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// The keyed index holding one entry per (blocker, blocked) pair.
pub const BLOCKS_INDEX: &str = "blocks";

/// The most principals one account may block at once. A safety valve
/// against unbounded index growth; far above any honest block list.
pub const MAX_BLOCKS: usize = 1_000;

/// One stored block pair. The identities are stored in the value
/// because the key is a hash: a prefix scan recovers who is blocked
/// from the values, never by parsing keys.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct BlockRecord {
    blocker_issuer: String,
    blocker_subject: String,
    blocked_issuer: String,
    blocked_subject: String,
    blocked: bool,
    updated_ms: u64,
}

/// The hash of one principal identity, for block index keys.
fn identity_hash(principal: &Principal) -> String {
    let mut hasher = Sha256::new();
    hasher.update(b"dekki:block:v1\0");
    hasher.update(principal.issuer.as_bytes());
    hasher.update(b"\0");
    hasher.update(principal.subject.as_bytes());
    hasher
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// The block index key for the ordered pair (`blocker`, `blocked`).
#[must_use]
pub fn block_key(blocker: &Principal, blocked: &Principal) -> String {
    format!("{}/{}", identity_hash(blocker), identity_hash(blocked))
}

/// The prefix of every block index key for `blocker`.
#[must_use]
pub fn block_key_prefix(blocker: &Principal) -> String {
    format!("{}/", identity_hash(blocker))
}

/// Whether `blocker` currently blocks `blocked`. A missing or
/// undecodable entry is not a block: the encoding is written only by
/// this service, so a bad value can only weaken the writer's own
/// blocking, never invent one.
///
/// # Errors
///
/// [`StoreError::Unavailable`] when the store fails.
pub fn is_blocked<S, E>(
    store: &impl Store<S, E, Principal>,
    blocker: &Principal,
    blocked: &Principal,
) -> Result<bool, StoreError> {
    let Some(bytes) = store.entry(BLOCKS_INDEX, &block_key(blocker, blocked))? else {
        return Ok(false);
    };
    Ok(
        serde_json::from_slice::<BlockRecord>(&bytes).is_ok_and(|record| {
            record.blocked
                && record.blocker_issuer == blocker.issuer
                && record.blocker_subject == blocker.subject
                && record.blocked_issuer == blocked.issuer
                && record.blocked_subject == blocked.subject
        }),
    )
}

/// Record `blocker`'s block state for `blocked` (`true` blocks,
/// `false` unblocks). Naturally idempotent: recording the same state
/// again rewrites the same entry.
///
/// # Errors
///
/// [`StoreError::Unavailable`] when the store fails.
pub fn set_blocked<S, E>(
    store: &impl Store<S, E, Principal>,
    blocker: &Principal,
    blocked: &Principal,
    is_blocked: bool,
    now_ms: u64,
) -> Result<(), StoreError> {
    let record = BlockRecord {
        blocker_issuer: blocker.issuer.clone(),
        blocker_subject: blocker.subject.clone(),
        blocked_issuer: blocked.issuer.clone(),
        blocked_subject: blocked.subject.clone(),
        blocked: is_blocked,
        updated_ms: now_ms,
    };
    let value = serde_json::to_vec(&record).expect("a block record always serializes");
    store.put_entry(BLOCKS_INDEX, &block_key(blocker, blocked), &value)
}

/// Every principal `blocker` currently blocks, from one prefix scan
/// of the block index. Tombstoned (unblocked) pairs and undecodable
/// entries are skipped.
///
/// # Errors
///
/// [`StoreError::Unavailable`] when the store fails.
pub fn blocked_principals<S, E>(
    store: &impl Store<S, E, Principal>,
    blocker: &Principal,
) -> Result<Vec<Principal>, StoreError> {
    let prefix = block_key_prefix(blocker);
    let mut blocked = Vec::new();
    let mut after: Option<String> = None;
    loop {
        let page = store.list_entries(BLOCKS_INDEX, &prefix, after.as_deref(), MAX_PAGE_LIMIT)?;
        for (_key, value) in &page.entries {
            let Ok(record) = serde_json::from_slice::<BlockRecord>(value) else {
                continue;
            };
            if record.blocked
                && record.blocker_issuer == blocker.issuer
                && record.blocker_subject == blocker.subject
            {
                blocked.push(Principal {
                    issuer: record.blocked_issuer,
                    subject: record.blocked_subject,
                    kind: PrincipalKind::Restored,
                });
            }
        }
        match page.next_after {
            Some(next) if !page.entries.is_empty() => after = Some(next),
            _ => break,
        }
    }
    Ok(blocked)
}

/// Clear `blocker`'s whole block list: account deletion removes the
/// deleted principal's own list (`spec/Membership.tla`
/// `CompleteDelete`). Each active entry is tombstoned in place;
/// entries naming `blocker` in other principals' lists are untouched.
/// Idempotent, so a deletion retry can run it again.
///
/// # Errors
///
/// [`StoreError::Unavailable`] when the store fails.
pub fn clear_blocks<S, E>(
    store: &impl Store<S, E, Principal>,
    blocker: &Principal,
    now_ms: u64,
) -> Result<(), StoreError> {
    for blocked in blocked_principals(store, blocker)? {
        set_blocked(store, blocker, &blocked, false, now_ms)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use dekki_store::MemoryStore;

    fn principal(subject: &str) -> Principal {
        Principal {
            issuer: "dekki-test".to_owned(),
            subject: subject.to_owned(),
            kind: PrincipalKind::Account {
                provider: "test".to_owned(),
            },
        }
    }

    fn store() -> MemoryStore<String, String, Principal> {
        MemoryStore::default()
    }

    #[test]
    fn block_unblock_round_trip_is_directional() {
        let store = store();
        let a = principal("a");
        let b = principal("b");
        assert!(!is_blocked(&store, &a, &b).unwrap());
        set_blocked(&store, &a, &b, true, 1_000).unwrap();
        assert!(is_blocked(&store, &a, &b).unwrap());
        // Directional: b has not blocked a.
        assert!(!is_blocked(&store, &b, &a).unwrap());
        assert_eq!(blocked_principals(&store, &a).unwrap(), vec![b.clone()]);
        assert!(blocked_principals(&store, &b).unwrap().is_empty());
        // Re-blocking is a no-op; unblocking tombstones the entry.
        set_blocked(&store, &a, &b, true, 2_000).unwrap();
        set_blocked(&store, &a, &b, false, 3_000).unwrap();
        assert!(!is_blocked(&store, &a, &b).unwrap());
        assert!(blocked_principals(&store, &a).unwrap().is_empty());
        // Unblocking someone not blocked is a no-op.
        set_blocked(&store, &a, &b, false, 4_000).unwrap();
        assert!(!is_blocked(&store, &a, &b).unwrap());
    }

    #[test]
    fn keys_carry_no_subject_and_prefix_scans_stay_scoped() {
        let store = store();
        let a = principal("alice-subject");
        let a2 = principal("alice-subject-2");
        let b = principal("bob-subject");
        assert!(!block_key(&a, &b).contains("alice"));
        assert!(!block_key(&a, &b).contains("bob"));
        set_blocked(&store, &a, &b, true, 1_000).unwrap();
        // A different blocker whose subject extends a's shares no scan.
        assert!(blocked_principals(&store, &a2).unwrap().is_empty());
        assert_eq!(blocked_principals(&store, &a).unwrap(), vec![b]);
    }

    #[test]
    fn clear_blocks_empties_only_the_own_list() {
        let store = store();
        let a = principal("a");
        let b = principal("b");
        let c = principal("c");
        set_blocked(&store, &a, &b, true, 1_000).unwrap();
        set_blocked(&store, &a, &c, true, 1_000).unwrap();
        set_blocked(&store, &b, &a, true, 1_000).unwrap();
        clear_blocks(&store, &a, 2_000).unwrap();
        assert!(blocked_principals(&store, &a).unwrap().is_empty());
        // Entries naming a in b's list are inert and left alone.
        assert!(is_blocked(&store, &b, &a).unwrap());
        // Idempotent.
        clear_blocks(&store, &a, 3_000).unwrap();
        assert!(blocked_principals(&store, &a).unwrap().is_empty());
    }
}
