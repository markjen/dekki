//! Seeded simulation for the Hearts computer player (#1563): the AI
//! against three trivial-baseline bots over hands and full matches,
//! AI self-play, and replay determinism.
//!
//! The baseline is the starter-client bot (`clients/ts/src/hearts-bot.ts`,
//! #96): lead low, follow suit low, shed points when void — explicitly
//! "not to win". That bot has no pass choice, so the baseline passes
//! with the engine's timeout fallback (the three highest cards). The
//! AI seat rotates so no seat position carries the result.

use dekki_game_hearts::{
    Action, Hearts, HeartsRules, Phase, SeatView, choose_action, fold_hand, match_over, points,
    winners,
};
use dekki_rules_core::{Card, DeterministicEntropy, GameModule, Seat, Suit, Zone};

/// The trivial baseline's play, restricted to the legal plays: lead
/// the lowest non-point card, follow suit with the lowest card of the
/// led suit, and when void shed the highest-point card (queen first),
/// else the highest card.
fn baseline_play(legal: &[Card], led: Option<Suit>) -> Card {
    let mut sorted = legal.to_vec();
    sorted.sort_by_key(|card| card.rank());
    match led {
        None => sorted
            .iter()
            .copied()
            .find(|card| points(*card) == 0)
            .unwrap_or(sorted[0]),
        Some(suit) => {
            if let Some(card) = sorted.iter().copied().find(|card| card.suit() == suit) {
                return card;
            }
            let point_cards: Vec<Card> = sorted
                .iter()
                .copied()
                .filter(|card| points(*card) > 0)
                .collect();
            if let Some(card) = point_cards.iter().copied().max_by_key(|card| points(*card)) {
                return card;
            }
            *sorted.last().expect("legal plays are non-empty")
        }
    }
}

/// The baseline's pass: the three highest cards (the engine's timeout
/// fallback), chosen from the legal pass actions.
fn baseline_pass(hand: &[Card]) -> [Card; 3] {
    let mut sorted = hand.to_vec();
    sorted.sort_by_key(|card| (card.rank(), card.suit()));
    sorted.reverse();
    let mut top = [sorted[0], sorted[1], sorted[2]];
    top.sort();
    top
}

/// Play one hand. `ai_seats[i]` says whether seat `i + 1` is the AI;
/// the rest are baseline bots. Returns the hand scores. Every AI
/// choice is asserted to be a legal action.
fn play_hand(seed: u64, hand_number: u32, match_scores: [i32; 4], ai_seats: [bool; 4]) -> [i32; 4] {
    let mut entropy = DeterministicEntropy::new(seed);
    let dealt = Hearts
        .deal_hand(
            &HeartsRules::default(),
            hand_number,
            match_scores,
            4,
            &mut entropy,
        )
        .expect("deal");
    let mut state = dealt.transition.state;
    let mut cards = dealt.transition.cards;
    // Every play this hand, in order. Completed tricks are the prefix
    // before the current trick's plays.
    let mut history: Vec<(Seat, Card)> = Vec::new();
    for _step in 0..200 {
        if state.phase == Phase::Complete {
            return state.hand_scores.expect("completed hand is scored");
        }
        let seat = state.turn;
        let legal = Hearts.legal_actions(&state, &cards, seat);
        assert!(!legal.is_empty(), "seat to act has legal actions");
        let action = if ai_seats[(seat.0 - 1) as usize] {
            let completed = &history[..history.len() - state.trick.len()];
            let view = SeatView::from_state(&state, &cards, seat, completed);
            let chosen = choose_action(&view, &legal).expect("AI chooses");
            assert!(legal.contains(&chosen), "AI choice is legal: {chosen:?}");
            chosen
        } else {
            match state.phase {
                Phase::Passing => {
                    let hand = cards.cards_in(dekki_rules_core::Zone::Hand(seat));
                    Action::Pass(baseline_pass(&hand))
                }
                Phase::Playing => {
                    let legal_cards: Vec<Card> = legal
                        .iter()
                        .filter_map(|action| match action {
                            Action::Play(card) => Some(*card),
                            Action::Pass(_) => None,
                        })
                        .collect();
                    let led = state.trick.first().map(|(_, card)| card.suit());
                    Action::Play(baseline_play(&legal_cards, led))
                }
                Phase::Complete => unreachable!("checked above"),
            }
        };
        if let Action::Play(card) = action {
            history.push((seat, card));
        }
        let next = Hearts
            .apply(&state, &cards, seat, &action)
            .expect("chosen action applies");
        state = next.state;
        cards = next.cards;
    }
    panic!("hand did not complete within 200 steps (seed {seed})");
}

#[test]
fn seat_view_contains_only_that_seats_hand() {
    // The hidden-card boundary, pinned directly: the simulation would
    // not catch a leak into `view.hand`, since choices are still drawn
    // from the legal set.
    let mut entropy = DeterministicEntropy::new(42);
    let dealt = Hearts
        .deal_hand(&HeartsRules::default(), 1, [0; 4], 4, &mut entropy)
        .expect("deal");
    let state = &dealt.transition.state;
    let cards = &dealt.transition.cards;
    for seat_number in 1..=4u8 {
        let seat = Seat(seat_number);
        let view = SeatView::from_state(state, cards, seat, &[]);
        assert_eq!(view.hand, cards.cards_in(Zone::Hand(seat)));
        for other_number in 1..=4u8 {
            let other = Seat(other_number);
            assert_eq!(
                view.hand_sizes[(other_number - 1) as usize],
                cards.cards_in(Zone::Hand(other)).len()
            );
            if other != seat {
                for card in cards.cards_in(Zone::Hand(other)) {
                    assert!(
                        !view.hand.contains(&card),
                        "seat {seat_number} view leaks {card:?} from seat {other_number}"
                    );
                }
            }
        }
    }
}

