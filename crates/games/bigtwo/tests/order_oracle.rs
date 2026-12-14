//! Card-order oracle for the Big Two module.
//!
//! Every other oracle in this crate uses `card_key` as a trusted helper
//! to sort and compare cards, and the combination, offered-actions and
//! transition oracles all inherit whatever order it encodes. The order
//! itself was pinned by only a few unit asserts in `order.rs` (the two
//! extreme cards and two adjacent-rank comparisons), so a transposed
//! rank or suit in the middle of the table would have passed every
//! suite while quietly reordering singles, pairs, flushes and the
//! offered-action list. This oracle derives the expected order
//! independently from the card-order section of
//! `docs/rules/big-two.md`:
//!
//! * rank order, low to high: `3 < 4 < 5 < 6 < 7 < 8 < 9 < 10 < J < Q
//!   < K < A < 2` — note `2` is highest, the reverse of the canonical
//!   `Rank` ordering in `dekki-rules-core`, where `Two` is lowest;
//! * suit order, low to high: `♦ < ♣ < ♥ < ♠` — note `♦` is lowest,
//!   where the canonical `Suit` ordering puts `♣` first;
//! * single cards compare rank first, then suit, so `3♦` is the lowest
//!   card in the deck and `2♠` the highest, and hands sort ascending
//!   by that order (`♦ ♣ ♥ ♠` within each rank).
//!
//! The oracle states both orders as literal tables transcribed from
//! the rules document and predicts every public order value from a
//! card's position in those tables, never from the code under test.
//! It also pins the divergence from the canonical orderings, so
//! "simplifying" the module to the derived `Ord` on `Rank`, `Suit` or
//! `Card` (identifier order) fails here instead of shipping.

use dekki_game_bigtwo::{card_key, opening_card, rank_value, sort_cards, suit_value};
use dekki_rules_core::{Card, Rank, Suit};

/// Ranks low to high, transcribed from `docs/rules/big-two.md`.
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

/// Suits low to high, transcribed from `docs/rules/big-two.md`.
const SUIT_ORDER: [Suit; 4] = [Suit::Diamonds, Suit::Clubs, Suit::Hearts, Suit::Spades];

fn oracle_rank_value(rank: Rank) -> u8 {
    let position = RANK_ORDER
        .iter()
        .position(|candidate| *candidate == rank)
        .expect("every rank is in the pinned order");
    u8::try_from(position).expect("rank position fits in u8")
}

fn oracle_suit_value(suit: Suit) -> u8 {
    let position = SUIT_ORDER
        .iter()
        .position(|candidate| *candidate == suit)
        .expect("every suit is in the pinned order");
    u8::try_from(position).expect("suit position fits in u8")
}

/// The single-card key the rules name: rank first, then suit.
fn oracle_key(card: Card) -> u8 {
    oracle_rank_value(card.rank()) * 4 + oracle_suit_value(card.suit())
}

/// The full deck in pinned ascending order: every rank low to high,
/// `♦ ♣ ♥ ♠` within each rank.
fn oracle_deck() -> Vec<Card> {
    RANK_ORDER
        .iter()
        .flat_map(|rank| SUIT_ORDER.iter().map(move |suit| Card::new(*rank, *suit)))
        .collect()
}

/// Deterministic shuffle (a small LCG Fisher–Yates) so the sort checks
/// cover scrambled inputs without a new dependency or a flaky seed.
fn shuffled(mut cards: Vec<Card>, seed: u64) -> Vec<Card> {
    let mut state = seed | 1;
    for index in (1..cards.len()).rev() {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        let swap_with = usize::try_from((state >> 33) % u64::try_from(index + 1).expect("fits"))
            .expect("index fits in usize");
        cards.swap(index, swap_with);
    }
    cards
}

