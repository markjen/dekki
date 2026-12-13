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
//!
//! A second test exhausts the smaller selections the five-card counts do
//! not reach: every 1-, 2-, 3- and 4-card subset of the deck, checked
//! against an oracle built from the pinned rank and suit orders, plus the
//! comparator over every ordered pair of legal singles, pairs and triples.
//!
//! A third test checks every five-card hand against that same oracle
//! per hand — kind, category and tie-break key — where the counts test
//! above checks only the aggregate totals, so a classifier that swapped
//! two categories (or mis-keyed a flush, house or four) while preserving
//! the totals would still fail.

use dekki_game_bigtwo::classify_selection;
use dekki_game_bigtwo::{Combination, CombinationKind, beats, classify, classify_kind};
use dekki_rules_core::{Card, Rank, Suit};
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

/// Pinned Big Two rank order, low to high (`docs/rules/big-two.md`).
const RANK_ORDER: [Rank; 13] = [
    Rank::Three,
    Rank::Four,
    Rank::Five,
    Rank::Six,
    Rank::Seven,
    Rank::Eight,
    Rank::Nine,
    Rank::Ten,
    Rank::Jack,
    Rank::Queen,
    Rank::King,
    Rank::Ace,
    Rank::Two,
];

/// Pinned Big Two suit order, low to high.
const SUIT_ORDER: [Suit; 4] = [Suit::Diamonds, Suit::Clubs, Suit::Hearts, Suit::Spades];

/// Oracle single-card key: rank first, then suit, derived from the pinned
/// orders above rather than from the crate's own `card_key`.
fn oracle_key(card: Card) -> u32 {
    let rank = RANK_ORDER
        .iter()
        .position(|candidate| *candidate == card.rank())
        .expect("every rank is in the pinned order");
    let suit = SUIT_ORDER
        .iter()
        .position(|candidate| *candidate == card.suit())
        .expect("every suit is in the pinned order");
    u32::try_from(rank * 4 + suit).expect("key fits in u32")
}

/// Oracle kind for a 1- to 4-card selection: a single always, a pair or
/// triple only on equal ranks, and never a four-card combination.
fn oracle_kind(cards: &[Card]) -> Option<CombinationKind> {
    match cards.len() {
        1 => Some(CombinationKind::Single),
        2 if cards[0].rank() == cards[1].rank() => Some(CombinationKind::Pair),
        3 if cards.iter().all(|card| card.rank() == cards[0].rank()) => {
            Some(CombinationKind::Triple)
        }
        _ => None,
    }
}

