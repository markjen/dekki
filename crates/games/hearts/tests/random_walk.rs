//! Seeded random walk: the engine and the reference model play the same
//! random hands and must agree after every step.
//!
//! Each seed shuffles a fresh deck, deals it round-robin, and plays the
//! hand with random legal moves (legality from the reference model, so
//! the engine's legality is cross-checked too). After every action the
//! test compares hands, trick, turn, leader, trick number, hearts
//! broken, taken cards, phase, and scores, and checks the model's
//! invariants: card conservation, hand sizes, and that the timeout
//! fallback is always a legal action. The seed is printed on failure.
//!
//! A second walk plays three-hand matches and compares the folded match
//! scores and the winners after every hand.

mod reference;

use std::collections::BTreeSet;

use dekki_game_hearts::{Action, Hearts, HeartsMatch, HeartsRules, PassDirection, Phase, State};
use dekki_rules_core::{
    Card, DeterministicEntropy, GameModule, HandCards, Seat, Zone, commitment::Salt, shuffle,
    uniform_below,
};
use reference::RefHand;

fn idx(seat: Seat) -> usize {
    (seat.0 - 1) as usize
}

/// Deal one hand from a shuffled deck, the same deal for the engine and
/// the reference: `order` is the deck order, dealt round-robin.
fn deal_both(
    order: Vec<Card>,
    direction: PassDirection,
    hand_number: u32,
    match_scores: [i32; 4],
    target_score: u32,
) -> ((State, HandCards), RefHand) {
    let (mut cards, _) =
        HandCards::from_order(order.clone(), Salt([0; 32])).expect("52-card order");
    for _ in 0..13 {
        for seat in [Seat(1), Seat(2), Seat(3), Seat(4)] {
            cards.draw(Zone::Hand(seat)).expect("cards remain");
        }
    }
    let hands = [
        cards.cards_in(Zone::Hand(Seat(1))),
        cards.cards_in(Zone::Hand(Seat(2))),
        cards.cards_in(Zone::Hand(Seat(3))),
        cards.cards_in(Zone::Hand(Seat(4))),
    ];
    let state = State::dealt(hands, direction, hand_number, match_scores, target_score);
    let ref_hands: [BTreeSet<Card>; 4] = [
        order
            .iter()
            .enumerate()
            .filter(|(i, _)| i % 4 == 0)
            .map(|(_, c)| *c)
            .collect(),
        order
            .iter()
            .enumerate()
            .filter(|(i, _)| i % 4 == 1)
            .map(|(_, c)| *c)
            .collect(),
        order
            .iter()
            .enumerate()
            .filter(|(i, _)| i % 4 == 2)
            .map(|(_, c)| *c)
            .collect(),
        order
            .iter()
            .enumerate()
            .filter(|(i, _)| i % 4 == 3)
            .map(|(_, c)| *c)
            .collect(),
    ];
    let reference = RefHand::new(ref_hands, direction);
    ((state, cards), reference)
}

