//! Big Two card order.
//!
//! Rank order (low to high): `3 < 4 < 5 < 6 < 7 < 8 < 9 < 10 < J < Q < K < A < 2`.
//! Suit order (low to high): `♦ < ♣ < ♥ < ♠`.
//!
//! A single-card comparison key packs rank first, then suit, so `3♦` is 0
//! and `2♠` is 51. This is the same ordering as `CardVal` in
//! `spec/BigTwo.tla`: `(rank - 1) * 4 + suit` with rank 1 = 3 and suit 1 = ♦.

use dekki_rules_core::{Card, Rank, Suit};

/// Big Two rank value: 3 is 0, …, A is 11, 2 is 12.
#[must_use]
pub const fn rank_value(rank: Rank) -> u8 {
    match rank {
        Rank::Three => 0,
        Rank::Four => 1,
        Rank::Five => 2,
        Rank::Six => 3,
        Rank::Seven => 4,
        Rank::Eight => 5,
        Rank::Nine => 6,
        Rank::Ten => 7,
        Rank::Jack => 8,
        Rank::Queen => 9,
        Rank::King => 10,
        Rank::Ace => 11,
        Rank::Two => 12,
    }
}

/// Big Two suit value: ♦ is 0, ♣ is 1, ♥ is 2, ♠ is 3.
#[must_use]
pub const fn suit_value(suit: Suit) -> u8 {
    match suit {
        Suit::Diamonds => 0,
        Suit::Clubs => 1,
        Suit::Hearts => 2,
        Suit::Spades => 3,
    }
}

/// Single-card comparison key: rank first, then suit. `3♦` is 0, `2♠` is 51.
#[must_use]
pub const fn card_key(card: Card) -> u8 {
    rank_value(card.rank()) * 4 + suit_value(card.suit())
}

/// Sort cards ascending by Big Two order (rank, then suit).
pub fn sort_cards(cards: &mut [Card]) {
    cards.sort_by_key(|card| card_key(*card));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_order_matches_pinned_order() {
        assert_eq!(card_key(Card::new(Rank::Three, Suit::Diamonds)), 0);
        assert_eq!(card_key(Card::new(Rank::Two, Suit::Spades)), 51);
        assert!(
            card_key(Card::new(Rank::Three, Suit::Spades))
                < card_key(Card::new(Rank::Four, Suit::Diamonds))
        );
        assert!(
            card_key(Card::new(Rank::Ace, Suit::Spades))
                < card_key(Card::new(Rank::Two, Suit::Diamonds))
        );
        let mut cards = vec![
            Card::new(Rank::Two, Suit::Clubs),
            Card::new(Rank::Three, Suit::Spades),
            Card::new(Rank::Ace, Suit::Hearts),
        ];
        sort_cards(&mut cards);
        assert_eq!(
            cards,
            vec![
                Card::new(Rank::Three, Suit::Spades),
                Card::new(Rank::Ace, Suit::Hearts),
                Card::new(Rank::Two, Suit::Clubs),
            ]
        );
    }
}
