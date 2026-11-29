//! Exhaustive 5-card verification (all 2,598,960 hands -> 7,462 equivalence classes)
//! and proptest cross-checks against an independent slow reference evaluator.

use dekki_holdem_eval::{Card, HandCategory, evaluate, evaluate_5_unchecked};
use proptest::prelude::*;

/// Independent, intentionally simple textbook 5-card evaluator used as an oracle.
fn reference_eval_5(cards: [Card; 5]) -> (HandCategory, [u8; 5]) {
    let mut ranks = [0u8; 5];
    let mut suits = [0u8; 5];
    for i in 0..5 {
        ranks[i] = cards[i].rank().index();
        suits[i] = cards[i].suit().index();
    }
    ranks.sort_unstable_by(|a, b| b.cmp(a));

    let is_flush = suits[0] == suits[1]
        && suits[1] == suits[2]
        && suits[2] == suits[3]
        && suits[3] == suits[4];

    let is_wheel = ranks == [12, 3, 2, 1, 0];
    let is_regular_straight = ranks[0] == ranks[1] + 1
        && ranks[1] == ranks[2] + 1
        && ranks[2] == ranks[3] + 1
        && ranks[3] == ranks[4] + 1;
    let is_straight = is_regular_straight || is_wheel;

    if is_flush && is_straight {
        let high = if is_wheel { 3 } else { ranks[0] };
        return (HandCategory::StraightFlush, [high, 0, 0, 0, 0]);
    }

    // Count rank multiplicities.
    let mut counts = [0u8; 13];
    for &r in &ranks {
        counts[r as usize] += 1;
    }

    // Collect (count, rank) pairs sorted by (count desc, rank desc).
    let mut groups: Vec<(u8, u8)> = counts
        .iter()
        .enumerate()
        .filter(|&(_, &c)| c > 0)
        .map(|(r, &c)| (c, r as u8))
        .collect();
    groups.sort_unstable_by(|a, b| b.cmp(a));

    if groups[0].0 == 4 {
        return (
            HandCategory::FourOfAKind,
            [groups[0].1, groups[1].1, 0, 0, 0],
        );
    }
    if groups[0].0 == 3 && groups[1].0 == 2 {
        return (HandCategory::FullHouse, [groups[0].1, groups[1].1, 0, 0, 0]);
    }
    if is_flush {
        return (HandCategory::Flush, ranks);
    }
    if is_straight {
        let high = if is_wheel { 3 } else { ranks[0] };
        return (HandCategory::Straight, [high, 0, 0, 0, 0]);
    }
    if groups[0].0 == 3 {
        return (
            HandCategory::ThreeOfAKind,
            [groups[0].1, groups[1].1, groups[2].1, 0, 0],
        );
    }
    if groups[0].0 == 2 && groups[1].0 == 2 {
        return (
            HandCategory::TwoPair,
            [groups[0].1, groups[1].1, groups[2].1, 0, 0],
        );
    }
    if groups[0].0 == 2 {
        return (
            HandCategory::OnePair,
            [groups[0].1, groups[1].1, groups[2].1, groups[3].1, 0],
        );
    }
    (HandCategory::HighCard, ranks)
}

/// Evaluates 5, 6, or 7 cards by brute-forcing all C(n, 5) five-card subsets.
fn reference_eval_any(cards: &[Card]) -> (HandCategory, [u8; 5]) {
    let n = cards.len();
    assert!((5..=7).contains(&n));
    let mut best: Option<(HandCategory, [u8; 5])> = None;
    for a in 0..n {
        for b in (a + 1)..n {
            for c in (b + 1)..n {
                for d in (c + 1)..n {
                    for e in (d + 1)..n {
                        let score =
                            reference_eval_5([cards[a], cards[b], cards[c], cards[d], cards[e]]);
                        best = Some(match best {
                            Some(cur) if cur >= score => cur,
                            _ => score,
                        });
                    }
                }
            }
        }
    }
    best.expect("at least one 5-card subset")
}