/// The engine and the reference agree on everything observable.
fn assert_agree(seed: u64, step: usize, state: &State, cards: &HandCards, reference: &RefHand) {
    assert_eq!(
        state.phase, reference.phase,
        "seed {seed} step {step}: phase"
    );
    assert_eq!(state.turn, reference.turn, "seed {seed} step {step}: turn");
    assert_eq!(
        state.leader, reference.leader,
        "seed {seed} step {step}: leader"
    );
    assert_eq!(
        state.trick_number, reference.trick_number,
        "seed {seed} step {step}: trick number"
    );
    assert_eq!(
        state.hearts_broken, reference.broken,
        "seed {seed} step {step}: hearts broken"
    );
    assert_eq!(
        state.trick, reference.trick,
        "seed {seed} step {step}: trick"
    );
    assert_eq!(
        state.hand_scores, reference.scores,
        "seed {seed} step {step}: hand scores"
    );
    for seat in [Seat(1), Seat(2), Seat(3), Seat(4)] {
        let engine_hand: BTreeSet<Card> = cards.cards_in(Zone::Hand(seat)).into_iter().collect();
        assert_eq!(
            engine_hand,
            reference.hands[idx(seat)],
            "seed {seed} step {step}: hand of seat {seat:?}"
        );
        let engine_taken: BTreeSet<Card> = state.taken[idx(seat)].iter().copied().collect();
        assert_eq!(
            engine_taken,
            reference.taken[idx(seat)],
            "seed {seed} step {step}: taken of seat {seat:?}"
        );
        assert_eq!(
            state.passed[idx(seat)],
            reference.passed[idx(seat)],
            "seed {seed} step {step}: passed of seat {seat:?}"
        );
    }
    // Card conservation: every card is in exactly one zone, and the
    // discard pile holds exactly the taken cards.
    let mut accounted = 0;
    for zone in [
        Zone::Hand(Seat(1)),
        Zone::Hand(Seat(2)),
        Zone::Hand(Seat(3)),
        Zone::Hand(Seat(4)),
        Zone::Trick,
        Zone::Discard,
    ] {
        accounted += cards.cards_in(zone).len();
    }
    assert_eq!(accounted, 52, "seed {seed} step {step}: card conservation");
    let discard: BTreeSet<Card> = cards.cards_in(Zone::Discard).into_iter().collect();
    let taken: BTreeSet<Card> = state.taken.iter().flatten().copied().collect();
    assert_eq!(
        discard, taken,
        "seed {seed} step {step}: discard is the taken cards"
    );
}

/// Play one hand with random moves, comparing the engine and the
/// reference after every step.
fn walk_hand(seed: u64, direction: PassDirection) {
    let mut rng = DeterministicEntropy::new(seed);
    let mut order = Card::standard_deck();
    shuffle(&mut order, &mut rng);
    let ((mut state, mut cards), mut reference) = deal_both(order, direction, 1, [0; 4], 100);
    assert_agree(seed, 0, &state, &cards, &reference);
    let mut step = 0;
    while !Hearts.is_complete(&state) {
        step += 1;
        // The timeout fallback must always be a legal action.
        let seat = state.turn;
        if let Some(fallback) = Hearts.automatic_action(&state, &cards, seat) {
            assert!(
                Hearts
                    .legal_actions(&state, &cards, seat)
                    .contains(&fallback),
                "seed {seed} step {step}: fallback is legal"
            );
        }
        match state.phase {
            Phase::Passing => {
                let hand = reference.hands[idx(seat)]
                    .iter()
                    .copied()
                    .collect::<Vec<_>>();
                // Pick three distinct cards: shuffle the hand and take
                // the first three.
                let mut shuffled = hand;
                shuffle(&mut shuffled, &mut rng);
                let mut picks = [shuffled[0], shuffled[1], shuffled[2]];
                picks.sort();
                reference
                    .pass(seat, picks)
                    .unwrap_or_else(|e| panic!("seed {seed} step {step}: ref pass refused: {e}"));
                let next = Hearts
                    .apply(&state, &cards, seat, &Action::Pass(picks))
                    .unwrap_or_else(|e| {
                        panic!("seed {seed} step {step}: engine pass refused: {e}")
                    });
                state = next.state;
                cards = next.cards;
            }
            Phase::Playing => {
                let legal = reference.legal_plays(seat);
                assert!(
                    !legal.is_empty(),
                    "seed {seed} step {step}: turn seat has a legal play"
                );
                let at = uniform_below(&mut rng, legal.len() as u64).expect("legal") as usize;
                let card = legal[at];
                // The engine must agree this card is legal.
                assert!(
                    Hearts
                        .legal_actions(&state, &cards, seat)
                        .contains(&Action::Play(card)),
                    "seed {seed} step {step}: engine disagrees on legality of {card}"
                );
                reference
                    .play(seat, card)
                    .unwrap_or_else(|e| panic!("seed {seed} step {step}: ref play refused: {e}"));
                let next = Hearts
                    .apply(&state, &cards, seat, &Action::Play(card))
                    .unwrap_or_else(|e| {
                        panic!("seed {seed} step {step}: engine play refused: {e}")
                    });
                state = next.state;
                cards = next.cards;
            }
            Phase::Complete => unreachable!("loop ends on completion"),
        }
        assert_agree(seed, step, &state, &cards, &reference);
    }
    // A completed hand scores 26 points in total, or -26 for a moon.
    let total = state.hand_scores.expect("scored").iter().sum::<i32>();
    assert!(
        total == 26 || total == -26,
        "seed {seed}: hand total is {total}"
    );
}

