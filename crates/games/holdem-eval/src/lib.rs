//! Pure, allocation-free Texas Hold'em 5–7 card hand evaluator.
//!
//! Ranks the best five-card hand from 5, 6, or 7 cards into a compact total
//! order ([`HandRank`]) with exact ties, and exposes [`HandCategory`] and
//! human-readable labels for showdown UIs.

mod card;
mod tables;

use core::fmt;

pub use card::{Card, EvalError, Rank, Suit};
use tables::{STRAIGHT_HIGH, TOP5_PACKED};

/// Returns the crate identifier for smoke verification.
///
/// ```
/// assert_eq!(dekki_holdem_eval::crate_name(), "dekki-holdem-eval");
/// ```
#[must_use]
pub const fn crate_name() -> &'static str {
    "dekki-holdem-eval"
}

/// The nine standard poker hand categories, ordered from weakest to strongest.
#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum HandCategory {
    HighCard = 0,
    OnePair = 1,
    TwoPair = 2,
    ThreeOfAKind = 3,
    Straight = 4,
    Flush = 5,
    FullHouse = 6,
    FourOfAKind = 7,
    StraightFlush = 8,
}

impl HandCategory {
    /// All nine categories in ascending strength order.
    pub const ALL: [Self; 9] = [
        Self::HighCard,
        Self::OnePair,
        Self::TwoPair,
        Self::ThreeOfAKind,
        Self::Straight,
        Self::Flush,
        Self::FullHouse,
        Self::FourOfAKind,
        Self::StraightFlush,
    ];

    /// Returns the human-readable category name for showdown UIs.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::HighCard => "High Card",
            Self::OnePair => "One Pair",
            Self::TwoPair => "Two Pair",
            Self::ThreeOfAKind => "Three of a Kind",
            Self::Straight => "Straight",
            Self::Flush => "Flush",
            Self::FullHouse => "Full House",
            Self::FourOfAKind => "Four of a Kind",
            Self::StraightFlush => "Straight Flush",
        }
    }

    #[inline]
    const fn from_u8(value: u8) -> Self {
        match value {
            0 => Self::HighCard,
            1 => Self::OnePair,
            2 => Self::TwoPair,
            3 => Self::ThreeOfAKind,
            4 => Self::Straight,
            5 => Self::Flush,
            6 => Self::FullHouse,
            7 => Self::FourOfAKind,
            _ => Self::StraightFlush,
        }
    }
}

impl fmt::Display for HandCategory {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// Compact total-ordered rank of the best five-card Texas Hold'em hand.
///
/// Higher values beat lower values; equal values represent an exact tie (split pot).
///
/// ```
/// use dekki_holdem_eval::{Card, HandCategory, evaluate};
///
/// let royal: Vec<Card> = ["As", "Ks", "Qs", "Js", "Ts", "2c", "3d"]
///     .into_iter()
///     .map(|s| s.parse().unwrap())
///     .collect();
/// let wheel: Vec<Card> = ["Ah", "2d", "3c", "4s", "5h", "Kd", "9c"]
///     .into_iter()
///     .map(|s| s.parse().unwrap())
///     .collect();
///
/// let r1 = evaluate(&royal).unwrap();
/// let r2 = evaluate(&wheel).unwrap();
/// assert!(r1 > r2);
/// assert_eq!(r1.category(), HandCategory::StraightFlush);
/// assert!(r1.is_royal_flush());
/// assert_eq!(r1.display_name(), "Royal Flush");
/// assert_eq!(r2.category(), HandCategory::Straight);
/// assert_eq!(r2.display_name(), "Straight");
/// ```
#[derive(
    Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize,
)]
pub struct HandRank(u32);

impl HandRank {
    /// Returns the [`HandCategory`] of this ranked hand.
    #[must_use]
    #[inline]
    pub const fn category(self) -> HandCategory {
        HandCategory::from_u8((self.0 >> 20) as u8)
    }

