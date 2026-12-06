//! Card identifiers.
//!
//! The four MVP games each use a single deck, so a card's face is its
//! identity (`docs/architecture.md`, portable backend). A variant that adds
//! duplicate faces needs separate internal IDs; this type would gain a copy
//! index then.

use std::fmt;

/// A suit, in the canonical sort order ♣ ♦ ♥ ♠ used by Hearts and Euchre
/// (`docs/ui-design.md`). Games with another order (Big Two) sort themselves.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize,
)]
pub enum Suit {
    /// ♣
    Clubs,
    /// ♦
    Diamonds,
    /// ♥
    Hearts,
    /// ♠
    Spades,
}

impl Suit {
    /// All suits in canonical order.
    pub const ALL: [Self; 4] = [Self::Clubs, Self::Diamonds, Self::Hearts, Self::Spades];

    const fn index(self) -> u8 {
        self as u8
    }
}

/// A rank, low to high with ace high. Games that rank differently (Big Two's
/// 2 high, Euchre's bowers) compare through their own functions.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Rank {
    /// 2
    Two,
    /// 3
    Three,
    /// 4
    Four,
    /// 5
    Five,
    /// 6
    Six,
    /// 7
    Seven,
    /// 8
    Eight,
    /// 9
    Nine,
    /// 10
    Ten,
    /// J
    Jack,
    /// Q
    Queen,
    /// K
    King,
    /// A
    Ace,
}

impl Rank {
    /// All ranks, low to high.
    pub const ALL: [Self; 13] = [
        Self::Two,
        Self::Three,
        Self::Four,
        Self::Five,
        Self::Six,
        Self::Seven,
        Self::Eight,
        Self::Nine,
        Self::Ten,
        Self::Jack,
        Self::Queen,
        Self::King,
        Self::Ace,
    ];

    const fn index(self) -> u8 {
        self as u8
    }
}

/// One card face. The wire and audit identifier is [`Card::id`]:
/// `suit * 13 + rank`, so 0 is 2♣ and 51 is A♠.
#[derive(
    Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize,
)]
pub struct Card(u8);

impl Card {
    /// The card with this rank and suit.
    #[must_use]
    pub const fn new(rank: Rank, suit: Suit) -> Self {
        Self(suit.index() * 13 + rank.index())
    }

    /// The card with this identifier, if it is in `0..52`.
    #[must_use]
    pub const fn from_id(id: u8) -> Option<Self> {
        if id < 52 { Some(Self(id)) } else { None }
    }

    /// The stable identifier used in canonical deck bytes and audit records.
    #[must_use]
    pub const fn id(self) -> u8 {
        self.0
    }

    /// The card's rank.
    #[must_use]
    pub const fn rank(self) -> Rank {
        Rank::ALL[(self.0 % 13) as usize]
    }

    /// The card's suit.
    #[must_use]
    pub const fn suit(self) -> Suit {
        Suit::ALL[(self.0 / 13) as usize]
    }

    /// The 52-card deck in identifier order (Hearts, Hold'em, Big Two).
    #[must_use]
    pub fn standard_deck() -> Vec<Self> {
        (0..52).map(Self).collect()
    }

    /// The 24-card Euchre deck: 9 through ace in every suit.
    #[must_use]
    pub fn euchre_deck() -> Vec<Self> {
        Self::standard_deck()
            .into_iter()
            .filter(|c| c.rank() >= Rank::Nine)
            .collect()
    }
}

impl fmt::Debug for Card {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

impl fmt::Display for Card {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let rank = [
            "2", "3", "4", "5", "6", "7", "8", "9", "10", "J", "Q", "K", "A",
        ][self.rank() as usize];
        let suit = ["♣", "♦", "♥", "♠"][self.suit() as usize];
        write!(f, "{rank}{suit}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_round_trip_rank_and_suit() {
        for suit in Suit::ALL {
            for rank in Rank::ALL {
                let card = Card::new(rank, suit);
                assert_eq!((card.rank(), card.suit()), (rank, suit));
                assert_eq!(Card::from_id(card.id()), Some(card));
            }
        }
        assert_eq!(Card::from_id(52), None);
        assert_eq!(Card::new(Rank::Two, Suit::Clubs).id(), 0);
        assert_eq!(Card::new(Rank::Ace, Suit::Spades).id(), 51);
        assert_eq!(Card::new(Rank::Queen, Suit::Spades).to_string(), "Q♠");
    }

    #[test]
    fn deck_compositions() {
        assert_eq!(Card::standard_deck().len(), 52);
        let euchre = Card::euchre_deck();
        assert_eq!(euchre.len(), 24);
        assert!(euchre.iter().all(|c| c.rank() >= Rank::Nine));
    }
}
