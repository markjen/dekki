//! The shared adapter contract. Every [`Store`] implementation runs
//! [`run_all`] in its tests (memory here; SQLite in #72; Firestore against
//! its emulator in #74), so all adapters honour the same command, cursor and
//! crash/retry behaviour, as `spec/CommandProtocol.tla` requires.
//!
//! Adapters implement [`ContractStore`] to expose two test hooks: fault
//! injection on the next commit, and trimming the hot log.

use dekki_table::command::{
    Applied, CommandError, Context, Machine, PayloadDigest, ReceiptKey, Request, RequestId,
};
use dekki_table::command::{Head, process};

use crate::{
    Fault, IndexOp, MemoryStore, Outcome, Page, Store, StoreError, TableId, execute,
    execute_indexed,
};

/// The contract's event type: `(principal, running total)`.
pub type Event = (u8, u64);

/// Test hooks an adapter provides for the contract.
pub trait ContractStore: Store<u64, Event, u8> {
    /// Make the next commit fail as described by `fault`.
    fn inject(&self, fault: Fault);
    /// Drop events below `cursor` from the hot log. The retained boundary
    /// must never pass the head's `next_cursor`, so a reader resuming from
    /// the head after a snapshot is not reset again.
    fn trim_before(&self, table: &TableId, cursor: u64);
}

impl ContractStore for MemoryStore<u64, Event, u8> {
    fn inject(&self, fault: Fault) {
        Self::inject(self, fault);
    }
    fn trim_before(&self, table: &TableId, cursor: u64) {
        Self::trim_before(self, table, cursor);
    }
}

/// A counter machine: each command adds its amount; principal 9 is refused.
pub struct Counter;

/// Principal 9 is not a member.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotMember;

impl Machine for Counter {
    type State = u64;
    type Principal = u8;
    type Command = u64;
    type Event = Event;
    type Error = NotMember;

    fn turn_token(&self, _: &u64) -> Option<u64> {
        None
    }

    fn apply(
        &self,
        state: &u64,
        who: &u8,
        add: &u64,
        _: &Context,
    ) -> Result<Applied<u64, Event>, NotMember> {
        if *who == 9 {
            return Err(NotMember);
        }
        Ok(Applied {
            state: state + add,
            events: vec![(*who, state + add)],
        })
    }
}

const CTX: Context = Context {
    now_ms: 1_000,
    seed: [0; 32],
};

fn table() -> TableId {
    TableId("contract-table".into())
}

/// A request from `who` with request ID `id`, adding `amount`, built from `expected`.
#[must_use]
pub fn request(who: u8, id: u128, amount: u64, expected: u64) -> Request<u8, u64> {
    let mut digest = [0u8; 32];
    digest[..8].copy_from_slice(&amount.to_be_bytes());
    Request {
        key: ReceiptKey {
            principal: who,
            request_id: RequestId(id),
        },
        digest: PayloadDigest(digest),
        expected_version: expected,
        expected_turn_token: 0,
        authority_epoch: 1,
        command: amount,
    }
}

type Out = Outcome<u64, Event, u8, NotMember>;

fn run<St: ContractStore>(store: &St, req: &Request<u8, u64>) -> Result<Out, StoreError> {
    execute(store, &Counter, &table(), req, &CTX)
}

/// Run every contract check against fresh stores from `make`.
///
/// # Panics
///
/// On the first contract violation, naming the check.
pub fn run_all<St: ContractStore>(make: impl Fn() -> St) {
    tables_are_created_once(&make());
    a_commit_writes_head_events_and_receipt_together(&make());
    a_failure_before_commit_writes_nothing(&make());
    a_lost_response_is_recovered_by_replay(&make());
    competing_commands_cannot_both_commit(&make());
    a_racing_duplicate_replays_after_its_conflict(&make());
    contention_refuses_the_stale_command(&make());
    refusals_write_nothing(&make());
    pages_are_bounded_contiguous_and_resettable(&make());
    seeded_walk(&make(), 0x00DE_CC1A);
    seeded_walk(&make(), 0x5EED_0002);
    reservations_are_unique_across_tables(&make());
    rotation_keeps_codes_unique_across_key_versions(&make());
    counters_stop_at_their_limit(&make());
    index_ops_land_only_with_their_head(&make());
    keyed_entries_put_and_delete_with_the_head(&make());
    keyed_entries_put_standalone(&make());
    keyed_entries_list_by_prefix(&make());
    keyed_entries_list_is_bounded(&make());
    keyed_entries_list_scopes_to_index_before_limiting(&make());
    create_indexed_writes_head_and_ops_together(&make());
}

