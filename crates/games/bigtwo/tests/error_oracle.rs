//! Error-surface oracle for the Big Two module.
//!
//! The random walks refuse each illegal action for one reason at a
//! time and name the error the rules pin for it, but nothing checked
//! the error surface a client actually reads: the `Display` text of
//! every [`BigTwoError`] variant, and which error wins when several
//! refusal reasons apply to the same action at once. That precedence
//! is the contract a client renders ("not your turn" versus "the
//! hand is complete" versus "that card is not in your hand"), so
//! this oracle pins it end to end:
//!
//! * every variant's message, including the payload it interpolates
//!   (seat count, seat, card) and the transparent card error, whose
//!   message and `source()` forward to the wrapped [`CardError`];
//! * `apply` checks in order: a complete hand, then whose turn it
//!   is, then whether the restored state is one a legal hand could
//!   have produced at all;
//! * a play then checks, in order: empty or duplicated cards, a
//!   card the seat does not hold (the lowest such card in Big Two
//!   order is named, however the play was ordered), whether the
//!   cards form a legal combination, the opening-card rule, the
//!   card count against the table, and only then whether the play
//!   beats the table;
//! * passing on a fresh lead is named only once the seat may act;
//! * `deal` names the seat count before an invalid previous
//!   winner, and `three_diamonds_every_hand` overrides even an
//!   invalid previous winner instead of refusing it.
//!
//! The opening and following states also apply one legal action
//! as a control, so a refusal cannot pass vacuously on a state
//! where nothing is legal.

use std::error::Error as _;

use dekki_game_bigtwo::{
    Action, BigTwo, BigTwoConfig, BigTwoError, BigTwoState, OpeningRule, card_key, opening_card,
};
use dekki_rules_core::{
    Card, CardError, DeterministicEntropy, GameModule, HandCards, Rank, Seat, Suit, Zone,
};

const SEATS: [Seat; 4] = [Seat(1), Seat(2), Seat(3), Seat(4)];

fn card(rank: Rank, suit: Suit) -> Card {
    Card::new(rank, suit)
}

/// Deal one hand under `config` from a fixed seed.
fn deal(config: &BigTwoConfig, seed: u64) -> (BigTwoState, HandCards) {
    let dealt = BigTwo
        .deal(config, 4, &mut DeterministicEntropy::new(seed))
        .expect("deal");
    (dealt.transition.state, dealt.transition.cards)
}

fn hand(cards: &HandCards, seat: Seat) -> Vec<Card> {
    cards.cards_in(Zone::Hand(seat))
}

/// The refusal `action` by `seat` earns, requiring that it is one.
fn refusal(state: &BigTwoState, cards: &HandCards, seat: Seat, action: &Action) -> BigTwoError {
    BigTwo
        .apply(state, cards, seat, action)
        .map(|_| ())
        .expect_err("action must be refused")
}

#[test]
fn every_error_variant_renders_its_pinned_message() {
    let cases: [(BigTwoError, &str); 13] = [
        (
            BigTwoError::SeatCount(3),
            "Big Two needs exactly 4 seats with the opening leader among them, got 3",
        ),
        (
            BigTwoError::SeatCount(9),
            "Big Two needs exactly 4 seats with the opening leader among them, got 9",
        ),
        (BigTwoError::HandComplete, "the hand is complete"),
        (BigTwoError::HandIncomplete, "the hand is not complete"),
        (BigTwoError::NotYourTurn(2), "it is not seat 2's turn"),
        (
            BigTwoError::AlreadyPassed(4),
            "seat 4 already passed on this combination",
        ),
        (
            BigTwoError::IllegalCombination,
            "the cards are not a legal Big Two combination",
        ),
        (
            BigTwoError::CardNotInHand(card(Rank::Two, Suit::Spades)),
            "2♠ is not in the seat's hand",
        ),
        (
            BigTwoError::CardNotInHand(card(Rank::Ten, Suit::Diamonds)),
            "10♦ is not in the seat's hand",
        ),
        (
            BigTwoError::MissingOpeningCard,
            "the opening play must contain 3♦",
        ),
        (
            BigTwoError::WrongCardCount,
            "the play must have the same card count as the current combination",
        ),
        (
            BigTwoError::DoesNotBeatCurrent,
            "the play does not beat the current combination",
        ),
        (BigTwoError::CannotPassOnLead, "cannot pass on a fresh lead"),
    ];
    for (error, message) in cases {
        assert_eq!(error.to_string(), message, "{error:?}");
        assert!(error.source().is_none(), "{error:?} wraps nothing");
    }

    // The card error is transparent: the message is the wrapped
    // error's, and `source()` forwards to the wrapped error's own
    // source — a leaf card error has none, so neither does this.
    let wrapped = BigTwoError::Card(CardError::EmptyDeck);
    assert_eq!(wrapped.to_string(), CardError::EmptyDeck.to_string());
    assert!(wrapped.source().is_none());
    let duplicate = BigTwoError::from(CardError::DuplicateCard(card(Rank::Ace, Suit::Hearts)));
    assert_eq!(duplicate.to_string(), "the deck repeats A♥");
}

