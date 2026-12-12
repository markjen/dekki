#![cfg(feature = "testgame")]
//! Store read/write counts for a scripted mini-game hand (#64, #109).
//!
//! Plays the scripted high-card hand (start, deal, reveal, reveal, settle)
//! through `dekki_store::execute` against a counting wrapper around the
//! in-memory store, and reports the exact logical store operations per hand:
//! head reads, receipt reads, commit writes, event-page reads, events read
//! back, and events written. The counts are adapter-independent by
//! construction — `execute` makes the same `Store` calls against any
//! adapter — so they are hard-gated in CI: any increase fails the
//! comparison job. (The SQLite adapter's physical writes for the same shape
//! of workload are covered by `crates/store-sqlite/benches/commit.rs`.)
//!
//! The hand is the same scripted hand the flow tests play
//! (`crates/table/tests/flow.rs`): two seats, deterministic entropy, the
//! winner computed from the dealt cards. Each measured hand also replays its
//! last request (a client retry returns the original receipt and writes
//! nothing) and reads its events back from cursor 0 (the resume path), so
//! the read side is measured too. `create` is setup and excluded from the
//! per-hand counts.
//!
//! A full run (`DEKKI_BENCH=1`) takes 7 samples of 32 hands; without it the
//! bench runs a small smoke workload so `cargo test --all-targets` stays
//! fast. Results are printed as `DEKKI_BENCH_JSON` lines for the CI
//! comparison job in `.github/workflows/bench.yml`.

use std::collections::BTreeMap;
use std::env;
use std::hint::black_box;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

use dekki_rules_core::{DeterministicEntropy, Seat};
use dekki_store::{
    IndexOp, IndexPage, MemoryStore, Outcome, Page, Store, StoreError, TableId, execute,
};
use dekki_table::command::{
    Applied, Context, Head, Machine, PayloadDigest, ReceiptKey, Request, RequestId,
};
use dekki_table::flow::{FlowAction, FlowError, FlowEvent, GameFlow, MAX_SEATS};
use dekki_table::testgame::{Action as GameAction, Config, TestGame, winner};

const MODULE: TestGame = TestGame;

/// Full measurement when `DEKKI_BENCH=1`; a small smoke workload otherwise.
fn full_run() -> bool {
    env::var_os("DEKKI_BENCH").is_some_and(|value| value == "1")
}

fn sample_count() -> usize {
    if full_run() { 7 } else { 1 }
}

fn hands_per_sample() -> usize {
    if full_run() { 32 } else { 2 }
}

/// Median of `samples` (odd counts only, so this is the middle element).
fn median_u128(samples: &mut [u128]) -> u128 {
    samples.sort_unstable();
    samples[samples.len() / 2]
}

/// Median of `samples` (odd counts only, so this is the middle element).
fn median_u64(samples: &mut [u64]) -> u64 {
    samples.sort_unstable();
    samples[samples.len() / 2]
}

/// One machine-readable result line for the CI comparison job.
fn emit_count(metric: &str, value: u64, unit: &str, workload: &str, samples: usize) {
    println!(
        "DEKKI_BENCH_JSON {{\"bench\":\"scripted_hand_store\",\"metric\":\"{metric}\",\"kind\":\"count\",\"gate\":\"fail\",\"unit\":\"{unit}\",\"median\":{value},\"workload\":\"{workload}\",\"samples\":{samples}}}"
    );
}

/// One machine-readable result line for the CI comparison job.
fn emit_timing(metric: &str, median_ns: u128, workload: &str, samples: usize) {
    println!(
        "DEKKI_BENCH_JSON {{\"bench\":\"scripted_hand_store\",\"metric\":\"{metric}\",\"kind\":\"timing\",\"gate\":\"warn\",\"unit\":\"ns/hand\",\"median\":{median_ns},\"workload\":\"{workload}\",\"samples\":{samples}}}"
    );
}