// ---- Secondary indexes (#175, spec/StoreIndexes.tla) ----

const INVITES: &str = "invites";
const GUESSES: &str = "guesses:ip";

fn other_table() -> TableId {
    TableId("contract-table-2".into())
}

fn setup_two<St: ContractStore>(store: &St) {
    setup(store);
    store
        .create(&other_table(), Head::new(0, 1))
        .expect("create the second table");
}

fn run_indexed<St: ContractStore>(
    store: &St,
    on: &TableId,
    req: &Request<u8, u64>,
    ops: &[IndexOp],
) -> Result<Out, StoreError> {
    execute_indexed(store, &Counter, on, req, &CTX, |_| ops.to_vec())
}

fn reserve(key: &str, aliases: &[&str], owner: &TableId) -> IndexOp {
    IndexOp::Reserve {
        index: INVITES.into(),
        key: key.into(),
        aliases: aliases.iter().map(|a| (*a).to_owned()).collect(),
        owner: owner.clone(),
    }
}

/// `UniqueCode`: two tables commit on independent heads, so only the live
/// index check stops both from holding one code. The loser writes nothing.
fn reservations_are_unique_across_tables<St: ContractStore>(store: &St) {
    setup_two(store);
    let a = table();
    let b = other_table();
    assert!(matches!(
        run_indexed(store, &a, &request(1, 1, 1, 0), &[reserve("v1:K", &[], &a)]),
        Ok(Outcome::Committed(_))
    ));
    assert_eq!(
        run_indexed(store, &b, &request(1, 2, 1, 0), &[reserve("v1:K", &[], &b)]),
        Err(StoreError::IndexConflict {
            index: INVITES.into(),
            key: "v1:K".into()
        }),
        "a second table cannot reserve a held code"
    );
    assert_eq!(store.index_owner(INVITES, "v1:K").unwrap(), Some(a.clone()));
    assert_eq!(
        store.head(&b).unwrap().version,
        0,
        "the refused commit wrote no head"
    );
    assert!(
        matches!(
            run_indexed(store, &a, &request(1, 3, 1, 1), &[reserve("v1:K", &[], &a)]),
            Ok(Outcome::Committed(_))
        ),
        "re-reserving one's own code is allowed"
    );
}

/// Codes stay unique across both HMAC key versions: aliases are checked,
/// and a reindex (release, then reserve) moves an entry in one commit.
fn rotation_keeps_codes_unique_across_key_versions<St: ContractStore>(store: &St) {
    setup_two(store);
    let a = table();
    let b = other_table();
    run_indexed(store, &a, &request(1, 1, 1, 0), &[reserve("v1:K", &[], &a)]).unwrap();
    assert!(
        matches!(
            run_indexed(
                store,
                &b,
                &request(1, 2, 1, 0),
                &[reserve("v2:K", &["v1:K"], &b)]
            ),
            Err(StoreError::IndexConflict { .. })
        ),
        "the same code under the new key version is still held"
    );
    let reindex = [
        IndexOp::Release {
            index: INVITES.into(),
            key: "v1:K".into(),
            owner: a.clone(),
        },
        reserve("v2:K", &["v1:K"], &a),
    ];
    assert!(matches!(
        run_indexed(store, &a, &request(1, 3, 1, 1), &reindex),
        Ok(Outcome::Committed(_))
    ));
    assert_eq!(store.index_owner(INVITES, "v1:K").unwrap(), None);
    assert_eq!(store.index_owner(INVITES, "v2:K").unwrap(), Some(a.clone()));
    assert!(
        matches!(
            run_indexed(
                store,
                &b,
                &request(1, 4, 1, 0),
                &[reserve("v1:K", &["v2:K"], &b)]
            ),
            Err(StoreError::IndexConflict { .. })
        ),
        "after reindexing, the old-version key still conflicts through its alias"
    );
}

