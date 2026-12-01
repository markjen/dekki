#![cfg(feature = "testgame")]
//! Deal and replay throughput for the scripted mini-game (#64, #109).
//!
//! Two measurements over the scripted mini-game:
//!
//! * `deal`: calls `TestGame::deal` directly — shuffle the eight-card deck
//!   and draw one card per seat — per hand, in nanoseconds.
//! * `replay`: from a post-deal snapshot, replay the recorded actions
//!   (reveal, reveal, settle) through the `GameFlow<TestGame>` flow back to
//!   the settled state, per hand, in nanoseconds. One replay per sample is
//!   checked against the live hand: snapshot + replay must equal the live
//!   settled state exactly (`snapshot_equals_replay` in
//!   `crates/table/tests/flow.rs`).
//!
//! Both run repeated samples and report the median, as
//! `docs/development.md#performance` requires. A full run
//! (`DEKKI_BENCH=1`) takes 7 samples; without it the benches run a small
//! smoke workload so `cargo test --all-targets` stays fast. Results are
//! printed as `DEKKI_BENCH_JSON` lines for the CI comparison job in
//! `.github/workflows/bench.yml`.

use std::collections::BTreeMap;
use std::env;
use std::hint::black_box;
use std::time::Instant;

use dekki_rules_core::{DeterministicEntropy, GameModule, Seat};
use dekki_table::flow::{FlowAction as Action, FlowPhase, GameFlow, MAX_SEATS};
use dekki_table::testgame::{Action as GameAction, Config, TestGame, winner};

const MODULE: TestGame = TestGame;

/// Full measurement when `DEKKI_BENCH=1`; a small smoke workload otherwise.
fn full_run() -> bool {
    env::var_os("DEKKI_BENCH").is_some_and(|value| value == "1")
}

fn sample_count() -> usize {
    if full_run() { 7 } else { 1 }
}

/// Median of `samples` (odd counts only, so this is the middle element).
fn median_ns(samples: &mut [u128]) -> u128 {
    samples.sort_unstable();
    samples[samples.len() / 2]
}

/// One machine-readable result line for the CI comparison job.
fn emit(bench: &str, metric: &str, median: u128, workload: &str, samples: usize) {
    println!(
        "DEKKI_BENCH_JSON {{\"bench\":\"{bench}\",\"metric\":\"{metric}\",\"kind\":\"timing\",\"gate\":\"warn\",\"unit\":\"ns/hand\",\"median\":{median},\"workload\":\"{workload}\",\"samples\":{samples}}}"
    );
}

fn stacks() -> BTreeMap<Seat, u64> {
    [(Seat(1), 100), (Seat(2), 100)].into_iter().collect()
}

fn new_flow() -> GameFlow<TestGame> {
    GameFlow::new(Config, [0; MAX_SEATS])
}

fn start_hand(
    state: &GameFlow<TestGame>,
    entropy: &mut DeterministicEntropy,
) -> GameFlow<TestGame> {
    state
        .apply(
            &MODULE,
            Action::StartHand {
                seat_count: 2,
                starting_stacks: stacks(),
            },
            entropy,
        )
        .expect("StartHand")
        .state
}

fn deal(state: &GameFlow<TestGame>, entropy: &mut DeterministicEntropy) -> GameFlow<TestGame> {
    state
        .apply(&MODULE, Action::Deal, entropy)
        .expect("Deal")
        .state
}

fn reveal(
    state: &GameFlow<TestGame>,
    seat: Seat,
    entropy: &mut DeterministicEntropy,
) -> GameFlow<TestGame> {
    state
        .apply(
            &MODULE,
            Action::Game {
                seat,
                action: GameAction::Reveal,
            },
            entropy,
        )
        .expect("Reveal")
        .state
}

