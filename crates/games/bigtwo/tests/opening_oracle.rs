//! Opening-done accessor oracle for the Big Two module.
//!
//! `opening_done` is persisted in every [`BigTwoState`], and every
//! other state field has a public accessor — but the flag itself had
//! none: outside the crate a caller could only see the derived
//! [`BigTwoState::opening_card_required`], which is false under
//! [`OpeningRule::PreviousWinnerLeads`] both before and after the
//! opening play, so the two could not be told apart.
//! [`BigTwoState::opening_done`] closes that gap, mirroring the
//! `phase()` accessor pinned by the phase oracle. This oracle pins
//! the accessor's contract:
//!
//! * along genuinely played hands under every opening rule and both
//!   endings, `opening_done()` is false exactly until the first
//!   play, true from that play on (monotone, one transition per
//!   hand), and the first play under
//!   [`OpeningRule::ThreeOfDiamonds`] contains the opening card;
//! * `opening_card_required` — on the state and in every view — is
//!   exactly `!opening_done()` under `ThreeOfDiamonds` and always
//!   false under `PreviousWinnerLeads`, genuine or restored;
//! * on restored states whose stored flag diverges from the layout
//!   — shapes no legal hand produces — `opening_done()` reports the
//!   stored flag verbatim.

use dekki_game_bigtwo::{Action, BigTwo, BigTwoConfig, BigTwoState, OpeningRule, opening_card};
use dekki_rules_core::{DeterministicEntropy, GameModule, HandCards, Seat};
use serde_json::Value;

const SEATS: [Seat; 4] = [Seat(1), Seat(2), Seat(3), Seat(4)];

fn deal(config: &BigTwoConfig, seed: u64) -> (BigTwoState, HandCards) {
    let dealt = BigTwo
        .deal(config, 4, &mut DeterministicEntropy::new(seed))
        .expect("deal");
    (dealt.transition.state, dealt.transition.cards)
}

/// The derived-requirement contract every state, genuine or
/// restored, must meet: `opening_card_required`, on the state and
/// in every view, follows the stored flag and the opening rule.
fn assert_requirement_agreement(state: &BigTwoState, cards: &HandCards, context: &str) {
    let expected = !state.opening_done() && matches!(state.opening(), OpeningRule::ThreeOfDiamonds);
    assert_eq!(
        state.opening_card_required(),
        expected,
        "{context}: opening_card_required disagrees with opening_done {} under {:?}",
        state.opening_done(),
        state.opening()
    );
    for viewer in SEATS {
        assert_eq!(
            state.view(cards, viewer).opening_card_required,
            expected,
            "{context}: view opening_card_required for {viewer:?} disagrees"
        );
    }
}

#[test]
fn opening_done_tracks_first_play_over_played_hands() {
    let mut pre_opening_steps = 0usize;
    let mut post_opening_steps = 0usize;
    let mut transitions = 0usize;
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
                let mut plays_made = 0usize;
                let mut steps = 0usize;
                loop {
                    let context = format!("{config:?} seed {seed} step {steps}");
                    assert_requirement_agreement(&state, &cards, &context);
                    assert_eq!(
                        state.opening_done(),
                        plays_made > 0,
                        "{context}: opening_done disagrees with {plays_made} plays made"
                    );
                    if state.opening_done() {
                        post_opening_steps += 1;
                    } else {
                        pre_opening_steps += 1;
                        assert_eq!(plays_made, 0, "{context}: play made before opening");
                        assert!(
                            state.current_play().is_empty(),
                            "{context}: table not empty"
                        );
                        assert_eq!(
                            state.current_owner(),
                            None,
                            "{context}: owner before opening"
                        );
                        assert!(
                            state.finish_order().is_empty(),
                            "{context}: finisher pre-opening"
                        );
                    }
                    if state.is_complete() {
                        assert!(state.opening_done(), "{context}: complete before opening");
                        break;
                    }
                    let turn = state.turn();
                    let action = BigTwo
                        .automatic_action(&state, &cards, turn)
                        .expect("the seat to act always has a fallback");
                    if plays_made == 0 {
                        // The opening action is a play — a fresh lead
                        // cannot pass — and under ThreeOfDiamonds it
                        // must contain the opening card.
                        let Action::Play(played) = &action else {
                            panic!("{context}: opening action is not a play: {action:?}");
                        };
                        if matches!(opening, OpeningRule::ThreeOfDiamonds) {
                            assert!(
                                played.contains(&opening_card()),
                                "{context}: opening play {played:?} lacks the opening card"
                            );
                        }
                    }
                    let was_done = state.opening_done();
                    let next = BigTwo
                        .apply(&state, &cards, turn, &action)
                        .expect("the fallback is legal");
                    if matches!(action, Action::Play(_)) {
                        plays_made += 1;
                    }
                    state = next.state;
                    cards = next.cards;
                    if !was_done && state.opening_done() {
                        transitions += 1;
                    }
                    assert!(
                        !was_done || state.opening_done(),
                        "{context}: opening_done went true to false"
                    );
                    steps += 1;
                    assert!(steps <= 500, "{context}: hand did not finish");
                }
            }
        }
    }
    // One pre-opening step and one transition per hand: 2 openings
    // x 2 endings x 8 seeds.
    assert_eq!(pre_opening_steps, 32, "pre-opening steps exercised");
    assert_eq!(transitions, 32, "opening transitions exercised");
    assert!(post_opening_steps > 0, "post-opening steps exercised");
}