/// `CounterBounded`: the window stops at its limit, even from two tables,
/// and a refused increment writes nothing. A new window starts over.
fn counters_stop_at_their_limit<St: ContractStore>(store: &St) {
    setup_two(store);
    let guess = |window| IndexOp::Count {
        counter: GUESSES.into(),
        window,
        limit: 1,
    };
    assert!(matches!(
        run_indexed(store, &table(), &request(1, 1, 1, 0), &[guess(10)]),
        Ok(Outcome::Committed(_))
    ));
    assert_eq!(
        run_indexed(store, &other_table(), &request(1, 2, 1, 0), &[guess(10)]),
        Err(StoreError::LimitExceeded {
            counter: GUESSES.into()
        }),
        "a second guess in the window is refused, from any table"
    );
    assert_eq!(store.count(GUESSES, 10).unwrap(), 1);
    assert_eq!(store.head(&other_table()).unwrap().version, 0);
    assert!(
        matches!(
            run_indexed(store, &other_table(), &request(1, 3, 1, 0), &[guess(11)]),
            Ok(Outcome::Committed(_))
        ),
        "a new window starts over"
    );
}

/// `IndexAtomic`: an index operation never lands without its head commit.
/// A failed commit and a command refused after contention apply no ops; a
/// lost response still committed its ops once, and the replay that recovers
/// it does not apply them again.
fn index_ops_land_only_with_their_head<St: ContractStore>(store: &St) {
    setup(store);
    let a = table();
    let guess = [IndexOp::Count {
        counter: GUESSES.into(),
        window: 1,
        limit: 5,
    }];
    store.inject(Fault::BeforeCommit);
    assert!(matches!(
        run_indexed(store, &a, &request(1, 1, 1, 0), &[reserve("v1:K", &[], &a)]),
        Err(StoreError::Unavailable(_))
    ));
    assert_eq!(
        store.index_owner(INVITES, "v1:K").unwrap(),
        None,
        "nothing lands when the commit fails"
    );
    store.inject(Fault::Contend);
    assert!(matches!(
        run_indexed(store, &a, &request(1, 2, 1, 0), &guess),
        Ok(Outcome::Refused(_))
    ));
    assert_eq!(
        store.count(GUESSES, 1).unwrap(),
        0,
        "a command refused after contention applies no ops"
    );
    let head = store.head(&a).unwrap();
    let req = request(1, 3, 1, head.version);
    store.inject(Fault::AfterCommit);
    assert!(matches!(
        run_indexed(store, &a, &req, &guess),
        Err(StoreError::Unavailable(_))
    ));
    assert_eq!(
        store.count(GUESSES, 1).unwrap(),
        1,
        "a lost response still committed its ops"
    );
    assert!(matches!(
        run_indexed(store, &a, &req, &guess),
        Ok(Outcome::Replayed(_))
    ));
    assert_eq!(
        store.count(GUESSES, 1).unwrap(),
        1,
        "a replay commits nothing and re-applies no ops"
    );
}

