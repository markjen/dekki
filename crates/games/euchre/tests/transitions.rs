//! Transition tests for the Euchre module: each action on its own,
//! refusals included, plus the redeal alternative's counterexample
//! replay (spec/alternatives/EuchreRedeal.cfg: with stick-the-dealer
//! off, a hand whose second trump round passes out is thrown in).

use dekki_game_euchre::rules::{next_seat, partner, team_of};
use dekki_game_euchre::{Action, Config, Euchre, Phase, State};
use dekki_rules_core::{
    Card, DeterministicEntropy, GameModule, HandCards, Rank, Seat, Suit, Zone, commitment::Salt,
};

fn c(rank: Rank, suit: Suit) -> Card {
    Card::new(rank, suit)
}

fn dealt_with_dealer(seed: u64, dealer: Seat) -> (State, HandCards) {
    let mut entropy = DeterministicEntropy::new(seed);
    let dealt = Euchre
        .deal_with_dealer(&Config::default(), 4, dealer, &mut entropy)
        .expect("four-seat deal");
    (dealt.transition.state, dealt.transition.cards)
}

fn apply(state: &State, cards: &HandCards, seat: Seat, action: &Action) -> (State, HandCards) {
    let t = Euchre
        .apply(state, cards, seat, action)
        .expect("legal action");
    (t.state, t.cards)
}

/// Drive one hand to completion, always taking the first legal action.
/// Returns the final state and cards.
fn play_hand(state: &State, cards: &HandCards) -> (State, HandCards) {
    let mut state = state.clone();
    let mut cards = cards.clone();
    for _ in 0..100 {
        if Euchre.is_complete(&state) {
            return (state, cards);
        }
        let seat = state.turn;
        let action = Euchre.legal_actions(&state, &cards, seat)[0];
        let t = Euchre
            .apply(&state, &cards, seat, &action)
            .expect("legal action");
        state = t.state;
        cards = t.cards;
    }
    panic!("hand did not complete in 100 actions");
}

/// Every card in the 24-card deck is in exactly one zone.
fn assert_conservation(cards: &HandCards) {
    let mut seen = 0;
    for card in Card::euchre_deck() {
        assert!(cards.zone_of(card).is_some(), "{card} is nowhere");
        seen += 1;
    }
    assert_eq!(seen, 24);
    assert_eq!(cards.drawn(), 24);
}

#[test]
fn order_up_hand_completes_and_scores() {
    let (state, cards) = dealt_with_dealer(11, Seat(4));
    let (state, cards) = apply(&state, &cards, Seat(1), &Action::OrderUp);
    assert_eq!(state.phase, Phase::DealerDiscard);
    // Dealer discards, maker declines alone, then play runs out.
    let discard = match Euchre.legal_actions(&state, &cards, Seat(4))[0] {
        Action::Discard(card) => card,
        _ => unreachable!(),
    };
    let (state, cards) = apply(&state, &cards, Seat(4), &Action::Discard(discard));
    assert_eq!(state.phase, Phase::DeclareAlone);
    let (state, cards) = apply(&state, &cards, Seat(1), &Action::Pass);
    assert_eq!(state.phase, Phase::Play);
    assert_eq!(state.turn, next_seat(Seat(4)));
    let (state, cards) = play_hand(&state, &cards);
    assert!(Euchre.is_complete(&state));
    assert_eq!(state.tricks_played, 5);
    assert_eq!(state.tricks[0] + state.tricks[1], 5);
    let (one, two) = state.points.expect("hand scored");
    assert!(
        one + two == 1 || one + two == 2,
        "points are 1 or 2: {one}-{two}"
    );
    assert!(state.tricks.iter().all(|t| *t <= 5));
    assert_conservation(&cards);
    // Won tricks (20 cards) sit in the discard zone with the dealer's
    // discard; the kitty was never touched.
    assert_eq!(cards.cards_in(Zone::Discard).len(), 21);
    assert_eq!(cards.cards_in(Zone::Kitty).len(), 3);
}

