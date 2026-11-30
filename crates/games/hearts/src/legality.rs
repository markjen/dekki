//! Play legality: the `Legal` predicate from `spec/Hearts.tla`, plus the
//! pass validation. Every refusal carries an [`IllegalReason`] so the UI
//! can explain it; see [`explain`](crate::state::explain).

use dekki_rules_core::{Card, Seat, Suit};

use crate::rules::{TWO_OF_CLUBS, is_point};
use crate::state::{Error, IllegalReason, Phase, State};

/// The reason `card` is illegal for `seat` to play now, or `None` when
/// it is legal. `hand` is the seat's current hand.
///
/// This is the `Legal` predicate of `spec/Hearts.tla`, with the turn and
/// possession checks added (the model only ever considers the acting
/// seat's cards):
/// - leading the first trick must be the 2♣;
/// - leading a heart needs hearts broken or a hand of only hearts;
/// - following suit is mandatory when the seat holds the led suit;
/// - no point card on the first trick unless the seat holds only points.
#[must_use]
pub fn play_reason(state: &State, hand: &[Card], seat: Seat, card: Card) -> Option<IllegalReason> {
    if state.phase != Phase::Playing {
        return Some(IllegalReason::WrongPhase);
    }
    if state.turn != seat {
        return Some(IllegalReason::NotYourTurn);
    }
    if !hand.contains(&card) {
        return Some(IllegalReason::NotInHand);
    }
    if state.trick.is_empty() {
        if state.trick_number == 1 && card != TWO_OF_CLUBS {
            return Some(IllegalReason::MustLeadTwoOfClubs);
        }
        if card.suit() == Suit::Hearts
            && !state.hearts_broken
            && !hand.iter().all(|c| c.suit() == Suit::Hearts)
        {
            return Some(IllegalReason::HeartsNotBroken);
        }
        return None;
    }
    let led = state.trick[0].1.suit();
    if hand.iter().any(|c| c.suit() == led) && card.suit() != led {
        return Some(IllegalReason::MustFollowSuit(led));
    }
    if state.trick_number == 1 && is_point(card) && !hand.iter().all(|c| is_point(*c)) {
        return Some(IllegalReason::NoPointsOnFirstTrick);
    }
    None
}

/// Whether `card` is legal for `seat` to play now.
#[must_use]
pub fn is_legal_play(state: &State, hand: &[Card], seat: Seat, card: Card) -> bool {
    play_reason(state, hand, seat, card).is_none()
}

/// Every card in `hand` with its play reason: `None` when legal. This is
/// what the UI renders per card.
#[must_use]
pub fn card_legality(
    state: &State,
    hand: &[Card],
    seat: Seat,
) -> Vec<(Card, Option<IllegalReason>)> {
    hand.iter()
        .map(|card| (*card, play_reason(state, hand, seat, *card)))
        .collect()
}

/// The legal plays for `seat` now, lowest first: lowest rank, then
/// lowest suit in canonical order (♣ ♦ ♥ ♠).
#[must_use]
pub fn legal_plays(state: &State, hand: &[Card], seat: Seat) -> Vec<Card> {
    let mut plays: Vec<Card> = hand
        .iter()
        .copied()
        .filter(|card| is_legal_play(state, hand, seat, *card))
        .collect();
    plays.sort_by_key(|card| (card.rank(), card.suit()));
    plays
}

/// The lowest legal card for `seat` now, if any. This is the timeout
/// fallback for the playing phase (pinned by #75: lowest legal card).
#[must_use]
pub fn lowest_legal_play(state: &State, hand: &[Card], seat: Seat) -> Option<Card> {
    legal_plays(state, hand, seat).into_iter().next()
}