/// The account table index: keyed entries are set and removed with the head.
fn keyed_entries_put_and_delete_with_the_head<St: ContractStore>(store: &St) {
    setup(store);
    let put = [IndexOp::Put {
        index: "accounts".into(),
        key: "principal-1/contract-table".into(),
        value: b"member".to_vec(),
    }];
    run_indexed(store, &table(), &request(1, 1, 1, 0), &put).unwrap();
    assert_eq!(
        store
            .entry("accounts", "principal-1/contract-table")
            .unwrap(),
        Some(b"member".to_vec())
    );
    let delete = [IndexOp::Delete {
        index: "accounts".into(),
        key: "principal-1/contract-table".into(),
    }];
    run_indexed(store, &table(), &request(1, 2, 1, 1), &delete).unwrap();
    assert_eq!(
        store
            .entry("accounts", "principal-1/contract-table")
            .unwrap(),
        None
    );
}

/// A keyed entry can also be written and deleted on its own, with no
/// table head to ride on: the write lands, overwrites, and reads back,
/// and the delete removes it and tolerates a retry.
fn keyed_entries_put_standalone<St: ContractStore>(store: &St) {
    assert_eq!(store.entry("accounts", "principal-9").unwrap(), None);
    store
        .put_entry("accounts", "principal-9", b"first")
        .unwrap();
    assert_eq!(
        store.entry("accounts", "principal-9").unwrap(),
        Some(b"first".to_vec())
    );
    store
        .put_entry("accounts", "principal-9", b"second")
        .unwrap();
    assert_eq!(
        store.entry("accounts", "principal-9").unwrap(),
        Some(b"second".to_vec()),
        "a retry overwrites the same entry"
    );
    store.delete_entry("accounts", "principal-9").unwrap();
    assert_eq!(store.entry("accounts", "principal-9").unwrap(), None);
    store.delete_entry("accounts", "principal-9").unwrap();
    assert_eq!(
        store.entry("accounts", "principal-9").unwrap(),
        None,
        "deleting an absent entry succeeds, so a retry is safe"
    );
}

/// The account table index is enumerable by key prefix: one principal's
/// tables, in key order, paged by cursor, without entries from another
/// principal, another index, or outside the prefix.
fn keyed_entries_list_by_prefix<St: ContractStore>(store: &St) {
    setup(store);
    let a = table();
    let put = |key: &str, value: &str| IndexOp::Put {
        index: "accounts".into(),
        key: key.into(),
        value: value.as_bytes().to_vec(),
    };
    let ops = vec![
        put("principal-1/t1", "member"),
        put("principal-1/t2", "member"),
        put("principal-1/t3", "retired"),
        put("principal-2/t1", "member"),
        // "principal-1" is a string prefix of "principal-10", but the
        // "principal-1/" scan must not match it: the "/" delimits.
        put("principal-10/t1", "member"),
        // Same key shape in another index: the scan is per index.
        IndexOp::Put {
            index: "invite-failures".into(),
            key: "principal-1/t9".into(),
            value: b"x".to_vec(),
        },
        put("other/t1", "member"),
    ];
    run_indexed(store, &a, &request(1, 1, 0, 0), &ops).unwrap();

    // Two per page: the first page ends mid-list with a cursor.
    let page = store
        .list_entries("accounts", "principal-1/", None, 2)
        .unwrap();
    assert_eq!(
        page.entries,
        vec![
            ("principal-1/t1".to_owned(), b"member".to_vec()),
            ("principal-1/t2".to_owned(), b"member".to_vec()),
        ]
    );
    assert_eq!(page.next_after.as_deref(), Some("principal-1/t2"));
    let next = store
        .list_entries("accounts", "principal-1/", page.next_after.as_deref(), 2)
        .unwrap();
    assert_eq!(
        next.entries,
        vec![("principal-1/t3".to_owned(), b"retired".to_vec())]
    );
    assert_eq!(next.next_after, None);

    // A zero limit takes the default: the whole list in one page.
    let whole = store
        .list_entries("accounts", "principal-1/", None, 0)
        .unwrap();
    assert_eq!(whole.entries.len(), 3);
    assert_eq!(whole.next_after, None);

    // Resuming past the last key reads an empty page.
    let past = store
        .list_entries("accounts", "principal-1/", Some("principal-1/t3"), 2)
        .unwrap();
    assert_eq!(past.entries, Vec::<(String, Vec<u8>)>::new());
    assert_eq!(past.next_after, None);

    // An empty prefix scans the whole index, in key order, without the
    // other index's entries.
    let all = store.list_entries("accounts", "", None, 0).unwrap();
    assert_eq!(
        all.entries
            .iter()
            .map(|(key, _)| key.as_str())
            .collect::<Vec<_>>(),
        [
            "other/t1",
            "principal-1/t1",
            "principal-1/t2",
            "principal-1/t3",
            "principal-10/t1",
            "principal-2/t1",
        ]
    );

    // A deleted entry leaves the list; an overwritten entry keeps its
    // place with the new value.
    let delete = [IndexOp::Delete {
        index: "accounts".into(),
        key: "principal-1/t2".into(),
    }];
    run_indexed(store, &a, &request(1, 2, 0, 1), &delete).unwrap();
    let overwrite = [put("principal-1/t1", "retired")];
    run_indexed(store, &a, &request(1, 3, 0, 2), &overwrite).unwrap();
    let after = store
        .list_entries("accounts", "principal-1/", None, 0)
        .unwrap();
    assert_eq!(
        after.entries,
        vec![
            ("principal-1/t1".to_owned(), b"retired".to_vec()),
            ("principal-1/t3".to_owned(), b"retired".to_vec()),
        ]
    );
}

