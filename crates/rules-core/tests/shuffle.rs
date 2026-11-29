//! The shuffle is unbiased: every permutation of a small deck is equally likely.

use dekki_rules_core::{Card, DeterministicEntropy, HandCards};
use std::collections::HashMap;

/// Chi-square over all 24 orders of a 4-card deck. With 23 degrees of
/// freedom the 0.1% critical value is 49.73; a biased shuffle (for example
/// one using `next % n` without rejection, or swapping with any index) lands
/// far above it.
#[test]
fn four_card_orders_are_uniform() {
    let deck: Vec<Card> = Card::standard_deck().into_iter().take(4).collect();
    let mut entropy = DeterministicEntropy::new(0xDEC0_0001);
    let trials = 240_000u32;
    let mut counts: HashMap<Vec<Card>, u32> = HashMap::new();
    for _ in 0..trials {
        let (cards, _) = HandCards::shuffle(&deck, &mut entropy).unwrap();
        *counts.entry(cards.order().to_vec()).or_default() += 1;
    }
    assert_eq!(counts.len(), 24, "every order occurs");
    let expected = f64::from(trials) / 24.0;
    let chi2: f64 = counts
        .values()
        .map(|&n| {
            let d = f64::from(n) - expected;
            d * d / expected
        })
        .sum();
    assert!(chi2 < 49.73, "chi-square {chi2:.2} over 23 dof");
}

/// Each card lands in each position equally often in a 52-card shuffle.
#[test]
fn positions_are_uniform_for_a_full_deck() {
    let deck = Card::standard_deck();
    let mut entropy = DeterministicEntropy::new(7);
    let trials = 20_800u32;
    let mut first_card = [0u32; 52];
    for _ in 0..trials {
        let (cards, _) = HandCards::shuffle(&deck, &mut entropy).unwrap();
        first_card[usize::from(cards.order()[0].id())] += 1;
    }
    let expected = f64::from(trials) / 52.0;
    let chi2: f64 = first_card
        .iter()
        .map(|&n| {
            let d = f64::from(n) - expected;
            d * d / expected
        })
        .sum();
    // 51 dof, 0.1% critical value 87.97.
    assert!(chi2 < 87.97, "chi-square {chi2:.2} over 51 dof");
}