#[test]
fn exhaustive_small_combination_classifier_and_comparator() {
    let deck = Card::standard_deck();
    assert_eq!(deck.len(), 52);
    // The oracle keys are a permutation of 0..52: 3♦ lowest, 2♠ highest.
    let mut keys: Vec<u32> = deck.iter().map(|card| oracle_key(*card)).collect();
    keys.sort_unstable();
    assert_eq!(keys, (0..52).collect::<Vec<u32>>());

    // C(52, n) totals and legal counts for n = 1..=4: every single, the
    // 13 * C(4, 2) = 78 pairs, the 13 * C(4, 3) = 52 triples, no fours.
    let expected_totals = [52u64, 1_326, 22_100, 270_725];
    let expected_legal = [52u64, 78, 52, 0];
    let mut legal: [Vec<Combination>; 3] = [Vec::new(), Vec::new(), Vec::new()];

    for size in 1..=4usize {
        let mut totals = 0u64;
        let mut legal_count = 0u64;
        let mut idx: Vec<usize> = (0..size).collect();
        loop {
            let cards: Vec<Card> = idx.iter().map(|position| deck[*position]).collect();
            totals += 1;
            let expected = oracle_kind(&cards);
            assert_eq!(
                classify_selection(&cards),
                expected,
                "selection type for {cards:?}"
            );
            // Reversed input classifies identically: order of the
            // selection never changes the combination.
            let reversed: Vec<Card> = cards.iter().rev().copied().collect();
            assert_eq!(
                classify(&reversed),
                classify(&cards),
                "permutation invariance for {cards:?}"
            );
            match (expected, classify(&cards)) {
                (Some(kind), Some(combination)) => {
                    legal_count += 1;
                    assert_eq!(combination.kind, kind, "kind for {cards:?}");
                    // Cards come back sorted by the pinned order and are
                    // exactly the selected cards.
                    let mut sorted = cards.clone();
                    sorted.sort_by_key(|card| oracle_key(*card));
                    assert_eq!(combination.cards, sorted, "sorted cards for {cards:?}");
                    // The tie-break key is the highest card's oracle key.
                    let highest = cards.iter().map(|card| oracle_key(*card)).max();
                    assert_eq!(Some(combination.key()), highest, "key for {cards:?}");
                    if size <= 3 {
                        legal[size - 1].push(combination);
                    }
                }
                (None, None) => {
                    // An illegal selection beats nothing of its own size
                    // and is beaten by nothing of its own size. The
                    // representative legal combination of the same size
                    // is built from the deck's first rank, so it exists
                    // from the first subset on (four-card selections
                    // have no legal representative).
                    assert!(!beats(&cards, &cards), "illegal {cards:?} beats itself");
                    let representative: Vec<Card> = SUIT_ORDER[..size.min(3)]
                        .iter()
                        .map(|suit| Card::new(RANK_ORDER[0], *suit))
                        .collect();
                    if representative.len() == size {
                        assert_eq!(
                            oracle_kind(&representative),
                            classify_selection(&representative)
                        );
                        assert!(
                            !beats(&cards, &representative),
                            "illegal {cards:?} beats a legal combination"
                        );
                        assert!(
                            !beats(&representative, &cards),
                            "legal combination beats illegal {cards:?}"
                        );
                    }
                }
                (expected, actual) => {
                    panic!("classify({cards:?}) = {actual:?}, oracle kind {expected:?}")
                }
            }
            // Advance to the next combination in lexicographic order.
            let mut position = size;
            let mut advanced = false;
            while position > 0 {
                position -= 1;
                if idx[position] < 52 - size + position {
                    idx[position] += 1;
                    for next in position + 1..size {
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
        assert_eq!(totals, expected_totals[size - 1], "C(52, {size}) subsets");
        assert_eq!(
            legal_count,
            expected_legal[size - 1],
            "legal {size}-card combinations"
        );
    }

    // Comparator: every ordered pair of legal singles, pairs and triples
    // is decided by the highest card alone, through both the method and
    // the free function; different sizes never beat each other.
    for (size, combinations) in legal.iter().enumerate() {
        assert_eq!(
            u64::try_from(combinations.len()).expect("count fits"),
            expected_legal[size]
        );
        for first in combinations {
            for second in combinations {
                let expected = oracle_key(
                    *first
                        .cards
                        .iter()
                        .max_by_key(|card| oracle_key(**card))
                        .expect("legal combination is non-empty"),
                ) > oracle_key(
                    *second
                        .cards
                        .iter()
                        .max_by_key(|card| oracle_key(**card))
                        .expect("legal combination is non-empty"),
                );
                assert_eq!(
                    first.beats(second),
                    expected,
                    "{:?} vs {:?}",
                    first.cards,
                    second.cards
                );
                assert_eq!(
                    beats(&first.cards, &second.cards),
                    expected,
                    "free beats {:?} vs {:?}",
                    first.cards,
                    second.cards
                );
            }
        }
    }
    for (first_size, first_set) in legal.iter().enumerate() {
        for (second_size, second_set) in legal.iter().enumerate() {
            if first_size == second_size {
                continue;
            }
            for first in first_set {
                for second in second_set {
                    assert!(
                        !first.beats(second),
                        "cross-size {:?} beats {:?}",
                        first.cards,
                        second.cards
                    );
                }
            }
        }
    }
}

/// Oracle rank value (3 low, 2 high) from the pinned rank order.
fn oracle_rank_value(card: Card) -> usize {
    RANK_ORDER
        .iter()
        .position(|candidate| *candidate == card.rank())
        .expect("every rank is in the pinned order")
}

/// Oracle suit value (♦ low, ♠ high) from the pinned suit order.
fn oracle_suit_value(card: Card) -> usize {
    SUIT_ORDER
        .iter()
        .position(|candidate| *candidate == card.suit())
        .expect("every suit is in the pinned order")
}

/// Oracle kind and tie-break key for a five-card hand, derived from the
/// pinned orders and the precedence in `docs/rules/big-two.md` (straight
/// < flush < full house < four of a kind + 1 < straight flush), not from
/// the crate's own classifier: a straight or straight flush keys by its
/// highest card, a flush by its rank bitmask (ranks compared high-to-low,
/// 2 high) times 4 plus its suit, a full house by its triple's rank, and
/// four of a kind by the four's rank — the pair and the kicker never
/// break a tie.
fn oracle_five_card(cards: &[Card]) -> Option<(CombinationKind, u32)> {
    let mut counts = [0u8; 13];
    for card in cards {
        counts[oracle_rank_value(*card)] += 1;
    }
    let flush = cards.iter().all(|card| card.suit() == cards[0].suit());
    let mut distinct = 0usize;
    let mut lowest = usize::MAX;
    let mut highest_rank = 0usize;
    for (rank, count) in counts.iter().enumerate() {
        if *count > 0 {
            distinct += 1;
            lowest = lowest.min(rank);
            highest_rank = highest_rank.max(rank);
        }
    }
    // Five distinct consecutive ranks, none of them a 2 (value 12, so the
    // highest rank value in a straight is the ace at 11).
    let straight = distinct == 5 && highest_rank - lowest == 4 && highest_rank <= 11;
    let rank_with = |wanted: u8| counts.iter().position(|count| *count == wanted);
    let highest = cards
        .iter()
        .map(|card| oracle_key(*card))
        .max()
        .expect("a five-card hand is non-empty");
    let rank_key = |rank: usize| u32::try_from(rank).expect("rank value fits in u32");
    if straight && flush {
        Some((CombinationKind::StraightFlush, highest))
    } else if let Some(quad) = rank_with(4) {
        Some((CombinationKind::FourOfAKind, rank_key(quad)))
    } else if let (Some(triple), Some(_pair)) = (rank_with(3), rank_with(2)) {
        Some((CombinationKind::FullHouse, rank_key(triple)))
    } else if flush {
        let bitmask = cards
            .iter()
            .fold(0u32, |mask, card| mask | (1u32 << oracle_rank_value(*card)));
        let suit = u32::try_from(oracle_suit_value(cards[0])).expect("suit value fits in u32");
        Some((CombinationKind::Flush, bitmask * 4 + suit))
    } else if straight {
        Some((CombinationKind::Straight, highest))
    } else {
        None
    }
}

#[test]
fn exhaustive_five_card_classifier_and_key_oracle() {
    let deck = Card::standard_deck();
    assert_eq!(deck.len(), 52);
    let mut totals = 0u64;
    // Legal hands per category, straight through straight flush.
    let mut legal_by_category = [0u64; 5];
    let mut sampled_illegal = 0u64;
    let mut hand = [deck[0]; 5];
    let mut idx = [0usize, 1, 2, 3, 4];
    loop {
        for (slot, position) in idx.iter().enumerate() {
            hand[slot] = deck[*position];
        }
        totals += 1;
        let expected = oracle_five_card(&hand);
        assert_eq!(
            classify_kind(&hand),
            expected.map(|(kind, _key)| kind),
            "kind for {hand:?}"
        );
        match expected {
            Some((kind, key)) => {
                let category = match kind {
                    CombinationKind::Straight => 1u8,
                    CombinationKind::Flush => 2,
                    CombinationKind::FullHouse => 3,
                    CombinationKind::FourOfAKind => 4,
                    CombinationKind::StraightFlush => 5,
                    other => panic!("five-card oracle returned {other:?}"),
                };
                legal_by_category[usize::from(category) - 1] += 1;
                assert_eq!(kind.category(), category, "category for {hand:?}");
                assert_eq!(
                    classify_selection(&hand),
                    Some(kind),
                    "selection type for {hand:?}"
                );
                let combination = classify(&hand)
                    .unwrap_or_else(|| panic!("legal five-card hand refused: {hand:?}"));
                assert_eq!(combination.kind, kind, "classify kind for {hand:?}");
                assert_eq!(combination.key(), key, "key for {hand:?}");
                // Cards come back sorted by the pinned order and are
                // exactly the selected cards; reversing the selection
                // classifies identically.
                let mut sorted = hand.to_vec();
                sorted.sort_by_key(|card| oracle_key(*card));
                assert_eq!(combination.cards, sorted, "sorted cards for {hand:?}");
                let reversed: Vec<Card> = hand.iter().rev().copied().collect();
                assert_eq!(
                    classify(&reversed),
                    Some(combination),
                    "permutation invariance for {hand:?}"
                );
            }
            None => {
                // `classify_kind` above is the allocation-free path; the
                // allocating `classify`/`classify_selection` agreement on
                // illegal hands is sampled deterministically so the test
                // stays fast over 2.58M illegal hands.
                if totals.is_multiple_of(997) {
                    sampled_illegal += 1;
                    assert_eq!(classify(&hand), None, "illegal {hand:?} classified");
                    assert_eq!(classify_selection(&hand), None, "illegal {hand:?} selected");
                }
            }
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
    assert_eq!(totals, 2_598_960, "C(52, 5) hands");
    assert_eq!(
        legal_by_category,
        [8_160, 5_116, 3_744, 624, 32],
        "legal hands per category, straight through straight flush"
    );
    assert!(sampled_illegal > 0, "no illegal hand was sampled");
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