/// A prefix scan never returns more than the clamped limit, however many
/// entries match: the cap is 500, and the cursor resumes after it.
fn keyed_entries_list_is_bounded<St: ContractStore>(store: &St) {
    setup(store);
    let a = table();
    let put = |n: u32| IndexOp::Put {
        index: "accounts".into(),
        key: format!("cap/{n:04}"),
        value: b"member".to_vec(),
    };
    let first: Vec<IndexOp> = (0..300).map(put).collect();
    run_indexed(store, &a, &request(1, 1, 0, 0), &first).unwrap();
    let second: Vec<IndexOp> = (300..600).map(put).collect();
    run_indexed(store, &a, &request(1, 2, 0, 1), &second).unwrap();
    let page = store
        .list_entries("accounts", "cap/", None, 10_000)
        .unwrap();
    assert_eq!(page.entries.len(), 500, "the scan is capped at 500");
    assert_eq!(page.next_after.as_deref(), Some("cap/0499"));
    let rest = store
        .list_entries("accounts", "cap/", page.next_after.as_deref(), 10_000)
        .unwrap();
    assert_eq!(rest.entries.len(), 100);
    assert_eq!(rest.next_after, None);
}

/// An empty-prefix scan is scoped to the named index before the page
/// limit applies: rows in another index that sort earlier must not
/// fill the page window and end the scan early (#356).
fn keyed_entries_list_scopes_to_index_before_limiting<St: ContractStore>(store: &St) {
    setup(store);
    let a = table();
    let put = |index: &str, key: &str| IndexOp::Put {
        index: index.into(),
        key: key.into(),
        value: b"member".to_vec(),
    };
    let ops = vec![
        // The other index's rows sort before the target rows: with an
        // empty prefix and a small limit they would fill the query
        // window first if the scan were not scoped to the index.
        put("other-index", "a/1"),
        put("other-index", "a/2"),
        put("other-index", "a/3"),
        put("accounts", "z/1"),
        put("accounts", "z/2"),
        put("accounts", "z/3"),
    ];
    run_indexed(store, &a, &request(1, 1, 0, 0), &ops).unwrap();

    let page = store.list_entries("accounts", "", None, 2).unwrap();
    assert_eq!(
        page.entries,
        vec![
            ("z/1".to_owned(), b"member".to_vec()),
            ("z/2".to_owned(), b"member".to_vec()),
        ]
    );
    assert_eq!(page.next_after.as_deref(), Some("z/2"));
    let rest = store
        .list_entries("accounts", "", page.next_after.as_deref(), 2)
        .unwrap();
    assert_eq!(rest.entries, vec![("z/3".to_owned(), b"member".to_vec())]);
    assert_eq!(rest.next_after, None);
}

