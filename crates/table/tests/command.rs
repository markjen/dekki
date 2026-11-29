//! Tests derived from `spec/CommandProtocol.tla`.
//!
//! * `Counter` is a tiny machine: commands add 1 or 2 to a total, a
//!   principal named "banned" is refused, and the turn token is the total + 1.
//! * `Store` is the minimal store the processor assumes: it looks the
//!   receipt up, calls `process`, and writes a `Commit` atomically.
//! * `reference` restates the model's `Handle` over the model's own
//!   variables (`journal`, `head`, `receipt`) to predict each outcome.
//! * `random_walk` interleaves `Begin`, `Handle` (with lost
//!   acknowledgements), `Read`, `Snapshot` and `Restart` for two clients and
//!   checks `AtomicHistory`, `ClientCursors` and `ProtocolStep` after every step.

use std::collections::BTreeMap;

use dekki_table::StatusClass;
use dekki_table::command::{
    Applied, CommandError, Context, Decision, Head, Machine, PayloadDigest, RECEIPT_RETENTION_MS,
    Receipt, ReceiptKey, Request, RequestId, process,
};
use proptest::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Client(u8);

const BANNED: Client = Client(9);

struct Counter;

#[derive(Debug, PartialEq, Eq)]
struct Banned;

impl Machine for Counter {
    type State = u64;
    type Principal = Client;
    type Command = u64;
    type Event = (Client, u64);
    type Error = Banned;

    fn turn_token(&self, state: &u64) -> Option<u64> {
        Some(state + 1)
    }

    fn apply(
        &self,
        state: &u64,
        who: &Client,
        add: &u64,
        _: &Context,
    ) -> Result<Applied<u64, (Client, u64)>, Banned> {
        if *who == BANNED {
            return Err(Banned);
        }
        // Two events per command, to check cursor ranges.
        Ok(Applied {
            state: state + add,
            events: vec![(*who, *add), (*who, state + add)],
        })
    }
}

#[derive(Default)]
struct Store {
    head: Option<Head<u64>>,
    events: Vec<(u64, (Client, u64))>,
    receipts: BTreeMap<ReceiptKey<Client>, Receipt<Client>>,
}

impl Store {
    fn head(&self) -> Head<u64> {
        self.head.clone().unwrap_or_else(|| Head::new(0, 1))
    }

    /// One store transaction: read, decide, write atomically.
    fn handle(
        &mut self,
        req: &Request<Client, u64>,
        ctx: &Context,
    ) -> Decision<u64, (Client, u64), Client, Banned> {
        let head = self.head();
        let decision = process(&Counter, &head, self.receipts.get(&req.key), req, ctx);
        if let Decision::Commit(c) = &decision {
            assert_eq!(
                c.head.version,
                head.version + 1,
                "conditional on the head read"
            );
            self.head = Some(c.head.clone());
            self.events
                .extend(c.events.iter().map(|e| (e.cursor, e.event)));
            self.receipts.insert(c.receipt.key, c.receipt.clone());
        }
        decision
    }
}

fn digest(amount: u64, expected: u64) -> PayloadDigest {
    let mut d = [0u8; 32];
    d[..8].copy_from_slice(&amount.to_be_bytes());
    d[8..16].copy_from_slice(&expected.to_be_bytes());
    PayloadDigest(d)
}

fn request(who: Client, id: u128, amount: u64, expected: u64) -> Request<Client, u64> {
    Request {
        key: ReceiptKey {
            principal: who,
            request_id: RequestId(id),
        },
        digest: digest(amount, expected),
        expected_version: expected,
        expected_turn_token: 0,
        authority_epoch: 1,
        command: amount,
    }
}

const CTX: Context = Context {
    now_ms: 1_000,
    seed: [0; 32],
};

#[test]
fn a_command_commits_with_sequenced_events_and_a_receipt() {
    let mut store = Store::default();
    let Decision::Commit(c) = store.handle(&request(Client(1), 7, 2, 0), &CTX) else {
        panic!("expected a commit")
    };
    assert_eq!(
        (c.head.state, c.head.version, c.head.next_cursor),
        (2, 1, 3)
    );
    assert_eq!(
        c.events.iter().map(|e| e.cursor).collect::<Vec<_>>(),
        vec![1, 2]
    );
    assert_eq!(
        (
            c.receipt.committed_version,
            c.receipt.first_cursor,
            c.receipt.end_cursor
        ),
        (1, 1, 3)
    );
}

#[test]
fn a_retry_after_a_lost_response_replays_the_receipt() {
    let mut store = Store::default();
    let req = request(Client(1), 7, 2, 0);
    let Decision::Commit(first) = store.handle(&req, &CTX) else {
        panic!()
    };
    // Another client commits in between, so the retry's expected version is stale.
    store.handle(&request(Client(2), 1, 1, 1), &CTX);
    assert_eq!(
        store.handle(&req, &CTX),
        Decision::Replay(first.receipt.clone()),
        "the receipt is checked before the version"
    );
    assert_eq!(store.head().version, 2, "the replay wrote nothing");
}