/// Validate a pass submission: three distinct cards, all in the seat's
/// hand. The seat, turn, phase, and already-passed checks live in the
/// engine; this checks only the cards.
pub fn check_pass(hand: &[Card], seat: Seat, picks: &[Card; 3]) -> Result<(), Error> {
    let mut seen = [false; 52];
    for card in picks {
        if seen[card.id() as usize] {
            return Err(Error::DuplicatePassCard(*card));
        }
        seen[card.id() as usize] = true;
        if !hand.contains(card) {
            return Err(Error::CardNotInHand(*card, seat));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::{QUEEN_OF_SPADES, is_point};
    use dekki_rules_core::{Rank, Suit};

    fn card(rank: Rank, suit: Suit) -> Card {
        Card::new(rank, suit)
    }

    /// A playing state with an empty trick, leader `turn`, and the given
    /// hand for the acting seat. Other fields are inert for legality.
    fn playing_state(trick_number: u8, hearts_broken: bool, turn: Seat) -> State {
        State {
            phase: Phase::Playing,
            direction: crate::rules::PassDirection::Hold,
            hand_number: 1,
            match_scores: [0; 4],
            target_score: 100,
            leader: turn,
            turn,
            trick: Vec::new(),
            trick_number,
            hearts_broken,
            taken: [Vec::new(), Vec::new(), Vec::new(), Vec::new()],
            passed: [false; 4],
            pass_picks: [None; 4],
            hand_scores: None,
        }
    }

    #[test]
    fn first_trick_must_lead_two_of_clubs() {
        let state = playing_state(1, false, Seat(1));
        let hand = [TWO_OF_CLUBS, card(Rank::Ace, Suit::Spades)];
        assert_eq!(play_reason(&state, &hand, Seat(1), TWO_OF_CLUBS), None);
        assert_eq!(
            play_reason(&state, &hand, Seat(1), card(Rank::Ace, Suit::Spades)),
            Some(IllegalReason::MustLeadTwoOfClubs)
        );
    }

    #[test]
    fn hearts_may_not_lead_before_broken_unless_only_hearts() {
        let state = playing_state(2, false, Seat(1));
        let mixed = [
            card(Rank::Ace, Suit::Hearts),
            card(Rank::Two, Suit::Diamonds),
        ];
        assert_eq!(
            play_reason(&state, &mixed, Seat(1), card(Rank::Ace, Suit::Hearts)),
            Some(IllegalReason::HeartsNotBroken)
        );
        assert_eq!(
            play_reason(&state, &mixed, Seat(1), card(Rank::Two, Suit::Diamonds)),
            None
        );
        let only_hearts = [card(Rank::Ace, Suit::Hearts), card(Rank::Two, Suit::Hearts)];
        assert_eq!(
            play_reason(&state, &only_hearts, Seat(1), card(Rank::Ace, Suit::Hearts)),
            None
        );
        let broken = playing_state(2, true, Seat(1));
        assert_eq!(
            play_reason(&broken, &mixed, Seat(1), card(Rank::Ace, Suit::Hearts)),
            None
        );
    }

    #[test]
    fn must_follow_the_led_suit_when_able() {
        let mut state = playing_state(3, true, Seat(2));
        state.trick = vec![(Seat(1), card(Rank::Five, Suit::Diamonds))];
        let hand = [
            card(Rank::Ace, Suit::Diamonds),
            card(Rank::Ace, Suit::Spades),
        ];
        assert_eq!(
            play_reason(&state, &hand, Seat(2), card(Rank::Ace, Suit::Spades)),
            Some(IllegalReason::MustFollowSuit(Suit::Diamonds))
        );
        assert_eq!(
            play_reason(&state, &hand, Seat(2), card(Rank::Ace, Suit::Diamonds)),
            None
        );
        // Void in the led suit: any card goes.
        let void = [card(Rank::Ace, Suit::Spades), card(Rank::Two, Suit::Clubs)];
        assert_eq!(
            play_reason(&state, &void, Seat(2), card(Rank::Ace, Suit::Spades)),
            None
        );
        assert_eq!(
            crate::state::explain(IllegalReason::MustFollowSuit(Suit::Diamonds)),
            "Must follow ♦"
        );
    }

    #[test]
    fn no_points_on_the_first_trick_unless_only_points() {
        let mut state = playing_state(1, false, Seat(2));
        state.trick = vec![(Seat(1), TWO_OF_CLUBS)];
        // Follower holds a non-point: the queen is barred.
        let hand = [QUEEN_OF_SPADES, card(Rank::Two, Suit::Spades)];
        assert_eq!(
            play_reason(&state, &hand, Seat(2), QUEEN_OF_SPADES),
            Some(IllegalReason::NoPointsOnFirstTrick)
        );
        assert_eq!(
            play_reason(&state, &hand, Seat(2), card(Rank::Two, Suit::Spades)),
            None
        );
        // Follower holds only points: the queen may be shed.
        let only_points = [QUEEN_OF_SPADES, card(Rank::Three, Suit::Hearts)];
        assert!(only_points.iter().all(|c| is_point(*c)));
        assert_eq!(
            play_reason(&state, &only_points, Seat(2), QUEEN_OF_SPADES),
            None
        );
    }

    #[test]
    fn wrong_turn_and_wrong_phase_have_reasons() {
        let state = playing_state(2, true, Seat(1));
        let hand = [card(Rank::Ace, Suit::Spades)];
        assert_eq!(
            play_reason(&state, &hand, Seat(2), card(Rank::Ace, Suit::Spades)),
            Some(IllegalReason::NotYourTurn)
        );
        assert_eq!(
            play_reason(&state, &hand, Seat(1), card(Rank::Two, Suit::Clubs)),
            Some(IllegalReason::NotInHand)
        );
        let mut passing = state.clone();
        passing.phase = Phase::Passing;
        assert_eq!(
            play_reason(&passing, &hand, Seat(1), card(Rank::Ace, Suit::Spades)),
            Some(IllegalReason::WrongPhase)
        );
    }
}