#[test]
fn rank_and_suit_values_match_the_pinned_order() {
    // Every value is exactly the position in the transcribed table,
    // and the tables cover each rank and suit exactly once.
    let mut rank_values: Vec<u8> = Rank::ALL.iter().map(|rank| rank_value(*rank)).collect();
    for rank in Rank::ALL {
        assert_eq!(
            rank_value(rank),
            oracle_rank_value(rank),
            "rank value of {rank:?}"
        );
    }
    rank_values.sort_unstable();
    assert_eq!(rank_values, (0..13).collect::<Vec<u8>>());

    let mut suit_values: Vec<u8> = Suit::ALL.iter().map(|suit| suit_value(*suit)).collect();
    for suit in Suit::ALL {
        assert_eq!(
            suit_value(suit),
            oracle_suit_value(suit),
            "suit value of {suit:?}"
        );
    }
    suit_values.sort_unstable();
    assert_eq!(suit_values, (0..4).collect::<Vec<u8>>());

    // Strictly increasing along the pinned order, with the ends the
    // rules name: 3 lowest, 2 highest; ♦ lowest, ♠ highest.
    for pair in RANK_ORDER.windows(2) {
        assert!(rank_value(pair[0]) < rank_value(pair[1]), "{pair:?}");
    }
    for pair in SUIT_ORDER.windows(2) {
        assert!(suit_value(pair[0]) < suit_value(pair[1]), "{pair:?}");
    }
    assert_eq!(rank_value(Rank::Three), 0);
    assert_eq!(rank_value(Rank::Ace), 11);
    assert_eq!(rank_value(Rank::Two), 12);
    assert_eq!(suit_value(Suit::Diamonds), 0);
    assert_eq!(suit_value(Suit::Spades), 3);

    // The pinned order deliberately diverges from the canonical
    // derived orderings in dekki-rules-core: canonically Two < Ace
    // and Clubs < Diamonds, but in Big Two both comparisons flip.
    // Pinning the divergence keeps a future cleanup from collapsing
    // this module onto the derived Ord.
    assert!(Rank::Two < Rank::Ace);
    assert!(rank_value(Rank::Two) > rank_value(Rank::Ace));
    assert!(Suit::Clubs < Suit::Diamonds);
    assert!(suit_value(Suit::Diamonds) < suit_value(Suit::Clubs));
}

#[test]
fn card_key_is_the_pinned_single_card_order() {
    let deck = Card::standard_deck();
    assert_eq!(deck.len(), 52);

    // Every card's key is the oracle key, and the keys are exactly
    // 0..=51, each once — a bijection onto the pinned positions.
    let mut keys: Vec<u8> = deck.iter().map(|card| card_key(*card)).collect();
    for card in &deck {
        assert_eq!(card_key(*card), oracle_key(*card), "key of {card}");
    }
    keys.sort_unstable();
    assert_eq!(keys, (0..52).collect::<Vec<u8>>());

    // Sorting the identifier-order deck by key yields exactly the
    // oracle deck: rank-major, ♦ ♣ ♥ ♠ within each rank.
    let mut by_key = deck.clone();
    by_key.sort_by_key(|card| card_key(*card));
    assert_eq!(by_key, oracle_deck());

    // Pairwise, key comparison is exactly the lexicographic
    // (rank position, suit position) comparison the rules name.
    let mut rank_decided = 0_u32;
    let mut suit_decided = 0_u32;
    for left in &deck {
        for right in &deck {
            let expected = (
                oracle_rank_value(left.rank()),
                oracle_suit_value(left.suit()),
            )
                .cmp(&(
                    oracle_rank_value(right.rank()),
                    oracle_suit_value(right.suit()),
                ));
            assert_eq!(
                card_key(*left).cmp(&card_key(*right)),
                expected,
                "{left} against {right}"
            );
            if left.rank() != right.rank() {
                rank_decided += 1;
            } else if left != right {
                suit_decided += 1;
            }
        }
    }
    // Both legs of the comparison were genuinely exercised: most pairs
    // are decided by rank, same-rank pairs by suit.
    assert!(rank_decided > 0 && suit_decided > 0);

    // Rank dominates suit at every boundary: the highest suit of a
    // rank still sits below the lowest suit of the next rank up.
    for pair in RANK_ORDER.windows(2) {
        assert!(
            card_key(Card::new(pair[0], Suit::Spades))
                < card_key(Card::new(pair[1], Suit::Diamonds)),
            "{pair:?} boundary"
        );
    }

    // The extremes the rules name, and the minimum/maximum over the
    // whole deck.
    let lowest = Card::new(Rank::Three, Suit::Diamonds);
    let highest = Card::new(Rank::Two, Suit::Spades);
    assert_eq!(card_key(lowest), 0);
    assert_eq!(card_key(highest), 51);
    assert_eq!(
        deck.iter().min_by_key(|card| card_key(**card)),
        Some(&lowest)
    );
    assert_eq!(
        deck.iter().max_by_key(|card| card_key(**card)),
        Some(&highest)
    );

    // Key order is not identifier order: 3♦ leads the pinned order
    // but not the canonical deck, and most cards sit at a different
    // position under the two orders.
    assert_ne!(lowest.id(), 0);
    let moved = deck
        .iter()
        .filter(|card| card_key(**card) != card.id())
        .count();
    assert!(moved > 26, "only {moved} cards moved from identifier order");
}

