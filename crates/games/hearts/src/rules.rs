//! Hearts rules: the pinned variant, its constants, and the pass rotation.
//!
//! The variant is pinned in `spec/Hearts.tla` (one hand) and
//! `spec/HeartsMatch.tla` (match play), and written up in
//! `docs/rules/hearts.md`:
//! - four seats, a standard 52-card deck, 13 cards each;
//! - pass rotation left, right, across, hold, by hand number;
//! - 2♣ leads the first trick;
//! - no point card on the first trick unless the player holds only point cards;
//! - hearts may not be led until broken unless the leader holds only hearts;
//! - Q♠ is 13 points, each heart is 1 point;
//! - shooting the moon (all 26 points) scores −26 for the shooter and 0
//!   for everyone else. The TLA+ model pins −16 because its bounded deck
//!   holds 16 points; the rule is the same — the shooter scores the
//!   negative of the hand's total points.
//! - a match plays hands until some player reaches the target score; the
//!   winners are all players tied for the lowest score (a tie is shared,
//!   not broken by extra hands).

use dekki_rules_core::{Card, Rank, Seat, Suit};

/// The module's rules version, pinned by every hand.
pub const RULES_VERSION: u32 = 1;

/// The default target score when [`HeartsRules::target_score`] is 0.
pub const DEFAULT_TARGET_SCORE: u32 = 100;

/// Points for the queen of spades.
pub const QUEEN_OF_SPADES_POINTS: i32 = 13;

/// Points for one heart.
pub const HEART_POINTS: i32 = 1;

/// Total points in a hand: 13 hearts plus the queen of spades.
pub const TOTAL_POINTS: i32 = 13 * HEART_POINTS + QUEEN_OF_SPADES_POINTS;

/// The moon score: the shooter takes every point, so they score the
/// negative of the hand total and everyone else scores 0.
pub const MOON_SCORE: i32 = -TOTAL_POINTS;

/// The 2♣, which leads the first trick.
pub const TWO_OF_CLUBS: Card = Card::new(Rank::Two, Suit::Clubs);

/// The queen of spades, worth [`QUEEN_OF_SPADES_POINTS`] points.
pub const QUEEN_OF_SPADES: Card = Card::new(Rank::Queen, Suit::Spades);

/// The variant options for a Hearts match.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct HeartsRules {
    /// The match target score. 0 means the default
    /// ([`DEFAULT_TARGET_SCORE`]).
    pub target_score: u32,
}

impl HeartsRules {
    /// The target score in force for this match.
    #[must_use]
    pub const fn effective_target(self) -> u32 {
        if self.target_score == 0 {
            DEFAULT_TARGET_SCORE
        } else {
            self.target_score
        }
    }
}

/// Which way the pass goes this hand.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize,
)]
pub enum PassDirection {
    /// Pass to the next seat clockwise.
    Left,
    /// Pass to the next seat counter-clockwise.
    Right,
    /// Pass to the opposite seat.
    Across,
    /// No pass this hand.
    Hold,
}

impl PassDirection {
    /// The pass direction for `hand_number` (1-based): left, right,
    /// across, hold, repeating. This is the rotation pinned by
    /// `spec/HeartsMatch.tla` (`DirectionFor`).
    #[must_use]
    pub const fn for_hand(hand_number: u32) -> Self {
        match hand_number % 4 {
            1 => Self::Left,
            2 => Self::Right,
            3 => Self::Across,
            _ => Self::Hold,
        }
    }

    /// The seat `seat` passes to, or `None` on a hold hand.
    #[must_use]
    pub const fn recipient(self, seat: Seat) -> Option<Seat> {
        let n = seat.0;
        match self {
            Self::Left => Some(Seat((n % 4) + 1)),
            Self::Right => Some(Seat(((n + 2) % 4) + 1)),
            Self::Across => Some(Seat(((n + 1) % 4) + 1)),
            Self::Hold => None,
        }
    }
}

/// Points a card is worth when taken in a trick.
#[must_use]
pub fn points(card: Card) -> i32 {
    if card.suit() == Suit::Hearts {
        HEART_POINTS
    } else if card == QUEEN_OF_SPADES {
        QUEEN_OF_SPADES_POINTS
    } else {
        0
    }
}

/// Whether a card is a point card (a heart or the queen of spades).
#[must_use]
pub fn is_point(card: Card) -> bool {
    points(card) > 0
}

/// The index of `seat` in a per-seat array (`Seat(1)` is index 0).
#[must_use]
pub const fn seat_index(seat: Seat) -> usize {
    (seat.0 - 1) as usize
}

/// The seat at per-seat array `index`.
#[must_use]
pub const fn index_seat(index: usize) -> Seat {
    Seat((index as u8) + 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pass_rotation_cycles_left_right_across_hold() {
        assert_eq!(
            (1..=8).map(PassDirection::for_hand).collect::<Vec<_>>(),
            vec![
                PassDirection::Left,
                PassDirection::Right,
                PassDirection::Across,
                PassDirection::Hold,
                PassDirection::Left,
                PassDirection::Right,
                PassDirection::Across,
                PassDirection::Hold,
            ]
        );
    }

    #[test]
    fn pass_recipients_match_the_model() {
        // Model PassTo: left (q%4)+1, right ((q+2)%4)+1, across ((q+1)%4)+1.
        for seat in [Seat(1), Seat(2), Seat(3), Seat(4)] {
            assert_eq!(
                PassDirection::Left.recipient(seat),
                Some(Seat((seat.0 % 4) + 1))
            );
            assert_eq!(
                PassDirection::Right.recipient(seat),
                Some(Seat(((seat.0 + 2) % 4) + 1))
            );
            assert_eq!(
                PassDirection::Across.recipient(seat),
                Some(Seat(((seat.0 + 1) % 4) + 1))
            );
            assert_eq!(PassDirection::Hold.recipient(seat), None);
        }
    }

    #[test]
    fn points_add_up_to_the_hand_total() {
        assert_eq!(points(QUEEN_OF_SPADES), 13);
        assert_eq!(
            Card::standard_deck()
                .iter()
                .map(|c| points(*c))
                .sum::<i32>(),
            TOTAL_POINTS
        );
        assert_eq!(TOTAL_POINTS, 26);
        assert_eq!(MOON_SCORE, -26);
    }
}