/// A create carries index operations atomically: the head and the entry
/// land together, and a refused operation creates nothing at all.
fn create_indexed_writes_head_and_ops_together<St: ContractStore>(store: &St) {
    let a = table();
    let put = IndexOp::Put {
        index: "accounts".into(),
        key: "principal-1/contract-table".into(),
        value: b"member".to_vec(),
    };
    store.create_indexed(&a, Head::new(0, 1), &[put]).unwrap();
    assert_eq!(store.head(&a).unwrap().version, 0);
    assert_eq!(
        store
            .entry("accounts", "principal-1/contract-table")
            .unwrap(),
        Some(b"member".to_vec())
    );
    // A plain duplicate create still refuses.
    assert_eq!(
        store.create_indexed(&a, Head::new(0, 1), &[]),
        Err(StoreError::AlreadyExists)
    );
    // A create whose reservation clashes with a held key refuses, and
    // the table does not exist afterwards.
    run_indexed(store, &a, &request(1, 1, 0, 0), &[reserve("v1:K", &[], &a)]).unwrap();
    let b = other_table();
    assert_eq!(
        store.create_indexed(&b, Head::new(0, 1), &[reserve("v1:K", &[], &b)]),
        Err(StoreError::IndexConflict {
            index: INVITES.into(),
            key: "v1:K".into()
        })
    );
    assert_eq!(store.head(&b), Err(StoreError::NotFound));
}

fn setup<St: ContractStore>(store: &St) {
    store.create(&table(), Head::new(0, 1)).expect("create");
}

fn tables_are_created_once<St: ContractStore>(store: &St) {
    assert_eq!(
        store.head(&table()),
        Err(StoreError::NotFound),
        "unknown table"
    );
    setup(store);
    assert_eq!(
        store.create(&table(), Head::new(0, 1)),
        Err(StoreError::AlreadyExists)
    );
    let head = store.head(&table()).unwrap();
    assert_eq!((head.version, head.next_cursor), (0, 1));
}

fn a_commit_writes_head_events_and_receipt_together<St: ContractStore>(store: &St) {
    setup(store);
    let req = request(1, 1, 5, 0);
    let Ok(Outcome::Committed(c)) = run(store, &req) else {
        panic!("commit expected")
    };
    let head = store.head(&table()).unwrap();
    assert_eq!((head.state, head.version, head.next_cursor), (5, 1, 2));
    assert_eq!(store.receipt(&table(), &req.key).unwrap(), Some(c.receipt));
    let Page::Events { events, .. } = store.events_after(&table(), 0, 10).unwrap() else {
        panic!("events")
    };
    assert_eq!(events.len(), 1);
    assert_eq!((events[0].cursor, events[0].event), (1, (1, 5)));
    assert_eq!(
        events[0].version, 1,
        "the event carries its commit version (#387)"
    );
}

fn a_failure_before_commit_writes_nothing<St: ContractStore>(store: &St) {
    setup(store);
    let req = request(1, 1, 5, 0);
    store.inject(Fault::BeforeCommit);
    assert!(matches!(run(store, &req), Err(StoreError::Unavailable(_))));
    assert_eq!(
        store.head(&table()).unwrap().version,
        0,
        "nothing committed"
    );
    assert_eq!(store.receipt(&table(), &req.key).unwrap(), None);
    assert!(
        matches!(run(store, &req), Ok(Outcome::Committed(_))),
        "the retry commits once"
    );
}

fn a_lost_response_is_recovered_by_replay<St: ContractStore>(store: &St) {
    setup(store);
    let req = request(1, 1, 5, 0);
    store.inject(Fault::AfterCommit);
    assert!(
        matches!(run(store, &req), Err(StoreError::Unavailable(_))),
        "response lost"
    );
    let Ok(Outcome::Replayed(r)) = run(store, &req) else {
        panic!("the exact retry must replay")
    };
    assert_eq!(r.committed_version, 1);
    assert_eq!(store.head(&table()).unwrap().version, 1, "one effect");
}

