//! Pure Euchre rules: bowers, trick strength, follow-suit legality and
//! team scoring.
//!
//! These functions carry no state and do no I/O, so the TLA+ model
//! (`spec/Euchre.tla`) and the module (`super`) share them as the single
//! statement of the pinned ruleset (`docs/rules/euchre.md`).

use dekki_rules_core::{Card, Rank, Seat, Suit};

/// A team: seats 1 and 3 play together against seats 2 and 4.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Team {
    /// Seats 1 and 3.
    One,
    /// Seats 2 and 4.
    Two,
}

impl Team {
    /// The team's index into per-team arrays (`tricks`, `scores`).
    #[must_use]
    pub const fn index(self) -> usize {
        match self {
            Self::One => 0,
            Self::Two => 1,
        }
    }
}

/// The team `seat` plays on. Seats are 1-based; 1 and 3 are partners.
#[must_use]
pub const fn team_of(seat: Seat) -> Team {
    if seat.0 % 2 == 1 {
        Team::One
    } else {
        Team::Two
    }
}

/// The seat opposite `seat`: the partner on the same team.
#[must_use]
pub const fn partner(seat: Seat) -> Seat {
    Seat(if seat.0 <= 2 { seat.0 + 2 } else { seat.0 - 2 })
}

/// The next seat clockwise (seat order 1 -> 2 -> 3 -> 4 -> 1).
#[must_use]
pub const fn next_seat(seat: Seat) -> Seat {
    Seat(seat.0 % 4 + 1)
}

/// The suit of the same colour: clubs <-> spades, diamonds <-> hearts.
#[must_use]
pub const fn same_color(suit: Suit) -> Suit {
    match suit {
        Suit::Clubs => Suit::Spades,
        Suit::Spades => Suit::Clubs,
        Suit::Diamonds => Suit::Hearts,
        Suit::Hearts => Suit::Diamonds,
    }
}

/// Whether `card` is the right bower: the jack of the trump suit.
#[must_use]
pub fn is_right_bower(card: Card, trump: Suit) -> bool {
    card.rank() == Rank::Jack && card.suit() == trump
}

/// Whether `card` is the left bower: the jack of the same-colour suit.
#[must_use]
pub fn is_left_bower(card: Card, trump: Suit) -> bool {
    card.rank() == Rank::Jack && card.suit() == same_color(trump)
}

/// Whether `card` is either bower under `trump`.
#[must_use]
pub fn is_bower(card: Card, trump: Suit) -> bool {
    is_right_bower(card, trump) || is_left_bower(card, trump)
}

/// The suit `card` counts as under `trump`: both bowers count as trump.
#[must_use]
pub fn effective_suit(card: Card, trump: Suit) -> Suit {
    if is_bower(card, trump) {
        trump
    } else {
        card.suit()
    }
}

/// Whether `card` counts as trump under `trump`.
#[must_use]
pub fn is_trump(card: Card, trump: Suit) -> bool {
    effective_suit(card, trump) == trump
}

/// Strength of `card` inside a trick led with effective suit `led`.
///
/// Trump outranks the led suit, and the bowers outrank every other
/// trump card; a card of neither suit cannot win the trick. Values
/// only order cards within one trick: trump 8..14, led suit 2..7,
/// anything else 0.
#[must_use]
pub fn trick_strength(card: Card, trump: Suit, led: Suit) -> u8 {
    if is_bower(card, trump) {
        if is_right_bower(card, trump) { 14 } else { 13 }
    } else if card.suit() == trump {
        match card.rank() {
            Rank::Ace => 12,
            Rank::King => 11,
            Rank::Queen => 10,
            Rank::Ten => 9,
            Rank::Nine => 8,
            _ => 0,
        }
    } else if card.suit() == led {
        match card.rank() {
            Rank::Ace => 7,
            Rank::King => 6,
            Rank::Queen => 5,
            Rank::Jack => 4,
            Rank::Ten => 3,
            Rank::Nine => 2,
            _ => 0,
        }
    } else {
        0
    }
}

