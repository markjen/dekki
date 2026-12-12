//! Contention test: N clients committing to one table on real Firestore (#74).
//!
//! This is the credentialed staging measurement for issue #74: it reports
//! p95 commit latency and reads/writes per hand for N concurrent clients on
//! a single table, against the staging Firestore database (or the emulator,
//! for a smoke run). It is a binary, not a test, because the credentialed
//! staging run invokes it as a command with credentials.
//!
//! A "hand" is one version-conditioned commit of `--events-per-commit`
//! events on the shared table, built the way [`dekki_store::execute`]
//! builds one (same [`Commit`] shape: new head at version + 1, cursors
//! from `next_cursor`, receipt under the hand's request key). Clients race
//! the same head; a commit that loses the race returns [`StoreError::Conflict`]
//! and the client re-reads and retries, so contention shows up as extra
//! attempts and higher hand latency. The loop drives the raw [`Store`]
//! trait (rather than `execute`) so every store call is visible to the
//! counters below.
//!
//! What is counted:
//!
//! * commit latency: wall time of one [`Store::commit`] call — one
//!   Firestore transaction — in milliseconds. Every attempt counts,
//!   successful, conflicted, or unavailable alike: excluding the
//!   conflicted attempts would hide exactly the contention cost this
//!   measurement exists to report, and bias p95 low.
//! * hand latency: wall time of the whole retry loop for a completed
//!   hand.
//! * reads: one [`Store::head`] read plus one head read inside the
//!   transaction, per attempt (2 per attempt).
//! * writes: one head + `--events-per-commit` events + one receipt, on the
//!   successful attempt only; a conflicted attempt writes nothing.
//!
//! Two caveats, both from the adapter's shape:
//!
//! * The Firestore client's `run_transaction` retries an `ABORTED`
//!   transaction internally (up to four times), re-reading the head each
//!   time, invisibly to this binary. Reported reads are therefore a lower
//!   bound on billed document reads. The adapter likewise re-sends a
//!   write after a transient `UNAVAILABLE` (up to twice, #758) inside one
//!   counted attempt: its extra reads and writes are invisible here too,
//!   while the re-send waits do land in that attempt's commit latency.
//! * An attempt that fails `Unavailable` may or may not have read the head
//!   inside its transaction, so its transaction read is not counted; and
//!   the production path ([`dekki_store::execute`]) reads the receipt
//!   before committing, one extra read per attempt. A production hand
//!   costs one more read per attempt than this test reports.
//!
//! The run leaves its table behind (`tables/{table}`, `contention-*` by
//! default): the head and events stay, the receipts expire after 24h by
//! the TTL Terraform declares. Remove a run's table by deleting that
//! document tree; the table ID is printed in the report.
//!
//! Run against the emulator (smoke run, no credentials):
//!
//! ```sh
//! FIRESTORE_EMULATOR_HOST=127.0.0.1:8080 cargo run -p dekki-store-firestore \
//!   --bin firestore-contention -- --project dekki-test --clients 4 --hands 10
//! ```
//!
//! Run against staging (needs Application Default Credentials for an
//! identity with `roles/datastore.user` on the staging database):
//!
//! ```sh
//! cargo run -p dekki-store-firestore --bin firestore-contention -- \
//!   --project dekki-staging --clients 8 --hands 50
//! ```
//!
//! Safety guard: a credentialed (non-emulator) run refuses a project
//! whose ID has no `staging` or `test` hyphen-delimited segment (so
//! `dekki-staging` and `dekki-test` pass, `dekki-prod` does not), so a
//! typo cannot write contention tables into production. Pass
//! `--allow-non-staging-project` to override deliberately. Runs with
//! `FIRESTORE_EMULATOR_HOST` set are exempt: they never leave the
//! emulator.
//!
//! No CI identity holds that grant today, so there is no credentialed
//! staging workflow for this binary yet — issue #74 records the
//! blocker. The only holders on `dekki-staging` are
//! `dekki-runtime-staging` (`roles/datastore.user`, operator root)
//! and `dekki-apply-staging` (`roles/datastore.owner`, bootstrap),
//! and the only workload-identity bindings accept the terraform
//! plan/apply workflows. A credentialed run needs a new
//! identity/binding (operator decision) or a local run with an
//! operator's ADC. Until then, no staging numbers are reported —
//! nothing here is faked.
//!
//! The prose report ends with one machine-readable
//! `DEKKI_CONTENTION_JSON {…}` line carrying the same numbers (plus an
//! `emulator` flag), so a staging job can record p95 commit latency
//! and reads/writes per hand without scraping prose.
//!
//! Exit code is 0 only when every hand committed with no unavailable
//! error; 1 when any hand failed or setup failed; 2 on a usage error
//! or when the staging-project guard refuses the project.
//!
//! [`Store`]: dekki_store::Store
//! [`StoreError::Conflict`]: dekki_store::StoreError::Conflict
//! [`Store::commit`]: dekki_store::Store::commit
//! [`Store::head`]: dekki_store::Store::head