fn competing_commands_cannot_both_commit<St: ContractStore>(store: &St) {
    setup(store);
    assert!(matches!(
        run(store, &request(1, 1, 1, 0)),
        Ok(Outcome::Committed(_))
    ));
    assert_eq!(
        run(store, &request(2, 1, 2, 0)),
        Ok(Outcome::Refused(CommandError::StaleVersion { current: 1 }))
    );
    assert_eq!(store.head(&table()).unwrap().state, 1);
}

fn a_racing_duplicate_replays_after_its_conflict<St: ContractStore>(store: &St) {
    setup(store);
    let req = request(1, 1, 5, 0);
    let head = store.head(&table()).unwrap();
    // Two in-flight copies of the same request both decide from version 0.
    let first = process(&Counter, &head, None, &req, &CTX);
    let second = process(&Counter, &head, None, &req, &CTX);
    let (dekki_table::command::Decision::Commit(a), dekki_table::command::Decision::Commit(b)) =
        (first, second)
    else {
        panic!("both decide to commit")
    };
    store.commit(&table(), 0, &a).unwrap();
    assert_eq!(
        store.commit(&table(), 0, &b),
        Err(StoreError::Conflict),
        "the CAS loser"
    );
    assert!(
        matches!(run(store, &req), Ok(Outcome::Replayed(_))),
        "re-reading after the conflict finds the receipt"
    );
    assert_eq!(store.head(&table()).unwrap().version, 1);
}

fn contention_refuses_the_stale_command<St: ContractStore>(store: &St) {
    setup(store);
    store.inject(Fault::Contend);
    assert_eq!(
        run(store, &request(1, 1, 5, 0)),
        Ok(Outcome::Refused(CommandError::StaleVersion { current: 1 })),
        "after a conflict the re-read shows the command is stale"
    );
}

fn refusals_write_nothing<St: ContractStore>(store: &St) {
    setup(store);
    let req = request(9, 1, 5, 0);
    assert_eq!(
        run(store, &req),
        Ok(Outcome::Refused(CommandError::Domain(NotMember)))
    );
    assert_eq!(store.head(&table()).unwrap().version, 0);
    assert_eq!(store.receipt(&table(), &req.key).unwrap(), None);
}

fn pages_are_bounded_contiguous_and_resettable<St: ContractStore>(store: &St) {
    setup(store);
    for i in 0..12u64 {
        let id = u128::from(i) + 1;
        assert!(matches!(
            run(store, &request(1, id, 1, i)),
            Ok(Outcome::Committed(_))
        ));
    }
    let mut cursor = 0;
    let mut seen = Vec::new();
    loop {
        let Page::Events {
            events,
            next_cursor,
            more,
        } = store.events_after(&table(), cursor, 5).unwrap()
        else {
            panic!("no reset expected")
        };
        assert!(events.len() <= 5, "page bound");
        seen.extend(events.iter().map(|e| e.cursor));
        cursor = next_cursor;
        if !more {
            break;
        }
    }
    assert_eq!(
        seen,
        (1..=12).collect::<Vec<_>>(),
        "contiguous, no gaps or repeats"
    );
    let Page::Events { events, .. } = store.events_after(&table(), 0, 0).unwrap() else {
        panic!("events")
    };
    assert_eq!(events.len(), 12, "a zero limit uses the default");
    store.trim_before(&table(), 8);
    assert_eq!(
        store.events_after(&table(), 3, 5).unwrap(),
        Page::Reset { oldest_retained: 8 },
        "a cursor behind the hot log resets to a snapshot"
    );
    let Page::Events { events, .. } = store.events_after(&table(), 7, 5).unwrap() else {
        panic!("a cursor at the edge still reads")
    };
    assert_eq!(events.first().map(|e| e.cursor), Some(8));

    // Trimming past the head caps at the head: the whole log is gone, an old
    // cursor resets to the head, and a reader resuming from the head (as it
    // would after loading the snapshot) gets an empty page, not another reset.
    let head = store.head(&table()).unwrap();
    store.trim_before(&table(), u64::MAX);
    assert_eq!(
        store.events_after(&table(), 3, 5).unwrap(),
        Page::Reset {
            oldest_retained: head.next_cursor
        },
        "after trimming the whole log, an old cursor resets to the head"
    );
    assert_eq!(
        store
            .events_after(&table(), head.next_cursor - 1, 5)
            .unwrap(),
        Page::Events {
            events: vec![],
            next_cursor: head.next_cursor - 1,
            more: false,
        },
        "a reader resuming from the head is not reset again"
    );
}

