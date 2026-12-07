//! Scoring rule vectors for the Euchre module: march, alone, and
//! euchred, driven through full hands so the points come from the
//! state machine, not from the pure function alone.
//!
//! The pure vectors live in `rules::tests`; here each vector is
//! reached by playing a hand, and the final points are checked
//! against `score_hand` for the same maker and trick count.

use dekki_game_euchre::rules::{match_winner, score_hand, team_of};
use dekki_game_euchre::{Action, Config, Euchre, Phase, State};
use dekki_rules_core::{DeterministicEntropy, GameModule, HandCards, Seat};

/// Play one hand, taking the first legal action each turn, and return
/// the final state. The driver sometimes goes alone so alone hands
/// occur.
fn play_hand(state: &State, cards: &HandCards, go_alone: bool) -> (State, HandCards) {
    let mut state = state.clone();
    let mut cards = cards.clone();
    for _ in 0..100 {
        if Euchre.is_complete(&state) {
            return (state, cards);
        }
        let seat = state.turn;
        let actions = Euchre.legal_actions(&state, &cards, seat);
        let action = if state.phase == Phase::DeclareAlone {
            // The first legal action here is GoAlone, so the alone
            // choice must be explicit, not positional.
            if go_alone {
                Action::GoAlone
            } else {
                Action::Pass
            }
        } else {
            actions[0]
        };
        let t = Euchre
            .apply(&state, &cards, seat, &action)
            .expect("legal action");
        state = t.state;
        cards = t.cards;
    }
    panic!("hand did not complete");
}

#[test]
fn full_hands_agree_with_the_scoring_table() {
    for seed in 0..40 {
        let mut entropy = DeterministicEntropy::new(seed);
        let dealt = Euchre
            .deal(&Config::default(), 4, &mut entropy)
            .expect("four-seat deal");
        let (state, _) = play_hand(
            &dealt.transition.state,
            &dealt.transition.cards,
            seed % 3 == 0,
        );
        if state.thrown_in {
            assert_eq!(state.points, None);
            continue;
        }
        let maker = state.maker.expect("a maker");
        let maker_tricks = state.tricks[team_of(maker).index()];
        let expected = score_hand(
            team_of(maker),
            maker_tricks,
            state.alone.is_some(),
            state.defender_alone.is_some(),
        );
        assert_eq!(state.points, Some(expected), "seed {seed}");
        // The points are one of the pinned vectors.
        let (one, two) = expected;
        assert!(
            (one, two) == (1, 0)
                || (one, two) == (0, 1)
                || (one, two) == (2, 0)
                || (one, two) == (0, 2)
                || (one, two) == (4, 0)
                || (one, two) == (0, 4),
            "unexpected vector {one}-{two}"
        );
    }
}

#[test]
fn every_scoring_vector_is_reached_by_real_play() {
    // March, march alone, make, and euchre must all occur across
    // driven hands; otherwise the vectors would be dead code.
    let mut seen = std::collections::BTreeSet::new();
    for seed in 0..400 {
        let mut entropy = DeterministicEntropy::new(seed);
        let dealt = Euchre
            .deal(&Config::default(), 4, &mut entropy)
            .expect("four-seat deal");
        let (state, _) = play_hand(
            &dealt.transition.state,
            &dealt.transition.cards,
            seed % 2 == 0,
        );
        if state.thrown_in {
            continue;
        }
        let maker = state.maker.expect("a maker");
        let maker_tricks = state.tricks[team_of(maker).index()];
        let alone = state.alone.is_some();
        seen.insert((maker_tricks, alone));
        if seen.contains(&(5, true))
            && seen.contains(&(5, false))
            && seen.contains(&(4, false))
            && seen.contains(&(3, false))
            && seen.contains(&(2, false))
            && seen.contains(&(0, false))
        {
            break;
        }
    }
    for wanted in [
        (5, true),
        (5, false),
        (4, false),
        (3, false),
        (2, false),
        (0, false),
    ] {
        assert!(
            seen.contains(&wanted),
            "never reached {wanted:?}; seen {seen:?}"
        );
    }
}

#[test]
fn match_winner_needs_the_target() {
    assert_eq!(match_winner([10, 9], 10), Some(team_of(Seat(1))));
    assert_eq!(match_winner([9, 10], 10), Some(team_of(Seat(2))));
    assert_eq!(match_winner([9, 9], 10), None);
    assert_eq!(match_winner([11, 3], 10), Some(team_of(Seat(1))));
}
