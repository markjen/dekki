//! Concrete rule vectors: fixed deals that exercise one pinned rule
//! each, played through the engine.
//!
//! - the moon: a constructed endgame where one seat takes all 26 points;
//! - the first-trick exception: a seat holding only point cards may shed
//!   one on the first trick;
//! - the all-hearts lead: a seat holding only hearts may lead one before
//!   hearts are broken;
//! - the shared match tie: a final hand that leaves two seats tied for
//!   the lowest score when the target is reached.

use dekki_game_hearts::{
    Action, Hearts, HeartsMatch, HeartsRules, PassDirection, Phase, State, is_point,
};
use dekki_rules_core::{Card, GameModule, HandCards, Rank, Seat, Suit, Zone, commitment::Salt};

fn card(rank: Rank, suit: Suit) -> Card {
    Card::new(rank, suit)
}

fn heart(rank: Rank) -> Card {
    Card::new(rank, Suit::Hearts)
}

/// All 38 non-point cards (no hearts, no queen of spades), in card order.
fn non_points() -> Vec<Card> {
    Card::standard_deck()
        .into_iter()
        .filter(|c| !is_point(*c))
        .collect()
}

/// The cards in `cards` that are not in `hands`, `taken`, or `trick`:
/// the filler for a taken pile.
fn unplaced(hands: &[Vec<Card>; 4], taken: &[Vec<Card>; 4], trick: &[(Seat, Card)]) -> Vec<Card> {
    let placed: std::collections::BTreeSet<Card> = hands
        .iter()
        .flatten()
        .chain(taken.iter().flatten())
        .chain(trick.iter().map(|(_, c)| c))
        .copied()
        .collect();
    Card::standard_deck()
        .into_iter()
        .filter(|c| !placed.contains(c))
        .collect()
}

/// Build `(State, HandCards)` for a constructed position.
///
/// `hands` are the hands per seat, `taken` the won cards per seat, and
/// `trick` the current trick in play order. `leader` leads (or led) the
/// current trick, `turn` is to act, and `trick_number` is the current
/// trick number. All 52 cards must appear exactly once across hands,
/// taken, and trick.
#[allow(clippy::too_many_arguments)]
fn build_position(
    hands: [Vec<Card>; 4],
    taken: [Vec<Card>; 4],
    trick: Vec<(Seat, Card)>,
    leader: Seat,
    turn: Seat,
    trick_number: u8,
    hearts_broken: bool,
    direction: PassDirection,
    match_scores: [i32; 4],
) -> (State, HandCards) {
    let mut placements: Vec<(Card, Zone)> = Vec::new();
    for (index, hand) in hands.iter().enumerate() {
        for card in hand {
            placements.push((*card, Zone::Hand(Seat((index as u8) + 1))));
        }
    }
    for pile in &taken {
        for card in pile {
            placements.push((*card, Zone::Discard));
        }
    }
    for (_, trick_card) in &trick {
        placements.push((*trick_card, Zone::Trick));
    }
    let mut placed: Vec<Card> = placements.iter().map(|(c, _)| *c).collect();
    assert_eq!(placed.len(), 52, "a position places all 52 cards");
    placed.sort();
    placed.dedup();
    assert_eq!(placed.len(), 52, "a position places no card twice");
    let (mut cards, _) =
        HandCards::from_order(placements.iter().map(|(c, _)| *c).collect(), Salt([0; 32]))
            .expect("52-card order");
    for (card, zone) in &placements {
        let moved = cards.draw(*zone).expect("cards remain to draw");
        assert_eq!(moved.card, *card, "draws follow the placement order");
    }
    let state = State {
        phase: Phase::Playing,
        direction,
        hand_number: 1,
        match_scores,
        target_score: 100,
        leader,
        turn,
        trick,
        trick_number,
        hearts_broken,
        taken,
        passed: [true; 4],
        pass_picks: [None; 4],
        hand_scores: None,
    };
    (state, cards)
}

/// Play `plays` in order through the engine, expecting each to succeed.
fn play_all(mut state: State, mut cards: HandCards, plays: &[(Seat, Card)]) -> (State, HandCards) {
    for (seat, card) in plays {
        let next = Hearts
            .apply(&state, &cards, *seat, &Action::Play(*card))
            .unwrap_or_else(|e| panic!("{seat:?} playing {card} refused: {e}"));
        state = next.state;
        cards = next.cards;
    }
    (state, cards)
}

/// The first non-point card in a hand.
fn first_non_point(hand: &[Card]) -> Card {
    *hand
        .iter()
        .find(|c| !is_point(**c))
        .expect("a non-point card")
}