#[test]
fn a_reused_request_id_with_another_payload_is_refused() {
    let mut store = Store::default();
    store.handle(&request(Client(1), 7, 2, 0), &CTX);
    let changed = request(Client(1), 7, 1, 0);
    let got = store.handle(&changed, &CTX);
    assert_eq!(got, Decision::Refused(CommandError::RequestReused));
    if let Decision::Refused(e) = got {
        assert_eq!(
            e.status(|_| StatusClass::InvalidArgument),
            StatusClass::AlreadyExists
        );
    }
    // The same ID from another principal is a different key.
    assert!(matches!(
        store.handle(&request(Client(2), 7, 1, 1), &CTX),
        Decision::Commit(_)
    ));
}

/// The receipt compares every precondition, not just the digest: a reused
/// request ID with a changed version, turn token or authority epoch is a
/// different request, refused as reused rather than replayed.
#[test]
fn a_reused_request_id_with_changed_preconditions_is_refused() {
    let mut store = Store::default();
    let mut original = request(Client(1), 7, 1, 0);
    original.expected_turn_token = 1;
    let Decision::Commit(first) = store.handle(&original, &CTX) else {
        panic!("expected a commit")
    };
    assert_eq!(
        (
            first.receipt.expected_turn_token,
            first.receipt.authority_epoch
        ),
        (1, 1),
        "the receipt records the preconditions"
    );
    let mut version = original.clone();
    version.expected_version = 1;
    let mut turn = original.clone();
    turn.expected_turn_token = 2;
    let mut epoch = original.clone();
    epoch.authority_epoch = 2;
    for changed in [version, turn, epoch] {
        assert_eq!(
            store.handle(&changed, &CTX),
            Decision::Refused(CommandError::RequestReused),
            "{changed:?}"
        );
    }
    assert_eq!(
        store.handle(&original, &CTX),
        Decision::Replay(first.receipt),
        "the exact retry still replays"
    );
}

#[test]
fn two_commands_from_one_version_cannot_both_commit() {
    let mut store = Store::default();
    assert!(matches!(
        store.handle(&request(Client(1), 1, 1, 0), &CTX),
        Decision::Commit(_)
    ));
    let got = store.handle(&request(Client(2), 1, 2, 0), &CTX);
    assert_eq!(
        got,
        Decision::Refused(CommandError::StaleVersion { current: 1 })
    );
    if let Decision::Refused(e) = got {
        assert_eq!(
            e.status(|_| StatusClass::InvalidArgument),
            StatusClass::Aborted
        );
    }
}

#[test]
fn turn_tokens_and_authority_epochs_fence_stale_commands() {
    let mut store = Store::default();
    let mut timed_out = request(Client(1), 1, 1, 0);
    timed_out.expected_turn_token = 5;
    assert_eq!(
        store.handle(&timed_out, &CTX),
        Decision::Refused(CommandError::StaleTurn)
    );
    timed_out.expected_turn_token = 1;
    assert!(matches!(
        store.handle(&timed_out, &CTX),
        Decision::Commit(_)
    ));
    let mut wrong_epoch = request(Client(1), 2, 1, 1);
    wrong_epoch.authority_epoch = 2;
    assert_eq!(
        store.handle(&wrong_epoch, &CTX),
        Decision::Refused(CommandError::AuthorityChanged)
    );
}

#[test]
fn machine_refusals_pass_through_and_write_nothing() {
    let mut store = Store::default();
    let got = store.handle(&request(BANNED, 1, 1, 0), &CTX);
    assert_eq!(got, Decision::Refused(CommandError::Domain(Banned)));
    if let Decision::Refused(e) = got {
        assert_eq!(
            e.status(|_| StatusClass::PermissionDenied),
            StatusClass::PermissionDenied
        );
    }
    assert_eq!(store.head().version, 0);
    assert!(store.receipts.is_empty(), "a refusal stores no receipt");
}

#[test]
fn an_expired_receipt_is_not_replayed() {
    let mut store = Store::default();
    let req = request(Client(1), 7, 2, 0);
    store.handle(&req, &CTX);
    let late = Context {
        now_ms: CTX.now_ms + RECEIPT_RETENTION_MS + 1,
        ..CTX
    };
    assert_eq!(
        store.handle(&req, &late),
        Decision::Refused(CommandError::RequestExpired)
    );
    store.receipts.clear();
    assert_eq!(
        store.handle(&req, &late),
        Decision::Refused(CommandError::StaleVersion { current: 1 }),
        "after the receipt is gone the stale version still blocks a second effect"
    );
}

mod reference {
    /// The model's server-side variables and `Handle` outcome.
    #[derive(Clone, Debug, Default)]
    pub struct Ref {
        pub journal: Vec<(u8, u128, u64, u64)>, // (client, id, amount, expected)
        pub receipt: std::collections::BTreeMap<(u8, u128), usize>, // -> journal index + 1
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Outcome {
        Committed,
        Replayed,
        Stale,
        Reused,
    }

    impl Ref {
        pub fn head(&self) -> u64 {
            self.journal.len() as u64
        }