#[test]
fn deal_names_seat_count_before_an_invalid_previous_winner() {
    let invalid_winner = BigTwoConfig {
        opening: OpeningRule::PreviousWinnerLeads(Seat(9)),
        ..BigTwoConfig::default()
    };
    // Both wrong at once: the seat count is named, not the winner.
    for seats in [0, 3, 5] {
        let error = BigTwo
            .deal(&invalid_winner, seats, &mut DeterministicEntropy::new(7))
            .map(|_| ())
            .expect_err("wrong seat count refused");
        assert_eq!(error, BigTwoError::SeatCount(seats), "seats {seats}");
    }
    // Four seats: now the non-seat winner is the refusal, named by
    // its seat number.
    let error = BigTwo
        .deal(&invalid_winner, 4, &mut DeterministicEntropy::new(7))
        .map(|_| ())
        .expect_err("invalid winner refused");
    assert_eq!(error, BigTwoError::SeatCount(9));

    // `three_diamonds_every_hand` overrides the carried winner, so
    // even a non-seat winner deals — as a 3♦ opening — instead of
    // refusing. The seat count is still checked first.
    let overridden = BigTwoConfig {
        three_diamonds_every_hand: true,
        ..invalid_winner
    };
    let (state, cards) = deal(&overridden, 7);
    assert_eq!(state.opening(), OpeningRule::ThreeOfDiamonds);
    assert!(state.opening_card_required());
    assert!(hand(&cards, state.turn()).contains(&opening_card()));
    let error = BigTwo
        .deal(&overridden, 3, &mut DeterministicEntropy::new(7))
        .map(|_| ())
        .expect_err("wrong seat count still refused");
    assert_eq!(error, BigTwoError::SeatCount(3));
}