    /// Returns `true` if this hand is an Ace-high straight flush (Royal Flush).
    #[must_use]
    #[inline]
    pub const fn is_royal_flush(self) -> bool {
        matches!(self.category(), HandCategory::StraightFlush)
            && ((self.0 >> 16) & 0xF) == Rank::Ace as u32
    }

    /// Returns the showdown UI label (`"Royal Flush"` for an Ace-high straight
    /// flush, otherwise the [`HandCategory::name`]).
    #[must_use]
    #[inline]
    pub const fn display_name(self) -> &'static str {
        if self.is_royal_flush() {
            "Royal Flush"
        } else {
            self.category().name()
        }
    }

    /// Returns the underlying packed total-order integer.
    #[must_use]
    #[inline]
    pub const fn raw(self) -> u32 {
        self.0
    }

    #[inline]
    const fn pack(cat: HandCategory, r0: u8, r1: u8, r2: u8, r3: u8, r4: u8) -> Self {
        Self(
            ((cat as u32) << 20)
                | ((r0 as u32) << 16)
                | ((r1 as u32) << 12)
                | ((r2 as u32) << 8)
                | ((r3 as u32) << 4)
                | (r4 as u32),
        )
    }

    #[inline]
    const fn from_cat_and_top5(cat: HandCategory, top5: u32) -> Self {
        Self(((cat as u32) << 20) | top5)
    }
}

impl fmt::Display for HandRank {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.display_name())
    }
}

/// Evaluates the best five-card hand from a slice of 5, 6, or 7 distinct cards.
///
/// # Errors
///
/// - [`EvalError::InvalidCardCount`] if `cards.len()` is not in `5..=7`.
/// - [`EvalError::DuplicateCard`] if any card appears more than once.
#[inline]
pub fn evaluate(cards: &[Card]) -> Result<HandRank, EvalError> {
    if !(5..=7).contains(&cards.len()) {
        return Err(EvalError::InvalidCardCount(cards.len()));
    }
    check_no_duplicates(cards)?;
    Ok(evaluate_slice_unchecked(cards))
}

/// Evaluates a five-card hand after checking for duplicate cards.
///
/// # Errors
///
/// Returns [`EvalError::DuplicateCard`] if any card appears more than once.
#[inline]
pub fn evaluate_5(cards: [Card; 5]) -> Result<HandRank, EvalError> {
    check_no_duplicates(&cards)?;
    Ok(evaluate_5_unchecked(cards))
}

/// Evaluates the best five-card hand from seven cards after checking for duplicate cards.
///
/// # Errors
///
/// Returns [`EvalError::DuplicateCard`] if any card appears more than once.
#[inline]
pub fn evaluate_7(cards: [Card; 7]) -> Result<HandRank, EvalError> {
    check_no_duplicates(&cards)?;
    Ok(evaluate_7_unchecked(cards))
}

/// Evaluates a five-card hand without checking for duplicate cards.
///
/// The caller must ensure all 5 cards are distinct; duplicate cards produce
/// an unspecified (but memory-safe) [`HandRank`].
#[must_use]
#[inline]
pub fn evaluate_5_unchecked(cards: [Card; 5]) -> HandRank {
    evaluate_slice_unchecked(&cards)
}

/// Evaluates the best five-card hand from seven cards without checking for duplicate cards.
///
/// The caller must ensure all 7 cards are distinct; duplicate cards produce
/// an unspecified (but memory-safe) [`HandRank`].
#[must_use]
#[inline]
pub fn evaluate_7_unchecked(cards: [Card; 7]) -> HandRank {
    evaluate_slice_unchecked(&cards)
}

#[inline]
fn check_no_duplicates(cards: &[Card]) -> Result<(), EvalError> {
    let mut seen: u64 = 0;
    for &card in cards {
        let bit = 1u64 << card.index();
        if (seen & bit) != 0 {
            return Err(EvalError::DuplicateCard(card));
        }
        seen |= bit;
    }
    Ok(())
}