use std::env;
use std::process::ExitCode;
use std::sync::{Arc, Barrier};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use dekki_store::{Store, StoreError, TableId};
use dekki_store_firestore::FirestoreStore;
use dekki_table::command::{
    Commit, Head, PayloadDigest, Receipt, ReceiptKey, RequestId, Sequenced,
};

/// The store types: a `u64` counter state, `(principal, total)` events
/// (the contract's event shape), `u8` principals.
type ContentionStore = FirestoreStore<u64, (u8, u64), u8>;

/// How many conflicting attempts one hand tolerates before failing.
const DEFAULT_MAX_ATTEMPTS: u32 = 32;

/// Principals are `u8`, so at most 255 clients fit distinct principals
/// (client 0 is reserved for table setup, which runs before the clients).
const MAX_CLIENTS: usize = 255;

struct Args {
    project: String,
    clients: usize,
    hands: usize,
    events_per_commit: usize,
    table: String,
    max_attempts: u32,
    allow_non_staging_project: bool,
}

const USAGE: &str = "usage: firestore-contention --project <project> [--clients N] [--hands N] \
     [--events-per-commit N] [--table <id>] [--max-attempts N] \
     [--allow-non-staging-project]";

fn usage() -> ! {
    eprintln!("{USAGE}");
    std::process::exit(2);
}

fn help() -> ! {
    println!("{USAGE}");
    std::process::exit(0);
}

fn parse_usize(raw: &str) -> usize {
    raw.parse::<usize>().unwrap_or_else(|_| usage())
}

fn parse_args() -> Args {
    let mut project = env::var("DEKKI_FIRESTORE_PROJECT").ok();
    let mut clients = 8_usize;
    let mut hands = 50_usize;
    let mut events_per_commit = 1_usize;
    let mut table: Option<String> = None;
    let mut max_attempts = DEFAULT_MAX_ATTEMPTS;
    let mut allow_non_staging_project = false;
    let mut argv = env::args().skip(1);
    while let Some(arg) = argv.next() {
        if arg == "--help" || arg == "-h" {
            help();
        }
        if arg == "--allow-non-staging-project" {
            allow_non_staging_project = true;
            continue;
        }
        let (flag, inline) = match arg.split_once('=') {
            Some((flag, value)) => (flag, Some(value.to_owned())),
            None => (arg.as_str(), None),
        };
        let value = inline.or_else(|| argv.next()).unwrap_or_else(|| usage());
        match flag {
            "--project" => project = Some(value),
            "--clients" => clients = parse_usize(&value),
            "--hands" => hands = parse_usize(&value),
            "--events-per-commit" => events_per_commit = parse_usize(&value),
            "--table" => table = Some(value),
            "--max-attempts" => {
                max_attempts = value.parse::<u32>().unwrap_or_else(|_| usage());
            }
            _ => usage(),
        }
    }
    let Some(project) = project else { usage() };
    if clients == 0
        || clients > MAX_CLIENTS
        || hands == 0
        || events_per_commit == 0
        || max_attempts == 0
    {
        usage();
    }
    let table = table.unwrap_or_else(|| {
        format!(
            "contention-{}-{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |d| d.as_millis()),
            std::process::id()
        )
    });
    Args {
        project,
        clients,
        hands,
        events_per_commit,
        table,
        max_attempts,
        allow_non_staging_project,
    }
}