#[test]
fn opening_play_refusals_follow_the_pinned_precedence() {
    let (state, cards) = deal(&BigTwoConfig::default(), 42);
    let leader = state.turn();
    let own = hand(&cards, leader);
    assert!(own.contains(&opening_card()), "leader holds 3♦");
    let foreign: Vec<Card> = SEATS
        .iter()
        .copied()
        .filter(|seat| *seat != leader)
        .flat_map(|seat| hand(&cards, seat))
        .collect();
    assert_eq!(foreign.len(), 39);

    // Control: the opening single is legal.
    BigTwo
        .apply(&state, &cards, leader, &Action::Play(vec![opening_card()]))
        .expect("opening single is legal");

    // Empty and duplicated plays are illegal combinations before
    // anything else is looked at — even a duplicated foreign card,
    // which is also not in the leader's hand and misses 3♦.
    assert_eq!(
        refusal(&state, &cards, leader, &Action::Play(vec![])),
        BigTwoError::IllegalCombination
    );
    assert_eq!(
        refusal(
            &state,
            &cards,
            leader,
            &Action::Play(vec![foreign[0], foreign[0]])
        ),
        BigTwoError::IllegalCombination
    );

    // A card the seat does not hold is named before combination
    // legality and before the opening-card rule: two foreign cards
    // of different ranks are also an illegal pair missing 3♦, and
    // the lowest foreign card in Big Two order is the one named,
    // however the play was ordered.
    let mut foreign_sorted = foreign.clone();
    foreign_sorted.sort_by_key(|card| card_key(*card));
    let (low, high) = (foreign_sorted[0], foreign_sorted[38]);
    assert_ne!(low.rank(), high.rank());
    for play in [vec![low, high], vec![high, low]] {
        assert_eq!(
            refusal(&state, &cards, leader, &Action::Play(play)),
            BigTwoError::CardNotInHand(low)
        );
    }
    // A single foreign card would be a legal combination missing
    // 3♦; not holding it is still the named refusal.
    assert_eq!(
        refusal(&state, &cards, leader, &Action::Play(vec![high])),
        BigTwoError::CardNotInHand(high)
    );

    // Combination legality comes before the opening-card rule: two
    // held cards of different ranks, neither of them 3♦, are an
    // illegal pair first and a missing opening card second.
    let held_without_opening: Vec<Card> = own
        .iter()
        .copied()
        .filter(|card| *card != opening_card())
        .collect();
    let first = held_without_opening[0];
    let other_rank = held_without_opening
        .iter()
        .copied()
        .find(|card| card.rank() != first.rank())
        .expect("leader holds two ranks besides 3♦");
    assert_eq!(
        refusal(
            &state,
            &cards,
            leader,
            &Action::Play(vec![first, other_rank])
        ),
        BigTwoError::IllegalCombination
    );
    // A legal combination of held cards that omits 3♦ reaches the
    // opening-card rule.
    assert_eq!(
        refusal(&state, &cards, leader, &Action::Play(vec![first])),
        BigTwoError::MissingOpeningCard
    );

    // Passing on the fresh lead is named for the leader; anyone
    // else is refused for acting out of turn first, whatever they
    // attempt.
    assert_eq!(
        refusal(&state, &cards, leader, &Action::Pass),
        BigTwoError::CannotPassOnLead
    );
    for seat in SEATS.iter().copied().filter(|seat| *seat != leader) {
        assert_eq!(
            refusal(&state, &cards, seat, &Action::Pass),
            BigTwoError::NotYourTurn(seat.0)
        );
        assert_eq!(
            refusal(&state, &cards, seat, &Action::Play(vec![])),
            BigTwoError::NotYourTurn(seat.0)
        );
    }
}

