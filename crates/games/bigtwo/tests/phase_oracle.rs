//! Phase-accessor oracle for the Big Two module.
//!
//! [`Phase`] is exported and persisted in every [`BigTwoState`], and
//! every other state field has a public accessor — but the phase
//! itself had none: outside the crate a caller could only infer it
//! from [`BigTwoState::is_complete`], a boolean that cannot name the
//! phase a restored state actually carries. [`BigTwoState::phase`]
//! closes that gap, mirroring the `HAND_SIZE` export pinned by the
//! identity oracle. This oracle pins the accessor's contract:
//!
//! * along genuinely played hands under every opening rule and both
//!   endings, `phase()` is `Playing` exactly while the hand is
//!   incomplete and `Done` exactly at completion, agreeing with
//!   `is_complete`, the view's `hand_complete`, the finishing
//!   order's fullness, and whether `hand_result` names a result;
//! * on restored states whose stored phase and finishing order
//!   diverge — shapes no legal hand produces — `phase()` reports
//!   the stored phase verbatim and `is_complete` follows the phase,
//!   not the finishing order, while `hand_result` still refuses a
//!   completion no legal hand could have produced.

use dekki_game_bigtwo::{BigTwo, BigTwoConfig, BigTwoState, OpeningRule, Phase, hand_result};
use dekki_rules_core::{DeterministicEntropy, GameModule, HandCards, Seat};
use serde_json::Value;

const SEATS: [Seat; 4] = [Seat(1), Seat(2), Seat(3), Seat(4)];

fn deal(config: &BigTwoConfig, seed: u64) -> (BigTwoState, HandCards) {
    let dealt = BigTwo
        .deal(config, 4, &mut DeterministicEntropy::new(seed))
        .expect("deal");
    (dealt.transition.state, dealt.transition.cards)
}

/// The phase contract every state, genuine or restored, must meet:
/// `is_complete` and the view's `hand_complete` follow the stored
/// phase, for every viewer.
fn assert_phase_agreement(state: &BigTwoState, cards: &HandCards, context: &str) {
    assert_eq!(
        state.is_complete(),
        state.phase() == Phase::Done,
        "{context}: is_complete disagrees with phase {:?}",
        state.phase()
    );
    assert_eq!(
        BigTwo.is_complete(state),
        state.phase() == Phase::Done,
        "{context}: module is_complete disagrees with phase {:?}",
        state.phase()
    );
    for viewer in SEATS {
        assert_eq!(
            state.view(cards, viewer).hand_complete,
            state.phase() == Phase::Done,
            "{context}: view hand_complete for {viewer:?} disagrees with phase {:?}",
            state.phase()
        );
    }
}

#[test]
fn phase_tracks_completion_over_played_hands() {
    let mut playing_steps = 0usize;
    let mut done_steps = 0usize;
    for opening in [
        OpeningRule::ThreeOfDiamonds,
        OpeningRule::PreviousWinnerLeads(Seat(2)),
    ] {
        for stop_on_first_out in [false, true] {
            let config = BigTwoConfig {
                opening,
                three_diamonds_every_hand: false,
                stop_on_first_out,
            };
            for seed in 0..8u64 {
                let (mut state, mut cards) = deal(&config, seed);
                let mut steps = 0usize;
                loop {
                    let context = format!("{config:?} seed {seed} step {steps}");
                    assert_phase_agreement(&state, &cards, &context);
                    match state.phase() {
                        Phase::Playing => {
                            playing_steps += 1;
                            assert!(
                                state.finish_order().len() < SEATS.len(),
                                "{context}: Playing with a full finishing order"
                            );
                            assert_eq!(
                                hand_result(&state, &cards),
                                None,
                                "{context}: result named while Playing"
                            );
                        }
                        Phase::Done => {
                            done_steps += 1;
                            assert_eq!(
                                state.finish_order().len(),
                                SEATS.len(),
                                "{context}: Done without a full finishing order"
                            );
                            assert!(
                                hand_result(&state, &cards).is_some(),
                                "{context}: genuine completion names no result"
                            );
                            break;
                        }
                    }
                    let turn = state.turn();
                    let action = BigTwo
                        .automatic_action(&state, &cards, turn)
                        .expect("the seat to act always has a fallback");
                    let next = BigTwo
                        .apply(&state, &cards, turn, &action)
                        .expect("the fallback is legal");
                    state = next.state;
                    cards = next.cards;
                    steps += 1;
                    assert!(steps <= 500, "{context}: hand did not finish");
                }
            }
        }
    }
    assert!(playing_steps > 0, "Playing steps exercised");
    assert!(done_steps > 0, "Done steps exercised");
}

/// A restored copy of `state` with only its stored phase replaced,
/// as a payload no legal hand could have produced would carry it.
fn with_phase(state: &BigTwoState, phase: &str) -> BigTwoState {
    let mut payload: Value = serde_json::to_value(state).expect("serialize state");
    payload["phase"] = Value::String(phase.to_string());
    serde_json::from_value(payload).expect("restore mutated state")
}

#[test]
fn phase_reports_the_stored_phase_on_restored_divergence() {
    let config = BigTwoConfig::default();
    let (playing, cards) = deal(&config, 7);
    assert_eq!(playing.phase(), Phase::Playing);

    // Play the same hand out to a genuine completion.
    let (mut state, mut cards) = (playing.clone(), cards.clone());
    while state.phase() == Phase::Playing {
        let turn = state.turn();
        let action = BigTwo
            .automatic_action(&state, &cards, turn)
            .expect("the seat to act always has a fallback");
        let next = BigTwo
            .apply(&state, &cards, turn, &action)
            .expect("the fallback is legal");
        state = next.state;
        cards = next.cards;
    }
    let done = state;
    assert_eq!(done.phase(), Phase::Done);
    assert_eq!(done.finish_order().len(), SEATS.len());
    assert!(hand_result(&done, &cards).is_some());

    // Done phase over the opening layout: the accessor and
    // is_complete follow the stored phase, but no result is named
    // for a completion no legal hand could have produced.
    let bogus_done = with_phase(&playing, "Done");
    assert_eq!(bogus_done.phase(), Phase::Done);
    assert!(bogus_done.finish_order().is_empty());
    assert_phase_agreement(&bogus_done, &cards, "bogus Done");
    assert_eq!(hand_result(&bogus_done, &cards), None);

    // Playing phase over a full finishing order: likewise verbatim,
    // and the full order alone names no result.
    let bogus_playing = with_phase(&done, "Playing");
    assert_eq!(bogus_playing.phase(), Phase::Playing);
    assert_eq!(bogus_playing.finish_order().len(), SEATS.len());
    assert_phase_agreement(&bogus_playing, &cards, "bogus Playing");
    assert_eq!(hand_result(&bogus_playing, &cards), None);

    // Controls: the unmutated states keep their genuine phases, so
    // the divergences above cannot pass vacuously.
    assert_eq!(with_phase(&playing, "Playing"), playing);
    assert_eq!(with_phase(&done, "Done"), done);
}