/// The winner of a trick: the seat whose card has the greatest
/// [`trick_strength`] against the led card's effective suit.
///
/// # Panics
///
/// Panics when `plays` is empty: a trick always has a lead card.
#[must_use]
pub fn trick_winner(plays: &[(Seat, Card)], trump: Suit) -> Seat {
    let led = effective_suit(plays[0].1, trump);
    plays
        .iter()
        .max_by_key(|(_, card)| (trick_strength(*card, trump, led), card.id()))
        .map(|(seat, _)| *seat)
        .expect("a trick has at least the lead card")
}

/// Whether `card` may be played from `hand` when the led effective
/// suit is `led`: a player holding a card of the led suit must follow
/// it (the left bower counts as trump, so it follows a trump lead and
/// does not follow its printed suit). With no led suit, any card may
/// be led.
#[must_use]
pub fn may_play(hand: &[Card], led: Option<Suit>, card: Card, trump: Suit) -> bool {
    let Some(led) = led else {
        return hand.contains(&card);
    };
    if !hand.contains(&card) {
        return false;
    }
    if hand.iter().any(|c| effective_suit(*c, trump) == led) {
        effective_suit(card, trump) == led
    } else {
        true
    }
}

/// The cards in `hand` that may be played when the led effective suit
/// is `led` (`None` leads the trick). Follows [`may_play`].
#[must_use]
pub fn legal_plays(hand: &[Card], led: Option<Suit>, trump: Suit) -> Vec<Card> {
    hand.iter()
        .copied()
        .filter(|card| may_play(hand, led, *card, trump))
        .collect()
}

/// How safe `card` is to discard: lower is safer. Trump is kept over
/// plain cards, the bowers over every other trump card, and within a
/// class the lower rank goes first.
#[must_use]
pub fn discard_value(card: Card, trump: Suit) -> u8 {
    if is_right_bower(card, trump) {
        20
    } else if is_left_bower(card, trump) {
        19
    } else if card.suit() == trump {
        match card.rank() {
            Rank::Ace => 18,
            Rank::King => 17,
            Rank::Queen => 16,
            Rank::Ten => 15,
            Rank::Nine => 14,
            _ => 13,
        }
    } else {
        match card.rank() {
            Rank::Ace => 6,
            Rank::King => 5,
            Rank::Queen => 4,
            Rank::Jack => 3,
            Rank::Ten => 2,
            Rank::Nine => 1,
            _ => 0,
        }
    }
}

/// Team points for one five-trick hand: `(team one, team two)`.
///
/// The makers (the team that named trump) score 1 for taking three or
/// four tricks, 2 for a march (all five), and 4 for a march while
/// playing alone. Taking two or fewer tricks is a euchre: the
/// defenders score 2, or 4 when a defender played alone
/// (`defender_alone`, only possible against a lone maker with the
/// defend-alone flip on).
#[must_use]
pub const fn score_hand(
    maker_team: Team,
    maker_tricks: u8,
    alone: bool,
    defender_alone: bool,
) -> (u8, u8) {
    let (makers, defenders) = if maker_tricks == 5 {
        (if alone { 4 } else { 2 }, 0)
    } else if maker_tricks >= 3 {
        (1, 0)
    } else {
        (0, if defender_alone { 4 } else { 2 })
    };
    match maker_team {
        Team::One => (makers, defenders),
        Team::Two => (defenders, makers),
    }
}