/// Play one full scripted hand from the lobby; returns the settled state.
fn play_hand(seed: u64) -> GameFlow<TestGame> {
    let mut entropy = DeterministicEntropy::new(seed);
    let mut state = start_hand(&new_flow(), &mut entropy);
    state = deal(&state, &mut entropy);
    assert_eq!(state.phase(), FlowPhase::Playing);
    for seat in [Seat(1), Seat(2)] {
        state = reveal(&state, seat, &mut entropy);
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
fn deal_throughput() {
    let deals_per_sample: u64 = if full_run() { 2_000 } else { 8 };
    let n_samples = sample_count();
    let mut per_deal_ns = Vec::with_capacity(n_samples);
    for sample in 0..n_samples {
        let start = Instant::now();
        for i in 0..deals_per_sample {
            // A fresh seed per deal, so every deal shuffles a new deck.
            let seed = 0xDEA1_0000_0000_0000 ^ ((sample as u64) << 32) ^ i;
            let mut entropy = DeterministicEntropy::new(seed);
            let dealt = MODULE
                .deal(&Config, 2, &mut entropy)
                .expect("two-seat deal");
            black_box(&dealt);
        }
        per_deal_ns.push(start.elapsed().as_nanos() / u128::from(deals_per_sample));
    }
    let median = median_ns(&mut per_deal_ns);
    emit(
        "deal_replay",
        "deal",
        median,
        &format!("{deals_per_sample} deals/sample"),
        n_samples,
    );
    println!("deal: median {median} ns/hand over {n_samples} samples");
}

#[test]
fn replay_throughput() {
    let replays_per_sample: u64 = if full_run() { 2_000 } else { 8 };
    let n_samples = sample_count();
    let mut per_replay_ns = Vec::with_capacity(n_samples);
    for sample in 0..n_samples {
        let seed = 0x5EED_0000_0000_0000 ^ (sample as u64);
        // The live hand, and the post-deal snapshot it is replayed from.
        let mut entropy = DeterministicEntropy::new(seed);
        let mut snapshot = start_hand(&new_flow(), &mut entropy);
        snapshot = deal(&snapshot, &mut entropy);
        // The winner comes from playing the snapshot once, untimed.
        let mut probe = snapshot.clone();
        let mut probe_entropy = DeterministicEntropy::new(seed);
        for seat in [Seat(1), Seat(2)] {
            probe = reveal(&probe, seat, &mut probe_entropy);
        }
        let game_state = probe
            .hand()
            .expect("a hand is pinned")
            .game_state()
            .expect("the hand is dealt");
        let won = winner(game_state).expect("both cards are revealed");
        let live_settled = probe
            .apply(&MODULE, Action::Settle { winner: won }, &mut probe_entropy)
            .expect("Settle")
            .state;
        assert_eq!(
            live_settled,
            play_hand(seed),
            "the probe plays the live hand"
        );

        let start = Instant::now();
        for _ in 0..replays_per_sample {
            let mut replay_entropy = DeterministicEntropy::new(seed);
            let mut state = snapshot.clone();
            for seat in [Seat(1), Seat(2)] {
                state = reveal(&state, seat, &mut replay_entropy);
            }
            state = state
                .apply(&MODULE, Action::Settle { winner: won }, &mut replay_entropy)
                .expect("Settle")
                .state;
            black_box(&state);
        }
        per_replay_ns.push(start.elapsed().as_nanos() / u128::from(replays_per_sample));

        // One checked replay per sample: snapshot + replay ≡ the live hand.
        let mut check_entropy = DeterministicEntropy::new(seed);
        let mut state = snapshot.clone();
        for seat in [Seat(1), Seat(2)] {
            state = reveal(&state, seat, &mut check_entropy);
        }
        let replayed = state
            .apply(&MODULE, Action::Settle { winner: won }, &mut check_entropy)
            .expect("Settle")
            .state;
        assert_eq!(replayed, live_settled, "snapshot + replay ≡ the live hand");
    }
    let median = median_ns(&mut per_replay_ns);
    emit(
        "deal_replay",
        "replay",
        median,
        &format!("{replays_per_sample} replays/sample"),
        n_samples,
    );
    println!("replay: median {median} ns/hand over {n_samples} samples");
}
