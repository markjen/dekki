//! Seat-integration tests for the Hearts computer player (#1563):
//! the `computer_action` driver entry point and the view derived from
//! durable hand state alone.
//!
//! The service driver restarts from stored flow state, which retains
//! no event log, so `SeatView::from_hand` must rebuild the
//! completed-trick history from `State::taken`. The first test pins
//! that derivation against a caller-tracked history at every step of
//! seeded hands; the rest pin the driver contract the service relies
//! on: all-computer hands complete through `computer_action` alone,
//! a mixed table stops at the human seat, and repeat calls agree.

use dekki_game_hearts::{
    Action, Hearts, HeartsRules, Phase, SeatView, choose_action, computer_action,
};
use dekki_rules_core::{Card, DeterministicEntropy, GameModule, Seat};

const ALL_SEATS: [Seat; 4] = [Seat(1), Seat(2), Seat(3), Seat(4)];

/// Deal one hand and return its state and cards.
fn deal(seed: u64, hand_number: u32) -> (dekki_game_hearts::State, dekki_rules_core::HandCards) {
    let mut entropy = DeterministicEntropy::new(seed);
    let dealt = Hearts
        .deal_hand(
            &HeartsRules::default(),
            hand_number,
            [0; 4],
            4,
            &mut entropy,
        )
        .expect("deal");
    (dealt.transition.state, dealt.transition.cards)
}

#[test]
fn derived_view_matches_history_tracked_view_at_every_step() {
    // Every pass direction (hand numbers 1..=4), several seeds each.
    for hand_number in 1..=4u32 {
        for seed in 0..25u64 {
            let (mut state, mut cards) =
                deal(90_000 + seed * 7 + u64::from(hand_number), hand_number);
            // Every play this hand, in order; completed tricks are the
            // prefix before the current trick's plays.
            let mut history: Vec<(Seat, Card)> = Vec::new();
            for _step in 0..200 {
                if state.phase == Phase::Complete {
                    break;
                }
                let seat = state.turn;
                let completed = &history[..history.len() - state.trick.len()];
                let tracked = SeatView::from_state(&state, &cards, seat, completed);
                let derived = SeatView::from_hand(&state, &cards, seat);
                // Same played cards with the same players (order
                // across tricks won by different seats may differ).
                let mut tracked_played = tracked.played.clone();
                let mut derived_played = derived.played.clone();
                tracked_played.sort_by_key(|(seat, card)| (seat.0, *card));
                derived_played.sort_by_key(|(seat, card)| (seat.0, *card));
                assert_eq!(
                    derived_played, tracked_played,
                    "hand {hand_number} seed {seed}: derived played history"
                );
                // And therefore the same decision.
                let legal = Hearts.legal_actions(&state, &cards, seat);
                assert_eq!(
                    choose_action(&derived, &legal),
                    choose_action(&tracked, &legal),
                    "hand {hand_number} seed {seed}: derived view decides identically"
                );
                let action = choose_action(&tracked, &legal).expect("AI chooses");
                if let Action::Play(card) = action {
                    history.push((seat, card));
                }
                let next = Hearts
                    .apply(&state, &cards, seat, &action)
                    .expect("applies");
                state = next.state;
                cards = next.cards;
            }
            assert_eq!(state.phase, Phase::Complete, "hand completes");
        }
    }
}

#[test]
fn all_computer_hands_complete_through_computer_action() {
    for hand_number in 1..=4u32 {
        for seed in 0..50u64 {
            let (mut state, mut cards) =
                deal(95_000 + seed * 13 + u64::from(hand_number), hand_number);
            for _step in 0..200 {
                if state.phase == Phase::Complete {
                    break;
                }
                let (seat, action) =
                    computer_action(&state, &cards, &ALL_SEATS).expect("computer seat to act");
                assert_eq!(seat, state.turn);
                // Deterministic: the same state decides identically.
                assert_eq!(
                    computer_action(&state, &cards, &ALL_SEATS),
                    Some((seat, action.clone()))
                );
                assert!(
                    Hearts.legal_actions(&state, &cards, seat).contains(&action),
                    "computer action is legal: {action:?}"
                );
                let next = Hearts
                    .apply(&state, &cards, seat, &action)
                    .expect("applies");
                state = next.state;
                cards = next.cards;
            }
            assert_eq!(state.phase, Phase::Complete, "hand completes");
            assert!(state.hand_scores.is_some(), "completed hand is scored");
            // No computer move once the hand is over.
            assert_eq!(computer_action(&state, &cards, &ALL_SEATS), None);
        }
    }
}

#[test]
fn mixed_table_stops_at_the_human_seat() {
    // One human (seat 1), three computers. Whenever the human is to
    // act the driver must return None; the test then plays the first
    // legal action for the human, as a stand-in client would.
    for hand_number in 1..=4u32 {
        let (mut state, mut cards) = deal(97_000 + u64::from(hand_number), hand_number);
        let computers = [Seat(2), Seat(3), Seat(4)];
        let mut human_turns = 0;
        let mut computer_turns = 0;
        for _step in 0..200 {
            if state.phase == Phase::Complete {
                break;
            }
            match computer_action(&state, &cards, &computers) {
                Some((seat, action)) => {
                    assert_ne!(seat, Seat(1), "driver never moves for the human");
                    computer_turns += 1;
                    let next = Hearts
                        .apply(&state, &cards, seat, &action)
                        .expect("applies");
                    state = next.state;
                    cards = next.cards;
                }
                None => {
                    assert_eq!(state.turn, Seat(1), "driver stops only at the human");
                    human_turns += 1;
                    let legal = Hearts.legal_actions(&state, &cards, Seat(1));
                    let next = Hearts
                        .apply(&state, &cards, Seat(1), &legal[0])
                        .expect("human action applies");
                    state = next.state;
                    cards = next.cards;
                }
            }
        }
        assert_eq!(state.phase, Phase::Complete, "mixed hand completes");
        assert!(human_turns > 0 && computer_turns > 0, "both sides acted");
    }
    // No computer seats at all: the driver never moves.
    let (state, cards) = deal(97_100, 1);
    assert_eq!(computer_action(&state, &cards, &[]), None);
}