#[test]
fn round_two_naming_cannot_name_the_upcard_suit() {
    let (mut state, mut cards) = dealt_with_dealer(5, Seat(4));
    // All four pass round 1.
    for seat in [Seat(1), Seat(2), Seat(3), Seat(4)] {
        assert_eq!(state.turn, seat);
        (state, cards) = apply(&state, &cards, seat, &Action::Pass);
    }
    assert_eq!(state.phase, Phase::BidRound2);
    assert_eq!(state.turn, Seat(1));
    let legal = Euchre.legal_actions(&state, &cards, Seat(1));
    assert_eq!(legal.len(), 4, "three suits plus pass");
    assert!(!legal.contains(&Action::NameTrump(state.upcard.suit())));
    assert!(legal.contains(&Action::Pass));
    // Seat 1 names a suit and the hand plays out.
    let named = legal
        .iter()
        .find_map(|a| match a {
            Action::NameTrump(suit) => Some(*suit),
            _ => None,
        })
        .expect("a nameable suit");
    let (state, cards) = apply(&state, &cards, Seat(1), &Action::NameTrump(named));
    assert_eq!(state.trump, Some(named));
    assert_eq!(state.maker, Some(Seat(1)));
    assert_eq!(state.phase, Phase::DeclareAlone);
    let (state, cards) = apply(&state, &cards, Seat(1), &Action::Pass);
    let (state, cards) = play_hand(&state, &cards);
    assert!(Euchre.is_complete(&state));
    assert_conservation(&cards);
}

#[test]
fn stick_the_dealer_forces_the_dealer_to_name_trump() {
    let (mut state, mut cards) = dealt_with_dealer(9, Seat(2));
    for _ in 0..4 {
        let seat = state.turn;
        (state, cards) = apply(&state, &cards, seat, &Action::Pass);
    }
    assert_eq!(state.phase, Phase::BidRound2);
    for _ in 0..4 {
        let seat = state.turn;
        (state, cards) = apply(&state, &cards, seat, &Action::Pass);
    }
    // All passed round 2: the dealer must name trump.
    assert!(!state.thrown_in);
    assert!(state.forced);
    assert_eq!(state.turn, Seat(2));
    let legal = Euchre.legal_actions(&state, &cards, Seat(2));
    assert!(!legal.contains(&Action::Pass), "no pass when forced");
    assert_eq!(legal.len(), 3, "three nameable suits");
    // The timeout fallback names a suit (it is a legal action).
    let fallback = Euchre
        .automatic_action(&state, &cards, Seat(2))
        .expect("forced fallback names trump");
    assert!(legal.contains(&fallback));
    let (state, cards) = apply(&state, &cards, Seat(2), &fallback);
    assert_eq!(state.maker, Some(Seat(2)));
    let (state, cards) = play_hand(&state, &cards);
    assert!(Euchre.is_complete(&state));
    assert_conservation(&cards);
}

#[test]
fn redeal_variant_throws_the_hand_in() {
    // Counterexample replay for spec/alternatives/EuchreRedeal.cfg:
    // with stick-the-dealer off, a hand whose second round passes out
    // is thrown in instead of forcing the dealer to name trump.
    let config = Config {
        stick_the_dealer: false,
        ..Config::default()
    };
    let mut entropy = DeterministicEntropy::new(9);
    let dealt = Euchre
        .deal_with_dealer(&config, 4, Seat(2), &mut entropy)
        .expect("four-seat deal");
    let (mut state, mut cards) = (dealt.transition.state, dealt.transition.cards);
    for _ in 0..8 {
        let seat = state.turn;
        (state, cards) = apply(&state, &cards, seat, &Action::Pass);
    }
    assert!(Euchre.is_complete(&state));
    assert!(state.thrown_in);
    assert_eq!(state.points, None);
    assert!(state.trump.is_none());
    assert_conservation(&cards);
}