/// Whether a project ID looks like a staging or test project: one of
/// its hyphen-delimited segments is exactly `staging` or `test`
/// (case-insensitive). Segment matching, not substring, so `contest`
/// and `stagington` do not pass.
fn looks_like_staging_or_test(project: &str) -> bool {
    project.split('-').any(|segment| {
        segment.eq_ignore_ascii_case("staging") || segment.eq_ignore_ascii_case("test")
    })
}

/// Whether a run may proceed against `project`: emulator runs never
/// leave the local emulator, an explicit override is the operator's
/// deliberate choice, and otherwise the project must look like
/// staging/test (see the module docs).
fn project_allowed(project: &str, emulator: bool, allow_non_staging_project: bool) -> bool {
    emulator || allow_non_staging_project || looks_like_staging_or_test(project)
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

/// Build the commit for `hand` from the head `client` just read: add
/// `events` increments, one event each, mirroring `dekki_table::command::process`.
fn build_commit(
    head: &Head<u64>,
    client: u8,
    hand: u128,
    events: usize,
) -> Commit<u64, (u8, u64), u8> {
    let key = ReceiptKey {
        principal: client,
        request_id: RequestId((u128::from(client) << 64) | hand),
    };
    let mut digest = [0_u8; 32];
    digest[0] = client;
    // Low eight bytes of the hand number; the full `to_be_bytes()` is
    // sixteen bytes and does not fit the eight-byte slice.
    digest[1..9].copy_from_slice(&hand.to_be_bytes()[8..]);
    let mut cursor = head.next_cursor;
    let mut sequenced = Vec::with_capacity(events);
    for i in 0..events {
        sequenced.push(Sequenced {
            cursor,
            version: head.version + 1,
            event: (client, head.state + (i as u64) + 1),
        });
        cursor += 1;
    }
    Commit {
        head: Head {
            state: head.state + events as u64,
            version: head.version + 1,
            next_cursor: cursor,
            authority_epoch: head.authority_epoch,
        },
        events: sequenced,
        receipt: Receipt {
            key,
            digest: PayloadDigest(digest),
            expected_version: head.version,
            expected_turn_token: 0,
            authority_epoch: head.authority_epoch,
            committed_version: head.version + 1,
            first_cursor: head.next_cursor,
            end_cursor: cursor,
            committed_at_ms: now_ms(),
        },
    }
}

#[derive(Default)]
struct ClientStats {
    hands_completed: usize,
    hands_failed: usize,
    /// [`Store::commit`] calls made.
    commit_calls: usize,
    /// Commit calls that returned `Conflict`.
    conflicts: usize,
    /// Store calls that returned an error other than `Conflict`.
    unavailable: usize,
    /// Reads spent on completed hands (head reads + transaction head reads).
    reads: u64,
    /// Writes spent on completed hands (head + events + receipt per commit).
    writes: u64,
    /// Reads spent on hands that failed (reported separately).
    failed_reads: u64,
    /// Wall time of every [`Store::commit`] call, whatever its outcome.
    commit_latencies: Vec<Duration>,
    hand_latencies: Vec<Duration>,
}

impl ClientStats {
    /// Record one [`Store::commit`] call and its wall time. Called for
    /// every attempt — success, conflict, and unavailable alike — so
    /// the latency summary covers all commit calls, not only the ones
    /// that won the race.
    fn record_commit_call(&mut self, latency: Duration) {
        self.commit_calls += 1;
        self.commit_latencies.push(latency);
    }
}

fn run_client(
    project: &str,
    table: &TableId,
    client: u8,
    hands: usize,
    events_per_commit: usize,
    max_attempts: u32,
    start: &Barrier,
) -> ClientStats {
    let store = match ContentionStore::open(project) {
        Ok(store) => store,
        Err(error) => {
            eprintln!("client {client}: cannot open store: {error}");
            // Still arrive at the barrier: the other clients wait for
            // all of us, and one failed open must not strand them.
            start.wait();
            return ClientStats {
                hands_failed: hands,
                unavailable: 1,
                ..Default::default()
            };
        }
    };
    // All clients start together so the contention is real, not staggered
    // by client construction.
    start.wait();
    let mut stats = ClientStats::default();
    for hand in 0..hands {
        let hand_started = Instant::now();
        let mut attempts: u32 = 0;
        let mut hand_reads: u64 = 0;
        loop {
            attempts += 1;
            let head = match store.head(table) {
                Ok(head) => {
                    hand_reads += 1;
                    head
                }
                Err(error) => {
                    eprintln!("client {client} hand {hand}: head failed: {error}");
                    stats.unavailable += 1;
                    stats.hands_failed += 1;
                    stats.failed_reads += hand_reads;
                    break;
                }
            };
            let commit = build_commit(&head, client, hand as u128, events_per_commit);
            let commit_started = Instant::now();
            match store.commit(table, head.version, &commit) {
                Ok(()) => {
                    // One head read inside the transaction, plus the
                    // head + events + receipt writes.
                    hand_reads += 1;
                    stats.record_commit_call(commit_started.elapsed());
                    stats.reads += hand_reads;
                    stats.writes += (events_per_commit as u64) + 2;
                    stats.hands_completed += 1;
                    stats.hand_latencies.push(hand_started.elapsed());
                    break;
                }
                Err(StoreError::Conflict) => {
                    // The transaction read the head before the version
                    // check refused it; nothing was written.
                    hand_reads += 1;
                    stats.record_commit_call(commit_started.elapsed());
                    stats.conflicts += 1;
                    if attempts >= max_attempts {
                        eprintln!(
                            "client {client} hand {hand}: still conflicting after {attempts} attempts"
                        );
                        stats.hands_failed += 1;
                        stats.failed_reads += hand_reads;
                        break;
                    }
                }
                Err(error) => {
                    eprintln!("client {client} hand {hand}: commit failed: {error}");
                    stats.record_commit_call(commit_started.elapsed());
                    stats.unavailable += 1;
                    stats.hands_failed += 1;
                    stats.failed_reads += hand_reads;
                    break;
                }
            }
        }
    }
    stats
}

fn percentile(sorted: &[Duration], p: f64) -> Duration {
    if sorted.is_empty() {
        return Duration::ZERO;
    }
    let rank = (p / 100.0 * sorted.len() as f64).ceil() as usize;
    sorted[rank.saturating_sub(1).min(sorted.len() - 1)]
}

fn mean(latencies: &[Duration]) -> Duration {
    if latencies.is_empty() {
        return Duration::ZERO;
    }
    latencies.iter().sum::<Duration>() / (latencies.len() as u32)
}

fn ms(duration: Duration) -> f64 {
    duration.as_secs_f64() * 1000.0
}

/// Latency summary in milliseconds, the shape both report lines use.
/// `sorted` must already be sorted ascending (the caller sorts once).
fn latency_summary_ms(sorted: &[Duration]) -> serde_json::Value {
    serde_json::json!({
        "p50": ms(percentile(sorted, 50.0)),
        "p95": ms(percentile(sorted, 95.0)),
        "p99": ms(percentile(sorted, 99.0)),
        "mean": ms(mean(sorted)),
        "max": ms(sorted.last().copied().unwrap_or_default()),
    })
}

/// One machine-readable summary line: `DEKKI_CONTENTION_JSON {…}` with
/// the same numbers as the prose report, so the credentialed staging
/// job records p95 commit latency and reads/writes per hand without
/// scraping prose. `emulator` distinguishes a smoke run from a
/// credentialed staging measurement. The latency vectors in `stats`
/// must already be sorted ascending.
fn contention_json_line(
    args: &Args,
    emulator: bool,
    stats: &ClientStats,
    elapsed: Duration,
) -> String {
    let per_hand = |total: u64| {
        if stats.hands_completed == 0 {
            0.0
        } else {
            total as f64 / stats.hands_completed as f64
        }
    };
    let summary = serde_json::json!({
        "project": args.project,
        "table": args.table,
        "emulator": emulator,
        "clients": args.clients,
        "hands_per_client": args.hands,
        "events_per_commit": args.events_per_commit,
        "hands_completed": stats.hands_completed,
        "hands_failed": stats.hands_failed,
        "commit_attempts": stats.commit_calls,
        "conflicts": stats.conflicts,
        "unavailable": stats.unavailable,
        "elapsed_s": elapsed.as_secs_f64(),
        "commit_latency_ms": latency_summary_ms(&stats.commit_latencies),
        "hand_latency_ms": latency_summary_ms(&stats.hand_latencies),
        "reads_per_hand": per_hand(stats.reads),
        "writes_per_hand": per_hand(stats.writes),
        "reads_total": stats.reads,
        "failed_reads": stats.failed_reads,
        "writes_total": stats.writes,
    });
    format!("DEKKI_CONTENTION_JSON {summary}")
}

fn main() -> ExitCode {
    let args = parse_args();
    let emulator = env::var_os("FIRESTORE_EMULATOR_HOST").is_some_and(|host| !host.is_empty());
    if !project_allowed(&args.project, emulator, args.allow_non_staging_project) {
        eprintln!(
            "refusing credentialed run against project {}: the project ID has no \
             `staging` or `test` segment, so it does not look like a staging/test \
             project and this run would write contention tables there. Re-run \
             against the staging project, or pass --allow-non-staging-project \
             to override deliberately.",
            args.project
        );
        return ExitCode::from(2);
    }
    let table = TableId(args.table.clone());
    let setup = match ContentionStore::open(&args.project) {
        Ok(store) => store,
        Err(error) => {
            eprintln!("cannot open store for project {}: {error}", args.project);
            return ExitCode::from(1);
        }
    };
    if let Err(error) = setup.create(&table, Head::new(0, 1)) {
        eprintln!("cannot create table {}: {error}", args.table);
        return ExitCode::from(1);
    }
    let started = Instant::now();
    let start = Arc::new(Barrier::new(args.clients));
    let mut merged = ClientStats::default();
    std::thread::scope(|scope| {
        let mut handles = Vec::with_capacity(args.clients);
        for client in 0..args.clients {
            let project = args.project.clone();
            let table = TableId(args.table.clone());
            let start = Arc::clone(&start);
            handles.push(scope.spawn(move || {
                run_client(
                    &project,
                    &table,
                    // Principals start at 1; 0 is unused.
                    (client as u8) + 1,
                    args.hands,
                    args.events_per_commit,
                    args.max_attempts,
                    &start,
                )
            }));
        }
        for handle in handles {
            let stats = handle.join().unwrap_or_else(|_| ClientStats {
                hands_failed: args.hands,
                unavailable: 1,
                ..Default::default()
            });
            merged.hands_completed += stats.hands_completed;
            merged.hands_failed += stats.hands_failed;
            merged.commit_calls += stats.commit_calls;
            merged.conflicts += stats.conflicts;
            merged.unavailable += stats.unavailable;
            merged.reads += stats.reads;
            merged.writes += stats.writes;
            merged.failed_reads += stats.failed_reads;
            merged.commit_latencies.extend(stats.commit_latencies);
            merged.hand_latencies.extend(stats.hand_latencies);
        }
    });
    let elapsed = started.elapsed();
    merged.commit_latencies.sort_unstable();
    merged.hand_latencies.sort_unstable();
    let reads_per_hand = if merged.hands_completed == 0 {
        0.0
    } else {
        merged.reads as f64 / merged.hands_completed as f64
    };
    let writes_per_hand = if merged.hands_completed == 0 {
        0.0
    } else {
        merged.writes as f64 / merged.hands_completed as f64
    };
    println!("Firestore contention report");
    println!("  project: {}", args.project);
    println!("  database: (default)");
    println!(
        "  table: {} (left in place; see the binary docs)",
        args.table
    );
    println!(
        "  clients: {}  hands/client: {}  events/commit: {}",
        args.clients, args.hands, args.events_per_commit
    );
    println!(
        "  hands completed: {} / {} (failed: {})",
        merged.hands_completed,
        merged.hands_completed + merged.hands_failed,
        merged.hands_failed
    );
    println!(
        "  commit attempts: {} (conflicts: {}, unavailable: {})",
        merged.commit_calls, merged.conflicts, merged.unavailable
    );
    println!("  elapsed: {:.2}s", elapsed.as_secs_f64());
    println!(
        "  commit latency (ms): p50 {:.1}  p95 {:.1}  p99 {:.1}  mean {:.1}  max {:.1}",
        ms(percentile(&merged.commit_latencies, 50.0)),
        ms(percentile(&merged.commit_latencies, 95.0)),
        ms(percentile(&merged.commit_latencies, 99.0)),
        ms(mean(&merged.commit_latencies)),
        ms(merged.commit_latencies.last().copied().unwrap_or_default()),
    );
    println!(
        "  hand latency (ms):   p50 {:.1}  p95 {:.1}  p99 {:.1}  mean {:.1}  max {:.1}",
        ms(percentile(&merged.hand_latencies, 50.0)),
        ms(percentile(&merged.hand_latencies, 95.0)),
        ms(percentile(&merged.hand_latencies, 99.0)),
        ms(mean(&merged.hand_latencies)),
        ms(merged.hand_latencies.last().copied().unwrap_or_default()),
    );
    println!(
        "  reads/hand: {:.2} (total {} on completed hands; {} on failed hands)",
        reads_per_hand, merged.reads, merged.failed_reads
    );
    println!(
        "  writes/hand: {:.2} (total {})",
        writes_per_hand, merged.writes
    );
    println!(
        "{}",
        contention_json_line(&args, emulator, &merged, elapsed)
    );
    if merged.hands_failed == 0 && merged.unavailable == 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::{
        Args, ClientStats, contention_json_line, looks_like_staging_or_test, mean, percentile,
        project_allowed,
    };

    fn ms_vec(values: &[u64]) -> Vec<Duration> {
        values.iter().map(|v| Duration::from_millis(*v)).collect()
    }

    #[test]
    fn record_commit_call_counts_every_attempt() {
        // One call per outcome (success, conflict, unavailable): all
        // three are commit calls, so all three latencies are recorded
        // and the summary cannot silently cover only the winners.
        let mut stats = ClientStats::default();
        for latency in ms_vec(&[10, 30, 20]) {
            stats.record_commit_call(latency);
        }
        assert_eq!(stats.commit_calls, 3);
        assert_eq!(stats.commit_latencies, ms_vec(&[10, 30, 20]));
        let mut sorted = stats.commit_latencies.clone();
        sorted.sort_unstable();
        assert_eq!(percentile(&sorted, 95.0), Duration::from_millis(30));
        assert_eq!(mean(&sorted), Duration::from_millis(20));
    }

    #[test]
    fn percentile_uses_nearest_rank() {
        let sorted = ms_vec(&[10, 20, 30, 40]);
        assert_eq!(percentile(&sorted, 50.0), Duration::from_millis(20));
        assert_eq!(percentile(&sorted, 95.0), Duration::from_millis(40));
        assert_eq!(percentile(&sorted, 99.0), Duration::from_millis(40));
        assert_eq!(percentile(&sorted, 100.0), Duration::from_millis(40));
        assert_eq!(percentile(&ms_vec(&[7]), 95.0), Duration::from_millis(7));
        assert_eq!(percentile(&[], 95.0), Duration::ZERO);
    }

    #[test]
    fn mean_averages_and_handles_empty() {
        assert_eq!(mean(&ms_vec(&[10, 20, 30, 40])), Duration::from_millis(25));
        assert_eq!(mean(&[]), Duration::ZERO);
    }

    #[test]
    fn contention_json_line_carries_the_report_numbers() {
        let args = Args {
            project: "dekki-staging".to_owned(),
            clients: 2,
            hands: 2,
            events_per_commit: 1,
            table: "contention-test".to_owned(),
            max_attempts: 32,
            allow_non_staging_project: false,
        };
        let stats = ClientStats {
            hands_completed: 4,
            hands_failed: 0,
            commit_calls: 5,
            conflicts: 1,
            unavailable: 0,
            reads: 10,
            writes: 12,
            failed_reads: 0,
            commit_latencies: ms_vec(&[10, 20, 30, 40]),
            hand_latencies: ms_vec(&[20, 40, 60, 80]),
        };
        let line = contention_json_line(&args, false, &stats, Duration::from_millis(1500));
        let json: serde_json::Value =
            serde_json::from_str(line.strip_prefix("DEKKI_CONTENTION_JSON ").unwrap()).unwrap();
        assert_eq!(json["project"], "dekki-staging");
        assert_eq!(json["table"], "contention-test");
        assert_eq!(json["emulator"], false);
        assert_eq!(json["clients"], 2);
        assert_eq!(json["hands_completed"], 4);
        assert_eq!(json["commit_attempts"], 5);
        assert_eq!(json["conflicts"], 1);
        assert_eq!(json["elapsed_s"], 1.5);
        assert_eq!(json["commit_latency_ms"]["p50"], 20.0);
        assert_eq!(json["commit_latency_ms"]["p95"], 40.0);
        assert_eq!(json["commit_latency_ms"]["mean"], 25.0);
        assert_eq!(json["commit_latency_ms"]["max"], 40.0);
        assert_eq!(json["hand_latency_ms"]["p95"], 80.0);
        assert_eq!(json["reads_per_hand"], 2.5);
        assert_eq!(json["writes_per_hand"], 3.0);
        assert_eq!(json["reads_total"], 10);
        assert_eq!(json["writes_total"], 12);
    }

    #[test]
    fn contention_json_line_with_no_completed_hands_is_zeroed() {
        let args = Args {
            project: "dekki-test".to_owned(),
            clients: 1,
            hands: 1,
            events_per_commit: 1,
            table: "contention-test".to_owned(),
            max_attempts: 32,
            allow_non_staging_project: false,
        };
        let line = contention_json_line(&args, true, &ClientStats::default(), Duration::ZERO);
        let json: serde_json::Value =
            serde_json::from_str(line.strip_prefix("DEKKI_CONTENTION_JSON ").unwrap()).unwrap();
        assert_eq!(json["emulator"], true);
        assert_eq!(json["commit_latency_ms"]["p95"], 0.0);
        assert_eq!(json["reads_per_hand"], 0.0);
        assert_eq!(json["writes_per_hand"], 0.0);
    }

    #[test]
    fn staging_and_test_projects_pass() {
        for project in [
            "dekki-staging",
            "dekki-test",
            "staging",
            "test",
            "staging-123",
            "my-test-project",
            "DEKKI-STAGING",
        ] {
            assert!(looks_like_staging_or_test(project), "{project}");
        }
    }

    #[test]
    fn production_like_projects_do_not_pass() {
        for project in [
            "dekki-prod",
            "dekki",
            "production",
            "contest",
            "latest",
            "stagington",
            "test123",
            "",
        ] {
            assert!(!looks_like_staging_or_test(project), "{project}");
        }
    }

    #[test]
    fn emulator_and_override_bypass_the_guard() {
        assert!(project_allowed("dekki-prod", true, false));
        assert!(project_allowed("dekki-prod", false, true));
        assert!(project_allowed("dekki-staging", false, false));
        assert!(!project_allowed("dekki-prod", false, false));
    }
}
