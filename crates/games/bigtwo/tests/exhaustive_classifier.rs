//! Exhaustive classifier test: every five-card hand from a 52-card deck.
//!
//! C(52, 5) = 2,598,960 hands. The expected counts are the combinatorial
//! counts for the pinned variant (straights only 3-4-5-6-7 through
//! 10-J-Q-K-A, so the A-2-3-4-5 and 2-3-4-5-6 sequences are not straights):
//!
//! * straight flush: 8 sequences × 4 suits = 32
//! * four of a kind: 13 ranks × 48 kickers = 624
//! * full house: 13 × C(4,3) × 12 × C(4,2) = 3,744
//! * flush (not a straight): 4 × (C(13,5) − 8) = 5,116
//! * straight (not a flush): 8 × (4⁵ − 4) = 8,160
//! * not a legal five-card combination: 2,581,284

use dekki_game_bigtwo::{CombinationKind, classify_kind};
use dekki_rules_core::Card;
use proptest::prelude::*;
use proptest::sample::subsequence;

#[test]
fn exhaustive_five_card_classifier_counts() {
    let deck = Card::standard_deck();
    let mut counts = [0u64; 6]; // straight flush, four, house, flush, straight, illegal
    let mut hand = [deck[0]; 5];
    let mut idx = [0usize, 1, 2, 3, 4];
    loop {
        for (slot, position) in idx.iter().enumerate() {
            hand[slot] = deck[*position];
        }
        match classify_kind(&hand) {
            Some(CombinationKind::StraightFlush) => counts[0] += 1,
            Some(CombinationKind::FourOfAKind) => counts[1] += 1,
            Some(CombinationKind::FullHouse) => counts[2] += 1,
            Some(CombinationKind::Flush) => counts[3] += 1,
            Some(CombinationKind::Straight) => counts[4] += 1,
            Some(_) | None => counts[5] += 1,
        }
        // Advance to the next combination in lexicographic order.
        let mut position = 5;
        let mut advanced = false;
        while position > 0 {
            position -= 1;
            if idx[position] < 52 - 5 + position {
                idx[position] += 1;
                for next in position + 1..5 {
                    idx[next] = idx[next - 1] + 1;
                }
                advanced = true;
                break;
            }
        }
        if !advanced {
            break;
        }
    }
    assert_eq!(
        counts,
        [32, 624, 3_744, 5_116, 8_160, 2_581_284],
        "category counts over all five-card hands"
    );
    assert_eq!(counts.iter().sum::<u64>(), 2_598_960);
}

proptest! {
    /// `beats` agrees with the (category, key) order on random pairs of
    /// five-card hands, and is irreflexive.
    #[test]
    fn beats_matches_category_and_key_order(
        first in subsequence(Card::standard_deck(), 5),
        second in subsequence(Card::standard_deck(), 5),
    ) {
        let first_combo = dekki_game_bigtwo::classify(&first);
        let second_combo = dekki_game_bigtwo::classify(&second);
        match (&first_combo, &second_combo) {
            (Some(a), Some(b)) => {
                let expected = if a.kind == b.kind {
                    a.key() > b.key()
                } else {
                    // Different kinds with the same card count only happen
                    // for five-card hands, where the category decides.
                    a.kind.category() > b.kind.category()
                };
                prop_assert_eq!(a.beats(b), expected);
                prop_assert!(!(a.beats(b) && b.beats(a)));
                prop_assert!(!a.beats(a));
                prop_assert!(!b.beats(b));
            }
            _ => {
                // An illegal hand beats nothing and is beaten by nothing.
                prop_assert!(!dekki_game_bigtwo::beats(&first, &second));
                prop_assert!(!dekki_game_bigtwo::beats(&second, &first));
            }
        }
    }
}