/// A `Store` wrapper that counts logical operations, delegating every call.
struct CountingStore<St> {
    inner: St,
    head_reads: AtomicU64,
    receipt_reads: AtomicU64,
    commit_writes: AtomicU64,
    event_page_reads: AtomicU64,
    create_writes: AtomicU64,
}

impl<St> CountingStore<St> {
    fn new(inner: St) -> Self {
        Self {
            inner,
            head_reads: AtomicU64::new(0),
            receipt_reads: AtomicU64::new(0),
            commit_writes: AtomicU64::new(0),
            event_page_reads: AtomicU64::new(0),
            create_writes: AtomicU64::new(0),
        }
    }

    fn snapshot(&self) -> Counts {
        Counts {
            head_reads: self.head_reads.load(Ordering::Relaxed),
            receipt_reads: self.receipt_reads.load(Ordering::Relaxed),
            commit_writes: self.commit_writes.load(Ordering::Relaxed),
            event_page_reads: self.event_page_reads.load(Ordering::Relaxed),
            create_writes: self.create_writes.load(Ordering::Relaxed),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Counts {
    head_reads: u64,
    receipt_reads: u64,
    commit_writes: u64,
    event_page_reads: u64,
    create_writes: u64,
}

impl<St, S, E, P> Store<S, E, P> for CountingStore<St>
where
    St: Store<S, E, P>,
{
    fn create(&self, table: &TableId, head: Head<S>) -> Result<(), StoreError> {
        self.create_writes.fetch_add(1, Ordering::Relaxed);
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
        self.head_reads.fetch_add(1, Ordering::Relaxed);
        self.inner.head(table)
    }

    fn receipt(
        &self,
        table: &TableId,
        key: &ReceiptKey<P>,
    ) -> Result<Option<dekki_table::command::Receipt<P>>, StoreError> {
        self.receipt_reads.fetch_add(1, Ordering::Relaxed);
        self.inner.receipt(table, key)
    }

    fn commit_indexed(
        &self,
        table: &TableId,
        read_version: u64,
        commit: &dekki_table::command::Commit<S, E, P>,
        ops: &[dekki_store::IndexOp],
    ) -> Result<(), StoreError> {
        self.commit_writes.fetch_add(1, Ordering::Relaxed);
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
        self.event_page_reads.fetch_add(1, Ordering::Relaxed);
        self.inner.events_after(table, after, limit)
    }
}

/// The `GameFlow` as a command-processor machine: each command is one flow
/// action, driven with the request's pre-drawn entropy.
struct FlowMachine;

impl Machine for FlowMachine {
    type State = GameFlow<TestGame>;
    type Principal = u64;
    type Command = FlowAction<TestGame>;
    type Event = FlowEvent<TestGame>;
    type Error = FlowError<TestGame>;

    fn turn_token(&self, state: &Self::State) -> Option<u64> {
        Some(state.turn_token())
    }

    fn apply(
        &self,
        state: &Self::State,
        _principal: &Self::Principal,
        command: &Self::Command,
        ctx: &Context,
    ) -> Result<Applied<Self::State, Self::Event>, Self::Error> {
        let seed = u64::from_le_bytes(ctx.seed[..8].try_into().expect("the seed is 32 bytes"));
        let mut entropy = DeterministicEntropy::new(seed);
        let outcome = state.apply(&MODULE, command.clone(), &mut entropy)?;
        Ok(Applied {
            state: outcome.state,
            events: outcome.events,
        })
    }
}

type HandStore = CountingStore<MemoryStore<GameFlow<TestGame>, FlowEvent<TestGame>, u64>>;

fn stacks() -> BTreeMap<Seat, u64> {
    [(Seat(1), 100), (Seat(2), 100)].into_iter().collect()
}

fn seed_bytes(seed: u64) -> [u8; 32] {
    let mut bytes = [0u8; 32];
    bytes[..8].copy_from_slice(&seed.to_le_bytes());
    bytes
}

/// The winner of the scripted hand for `seed`, played offline through the
/// flow (setup, not counted): the store-driven hand then issues the same
/// commands and must agree with it.
fn winner_for_seed(seed: u64) -> Seat {
    let mut entropy = DeterministicEntropy::new(seed);
    let mut state = GameFlow::new(Config, [0; MAX_SEATS]);
    state = state
        .apply(
            &MODULE,
            FlowAction::StartHand {
                seat_count: 2,
                starting_stacks: stacks(),
            },
            &mut entropy,
        )
        .expect("StartHand")
        .state;
    state = state
        .apply(&MODULE, FlowAction::Deal, &mut entropy)
        .expect("Deal")
        .state;
    for seat in [Seat(1), Seat(2)] {
        state = state
            .apply(
                &MODULE,
                FlowAction::Game {
                    seat,
                    action: GameAction::Reveal,
                },
                &mut entropy,
            )
            .expect("Reveal")
            .state;
    }
    let game_state = state
        .hand()
        .expect("a hand is pinned")
        .game_state()
        .expect("the hand is dealt");
    winner(game_state).expect("both cards are revealed")
}

fn request(
    id: u128,
    expected_version: u64,
    command: FlowAction<TestGame>,
) -> Request<u64, FlowAction<TestGame>> {
    let mut digest = [0u8; 32];
    digest[..16].copy_from_slice(&id.to_be_bytes());
    Request {
        key: ReceiptKey {
            principal: 1,
            request_id: RequestId(id),
        },
        digest: PayloadDigest(digest),
        expected_version,
        expected_turn_token: 0,
        authority_epoch: 1,
        command,
    }
}

/// Play one scripted hand through `store` and return the events written and
/// read. The table is created by the caller (setup, not counted here).
fn play_hand_through_store(
    store: &HandStore,
    table: &TableId,
    hand_no: u64,
    seed: u64,
) -> (usize, usize) {
    let won = winner_for_seed(seed);
    let ctx = Context {
        now_ms: 1_700_000_000_000 + hand_no,
        seed: seed_bytes(seed),
    };
    let commands = [
        FlowAction::StartHand {
            seat_count: 2,
            starting_stacks: stacks(),
        },
        FlowAction::Deal,
        FlowAction::Game {
            seat: Seat(1),
            action: GameAction::Reveal,
        },
        FlowAction::Game {
            seat: Seat(2),
            action: GameAction::Reveal,
        },
        FlowAction::Settle { winner: won },
    ];
    let mut version = 0;
    let mut events_written = 0;
    let mut settle_request = None;
    let command_count = commands.len();
    for (step, command) in commands.into_iter().enumerate() {
        let id = u128::from(hand_no * 100 + step as u64);
        let req = request(id, version, command);
        let outcome =
            execute(store, &FlowMachine, table, &req, &ctx).expect("the scripted hand commits");
        match outcome {
            Outcome::Committed(commit) => {
                events_written += commit.events.len();
                version = commit.head.version;
            }
            other => panic!("step {step} of hand {hand_no} did not commit: {other:?}"),
        }
        if step == command_count - 1 {
            settle_request = Some(req);
        }
    }
    // A client retry of the settle returns the original receipt and writes
    // nothing.
    let replayed = execute(
        store,
        &FlowMachine,
        table,
        settle_request
            .as_ref()
            .expect("the settle request was kept"),
        &ctx,
    )
    .expect("a retry reads the receipt");
    assert!(
        matches!(replayed, Outcome::Replayed(_)),
        "the settle retry replays its receipt"
    );
    // The resume path: read the hand's events back from cursor 0.
    let Page::Events {
        events,
        next_cursor,
        more,
    } = store
        .events_after(table, 0, 100)
        .expect("the hand's events read back")
    else {
        panic!("the event log was not trimmed mid-hand");
    };
    assert_eq!(
        events.len(),
        events_written,
        "every committed event reads back"
    );
    assert!(!more, "the hand's events fit one page");
    black_box(next_cursor);
    (events_written, events.len())
}

#[test]
fn scripted_hand_store_counts() {
    let n_samples = sample_count();
    let hands = hands_per_sample();
    let mut head_reads = Vec::with_capacity(n_samples);
    let mut receipt_reads = Vec::with_capacity(n_samples);
    let mut commit_writes = Vec::with_capacity(n_samples);
    let mut event_page_reads = Vec::with_capacity(n_samples);
    let mut events_read = Vec::with_capacity(n_samples);
    let mut events_written = Vec::with_capacity(n_samples);
    let mut per_hand_ns = Vec::with_capacity(n_samples);

    for sample in 0..n_samples {
        let store = HandStore::new(MemoryStore::default());
        let start = Instant::now();
        let mut sample_head = 0;
        let mut sample_receipt = 0;
        let mut sample_commit = 0;
        let mut sample_pages = 0;
        let mut sample_events_read = 0;
        let mut sample_events_written = 0;
        for hand in 0..hands {
            let hand_no = (sample * hands + hand) as u64;
            let table = TableId(format!("bench-table-{hand_no}"));
            store
                .create(&table, Head::new(GameFlow::new(Config, [0; MAX_SEATS]), 1))
                .expect("the bench table is created");
            let before = store.snapshot();
            let seed = 0x5EED_0000_0000_0000 ^ hand_no;
            let (written, read) = play_hand_through_store(&store, &table, hand_no, seed);
            let after = store.snapshot();
            sample_head += after.head_reads - before.head_reads;
            sample_receipt += after.receipt_reads - before.receipt_reads;
            sample_commit += after.commit_writes - before.commit_writes;
            sample_pages += after.event_page_reads - before.event_page_reads;
            sample_events_read += read as u64;
            sample_events_written += written as u64;
        }
        let elapsed = start.elapsed();
        let per_hand = hands as u64;
        head_reads.push(sample_head / per_hand);
        receipt_reads.push(sample_receipt / per_hand);
        commit_writes.push(sample_commit / per_hand);
        event_page_reads.push(sample_pages / per_hand);
        events_read.push(sample_events_read / per_hand);
        events_written.push(sample_events_written / per_hand);
        per_hand_ns.push(elapsed.as_nanos() / u128::from(per_hand));
    }

    // Five commands per hand, each a head read + receipt read + commit;
    // the settle retry adds one more head + receipt read and no write;
    // one event-page read returns the hand's five events.
    let head = median_u64(&mut head_reads);
    let receipt = median_u64(&mut receipt_reads);
    let commits = median_u64(&mut commit_writes);
    let pages = median_u64(&mut event_page_reads);
    let read = median_u64(&mut events_read);
    let written = median_u64(&mut events_written);
    assert_eq!(head, 6, "one head read per command plus the retry's");
    assert_eq!(receipt, 6, "one receipt read per command plus the retry's");
    assert_eq!(
        commits, 5,
        "one commit per command; the retry writes nothing"
    );
    assert_eq!(pages, 1, "one event-page read resumes the hand");
    assert_eq!(read, 5, "five events read back per hand");
    assert_eq!(written, 5, "five events written per hand");

    let workload = format!("{hands} hands/sample");
    emit_count(
        "head_reads_per_hand",
        head,
        "reads/hand",
        &workload,
        n_samples,
    );
    emit_count(
        "receipt_reads_per_hand",
        receipt,
        "reads/hand",
        &workload,
        n_samples,
    );
    emit_count(
        "commit_writes_per_hand",
        commits,
        "writes/hand",
        &workload,
        n_samples,
    );
    emit_count(
        "event_page_reads_per_hand",
        pages,
        "reads/hand",
        &workload,
        n_samples,
    );
    emit_count(
        "events_read_per_hand",
        read,
        "events/hand",
        &workload,
        n_samples,
    );
    emit_count(
        "events_written_per_hand",
        written,
        "events/hand",
        &workload,
        n_samples,
    );
    let median = median_u128(&mut per_hand_ns);
    emit_timing("hand_through_store", median, &workload, n_samples);
    println!(
        "scripted hand: {head} head reads, {receipt} receipt reads, {commits} commits, \
         {pages} event-page read, {read} events read, {written} events written per hand; \
         median {median} ns/hand over {n_samples} samples"
    );
}