#[test]
fn ai_beats_three_baseline_bots_over_1000_hands() {
    let hands = 1000u64;
    let mut ai_total = 0i64;
    let mut baseline_total = 0i64;
    let mut ai_lowest = 0u64;
    for i in 0..hands {
        let ai_seat = (i % 4) as usize;
        let mut ai_seats = [false; 4];
        ai_seats[ai_seat] = true;
        // Rotate the hand number too, so every pass direction is
        // covered evenly.
        let scores = play_hand(10_000 + i, (i % 4) as u32 + 1, [0; 4], ai_seats);
        ai_total += i64::from(scores[ai_seat]);
        baseline_total += scores
            .iter()
            .enumerate()
            .filter(|(seat, _)| *seat != ai_seat)
            .map(|(_, score)| i64::from(*score))
            .sum::<i64>();
        if scores[ai_seat] == *scores.iter().min().expect("four scores") {
            ai_lowest += 1;
        }
    }
    let ai_average = ai_total as f64 / hands as f64;
    let baseline_average = baseline_total as f64 / (3 * hands) as f64;
    let lowest_rate = ai_lowest as f64 / hands as f64;
    println!(
        "AI vs 3 baseline bots, {hands} hands: AI average {ai_average:.2}, \
         baseline average {baseline_average:.2}, AI lowest (incl. ties) {:.1}%",
        lowest_rate * 100.0
    );
    // Chance is a 6.5 average and 25% lowest. The thresholds sit well
    // inside the observed numbers so the test catches regressions, not
    // noise; the seeds are fixed, so the run is deterministic.
    assert!(
        ai_average < 5.6,
        "AI average {ai_average:.2} should be clearly under the 6.5 chance line"
    );
    assert!(
        ai_average < baseline_average - 1.0,
        "AI average {ai_average:.2} vs baseline {baseline_average:.2}"
    );
    assert!(
        lowest_rate > 0.38,
        "AI lowest rate {:.1}% should beat the 25% baseline materially",
        lowest_rate * 100.0
    );
}

#[test]
fn ai_wins_full_matches_against_three_baseline_bots() {
    // The match-level half of the #1563 simulation criterion: over
    // seeded full matches to the 100-point target, the AI (seat
    // rotating per match) should finish as a match winner materially
    // more often than the 25% chance line. A tie for lowest is a
    // shared win under the pinned end-of-match rule, so wins are
    // counted through `winners`, ties included; sole wins are printed
    // alongside for the record.
    let matches = 200u64;
    let mut ai_wins = 0u64;
    let mut ai_sole_wins = 0u64;
    for match_index in 0..matches {
        let ai_seat = (match_index % 4) as usize;
        let mut ai_seats = [false; 4];
        ai_seats[ai_seat] = true;
        let mut match_scores = [0i32; 4];
        let mut hand_number = 1u32;
        loop {
            let scores = play_hand(
                110_000 + match_index * 100 + u64::from(hand_number),
                hand_number,
                match_scores,
                ai_seats,
            );
            match_scores = fold_hand(match_scores, scores);
            hand_number += 1;
            if match_over(match_scores, 100) {
                break;
            }
            assert!(hand_number <= 40, "match ends in a sane number of hands");
        }
        let match_winners = winners(match_scores);
        if match_winners.contains(&Seat((ai_seat + 1) as u8)) {
            ai_wins += 1;
            if match_winners.len() == 1 {
                ai_sole_wins += 1;
            }
        }
    }
    let win_rate = ai_wins as f64 / matches as f64;
    println!(
        "AI vs 3 baseline bots, {matches} full matches to 100: AI wins \
         {ai_wins} ({:.1}%, {ai_sole_wins} sole)",
        win_rate * 100.0
    );
    // Observed on these seeds: 70 of 200 matches won (35.0%, 69 sole).
    // The threshold sits inside that rate, above the 25% chance line,
    // so the test catches regressions, not noise; the seeds are
    // fixed, so the run is deterministic.
    assert!(
        win_rate > 0.30,
        "AI match win rate {:.1}% should beat the 25% baseline materially",
        win_rate * 100.0
    );
}

#[test]
fn ai_self_play_completes_full_matches() {
    for match_index in 0..50u64 {
        let mut match_scores = [0i32; 4];
        let mut hand_number = 1u32;
        loop {
            let scores = play_hand(
                50_000 + match_index * 100 + u64::from(hand_number),
                hand_number,
                match_scores,
                [true; 4],
            );
            match_scores = fold_hand(match_scores, scores);
            hand_number += 1;
            if match_over(match_scores, 100) {
                break;
            }
            assert!(hand_number <= 40, "match ends in a sane number of hands");
        }
    }
}

#[test]
fn ai_hands_replay_identically() {
    for i in 0..20u64 {
        let first = play_hand(70_000 + i, (i % 4) as u32 + 1, [0; 4], [true; 4]);
        let second = play_hand(70_000 + i, (i % 4) as u32 + 1, [0; 4], [true; 4]);
        assert_eq!(first, second, "seed {} replays identically", 70_000 + i);
    }
}