#[test]
fn exhaustive_five_card_hands_match_known_frequencies_and_equivalence_classes() {
    let mut deck = [Card::from_index(0).unwrap(); 52];
    for (i, slot) in deck.iter_mut().enumerate() {
        *slot = Card::from_index(i as u8).unwrap();
    }

    let mut category_counts = [0u64; 9];
    let mut royal_flush_count = 0u64;
    let mut distinct_per_category: [Vec<u32>; 9] = Default::default();

    for a in 0..52 {
        for b in (a + 1)..52 {
            for c in (b + 1)..52 {
                for d in (c + 1)..52 {
                    for e in (d + 1)..52 {
                        let rank =
                            evaluate_5_unchecked([deck[a], deck[b], deck[c], deck[d], deck[e]]);
                        let cat = rank.category() as usize;
                        category_counts[cat] += 1;
                        if rank.is_royal_flush() {
                            royal_flush_count += 1;
                        }
                        distinct_per_category[cat].push(rank.raw());
                    }
                }
            }
        }
    }

    // Known exact 5-card poker hand frequencies across C(52, 5) = 2,598,960 hands.
    let expected_counts: [u64; 9] = [
        1_302_540, // HighCard
        1_098_240, // OnePair
        123_552,   // TwoPair
        54_912,    // ThreeOfAKind
        10_200,    // Straight
        5_108,     // Flush
        3_744,     // FullHouse
        624,       // FourOfAKind
        40,        // StraightFlush (36 non-royal + 4 royal)
    ];
    assert_eq!(category_counts.iter().sum::<u64>(), 2_598_960);
    assert_eq!(category_counts, expected_counts);
    assert_eq!(royal_flush_count, 4);

    // Known exact equivalence class counts totaling 7,462 distinct 5-card hands.
    let expected_classes: [usize; 9] = [
        1_277, // HighCard
        2_860, // OnePair
        858,   // TwoPair
        858,   // ThreeOfAKind
        10,    // Straight
        1_277, // Flush
        156,   // FullHouse
        156,   // FourOfAKind
        10,    // StraightFlush
    ];
    let mut total_classes = 0usize;
    for cat in 0..9 {
        distinct_per_category[cat].sort_unstable();
        distinct_per_category[cat].dedup();
        assert_eq!(
            distinct_per_category[cat].len(),
            expected_classes[cat],
            "equivalence class mismatch for category {:?}",
            HandCategory::ALL[cat]
        );
        total_classes += distinct_per_category[cat].len();
    }
    assert_eq!(total_classes, 7_462);
}

fn distinct_cards_strategy(len: usize) -> impl Strategy<Value = Vec<Card>> {
    proptest::sample::subsequence((0..52u8).collect::<Vec<_>>(), len)
        .prop_shuffle()
        .prop_map(|indices| {
            indices
                .into_iter()
                .map(|i| Card::from_index(i).unwrap())
                .collect()
        })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(2_000))]

    #[test]
    fn proptest_5_to_7_card_pairs_match_reference_oracle(
        len in 5usize..=7,
        hand1 in distinct_cards_strategy(7),
        hand2 in distinct_cards_strategy(7),
    ) {
        let h1 = &hand1[..len];
        let h2 = &hand2[..len];

        let fast1 = evaluate(h1).unwrap();
        let fast2 = evaluate(h2).unwrap();
        let ref1 = reference_eval_any(h1);
        let ref2 = reference_eval_any(h2);

        prop_assert_eq!(fast1.category(), ref1.0);
        prop_assert_eq!(fast2.category(), ref2.0);
        prop_assert_eq!(fast1.cmp(&fast2), ref1.cmp(&ref2));
    }

    #[test]
    fn proptest_seven_card_permutation_invariant(
        hand in distinct_cards_strategy(7),
        perm in Just((0..7usize).collect::<Vec<_>>()).prop_shuffle(),
    ) {
        let permuted: Vec<Card> = perm.into_iter().map(|i| hand[i]).collect();
        let r1 = evaluate(&hand).unwrap();
        let r2 = evaluate(&permuted).unwrap();
        prop_assert_eq!(r1, r2);
    }
}