/// A deterministic walk: two clients send commands built from their last
/// observed version, with injected faults; a lost response is retried with
/// the identical request. After every step the store must satisfy
/// `AtomicHistory`: the version equals the number of distinct committed
/// requests, the state is their sum, events are contiguous from cursor 1,
/// and each committed request's receipt points at its own commit.
fn seeded_walk<St: ContractStore>(store: &St, seed: u64) {
    setup(store);
    let mut rng = seed;
    let mut next = || {
        rng = rng
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        rng >> 33
    };
    let mut committed: Vec<(Request<u8, u64>, u64)> = Vec::new();
    let mut pending: [Option<Request<u8, u64>>; 2] = [None, None];
    let mut view = [0u64; 2];
    let mut next_id = [1u128; 2];
    for _ in 0..120 {
        let c = usize::try_from(next() % 2).unwrap();
        let who = u8::try_from(c).unwrap() + 1;
        let req = pending[c].take().unwrap_or_else(|| {
            let id = next_id[c];
            next_id[c] += 1;
            request(who, id, 1 + next() % 3, view[c])
        });
        match next() % 6 {
            0 => store.inject(Fault::BeforeCommit),
            1 => store.inject(Fault::AfterCommit),
            _ => {}
        }
        match run(store, &req) {
            Ok(Outcome::Committed(commit)) => {
                committed.push((req.clone(), commit.receipt.committed_version));
                view[c] = commit.head.version;
            }
            Ok(Outcome::Replayed(r)) => {
                assert!(
                    committed
                        .iter()
                        .any(|(q, v)| q.key == req.key && *v == r.committed_version)
                );
                view[c] = view[c].max(r.committed_version);
            }
            Ok(Outcome::Refused(CommandError::StaleVersion { current })) => view[c] = current,
            Ok(Outcome::Refused(other)) => panic!("unexpected refusal {other:?}"),
            Err(StoreError::Unavailable(_)) => {
                // Outcome unknown: the client retries the identical request.
                let found = store.receipt(&table(), &req.key).unwrap();
                if let Some(r) = found.filter(|r| !committed.iter().any(|(q, _)| q.key == r.key)) {
                    committed.push((req.clone(), r.committed_version));
                }
                pending[c] = Some(req);
            }
            Err(other) => panic!("unexpected store error {other:?}"),
        }
        let head = store.head(&table()).unwrap();
        assert_eq!(
            head.version,
            committed.len() as u64,
            "one commit per distinct request"
        );
        assert_eq!(
            head.state,
            committed.iter().map(|(q, _)| q.command).sum::<u64>()
        );
        let Page::Events { events, .. } = store.events_after(&table(), 0, 500).unwrap() else {
            panic!("events")
        };
        let cursors: Vec<u64> = events.iter().map(|e| e.cursor).collect();
        assert_eq!(
            cursors,
            (1..=head.version).collect::<Vec<_>>(),
            "contiguous events"
        );
        for (q, v) in &committed {
            let r = store
                .receipt(&table(), &q.key)
                .unwrap()
                .expect("receipt stored");
            assert_eq!(
                r.committed_version, *v,
                "the receipt points at its own commit"
            );
        }
    }
}