#[test]
fn random_walk_over_full_hands_with_random_deals() {
    // Every pass direction, 25 seeds each: 100 full hands.
    for (direction_index, direction) in [
        PassDirection::Left,
        PassDirection::Right,
        PassDirection::Across,
        PassDirection::Hold,
    ]
    .iter()
    .enumerate()
    {
        for seed in 0..25 {
            walk_hand(seed * 4 + direction_index as u64, *direction);
        }
    }
}

#[test]
fn random_walk_match_folds_scores_across_hands() {
    for seed in 0..20u64 {
        let mut game = HeartsMatch::new(HeartsRules { target_score: 40 });
        let mut rng = DeterministicEntropy::new(10_000 + seed);
        let mut expected_scores = [0; 4];
        let mut hands = 0;
        while !game.is_over() {
            hands += 1;
            assert!(hands <= 10, "seed {seed}: a 40-point match ends quickly");
            // Deal the next hand from a fresh shuffle, through the
            // engine, and play it with random moves.
            let mut order = Card::standard_deck();
            shuffle(&mut order, &mut rng);
            let direction = PassDirection::for_hand(game.hand_number);
            let ((mut state, mut cards), mut reference) =
                deal_both(order, direction, game.hand_number, game.scores, 40);
            assert_eq!(
                state.match_scores, game.scores,
                "seed {seed}: match context"
            );
            let mut step = 0;
            while !Hearts.is_complete(&state) {
                step += 1;
                let seat = state.turn;
                match state.phase {
                    Phase::Passing => {
                        let hand = reference.hands[idx(seat)]
                            .iter()
                            .copied()
                            .collect::<Vec<_>>();
                        let mut shuffled = hand;
                        shuffle(&mut shuffled, &mut rng);
                        let mut picks = [shuffled[0], shuffled[1], shuffled[2]];
                        picks.sort();
                        reference.pass(seat, picks).expect("ref pass");
                        let next = Hearts
                            .apply(&state, &cards, seat, &Action::Pass(picks))
                            .expect("engine pass");
                        state = next.state;
                        cards = next.cards;
                    }
                    Phase::Playing => {
                        let legal = reference.legal_plays(seat);
                        let at =
                            uniform_below(&mut rng, legal.len() as u64).expect("legal") as usize;
                        let card = legal[at];
                        reference.play(seat, card).expect("ref play");
                        let next = Hearts
                            .apply(&state, &cards, seat, &Action::Play(card))
                            .expect("engine play");
                        state = next.state;
                        cards = next.cards;
                    }
                    Phase::Complete => unreachable!("loop ends on completion"),
                }
                assert_agree(seed * 100 + hands as u64, step, &state, &cards, &reference);
            }
            let hand_scores = state.hand_scores.expect("scored");
            expected_scores = [
                expected_scores[0] + hand_scores[0],
                expected_scores[1] + hand_scores[1],
                expected_scores[2] + hand_scores[2],
                expected_scores[3] + hand_scores[3],
            ];
            game.finish_hand(&state).expect("fold the hand");
            assert_eq!(game.scores, expected_scores, "seed {seed}: folded scores");
        }
        assert!(game.scores.iter().any(|score| *score >= 40));
        let lowest = *game.scores.iter().min().unwrap();
        let winners = game.winners.clone().expect("winners");
        assert!(!winners.is_empty(), "seed {seed}: someone won");
        assert!(
            winners.iter().all(|seat| game.scores[idx(*seat)] == lowest),
            "seed {seed}: winners hold the lowest score"
        );
    }
}