/// A restored copy of `state` with only its stored opening flag
/// replaced, as a payload no legal hand could have produced would
/// carry it.
fn with_opening_done(state: &BigTwoState, opening_done: bool) -> BigTwoState {
    let mut payload: Value = serde_json::to_value(state).expect("serialize state");
    payload["opening_done"] = Value::Bool(opening_done);
    serde_json::from_value(payload).expect("restore mutated state")
}

#[test]
fn opening_done_reports_the_stored_flag_on_restored_divergence() {
    // ThreeOfDiamonds, opening layout, flag flipped on: the
    // accessor reports it verbatim and the 3♦ requirement lifts
    // even though no card has been played.
    let config = BigTwoConfig::default();
    let (dealt, cards) = deal(&config, 7);
    assert!(!dealt.opening_done());
    assert!(dealt.opening_card_required());
    let bogus_done = with_opening_done(&dealt, true);
    assert!(bogus_done.opening_done());
    assert!(!bogus_done.opening_card_required());
    assert_requirement_agreement(&bogus_done, &cards, "bogus opening_done on deal");

    // Play the same hand out, then flip the flag off on the
    // completed state: verbatim again, and the derived requirement
    // follows the stored flag even in the Done phase.
    let (mut state, mut cards) = (dealt.clone(), cards.clone());
    while !state.is_complete() {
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
    assert!(state.opening_done());
    let bogus_not_done = with_opening_done(&state, false);
    assert!(!bogus_not_done.opening_done());
    assert!(bogus_not_done.is_complete());
    assert!(bogus_not_done.opening_card_required());
    assert_requirement_agreement(&bogus_not_done, &cards, "bogus opening_done on completion");

    // PreviousWinnerLeads: the requirement is false on both sides
    // of the opening play — exactly the gap the accessor closes —
    // while the accessor itself distinguishes them, genuine and
    // restored alike.
    let config = BigTwoConfig {
        opening: OpeningRule::PreviousWinnerLeads(Seat(2)),
        three_diamonds_every_hand: false,
        stop_on_first_out: false,
    };
    let (dealt, cards) = deal(&config, 7);
    assert!(!dealt.opening_done());
    assert!(!dealt.opening_card_required());
    assert_requirement_agreement(&dealt, &cards, "previous-winner deal");
    let flipped = with_opening_done(&dealt, true);
    assert!(flipped.opening_done());
    assert!(!flipped.opening_card_required());
    assert_requirement_agreement(&flipped, &cards, "previous-winner flipped");

    // Controls: the unmutated states keep their genuine flags, so
    // the divergences above cannot pass vacuously.
    assert_eq!(with_opening_done(&dealt, false), dealt);
    assert_eq!(with_opening_done(&state, true), state);
}