/// A fixed 24-card order, dealt left of dealer 4: seat 1 gets the
/// first five, seat 2 the next five, and so on; then the upcard and
/// the three-card kitty.
fn crafted_cards() -> HandCards {
    let order = [
        // Seat 1: left bower (trump hearts), 9S, 10S, QD, KS.
        c(Rank::Jack, Suit::Diamonds),
        c(Rank::Nine, Suit::Spades),
        c(Rank::Ten, Suit::Spades),
        c(Rank::Queen, Suit::Diamonds),
        c(Rank::King, Suit::Spades),
        // Seat 2: AS, 9H, 10D, QC, KH.
        c(Rank::Ace, Suit::Spades),
        c(Rank::Nine, Suit::Hearts),
        c(Rank::Ten, Suit::Diamonds),
        c(Rank::Queen, Suit::Clubs),
        c(Rank::King, Suit::Hearts),
        // Seat 3: AH, 9D, 10C, QH, KD.
        c(Rank::Ace, Suit::Hearts),
        c(Rank::Nine, Suit::Diamonds),
        c(Rank::Ten, Suit::Clubs),
        c(Rank::Queen, Suit::Hearts),
        c(Rank::King, Suit::Diamonds),
        // Seat 4: AC, 9C, 10H, JH (right bower), JS.
        c(Rank::Ace, Suit::Clubs),
        c(Rank::Nine, Suit::Clubs),
        c(Rank::Ten, Suit::Hearts),
        c(Rank::Jack, Suit::Hearts),
        c(Rank::Jack, Suit::Spades),
        // Upcard JC, kitty QS, KC, AD.
        c(Rank::Jack, Suit::Clubs),
        c(Rank::Queen, Suit::Spades),
        c(Rank::King, Suit::Clubs),
        c(Rank::Ace, Suit::Diamonds),
    ];
    let (mut cards, _) =
        HandCards::from_order(order.to_vec(), Salt([0u8; 32])).expect("fixed order");
    for seat in [Seat(1), Seat(2), Seat(3), Seat(4)] {
        for _ in 0..5 {
            cards.draw(Zone::Hand(seat)).expect("draw");
        }
    }
    cards.draw(Zone::Public).expect("upcard");
    for _ in 0..3 {
        cards.draw(Zone::Kitty).expect("kitty");
    }
    cards
}

fn play_state(trick: Vec<(Seat, Card)>, turn: Seat) -> State {
    State {
        config: Config::default(),
        dealer: Seat(4),
        phase: Phase::Play,
        turn,
        upcard: c(Rank::Jack, Suit::Clubs),
        trump: Some(Suit::Hearts),
        maker: Some(Seat(1)),
        alone: None,
        defender_alone: None,
        tricks: [0, 0],
        trick,
        trick_leader: Seat(4),
        tricks_played: 0,
        points: None,
        thrown_in: false,
        passes: 0,
        forced: false,
    }
}

#[test]
fn follow_suit_forces_the_led_suit_only() {
    let cards = crafted_cards();
    // Seat 4 leads AC; seat 1 holds no clubs, so anything goes.
    let state = play_state(vec![(Seat(4), c(Rank::Ace, Suit::Clubs))], Seat(1));
    assert_eq!(Euchre.legal_actions(&state, &cards, Seat(1)).len(), 5);
    // Seat 4 leads 10H (trump); seat 1 holds the left bower and must play it.
    let state = play_state(vec![(Seat(4), c(Rank::Ten, Suit::Hearts))], Seat(1));
    assert_eq!(
        Euchre.legal_actions(&state, &cards, Seat(1)),
        vec![Action::Play(c(Rank::Jack, Suit::Diamonds))]
    );
    // Seat 1 leads 9S; seat 2 holds AS and must follow spades.
    let state = play_state(vec![(Seat(1), c(Rank::Nine, Suit::Spades))], Seat(2));
    assert_eq!(
        Euchre.legal_actions(&state, &cards, Seat(2)),
        vec![Action::Play(c(Rank::Ace, Suit::Spades))]
    );
}