#[test]
fn moon_scores_minus_26_for_the_shooter_and_zero_for_others() {
    // Trick 13: P1's taken pile holds twelve hearts and the queen
    // (25 points); the last heart, the ace, is in P1's hand. The other
    // taken piles hold the remaining non-point cards.
    let mut taken_p1: Vec<Card> = [
        Rank::King,
        Rank::Queen,
        Rank::Jack,
        Rank::Ten,
        Rank::Nine,
        Rank::Eight,
        Rank::Seven,
        Rank::Six,
        Rank::Five,
        Rank::Four,
        Rank::Three,
        Rank::Two,
    ]
    .iter()
    .map(|rank| heart(*rank))
    .chain([Card::new(Rank::Queen, Suit::Spades)])
    .collect();
    let hands = [
        vec![heart(Rank::Ace)],
        vec![card(Rank::Five, Suit::Clubs)],
        vec![card(Rank::Seven, Suit::Diamonds)],
        vec![card(Rank::Nine, Suit::Spades)],
    ];
    let mut taken: [Vec<Card>; 4] = [
        std::mem::take(&mut taken_p1),
        Vec::new(),
        Vec::new(),
        Vec::new(),
    ];
    let filler = unplaced(&hands, &taken, &[]);
    assert_eq!(filler.len(), 35, "35 non-point cards fill the taken piles");
    assert!(filler.iter().all(|c| !is_point(*c)));
    for (i, card) in filler.into_iter().enumerate() {
        taken[1 + (i % 3)].push(card);
    }
    let (state, cards) = build_position(
        hands,
        taken,
        Vec::new(),
        Seat(1),
        Seat(1),
        13,
        true,
        PassDirection::Hold,
        [0; 4],
    );
    // P1 leads the ace of hearts and takes the last heart.
    let (state, _) = play_all(
        state,
        cards,
        &[
            (Seat(1), heart(Rank::Ace)),
            (Seat(2), card(Rank::Five, Suit::Clubs)),
            (Seat(3), card(Rank::Seven, Suit::Diamonds)),
            (Seat(4), card(Rank::Nine, Suit::Spades)),
        ],
    );
    assert_eq!(state.phase, Phase::Complete);
    assert_eq!(state.hand_scores, Some([-26, 0, 0, 0]));
}

#[test]
fn first_trick_exception_for_a_hand_of_only_point_cards() {
    // P2 holds all thirteen hearts: only point cards. P1 leads the 2♣;
    // P2 may shed a heart on the first trick, while P3 — holding the
    // queen plus diamonds — may not shed the queen.
    let p2_hand: Vec<Card> = Rank::ALL.iter().map(|rank| heart(*rank)).collect();
    let rest: Vec<Card> = non_points()
        .into_iter()
        .filter(|c| *c != Card::new(Rank::Two, Suit::Clubs))
        .collect();
    assert_eq!(rest.len(), 37);
    let mut p1_hand = vec![Card::new(Rank::Two, Suit::Clubs)];
    p1_hand.extend_from_slice(&rest[0..12]);
    let mut p3_hand = vec![Card::new(Rank::Queen, Suit::Spades)];
    p3_hand.extend_from_slice(&rest[12..24]);
    let p4_hand = rest[24..37].to_vec();
    assert_eq!(p1_hand.len(), 13);
    assert_eq!(p3_hand.len(), 13);
    assert_eq!(p4_hand.len(), 13);
    let (state, cards) = build_position(
        [p1_hand, p2_hand, p3_hand, p4_hand],
        [Vec::new(), Vec::new(), Vec::new(), Vec::new()],
        Vec::new(),
        Seat(1),
        Seat(1),
        1,
        false,
        PassDirection::Hold,
        [0; 4],
    );
    // P1 leads the 2♣.
    let (state, cards) = play_all(
        state,
        cards,
        &[(Seat(1), Card::new(Rank::Two, Suit::Clubs))],
    );
    // P2 may shed a heart on the first trick.
    let next = Hearts
        .apply(&state, &cards, Seat(2), &Action::Play(heart(Rank::Two)))
        .expect("a hand of only points may shed one on trick 1");
    let (state, cards) = (next.state, next.cards);
    // P3 may not shed the queen: it holds non-point cards.
    let queen = Card::new(Rank::Queen, Suit::Spades);
    assert!(
        Hearts
            .apply(&state, &cards, Seat(3), &Action::Play(queen))
            .is_err(),
        "the queen is barred on trick 1 while P3 holds non-points"
    );
    assert_eq!(state.trick.len(), 2);
}