#[test]
fn following_refusals_check_count_before_strength() {
    // A previous-winner leader who holds 2♠ opens with it; the next
    // seat then faces the strongest single. Search seeds for that
    // deal and for a held pair in the following seat.
    let config = BigTwoConfig {
        opening: OpeningRule::PreviousWinnerLeads(Seat(1)),
        ..BigTwoConfig::default()
    };
    let two_spades = card(Rank::Two, Suit::Spades);
    let mut found = None;
    for seed in 0..200 {
        let (state, cards) = deal(&config, seed);
        if !hand(&cards, Seat(1)).contains(&two_spades) {
            continue;
        }
        let played = BigTwo
            .apply(&state, &cards, Seat(1), &Action::Play(vec![two_spades]))
            .expect("leader opens with 2♠");
        let follower = played.state.turn();
        let follower_hand = hand(&played.cards, follower);
        let pair = follower_hand.iter().copied().find_map(|first| {
            follower_hand
                .iter()
                .copied()
                .find(|second| second.rank() == first.rank() && *second != first)
                .map(|second| vec![first, second])
        });
        if let Some(pair) = pair {
            found = Some((played.state, played.cards, follower, pair));
            break;
        }
    }
    let (state, cards, follower, pair) = found.expect("a seed deals 2♠ to the leader");
    assert_eq!(state.current_play(), [two_spades]);

    // Control: passing a combination the seat cannot beat is legal.
    BigTwo
        .apply(&state, &cards, follower, &Action::Pass)
        .expect("pass is legal when following");

    // A legal pair is the wrong count against a single, and that is
    // named even though no pair could beat 2♠ either.
    assert_eq!(
        refusal(&state, &cards, follower, &Action::Play(pair)),
        BigTwoError::WrongCardCount
    );
    // An illegal two-card play never reaches the count check.
    let follower_hand = hand(&cards, follower);
    let first = follower_hand[0];
    let other_rank = follower_hand
        .iter()
        .copied()
        .find(|card| card.rank() != first.rank())
        .expect("follower holds two ranks");
    assert_eq!(
        refusal(
            &state,
            &cards,
            follower,
            &Action::Play(vec![first, other_rank])
        ),
        BigTwoError::IllegalCombination
    );
    // A same-count play that does not beat the table is named last:
    // every held single loses to 2♠.
    assert_eq!(
        refusal(&state, &cards, follower, &Action::Play(vec![first])),
        BigTwoError::DoesNotBeatCurrent
    );
    // And a foreign single loses to 2♠ too, but not holding it is
    // named first.
    let foreign = SEATS
        .iter()
        .copied()
        .filter(|seat| *seat != follower)
        .flat_map(|seat| hand(&cards, seat))
        .next()
        .expect("another seat holds cards");
    assert_eq!(
        refusal(&state, &cards, follower, &Action::Play(vec![foreign])),
        BigTwoError::CardNotInHand(foreign)
    );
}

#[test]
fn a_complete_hand_outranks_every_other_refusal() {
    // Play a whole hand out with the timeout fallback.
    let (mut state, mut cards) = deal(&BigTwoConfig::default(), 99);
    for _ in 0..500 {
        if state.is_complete() {
            break;
        }
        let seat = state.turn();
        let action = BigTwo
            .automatic_action(&state, &cards, seat)
            .expect("fallback exists while playing");
        let transition = BigTwo
            .apply(&state, &cards, seat, &action)
            .expect("fallback is legal");
        state = transition.state;
        cards = transition.cards;
    }
    assert!(state.is_complete(), "hand completes under the fallback");

    // Every seat, every action shape: the completed hand is the
    // refusal, ahead of turn order, pass-on-lead, and combination
    // legality.
    for seat in SEATS {
        for action in [Action::Pass, Action::Play(vec![])] {
            assert_eq!(
                refusal(&state, &cards, seat, &action),
                BigTwoError::HandComplete,
                "seat {seat:?} action {action:?}"
            );
        }
    }
}

#[test]
fn an_inconsistent_restored_state_is_refused_before_play_checks() {
    let (state, cards) = deal(&BigTwoConfig::default(), 42);
    let leader = state.turn();

    // Tamper with the persisted form the way a corrupt restore
    // could: the seat to act is marked as already passed on a
    // fresh lead, a state no legal hand produces. Decoding accepts
    // it; `apply` refuses it as an illegal combination — ahead of
    // the already-passed check and every play check — rather than
    // letting the hand continue from it.
    let mut payload = serde_json::to_value(&state).expect("state serializes");
    let mut passed = [false; 4];
    passed[usize::from(leader.0 - 1)] = true;
    payload["passed"] = serde_json::json!(passed);
    let restored: BigTwoState =
        serde_json::from_value(payload).expect("tampered state still decodes");
    assert!(restored.has_passed(leader));
    for action in [Action::Pass, Action::Play(vec![opening_card()])] {
        assert_eq!(
            refusal(&restored, &cards, leader, &action),
            BigTwoError::IllegalCombination,
            "action {action:?}"
        );
    }
    // Turn order still outranks the inconsistency: a seat that is
    // not to act is told so, not handed the state's problem.
    let other = SEATS
        .iter()
        .copied()
        .find(|seat| *seat != leader)
        .expect("another seat");
    assert_eq!(
        refusal(&restored, &cards, other, &Action::Pass),
        BigTwoError::NotYourTurn(other.0)
    );
}