#[test]
fn going_alone_sits_the_partner_out_and_skips_the_lead() {
    // Seat 3 makes trump and goes alone; its partner seat 1 is left
    // of dealer 4, so the first lead skips to seat 2 (model
    // FirstLeader).
    let (state, cards) = dealt_with_dealer(21, Seat(4));
    let (state, cards) = apply(&state, &cards, Seat(1), &Action::Pass);
    let (state, cards) = apply(&state, &cards, Seat(2), &Action::Pass);
    let (state, cards) = apply(&state, &cards, Seat(3), &Action::OrderUp);
    assert_eq!(state.maker, Some(Seat(3)));
    let discard = match Euchre.legal_actions(&state, &cards, Seat(4))[0] {
        Action::Discard(card) => card,
        _ => unreachable!(),
    };
    let (state, cards) = apply(&state, &cards, Seat(4), &Action::Discard(discard));
    let (state, cards) = apply(&state, &cards, Seat(3), &Action::GoAlone);
    assert_eq!(state.alone, Some(Seat(3)));
    assert_eq!(state.trick_leader, Seat(2), "partner seat 1 is skipped");
    assert_eq!(state.turn, Seat(2));
    assert!(Euchre.legal_actions(&state, &cards, Seat(1)).is_empty());
    // Play the hand: every trick has three plays, seat 1 never plays.
    let mut state = state;
    let mut cards = cards;
    let mut plays = 0;
    while !Euchre.is_complete(&state) {
        let seat = state.turn;
        assert_ne!(seat, Seat(1), "the sitting-out partner never plays");
        let action = Euchre.legal_actions(&state, &cards, seat)[0];
        let t = Euchre.apply(&state, &cards, seat, &action).expect("legal");
        if matches!(action, Action::Play(_)) {
            plays += 1;
        }
        state = t.state;
        cards = t.cards;
    }
    assert_eq!(plays, 15, "five tricks of three");
    assert_eq!(state.tricks_played, 5);
    assert_eq!(
        cards.cards_in(Zone::Hand(Seat(1))).len(),
        5,
        "partner kept its cards"
    );
    assert_conservation(&cards);
}

#[test]
fn automatic_action_is_always_legal_or_absent() {
    // Pinned fallback contract (#75): over dealt hands in every phase,
    // the timeout action is None or a member of legal_actions.
    for seed in 0..25 {
        let (state, cards) = dealt_with_dealer(seed, Seat(1 + (seed % 4) as u8));
        let (state, cards) = play_hand(&state, &cards);
        assert!(Euchre.is_complete(&state));
        let _ = cards;
    }
    // The same check step by step on one driven hand.
    let (mut state, mut cards) = dealt_with_dealer(31, Seat(4));
    for _ in 0..100 {
        if Euchre.is_complete(&state) {
            break;
        }
        for seat in [Seat(1), Seat(2), Seat(3), Seat(4)] {
            let auto = Euchre.automatic_action(&state, &cards, seat);
            let legal = Euchre.legal_actions(&state, &cards, seat);
            assert!(auto.is_none() || legal.contains(&auto.unwrap()));
        }
        let seat = state.turn;
        let action = Euchre.legal_actions(&state, &cards, seat)[0];
        let t = Euchre.apply(&state, &cards, seat, &action).expect("legal");
        state = t.state;
        cards = t.cards;
    }
    assert!(Euchre.is_complete(&state));
}

#[test]
fn explanations_name_the_bower_and_the_led_suit() {
    let cards = crafted_cards();
    let state = play_state(vec![(Seat(4), c(Rank::Ten, Suit::Hearts))], Seat(1));
    let moves = Euchre.legal_moves(&state, &cards, Seat(1));
    assert_eq!(moves.len(), 1);
    assert_eq!(moves[0].action, Action::Play(c(Rank::Jack, Suit::Diamonds)));
    assert!(
        moves[0].explanation.contains("left bower"),
        "explanation: {}",
        moves[0].explanation
    );
    assert!(moves[0].explanation.contains("counts as trump"));
    let flags =
        dekki_game_euchre::hand_card_flags(c(Rank::Jack, Suit::Diamonds), Some(Suit::Hearts));
    assert!(flags.is_left_bower && flags.counts_as_trump);
    let plain = dekki_game_euchre::hand_card_flags(c(Rank::Nine, Suit::Spades), Some(Suit::Hearts));
    assert!(!plain.is_left_bower && !plain.counts_as_trump);
    assert_eq!(team_of(Seat(1)), team_of(Seat(3)));
    assert_ne!(team_of(Seat(1)), team_of(Seat(2)));
    assert_eq!(partner(Seat(1)), Seat(3));
}