#[test]
fn all_hearts_lead_before_hearts_are_broken() {
    // P2 holds the A♣ and twelve hearts. P1 leads the 2♣ on trick 1;
    // P2 follows with the A♣ and wins the trick, leaving only hearts
    // in hand — so P2 may lead a heart on trick 2 although hearts are
    // not broken.
    let rest: Vec<Card> = non_points()
        .into_iter()
        .filter(|c| {
            *c != Card::new(Rank::Two, Suit::Clubs) && *c != Card::new(Rank::Ace, Suit::Clubs)
        })
        .collect();
    assert_eq!(rest.len(), 36);
    let mut p1_hand = vec![Card::new(Rank::Two, Suit::Clubs)];
    p1_hand.extend_from_slice(&rest[0..12]);
    let p2_hand: Vec<Card> = [Card::new(Rank::Ace, Suit::Clubs)]
        .into_iter()
        .chain(
            Rank::ALL
                .iter()
                .filter(|r| **r != Rank::Ace)
                .map(|r| heart(*r)),
        )
        .collect();
    assert_eq!(p2_hand.len(), 13);
    let mut p3_hand = vec![heart(Rank::Ace)];
    p3_hand.extend_from_slice(&rest[12..24]);
    let mut p4_hand = vec![Card::new(Rank::Queen, Suit::Spades)];
    p4_hand.extend_from_slice(&rest[24..36]);
    assert_eq!(p1_hand.len(), 13);
    assert_eq!(p3_hand.len(), 13);
    assert_eq!(p4_hand.len(), 13);
    let (state, cards) = build_position(
        [p1_hand, p2_hand, p3_hand, p4_hand],
        [Vec::new(), Vec::new(), Vec::new(), Vec::new()],
        Vec::new(),
        Seat(1),
        Seat(1),
        1,
        false,
        PassDirection::Hold,
        [0; 4],
    );
    // Trick 1: P1 leads 2♣, P2 follows A♣ and wins; P3 and P4 shed
    // non-points (neither holds a club).
    let p3_shed = first_non_point(&cards.cards_in(Zone::Hand(Seat(3))));
    let p4_shed = first_non_point(&cards.cards_in(Zone::Hand(Seat(4))));
    let (state, cards) = play_all(
        state,
        cards,
        &[
            (Seat(1), Card::new(Rank::Two, Suit::Clubs)),
            (Seat(2), Card::new(Rank::Ace, Suit::Clubs)),
            (Seat(3), p3_shed),
            (Seat(4), p4_shed),
        ],
    );
    assert_eq!(state.leader, Seat(2));
    assert_eq!(state.turn, Seat(2));
    assert_eq!(state.trick_number, 2);
    assert!(!state.hearts_broken);
    assert!(
        cards
            .cards_in(Zone::Hand(Seat(2)))
            .iter()
            .all(|c| c.suit() == Suit::Hearts),
        "P2 holds only hearts after winning trick 1"
    );
    // P2 may lead a heart before hearts break.
    let next = Hearts
        .apply(&state, &cards, Seat(2), &Action::Play(heart(Rank::King)))
        .expect("only hearts may be led before hearts break");
    assert!(next.state.hearts_broken);
}

#[test]
fn match_tie_for_lowest_is_shared_when_the_target_is_reached() {
    // Match scores before the final hand: P1 95, P2 90, P3 90, P4 85.
    // The final hand scores P1 11, P2 0, P3 0, P4 15 (26 in total), so
    // the match ends with P2 and P3 tied for the lowest score at 90.
    let p1_hearts: Vec<Card> = [
        Rank::Ace,
        Rank::King,
        Rank::Queen,
        Rank::Jack,
        Rank::Ten,
        Rank::Nine,
        Rank::Eight,
        Rank::Seven,
        Rank::Six,
        Rank::Five,
        Rank::Four,
    ]
    .iter()
    .map(|rank| heart(*rank))
    .collect();
    let p4_taken: Vec<Card> = [
        Card::new(Rank::Queen, Suit::Spades),
        heart(Rank::Two),
        heart(Rank::Three),
    ]
    .into_iter()
    .collect();
    let hands = [
        vec![card(Rank::Five, Suit::Clubs)],
        vec![card(Rank::Seven, Suit::Diamonds)],
        vec![card(Rank::Nine, Suit::Spades)],
        vec![card(Rank::Two, Suit::Diamonds)],
    ];
    let mut taken: [Vec<Card>; 4] = [p1_hearts, Vec::new(), Vec::new(), p4_taken];
    let filler = unplaced(&hands, &taken, &[]);
    assert_eq!(filler.len(), 34, "34 non-point cards fill the taken piles");
    assert!(filler.iter().all(|c| !is_point(*c)));
    for (i, card) in filler.into_iter().enumerate() {
        taken[1 + (i % 2)].push(card);
    }
    let (state, cards) = build_position(
        hands,
        taken,
        Vec::new(),
        Seat(1),
        Seat(1),
        13,
        true,
        PassDirection::Hold,
        [95, 90, 90, 85],
    );
    let (state, _) = play_all(
        state,
        cards,
        &[
            (Seat(1), card(Rank::Five, Suit::Clubs)),
            (Seat(2), card(Rank::Seven, Suit::Diamonds)),
            (Seat(3), card(Rank::Nine, Suit::Spades)),
            (Seat(4), card(Rank::Two, Suit::Diamonds)),
        ],
    );
    assert_eq!(state.phase, Phase::Complete);
    assert_eq!(state.hand_scores, Some([11, 0, 0, 15]));
    let mut game = HeartsMatch::new(HeartsRules { target_score: 100 });
    game.scores = [95, 90, 90, 85];
    game.hand_number = 1;
    game.finish_hand(&state).expect("fold the final hand");
    assert_eq!(game.scores, [106, 90, 90, 100]);
    assert!(game.is_over());
    assert_eq!(game.winners, Some(vec![Seat(2), Seat(3)]));
}
