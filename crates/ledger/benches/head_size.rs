//! Ledger head size across hands (#294).
//!
//! Plays 200 scripted hands through `Ledger` directly — two members funded
//! with 100 each; every hand both commit 2, member 0 takes the 4-chip pot,
//! then corrections restore both stacks to 100 — and records the JSON size
//! of the ledger (the head, as the Firestore adapter encodes it with
//! `serde_json::to_vec`) after hands 1 / 10 / 50 / 100 / 200. The head holds
//! no history, so the size stays flat: only the `hands` / `next_seq`
//! counters' digit widths move.
//!
//! This lives here, not in the `scripted-hand-store` suite: that suite
//! drives `GameFlow`, which contains no ledger, and `SessionState` is not
//! yet `Serialize` (the Firestore adapter is not wired to the service), so
//! the ledger — the unbounded part of the head — is measured directly.
//!
//! A hand-rolled `#[test]`, like the other suites: it runs under
//! `cargo test --release` and prints one `DEKKI_BENCH_JSON` line per
//! checkpoint for the CI comparison job in `.github/workflows/bench.yml`.
//! Sizes are warn-only: they warn above +20% over the base median and never
//! fail the job (see `docs/development.md#performance`).

use std::collections::BTreeMap;

use dekki_ledger::{AdjustKind, Ledger, Limits, RequestId};

const CHECKPOINTS: [u32; 5] = [1, 10, 50, 100, 200];

/// One machine-readable result line for the CI comparison job.
fn emit_size(hand: u32, bytes: u64) {
    println!(
        "DEKKI_BENCH_JSON {{\"bench\":\"ledger_head_size\",\"metric\":\"head_size_bytes_after_hand_{hand}\",\"kind\":\"size\",\"gate\":\"warn\",\"unit\":\"bytes\",\"median\":{bytes},\"workload\":\"200 hands\",\"samples\":1}}"
    );
}

#[test]
fn ledger_head_size() {
    let mut ledger: Ledger<u32, usize> = Ledger::new(77, Limits::default()).unwrap();
    ledger
        .adjust(0, 0, AdjustKind::Grant, 100, "buy-in")
        .unwrap();
    ledger
        .adjust(1, 1, AdjustKind::Grant, 100, "buy-in")
        .unwrap();
    let mut played = 0u32;
    let mut sizes = Vec::with_capacity(CHECKPOINTS.len());
    for checkpoint in CHECKPOINTS {
        for _ in played..checkpoint {
            ledger.begin_hand().unwrap();
            ledger.commit(0, 2, RequestId(1)).unwrap();
            ledger.commit(1, 2, RequestId(2)).unwrap();
            ledger.settle(&BTreeMap::from([(0, 4)])).unwrap();
            ledger
                .adjust(0, 0, AdjustKind::Correction, -2, "top-up")
                .unwrap();
            ledger
                .adjust(1, 1, AdjustKind::Correction, 2, "top-up")
                .unwrap();
        }
        played = checkpoint;
        assert_eq!((ledger.stack(0), ledger.stack(1)), (100, 100));
        assert!(ledger.is_conserved());
        let bytes = serde_json::to_vec(&ledger).unwrap().len() as u64;
        sizes.push(bytes);
        emit_size(checkpoint, bytes);
    }
    // Flat: only counter digit widths move — hand 100 to 200 is one byte
    // (`next_seq` 502 to 1002); hand 1 to 200 is nine.
    assert!(
        sizes[4].saturating_sub(sizes[3]) <= 4,
        "head grew from {} to {} bytes between hands 100 and 200: {sizes:?}",
        sizes[3],
        sizes[4]
    );
    assert!(
        sizes[4].saturating_sub(sizes[0]) <= 16,
        "head grew from {} to {} bytes over 200 hands: {sizes:?}",
        sizes[0],
        sizes[4]
    );
    println!(
        "ledger head size: {} bytes after hand 1, {} after hand 200",
        sizes[0], sizes[4]
    );
}
