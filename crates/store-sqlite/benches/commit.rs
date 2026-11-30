use std::error::Error;
use std::time::{Duration, Instant};

use dekki_store::contract::{Counter, Event, request};
use dekki_store::{Store, TableId};
use dekki_store_sqlite::SqliteStore;
use dekki_table::command::{Context, Decision, Head, process};
use rusqlite::{Connection, OpenFlags};

const SAMPLES: usize = 8;
const HANDS_PER_SAMPLE: usize = 32;
// Deal, first play, second play, settlement. The shared counter fixture
// emits one event at each step, as a deterministic storage workload.
const HAND_STEPS: [u8; 4] = [1, 1, 2, 1];

fn main() -> Result<(), Box<dyn Error>> {
    let directory = tempfile::tempdir()?;
    let table = TableId("benchmark-table".into());
    let mut durations = Vec::with_capacity(SAMPLES * HANDS_PER_SAMPLE * HAND_STEPS.len());
    let mut head_writes = 0;
    let mut event_writes = 0;
    let mut receipt_writes = 0;

    for sample in 0..SAMPLES {
        let path = directory.path().join(format!("sample-{sample}.sqlite"));
        let store = SqliteStore::<u64, Event, u8>::open(&path)?;
        let mut head = Head::new(0, 1);
        store.create(&table, head.clone())?;

        for principal in HAND_STEPS
            .into_iter()
            .cycle()
            .take(HANDS_PER_SAMPLE * HAND_STEPS.len())
        {
            let ctx = Context {
                now_ms: head.version,
                seed: [0; 32],
            };
            let request = request(principal, u128::from(head.version), 1, head.version);
            let Decision::Commit(commit) = process(&Counter, &head, None, &request, &ctx) else {
                return Err("benchmark fixture did not produce a commit".into());
            };
            let start = Instant::now();
            store.commit(&table, head.version, &commit)?;
            durations.push(start.elapsed());
            head = commit.head;
        }

        // No setup writes are timed. Count committed logical rows while the
        // sample database is still open, including any pages in its WAL.
        head_writes += store.head(&table)?.version;
        let check = Connection::open_with_flags(&path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        let (events, receipts): (i64, i64) = check.query_row(
            "SELECT (SELECT COUNT(*) FROM events), (SELECT COUNT(*) FROM receipts)",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )?;
        event_writes += u64::try_from(events)?;
        receipt_writes += u64::try_from(receipts)?;
    }

    let hands = (SAMPLES * HANDS_PER_SAMPLE) as u64;
    let expected_commits = hands * HAND_STEPS.len() as u64;
    assert_eq!(head_writes, expected_commits);
    assert_eq!(event_writes, expected_commits);
    assert_eq!(receipt_writes, expected_commits);
    durations.sort_unstable();
    println!(
        "SQLite {} WAL synchronous=FULL, {SAMPLES} samples, {HANDS_PER_SAMPLE} hands per sample",
        rusqlite::version()
    );
    println!("Timed commits: {}", durations.len());
    println!("Commit p50: {:.1} us", micros(percentile(&durations, 50)));
    println!("Commit p95: {:.1} us", micros(percentile(&durations, 95)));
    println!(
        "Logical row writes per scripted hand: {} head updates, {} events, {} receipts",
        head_writes / hands,
        event_writes / hands,
        receipt_writes / hands,
    );
    Ok(())
}

fn percentile(samples: &[Duration], percentage: usize) -> Duration {
    samples[(samples.len() * percentage).div_ceil(100) - 1]
}

fn micros(duration: Duration) -> f64 {
    duration.as_secs_f64() * 1_000_000.0
}