/// The match winner once `scores` reach `target`, if either team has.
#[must_use]
pub const fn match_winner(scores: [u8; 2], target: u8) -> Option<Team> {
    if scores[0] >= target {
        Some(Team::One)
    } else if scores[1] >= target {
        Some(Team::Two)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dekki_rules_core::Card;

    fn card(rank: Rank, suit: Suit) -> Card {
        Card::new(rank, suit)
    }

    #[test]
    fn teams_and_partners_are_fixed_opposites() {
        assert_eq!(team_of(Seat(1)), Team::One);
        assert_eq!(team_of(Seat(3)), Team::One);
        assert_eq!(team_of(Seat(2)), Team::Two);
        assert_eq!(team_of(Seat(4)), Team::Two);
        assert_eq!(partner(Seat(1)), Seat(3));
        assert_eq!(partner(Seat(3)), Seat(1));
        assert_eq!(partner(Seat(2)), Seat(4));
        assert_eq!(next_seat(Seat(4)), Seat(1));
    }

    #[test]
    fn bowers_count_as_trump() {
        let trump = Suit::Hearts;
        assert!(is_right_bower(card(Rank::Jack, Suit::Hearts), trump));
        assert!(is_left_bower(card(Rank::Jack, Suit::Diamonds), trump));
        assert!(!is_left_bower(card(Rank::Jack, Suit::Spades), trump));
        assert!(!is_bower(card(Rank::Queen, Suit::Hearts), trump));
        assert_eq!(
            effective_suit(card(Rank::Jack, Suit::Diamonds), trump),
            Suit::Hearts
        );
        assert_eq!(
            effective_suit(card(Rank::Jack, Suit::Spades), trump),
            Suit::Spades
        );
        assert_eq!(same_color(Suit::Clubs), Suit::Spades);
        assert_eq!(same_color(Suit::Diamonds), Suit::Hearts);
    }

    #[test]
    fn bower_ordering_decides_tricks() {
        let trump = Suit::Hearts;
        let plays = [
            (Seat(1), card(Rank::Ace, Suit::Hearts)),
            (Seat(2), card(Rank::Jack, Suit::Diamonds)),
            (Seat(3), card(Rank::Jack, Suit::Hearts)),
            (Seat(4), card(Rank::Nine, Suit::Hearts)),
        ];
        assert_eq!(trick_winner(&plays, trump), Seat(3));
        let led = effective_suit(card(Rank::Ace, Suit::Hearts), trump);
        assert!(
            trick_strength(card(Rank::Jack, Suit::Diamonds), trump, led)
                > trick_strength(card(Rank::Ace, Suit::Hearts), trump, led)
        );
        assert!(
            trick_strength(card(Rank::Ace, Suit::Spades), trump, led)
                < trick_strength(card(Rank::Nine, Suit::Hearts), trump, led)
        );
    }

    #[test]
    fn left_bower_must_follow_a_trump_lead() {
        let trump = Suit::Hearts;
        let hand = [
            card(Rank::Jack, Suit::Diamonds),
            card(Rank::Nine, Suit::Spades),
        ];
        // The left bower follows a trump lead, not its printed suit.
        assert!(!may_play(
            &hand,
            Some(Suit::Hearts),
            card(Rank::Nine, Suit::Spades),
            trump
        ));
        assert!(may_play(
            &hand,
            Some(Suit::Hearts),
            card(Rank::Jack, Suit::Diamonds),
            trump
        ));
        // ... and it does not follow a spades lead when a spade is held.
        assert!(!may_play(
            &hand,
            Some(Suit::Spades),
            card(Rank::Jack, Suit::Diamonds),
            trump
        ));
        assert!(may_play(
            &hand,
            Some(Suit::Spades),
            card(Rank::Nine, Suit::Spades),
            trump
        ));
        // With no spade in hand, any card may be shed on a spades lead.
        let void_hand = [
            card(Rank::Jack, Suit::Diamonds),
            card(Rank::Nine, Suit::Hearts),
        ];
        assert!(may_play(
            &void_hand,
            Some(Suit::Spades),
            card(Rank::Jack, Suit::Diamonds),
            trump
        ));
    }

    #[test]
    fn scoring_vectors_cover_march_alone_and_euchre() {
        assert_eq!(score_hand(Team::One, 5, true, false), (4, 0));
        assert_eq!(score_hand(Team::One, 5, false, false), (2, 0));
        assert_eq!(score_hand(Team::One, 4, true, false), (1, 0));
        assert_eq!(score_hand(Team::One, 3, false, false), (1, 0));
        assert_eq!(score_hand(Team::One, 2, false, false), (0, 2));
        assert_eq!(score_hand(Team::One, 0, false, false), (0, 2));
        assert_eq!(score_hand(Team::Two, 5, true, false), (0, 4));
        assert_eq!(score_hand(Team::Two, 2, false, false), (2, 0));
        // A lone defender who euchres the lone maker scores 4; a lone
        // maker still scores 4 for a march, or 1 for three or four.
        assert_eq!(score_hand(Team::One, 2, true, true), (0, 4));
        assert_eq!(score_hand(Team::Two, 0, true, true), (4, 0));
        assert_eq!(score_hand(Team::One, 5, true, true), (4, 0));
        assert_eq!(score_hand(Team::One, 3, true, true), (1, 0));
        assert_eq!(match_winner([9, 10], 10), Some(Team::Two));
        assert_eq!(match_winner([9, 9], 10), None);
    }
}