#[test]
fn sort_cards_sorts_by_the_pinned_order() {
    let expected = oracle_deck();

    // Scrambled full decks sort to exactly the oracle deck, and the
    // input really was scrambled (not already sorted) each time.
    for seed in [1_u64, 7, 42, 1_000_003, u64::MAX - 1] {
        let mut cards = shuffled(Card::standard_deck(), seed);
        assert_ne!(cards, expected, "seed {seed} did not scramble");
        sort_cards(&mut cards);
        assert_eq!(cards, expected, "seed {seed}");
        // Sorting an already sorted hand is a no-op (idempotent).
        sort_cards(&mut cards);
        assert_eq!(cards, expected, "seed {seed} second sort");
    }

    // Reversed and rotated decks are the adversarial extremes.
    let mut reversed = expected.clone();
    reversed.reverse();
    sort_cards(&mut reversed);
    assert_eq!(reversed, expected);
    for rotation in [1_usize, 13, 26, 51] {
        let mut rotated = expected.clone();
        rotated.rotate_left(rotation);
        sort_cards(&mut rotated);
        assert_eq!(rotated, expected, "rotation {rotation}");
    }

    // Subsets sort to the oracle order restricted to the subset:
    // a dealt-size hand, one full suit, one full rank, and a hand
    // spanning the A/2 boundary where Big Two order wraps past the
    // canonical one.
    let subsets: Vec<Vec<Card>> = vec![
        expected.iter().step_by(4).copied().collect(),
        SUIT_ORDER
            .iter()
            .map(|suit| Card::new(Rank::Queen, *suit))
            .collect(),
        RANK_ORDER
            .iter()
            .map(|rank| Card::new(*rank, Suit::Hearts))
            .collect(),
        vec![
            Card::new(Rank::Two, Suit::Diamonds),
            Card::new(Rank::Ace, Suit::Spades),
            Card::new(Rank::Three, Suit::Spades),
            Card::new(Rank::Two, Suit::Clubs),
            Card::new(Rank::Ace, Suit::Diamonds),
        ],
    ];
    for subset in subsets {
        let want: Vec<Card> = expected
            .iter()
            .filter(|card| subset.contains(card))
            .copied()
            .collect();
        // The A/2-boundary hand lists 2♦ before A♠ in the input and
        // holds both; `want` is the oracle restriction either way.
        assert_eq!(want.len(), subset.len());
        let mut cards = shuffled(subset, 99);
        sort_cards(&mut cards);
        assert_eq!(cards, want);
    }

    // Duplicates (a restored layout can name a card twice) are kept,
    // grouped together, and the result stays nondecreasing.
    let mut duplicated = vec![
        Card::new(Rank::Two, Suit::Spades),
        Card::new(Rank::Three, Suit::Diamonds),
        Card::new(Rank::Two, Suit::Spades),
        Card::new(Rank::Three, Suit::Diamonds),
        Card::new(Rank::King, Suit::Hearts),
    ];
    sort_cards(&mut duplicated);
    assert_eq!(
        duplicated,
        vec![
            Card::new(Rank::Three, Suit::Diamonds),
            Card::new(Rank::Three, Suit::Diamonds),
            Card::new(Rank::King, Suit::Hearts),
            Card::new(Rank::Two, Suit::Spades),
            Card::new(Rank::Two, Suit::Spades),
        ]
    );

    // Empty and single-card hands are untouched.
    let mut empty: Vec<Card> = Vec::new();
    sort_cards(&mut empty);
    assert!(empty.is_empty());
    let mut single = vec![Card::new(Rank::Two, Suit::Spades)];
    sort_cards(&mut single);
    assert_eq!(single, vec![Card::new(Rank::Two, Suit::Spades)]);
}

#[test]
fn opening_card_is_the_lowest_card() {
    // The opening card is 3♦, the lowest card in the pinned order:
    // key 0, below every other card in the deck, and first after a
    // sort of any hand that contains it.
    let opening = opening_card();
    assert_eq!(opening, Card::new(Rank::Three, Suit::Diamonds));
    assert_eq!(opening.rank(), Rank::Three);
    assert_eq!(opening.suit(), Suit::Diamonds);
    assert_eq!(card_key(opening), 0);
    assert_eq!(card_key(opening), oracle_key(opening));
    for card in Card::standard_deck() {
        if card != opening {
            assert!(card_key(opening) < card_key(card), "opening against {card}");
        }
    }
    let mut hand = shuffled(Card::standard_deck(), 2026);
    sort_cards(&mut hand);
    assert_eq!(hand.first(), Some(&opening));
    assert_eq!(hand.last(), Some(&Card::new(Rank::Two, Suit::Spades)));
}