/// Returns the highest set bit index (`0..13`) in a non-zero 13-bit rank mask.
#[inline]
const fn highest_rank(mask: u16) -> u8 {
    debug_assert!(mask != 0);
    (15 - mask.leading_zeros()) as u8
}

/// Core bitboard evaluator for 5, 6, or 7 distinct cards.
#[inline]
fn evaluate_slice_unchecked(cards: &[Card]) -> HandRank {
    let mut suit_masks = [0u16; 4];
    let mut ge1: u16 = 0;
    let mut ge2: u16 = 0;
    let mut ge3: u16 = 0;
    let mut ge4: u16 = 0;

    for &card in cards {
        let bit = 1u16 << card.rank_index();
        suit_masks[card.suit_index()] |= bit;

        let c1 = ge1 & bit;
        ge1 |= bit;
        let c2 = ge2 & c1;
        ge2 |= c1;
        let c3 = ge3 & c2;
        ge3 |= c2;
        ge4 |= c3;
    }

    // In 5..=7 distinct cards, at most one suit can have >= 5 cards, and a flush
    // cannot coexist with four of a kind or a full house (5 + 3 = 8 > 7).
    let flush_mask = if suit_masks[0].count_ones() >= 5 {
        suit_masks[0]
    } else if suit_masks[1].count_ones() >= 5 {
        suit_masks[1]
    } else if suit_masks[2].count_ones() >= 5 {
        suit_masks[2]
    } else if suit_masks[3].count_ones() >= 5 {
        suit_masks[3]
    } else {
        0
    };

    if flush_mask != 0 {
        let sf = STRAIGHT_HIGH[flush_mask as usize];
        if sf != 0 {
            return HandRank::pack(HandCategory::StraightFlush, sf - 1, 0, 0, 0, 0);
        }
        return HandRank::from_cat_and_top5(HandCategory::Flush, TOP5_PACKED[flush_mask as usize]);
    }

    if ge4 != 0 {
        let quads = highest_rank(ge4);
        let kicker = highest_rank(ge1 & !ge4);
        return HandRank::pack(HandCategory::FourOfAKind, quads, kicker, 0, 0, 0);
    }

    if ge3 != 0 {
        let trips = highest_rank(ge3);
        // `ge2` includes both pairs and any second three-of-a-kind in 6–7 card hands.
        let pair_candidates = ge2 & !(1u16 << trips);
        if pair_candidates != 0 {
            let pair = highest_rank(pair_candidates);
            return HandRank::pack(HandCategory::FullHouse, trips, pair, 0, 0, 0);
        }
    }

    let straight = STRAIGHT_HIGH[ge1 as usize];
    if straight != 0 {
        return HandRank::pack(HandCategory::Straight, straight - 1, 0, 0, 0, 0);
    }

    if ge3 != 0 {
        let trips = highest_rank(ge3);
        let kickers = ge1 & !ge3;
        let k0 = highest_rank(kickers);
        let k1 = highest_rank(kickers & !(1u16 << k0));
        return HandRank::pack(HandCategory::ThreeOfAKind, trips, k0, k1, 0, 0);
    }

    if ge2 != 0 {
        let p0 = highest_rank(ge2);
        let rest_pairs = ge2 & !(1u16 << p0);
        if rest_pairs != 0 {
            let p1 = highest_rank(rest_pairs);
            // Exclude only the two chosen pairs so a 3rd pair in 7 cards can serve as kicker.
            let kicker = highest_rank(ge1 & !((1u16 << p0) | (1u16 << p1)));
            return HandRank::pack(HandCategory::TwoPair, p0, p1, kicker, 0, 0);
        }

        let kickers = ge1 & !ge2;
        let k0 = highest_rank(kickers);
        let rem1 = kickers & !(1u16 << k0);
        let k1 = highest_rank(rem1);
        let k2 = highest_rank(rem1 & !(1u16 << k1));
        return HandRank::pack(HandCategory::OnePair, p0, k0, k1, k2, 0);
    }

    HandRank::from_cat_and_top5(HandCategory::HighCard, TOP5_PACKED[ge1 as usize])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_cards(s: &str) -> Vec<Card> {
        s.split_whitespace()
            .map(|tok| tok.parse::<Card>().expect("valid card token"))
            .collect()
    }

    fn eval(s: &str) -> HandRank {
        evaluate(&parse_cards(s)).expect("valid hand")
    }

    #[test]
    fn placeholder_smoke() {
        assert_eq!(crate_name(), "dekki-holdem-eval");
    }

    #[test]
    fn card_roundtrip_all_52() {
        for idx in 0..52u8 {
            let card = Card::from_index(idx).expect("valid index");
            assert_eq!(card.index(), idx);
            let formatted = card.to_string();
            let parsed: Card = formatted.parse().expect("valid format");
            assert_eq!(parsed, card);
            assert_eq!(Card::new(card.rank(), card.suit()), card);
        }
        assert!(Card::from_index(52).is_none());
    }

    #[test]
    fn validation_errors() {
        assert_eq!(
            evaluate(&parse_cards("As Ks Qs Js")),
            Err(EvalError::InvalidCardCount(4))
        );
        assert_eq!(
            evaluate(&parse_cards("As Ks Qs Js Ts 9s 8s 7s")),
            Err(EvalError::InvalidCardCount(8))
        );
        assert_eq!(
            evaluate(&parse_cards("As Ks Qs Js As")),
            Err(EvalError::DuplicateCard("As".parse().unwrap()))
        );
        assert_eq!("1s".parse::<Card>(), Err(EvalError::InvalidCardString));
        assert_eq!("Ax".parse::<Card>(), Err(EvalError::InvalidCardString));
        assert_eq!("Asd".parse::<Card>(), Err(EvalError::InvalidCardString));
        assert_eq!("".parse::<Card>(), Err(EvalError::InvalidCardString));
    }

    #[test]
    fn category_ordering_and_names() {
        let royal = eval("As Ks Qs Js Ts 2c 3d");
        let king_sf = eval("Ks Qs Js Ts 9s 2c 3d");
        let wheel_sf = eval("As 2s 3s 4s 5s Kd Qc");
        let quads = eval("Ah Ad Ac As 2h 3d 4c");
        let full_house = eval("Kh Kd Kc Qs Qd 2c 3d");
        let flush = eval("Ah Jh 9h 5h 2h Kc Qd");
        let broadway = eval("As Kd Qc Jh Td 2c 3s");
        let six_straight = eval("6s 5d 4c 3h 2s Kd Qc");
        let wheel = eval("As 2d 3c 4h 5s Kd Qc");
        let trips = eval("Qs Qd Qc Ah 9d 4c 2s");
        let two_pair = eval("Js Jd 8c 8h As 3d 2c");
        let one_pair = eval("Ts Td Ah Kc 9d 4c 2s");
        let high_card = eval("As Kd Jc 9h 7d 4c 2s");

        assert!(royal.is_royal_flush());
        assert_eq!(royal.display_name(), "Royal Flush");
        assert!(!king_sf.is_royal_flush());
        assert_eq!(king_sf.display_name(), "Straight Flush");
        assert_eq!(wheel_sf.category(), HandCategory::StraightFlush);
        assert_eq!(quads.category(), HandCategory::FourOfAKind);
        assert_eq!(full_house.category(), HandCategory::FullHouse);
        assert_eq!(flush.category(), HandCategory::Flush);
        assert_eq!(broadway.category(), HandCategory::Straight);
        assert_eq!(six_straight.category(), HandCategory::Straight);
        assert_eq!(wheel.category(), HandCategory::Straight);
        assert_eq!(trips.category(), HandCategory::ThreeOfAKind);
        assert_eq!(two_pair.category(), HandCategory::TwoPair);
        assert_eq!(one_pair.category(), HandCategory::OnePair);
        assert_eq!(high_card.category(), HandCategory::HighCard);

        let ladder = [
            high_card,
            one_pair,
            two_pair,
            trips,
            wheel,
            six_straight,
            broadway,
            flush,
            full_house,
            quads,
            wheel_sf,
            king_sf,
            royal,
        ];
        for pair in ladder.windows(2) {
            assert!(pair[0] < pair[1], "expected {:?} < {:?}", pair[0], pair[1]);
        }
    }

    #[test]
    fn seven_card_tricky_edge_cases() {
        // 6-card flush containing a lower straight flush must choose the straight flush.
        let sf_over_ace_flush = eval("As 9s 8s 7s 6s 5s 2c");
        assert_eq!(sf_over_ace_flush.category(), HandCategory::StraightFlush);
        assert!(!sf_over_ace_flush.is_royal_flush());

        // Wheel straight flush with Ace and King of same suit.
        let wheel_sf_with_king = eval("As Ks 5s 4s 3s 2s 9d");
        assert_eq!(wheel_sf_with_king.category(), HandCategory::StraightFlush);
        assert_eq!(wheel_sf_with_king, eval("As 2s 3s 4s 5s 9d Tc"));

        // 3 pairs in 7 cards: 3rd pair's rank must be eligible as kicker!
        let three_pairs_q_kicker = eval("As Ad Ks Kd Qs Qd 2c");
        let two_pairs_j_kicker = eval("As Ad Ks Kd Js 9c 2c");
        assert_eq!(three_pairs_q_kicker.category(), HandCategory::TwoPair);
        assert!(three_pairs_q_kicker > two_pairs_j_kicker);
        assert_eq!(three_pairs_q_kicker, eval("Ah Ac Kh Kc Qh 3d 2s"));

        // 2 trips in 7 cards: higher trips + lower trips as pair.
        let two_trips = eval("Ks Kd Kc Qs Qd Qc 2h");
        assert_eq!(two_trips.category(), HandCategory::FullHouse);
        assert_eq!(two_trips, eval("Kh Kd Kc Qh Qd 3s 2c"));

        // Quads with a higher pair on board: Ace must be the kicker.
        let quads_with_ace_pair = eval("7s 7d 7c 7h As Ad 2c");
        let quads_with_king_kicker = eval("7s 7d 7c 7h Ks Qd 2c");
        assert!(quads_with_ace_pair > quads_with_king_kicker);

        // Straight + Flush (non-straight-flush) -> Flush wins.
        let flush_over_straight = eval("As Js 9s 8s 7s 6d 5c");
        assert_eq!(flush_over_straight.category(), HandCategory::Flush);

        // 6-high straight beats wheel when both A and 6 are present.
        let six_high = eval("As 6d 5c 4h 3s 2d Kc");
        assert_eq!(six_high, eval("6s 5d 4c 3h 2s Kd Qc"));
        assert!(six_high > eval("As 5d 4c 3h 2s Kd Qc"));
    }

    #[test]
    fn splits_and_kickers() {
        // Board plays (exact split pot).
        let p1 = eval("As Ks Qs Js Ts 2h 3d");
        let p2 = eval("As Ks Qs Js Ts 9c 8d");
        assert_eq!(p1, p2);

        // Suit-independent tie on straight.
        let s1 = eval("Ah Kd Qs Jc Th 2d 3s");
        let s2 = eval("As Kc Qd Jh Ts 4c 7d");
        assert_eq!(s1, s2);

        // Counterfeited small pocket pair on two-pair board -> tie on A kicker.
        let board_and_p1 = eval("Ks Kd Qs Qd Ah 2c 2d");
        let board_and_p2 = eval("Ks Kd Qs Qd Ah 7c 6d");
        assert_eq!(board_and_p1, board_and_p2);

        // Kicker difference on one pair.
        let pair_k_kicker = eval("As Ad Kh 9c 4d 3s 2c");
        let pair_q_kicker = eval("As Ad Qh Jc Td 3s 2c");
        assert!(pair_k_kicker > pair_q_kicker);
    }
}
