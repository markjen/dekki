#![cfg(feature = "testgame")]
//! Allocations per scripted mini-game hand (#64, #109).
//!
//! Plays full mini-game hands through `GameFlow<TestGame>` (start, deal,
//! reveal, reveal, settle) under the instrumented system allocator and
//! reports the median heap allocations, bytes allocated, and reallocations
//! per hand.
//!
//! The counting allocator cannot live in this file: the workspace forbids
//! `unsafe_code`, and a `GlobalAlloc` implementation needs `unsafe impl`
//! (an `allow` cannot override a `forbid`). The `stats_alloc` dev-dependency
//! carries the `unsafe impl` instead; this file only reads its counters.
//!
//! The counts are exact for the scripted hand — the flow is deterministic
//! (seeded entropy, `BTreeMap` stacks) — so the bench also checks that every
//! sample agrees, and CI warns on any increase over the base revision
//! (`docs/development.md#performance`). Runs must be serial
//! (`--test-threads=1`): the counters are process-global, so a concurrent
//! test would pollute them. A full run (`DEKKI_BENCH=1`) takes 7 samples;
//! without it the bench runs a small smoke workload so
//! `cargo test --all-targets` stays fast. Results are printed as
//! `DEKKI_BENCH_JSON` lines for the CI comparison job in
//! `.github/workflows/bench.yml`.

use std::alloc::System;
use std::collections::BTreeMap;
use std::env;
use std::hint::black_box;
use std::time::Instant;

use dekki_rules_core::{DeterministicEntropy, Seat};
use dekki_table::flow::{FlowAction as Action, GameFlow, MAX_SEATS};
use dekki_table::testgame::{Action as GameAction, Config, TestGame, winner};
use stats_alloc::{INSTRUMENTED_SYSTEM, Region, StatsAlloc};

#[global_allocator]
static GLOBAL: &StatsAlloc<System> = &INSTRUMENTED_SYSTEM;

const MODULE: TestGame = TestGame;

/// Full measurement when `DEKKI_BENCH=1`; a small smoke workload otherwise.
fn full_run() -> bool {
    env::var_os("DEKKI_BENCH").is_some_and(|value| value == "1")
}

fn sample_count() -> usize {
    if full_run() { 7 } else { 1 }
}

fn hands_per_sample() -> usize {
    if full_run() { 200 } else { 4 }
}

/// Median of `samples` (odd counts only, so this is the middle element).
fn median_u64(samples: &mut [u64]) -> u64 {
    samples.sort_unstable();
    samples[samples.len() / 2]
}

/// One machine-readable result line for the CI comparison job.
fn emit_count(metric: &str, value: u64, unit: &str, workload: &str, samples: usize) {
    println!(
        "DEKKI_BENCH_JSON {{\"bench\":\"allocations\",\"metric\":\"{metric}\",\"kind\":\"count\",\"gate\":\"warn\",\"unit\":\"{unit}\",\"median\":{value},\"workload\":\"{workload}\",\"samples\":{samples}}}"
    );
}

fn stacks() -> BTreeMap<Seat, u64> {
    [(Seat(1), 100), (Seat(2), 100)].into_iter().collect()
}

/// Play one full scripted hand from the lobby; returns the settled state.
fn play_hand(seed: u64) -> GameFlow<TestGame> {
    let mut entropy = DeterministicEntropy::new(seed);
    let mut state = GameFlow::new(Config, [0; MAX_SEATS]);
    state = state
        .apply(
            &MODULE,
            Action::StartHand {
                seat_count: 2,
                starting_stacks: stacks(),
            },
            &mut entropy,
        )
        .expect("StartHand")
        .state;
    state = state
        .apply(&MODULE, Action::Deal, &mut entropy)
        .expect("Deal")
        .state;
    for seat in [Seat(1), Seat(2)] {
        state = state
            .apply(
                &MODULE,
                Action::Game {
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
    let won = winner(game_state).expect("both cards are revealed");
    state
        .apply(&MODULE, Action::Settle { winner: won }, &mut entropy)
        .expect("Settle")
        .state
}

#[test]
fn allocations_per_hand() {
    let n_samples = sample_count();
    let hands = hands_per_sample();
    let mut allocs = Vec::with_capacity(n_samples);
    let mut bytes = Vec::with_capacity(n_samples);
    let mut reallocs = Vec::with_capacity(n_samples);
    let mut per_hand_ns = Vec::with_capacity(n_samples);

    for sample in 0..n_samples {
        let start = Instant::now();
        let region = Region::new(GLOBAL);
        let mut settled = 0u64;
        for hand in 0..hands {
            let seed = 0xA110_C000_0000_0000 ^ ((sample as u64) << 32) ^ (hand as u64);
            let state = play_hand(seed);
            settled += u64::from(state.scores().iter().sum::<u32>());
            black_box(&state);
        }
        let stats = region.change();
        let elapsed = start.elapsed();
        assert_eq!(settled, hands as u64, "every hand settles one point");
        // Reallocations are counted separately from allocations, so the
        // per-hand figures divide each counter by the hands played.
        allocs.push(stats.allocations as u64 / hands as u64);
        bytes.push(stats.bytes_allocated as u64 / hands as u64);
        reallocs.push(stats.reallocations as u64 / hands as u64);
        per_hand_ns.push(elapsed.as_nanos() / hands as u128);
    }

    let median_allocs = median_u64(&mut allocs);
    let median_bytes = median_u64(&mut bytes);
    let median_reallocs = median_u64(&mut reallocs);
    // The scripted hand is deterministic, so every sample must agree
    // exactly; a spread would mean the measurement is polluted.
    assert_eq!(
        (
            *allocs.iter().min().expect("a sample ran"),
            *allocs.iter().max().expect("a sample ran")
        ),
        (median_allocs, median_allocs),
        "allocations per hand are identical across samples"
    );
    assert_eq!(
        (
            *bytes.iter().min().expect("a sample ran"),
            *bytes.iter().max().expect("a sample ran")
        ),
        (median_bytes, median_bytes),
        "bytes per hand are identical across samples"
    );

    let workload = format!("{hands} hands/sample");
    emit_count(
        "allocations_per_hand",
        median_allocs,
        "allocs/hand",
        &workload,
        n_samples,
    );
    emit_count(
        "bytes_allocated_per_hand",
        median_bytes,
        "bytes/hand",
        &workload,
        n_samples,
    );
    emit_count(
        "reallocations_per_hand",
        median_reallocs,
        "reallocs/hand",
        &workload,
        n_samples,
    );
    per_hand_ns.sort_unstable();
    let median_ns = per_hand_ns[per_hand_ns.len() / 2];
    println!(
        "allocations: median {median_allocs} allocs, {median_bytes} bytes, {median_reallocs} reallocs per hand ({median_ns} ns/hand) over {n_samples} samples"
    );
}