        pub fn handle(&mut self, c: u8, id: u128, amount: u64, expected: u64) -> Outcome {
            match self.receipt.get(&(c, id)) {
                Some(&i) => {
                    let (_, _, a, e) = self.journal[i - 1];
                    if a == amount && e == expected {
                        Outcome::Replayed
                    } else {
                        Outcome::Reused
                    }
                }
                None if expected == self.head() => {
                    self.journal.push((c, id, amount, expected));
                    self.receipt.insert((c, id), self.journal.len());
                    Outcome::Committed
                }
                None => Outcome::Stale,
            }
        }
    }
}

#[derive(Clone, Copy, Debug)]
enum Step {
    Begin(u8, u128, u64),
    Handle(u8, bool),
    Read(u8, u64),
    Snapshot(u8),
    Restart,
}

fn step() -> impl Strategy<Value = Step> {
    prop_oneof![
        3 => (0u8..2, 0u128..2, 1u64..3).prop_map(|(c, id, a)| Step::Begin(c, id, a)),
        4 => (0u8..2, any::<bool>()).prop_map(|(c, ack)| Step::Handle(c, ack)),
        2 => (0u8..2, 1u64..3).prop_map(|(c, n)| Step::Read(c, n)),
        1 => (0u8..2).prop_map(Step::Snapshot),
        1 => Just(Step::Restart),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(512))]

    #[test]
    fn random_walk(steps in prop::collection::vec(step(), 0..60)) {
        let mut store = Store::default();
        let mut model = reference::Ref::default();
        let mut up = true;
        let mut pending: [Option<Request<Client, u64>>; 2] = [None, None];
        let mut cursor = [0u64; 2]; // client's view: committed versions it has read
        for (i, s) in steps.into_iter().enumerate() {
            let before_events = store.events.clone();
            let before_receipts = store.receipts.clone();
            let before_cursor = cursor;
            match s {
                Step::Begin(c, id, amount) => {
                    let slot = &mut pending[usize::from(c)];
                    if slot.is_none() {
                        *slot = Some(request(Client(c), id, amount, cursor[usize::from(c)]));
                    }
                }
                Step::Handle(c, _ack) if !up => { let _ = c; }
                Step::Handle(c, ack) => {
                    if let Some(req) = pending[usize::from(c)].take() {
                        let want = model.handle(c, req.key.request_id.0, req.command, req.expected_version);
                        let got = store.handle(&req, &CTX);
                        let outcome = match got {
                            Decision::Commit(_) => reference::Outcome::Committed,
                            Decision::Replay(_) => reference::Outcome::Replayed,
                            Decision::Refused(CommandError::StaleVersion { .. }) => reference::Outcome::Stale,
                            Decision::Refused(CommandError::RequestReused) => reference::Outcome::Reused,
                            Decision::Refused(other) => { prop_assert!(false, "step {}: unexpected {:?}", i, other); unreachable!() }
                        };
                        prop_assert_eq!(outcome, want, "step {} {:?}", i, s);
                        // A lost acknowledgement is the model's "lost": the client
                        // forgets the outcome; it may Begin again with the same ID.
                        let _ = ack;
                    }
                }
                Step::Read(c, n) if up => {
                    let head = store.head().version;
                    let k = usize::from(c);
                    cursor[k] = (cursor[k] + n).min(head);
                }
                Step::Snapshot(c) if up => cursor[usize::from(c)] = store.head().version,
                Step::Read(..) | Step::Snapshot(_) => {}
                Step::Restart => up = !up,
            }
            let head = store.head();
            // AtomicHistory: head = journal length; each commit's expected version
            // was the version before it; each receipt points at its own commit.
            prop_assert_eq!(head.version, model.head());
            prop_assert_eq!(head.state, model.journal.iter().map(|j| j.2).sum::<u64>());
            for (idx, &(c, id, _, expected)) in model.journal.iter().enumerate() {
                prop_assert_eq!(expected, idx as u64);
                let r = &store.receipts[&ReceiptKey { principal: Client(c), request_id: RequestId(id) }];
                prop_assert_eq!(r.committed_version, idx as u64 + 1);
                prop_assert_eq!(r.expected_version, expected);
            }
            prop_assert_eq!(store.receipts.len(), model.receipt.len());
            // Events are contiguous from cursor 1, two per commit.
            let cursors: Vec<u64> = store.events.iter().map(|e| e.0).collect();
            prop_assert_eq!(cursors, (1..=2 * head.version).collect::<Vec<_>>());
            prop_assert_eq!(head.next_cursor, 2 * head.version + 1);
            // ClientCursors and ProtocolStep.
            for k in 0..2 {
                prop_assert!(cursor[k] <= head.version && cursor[k] >= before_cursor[k]);
            }
            prop_assert!(store.events.starts_with(&before_events), "the journal is append-only");
            for (key, r) in &before_receipts {
                prop_assert_eq!(Some(r), store.receipts.get(key), "receipts are immutable");
            }
            if !up {
                prop_assert_eq!(store.events.len(), before_events.len(), "nothing commits while down");
            }
        }
    }
}
