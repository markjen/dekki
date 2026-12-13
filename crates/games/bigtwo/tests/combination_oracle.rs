//! Malformed-input oracle for the Big Two combination surface.
//!
//! The exhaustive classifier test covers every distinct-card subset of
//! the deck in sorted order (plus its reverse), and the unit tests pin
//! a few hand-built combinations. Nothing checked the whole public
//! value surface against the inputs a caller can actually construct
//! through the public fields: a [`Combination`] whose kind label does
//! not match its cards, illegal or duplicated card sets under every
//! label, selections in any order, and hand-built pattern groups.
//! This oracle derives the expected behaviour independently from
//! `docs/rules/big-two.md`:
//!
//! * a selection is legal exactly as the rules table says (single,
//!   pair, triple, or a five-card straight / flush / full house /
//!   four of a kind + 1 / straight flush, straights running
//!   3-4-5-6-7 through 10-J-Q-K-A with no 2); duplicates, four-card
//!   plays, and every other size are illegal, in any order;
//! * the tie-break key is the highest card for singles, pairs,
//!   triples, straights and straight flushes, the rank bitmask
//!   (high-to-low, 2 high) times 4 plus the suit for a flush, the
//!   triple's rank for a full house, and the four's rank for four of
//!   a kind — the pair and the kicker never break a tie;
//! * a hand-built combination whose label does not match its cards
//!   (or whose cards are illegal) keys to 0 and neither beats nor is
//!   beaten, exactly as the free [`beats`] treats an illegal hand;
//!   a legal combination whose cards are merely unsorted keys and
//!   beats as its sorted form;
//! * `classify_kind` answers only for five-card selections;
//! * a straight pattern group reports its low rank exactly when it
//!   is labelled straight, has options, and every option is a legal
//!   straight starting at the same rank.
//!
//! The cross product is a pool of legal and illegal card sets (every
//! category, tie-break neighbours, two-pair, 2-high "straights",
//! duplicates, empty, four- and six-card sets) crossed with every
//! permutation of each set and every kind label, plus duplicate
//! injection into every legal set.

use std::collections::BTreeSet;

use dekki_game_bigtwo::{
    Combination, CombinationKind, PatternGroup, PatternKind, beats, card_key, classify,
    classify_kind, classify_selection, rank_value, sort_cards, straight_low_rank, suit_value,
};
use dekki_rules_core::{Card, Rank, Suit};

/// Pinned Big Two rank order, low to high.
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

const ALL_KINDS: [CombinationKind; 8] = [
    CombinationKind::Single,
    CombinationKind::Pair,
    CombinationKind::Triple,
    CombinationKind::Straight,
    CombinationKind::Flush,
    CombinationKind::FullHouse,
    CombinationKind::FourOfAKind,
    CombinationKind::StraightFlush,
];

fn card(rank: Rank, suit: Suit) -> Card {
    Card::new(rank, suit)
}

fn oracle_rank(card: Card) -> usize {
    RANK_ORDER
        .iter()
        .position(|candidate| *candidate == card.rank())
        .expect("every rank is in the pinned order")
}

fn oracle_suit(card: Card) -> usize {
    SUIT_ORDER
        .iter()
        .position(|candidate| *candidate == card.suit())
        .expect("every suit is in the pinned order")
}

fn oracle_card_key(card: Card) -> u32 {
    u32::try_from(oracle_rank(card) * 4 + oracle_suit(card)).expect("card key fits in u32")
}

fn oracle_sorted(cards: &[Card]) -> Vec<Card> {
    let mut sorted = cards.to_vec();
    sorted.sort_by_key(|card| oracle_card_key(*card));
    sorted
}

/// Oracle classification: the kind, tie-break key, and sorted cards
/// for a legal selection, or `None` for an illegal one.
fn oracle_classify(cards: &[Card]) -> Option<(CombinationKind, u32, Vec<Card>)> {
    let sorted = oracle_sorted(cards);
    if sorted.windows(2).any(|pair| pair[0] == pair[1]) {
        return None;
    }
    let highest = sorted.iter().map(|card| oracle_card_key(*card)).max();
    let (kind, key) = match sorted.len() {
        1 => (CombinationKind::Single, highest.expect("one card")),
        2 if sorted[0].rank() == sorted[1].rank() => {
            (CombinationKind::Pair, highest.expect("two cards"))
        }
        3 if sorted.iter().all(|card| card.rank() == sorted[0].rank()) => {
            (CombinationKind::Triple, highest.expect("three cards"))
        }
        5 => oracle_five(&sorted)?,
        _ => return None,
    };
    Some((kind, key, sorted))
}

fn oracle_five(sorted: &[Card]) -> Option<(CombinationKind, u32)> {
    let mut counts = [0u8; 13];
    for card in sorted {
        counts[oracle_rank(*card)] += 1;
    }
    let flush = sorted.iter().all(|card| card.suit() == sorted[0].suit());
    let ranks: Vec<usize> = (0..13).filter(|rank| counts[*rank] > 0).collect();
    // Five distinct consecutive ranks, none of them a 2 (value 12).
    let straight = ranks.len() == 5 && ranks[4] - ranks[0] == 4 && ranks[4] <= 11;
    let rank_with = |wanted: u8| counts.iter().position(|count| *count == wanted);
    let highest = sorted
        .iter()
        .map(|card| oracle_card_key(*card))
        .max()
        .expect("five cards");
    let rank_key = |rank: usize| u32::try_from(rank).expect("rank value fits in u32");
    if straight && flush {
        Some((CombinationKind::StraightFlush, highest))
    } else if let Some(quad) = rank_with(4) {
        Some((CombinationKind::FourOfAKind, rank_key(quad)))
    } else if let (Some(triple), Some(_pair)) = (rank_with(3), rank_with(2)) {
        Some((CombinationKind::FullHouse, rank_key(triple)))
    } else if flush {
        let bitmask = sorted
            .iter()
            .fold(0u32, |mask, card| mask | (1u32 << oracle_rank(*card)));
        let suit = u32::try_from(oracle_suit(sorted[0])).expect("suit value fits in u32");
        Some((CombinationKind::Flush, bitmask * 4 + suit))
    } else if straight {
        Some((CombinationKind::Straight, highest))
    } else {
        None
    }
}

fn oracle_category(kind: CombinationKind) -> u8 {
    match kind {
        CombinationKind::Straight => 1,
        CombinationKind::Flush => 2,
        CombinationKind::FullHouse => 3,
        CombinationKind::FourOfAKind => 4,
        CombinationKind::StraightFlush => 5,
        CombinationKind::Single | CombinationKind::Pair | CombinationKind::Triple => 0,
    }
}

/// Oracle `beats` for two card sets: both legal, same count, then
/// category (five-card only) and key decide.
fn oracle_beats(new_play: &[Card], current_play: &[Card]) -> bool {
    let (Some((new_kind, new_key, _)), Some((current_kind, current_key, _))) =
        (oracle_classify(new_play), oracle_classify(current_play))
    else {
        return false;
    };
    if new_play.len() != current_play.len() {
        return false;
    }
    if new_play.len() == 5 {
        oracle_category(new_kind) > oracle_category(current_kind)
            || (oracle_category(new_kind) == oracle_category(current_kind) && new_key > current_key)
    } else {
        new_key > current_key
    }
}

/// Oracle key for a hand-built combination: the real key only when
/// the label matches the cards, else 0.
fn oracle_hand_built_key(kind: CombinationKind, cards: &[Card]) -> u32 {
    match oracle_classify(cards) {
        Some((actual, key, _)) if actual == kind => key,
        _ => 0,
    }
}

/// Oracle `beats` for hand-built combinations: a mislabelled or
/// illegal side neither beats nor is beaten.
fn oracle_hand_built_beats(
    new_kind: CombinationKind,
    new_cards: &[Card],
    current_kind: CombinationKind,
    current_cards: &[Card],
) -> bool {
    let labelled =
        |kind, cards: &[Card]| oracle_classify(cards).is_some_and(|(actual, _, _)| actual == kind);
    labelled(new_kind, new_cards)
        && labelled(current_kind, current_cards)
        && oracle_beats(new_cards, current_cards)
}

/// The pool: every category with tie-break neighbours, plus one
/// illegal set per way a selection can be illegal.
#[allow(clippy::too_many_lines)]
fn pool() -> Vec<Vec<Card>> {
    use Rank::{Ace, Eight, Five, Four, Jack, King, Nine, Queen, Seven, Six, Ten, Three, Two};
    use Suit::{Clubs, Diamonds, Hearts, Spades};
    vec![
        // Empty and singles.
        vec![],
        vec![card(Three, Diamonds)],
        vec![card(Three, Spades)],
        vec![card(Ace, Spades)],
        vec![card(Two, Spades)],
        // Pairs: legal neighbours, a non-pair, a duplicate.
        vec![card(Three, Diamonds), card(Three, Clubs)],
        vec![card(Three, Hearts), card(Three, Spades)],
        vec![card(Eight, Diamonds), card(Eight, Spades)],
        vec![card(Two, Diamonds), card(Two, Clubs)],
        vec![card(Three, Diamonds), card(Four, Diamonds)],
        vec![card(Two, Spades), card(Two, Spades)],
        // Triples: legal neighbours, mixed ranks, a duplicate.
        vec![
            card(Three, Diamonds),
            card(Three, Clubs),
            card(Three, Hearts),
        ],
        vec![
            card(Three, Diamonds),
            card(Three, Clubs),
            card(Three, Spades),
        ],
        vec![card(Two, Diamonds), card(Two, Clubs), card(Two, Spades)],
        vec![
            card(Three, Diamonds),
            card(Three, Clubs),
            card(Four, Diamonds),
        ],
        vec![card(Three, Diamonds), card(Four, Clubs), card(Five, Hearts)],
        vec![
            card(Three, Diamonds),
            card(Three, Diamonds),
            card(Three, Clubs),
        ],
        // Four-card plays are never legal.
        vec![
            card(Two, Diamonds),
            card(Two, Clubs),
            card(Two, Hearts),
            card(Two, Spades),
        ],
        vec![
            card(Three, Diamonds),
            card(Four, Clubs),
            card(Five, Hearts),
            card(Six, Spades),
        ],
        // Straights: lowest, same ranks with a higher top suit, highest.
        vec![
            card(Three, Diamonds),
            card(Four, Clubs),
            card(Five, Hearts),
            card(Six, Spades),
            card(Seven, Diamonds),
        ],
        vec![
            card(Three, Clubs),
            card(Four, Diamonds),
            card(Five, Spades),
            card(Six, Hearts),
            card(Seven, Spades),
        ],
        vec![
            card(Ten, Diamonds),
            card(Jack, Clubs),
            card(Queen, Hearts),
            card(King, Spades),
            card(Ace, Diamonds),
        ],
        // Flushes: suit neighbours, a 2-high flush, an ace-high flush,
        // and suited 2-high sequences (flushes, never straights).
        vec![
            card(Three, Diamonds),
            card(Five, Diamonds),
            card(Seven, Diamonds),
            card(Nine, Diamonds),
            card(Jack, Diamonds),
        ],
        vec![
            card(Three, Spades),
            card(Five, Spades),
            card(Seven, Spades),
            card(Nine, Spades),
            card(Jack, Spades),
        ],
        vec![
            card(Two, Clubs),
            card(Three, Clubs),
            card(Five, Clubs),
            card(Seven, Clubs),
            card(Nine, Clubs),
        ],
        vec![
            card(Three, Hearts),
            card(Four, Hearts),
            card(Six, Hearts),
            card(Nine, Hearts),
            card(Ace, Hearts),
        ],
        vec![
            card(Ace, Diamonds),
            card(Two, Diamonds),
            card(Three, Diamonds),
            card(Four, Diamonds),
            card(Five, Diamonds),
        ],
        vec![
            card(Jack, Hearts),
            card(Queen, Hearts),
            card(King, Hearts),
            card(Ace, Hearts),
            card(Two, Hearts),
        ],
        // Full houses: the pair never breaks the tie.
        vec![
            card(Three, Diamonds),
            card(Three, Clubs),
            card(Three, Hearts),
            card(Nine, Diamonds),
            card(Nine, Clubs),
        ],
        vec![
            card(Three, Diamonds),
            card(Three, Clubs),
            card(Three, Hearts),
            card(Two, Diamonds),
            card(Two, Clubs),
        ],
        vec![
            card(Nine, Diamonds),
            card(Nine, Clubs),
            card(Nine, Hearts),
            card(Three, Diamonds),
            card(Three, Clubs),
        ],
        // Four of a kind: the kicker never breaks the tie.
        vec![
            card(Three, Diamonds),
            card(Three, Clubs),
            card(Three, Hearts),
            card(Three, Spades),
            card(Two, Spades),
        ],
        vec![
            card(Three, Diamonds),
            card(Three, Clubs),
            card(Three, Hearts),
            card(Three, Spades),
            card(Four, Diamonds),
        ],
        vec![
            card(Four, Diamonds),
            card(Four, Clubs),
            card(Four, Hearts),
            card(Four, Spades),
            card(Three, Diamonds),
        ],
        // Straight flushes: lowest, a higher one, highest.
        vec![
            card(Three, Spades),
            card(Four, Spades),
            card(Five, Spades),
            card(Six, Spades),
            card(Seven, Spades),
        ],
        vec![
            card(Four, Diamonds),
            card(Five, Diamonds),
            card(Six, Diamonds),
            card(Seven, Diamonds),
            card(Eight, Diamonds),
        ],
        vec![
            card(Ten, Hearts),
            card(Jack, Hearts),
            card(Queen, Hearts),
            card(King, Hearts),
            card(Ace, Hearts),
        ],
        // Illegal five-card sets: two pair, mixed 2-high sequences,
        // distinct non-straight non-flush, triple/pair with loose
        // cards, and duplicates inside would-be legal shapes.
        vec![
            card(Three, Diamonds),
            card(Three, Clubs),
            card(Five, Hearts),
            card(Five, Spades),
            card(Nine, Diamonds),
        ],
        vec![
            card(Ace, Diamonds),
            card(Two, Clubs),
            card(Three, Hearts),
            card(Four, Spades),
            card(Five, Diamonds),
        ],
        vec![
            card(Jack, Diamonds),
            card(Queen, Clubs),
            card(King, Hearts),
            card(Ace, Spades),
            card(Two, Diamonds),
        ],
        vec![
            card(Three, Diamonds),
            card(Five, Clubs),
            card(Seven, Hearts),
            card(Nine, Spades),
            card(Jack, Diamonds),
        ],
        vec![
            card(Three, Diamonds),
            card(Three, Clubs),
            card(Three, Hearts),
            card(Five, Spades),
            card(Nine, Diamonds),
        ],
        vec![
            card(Three, Diamonds),
            card(Three, Clubs),
            card(Five, Hearts),
            card(Seven, Spades),
            card(Nine, Diamonds),
        ],
        vec![
            card(Three, Diamonds),
            card(Four, Clubs),
            card(Five, Hearts),
            card(Six, Spades),
            card(Six, Spades),
        ],
        vec![
            card(Three, Diamonds),
            card(Three, Diamonds),
            card(Three, Clubs),
            card(Nine, Diamonds),
            card(Nine, Clubs),
        ],
        // Six-card sets are never legal.
        vec![
            card(Three, Diamonds),
            card(Four, Clubs),
            card(Five, Hearts),
            card(Six, Spades),
            card(Seven, Diamonds),
            card(Eight, Clubs),
        ],
        vec![
            card(Three, Diamonds),
            card(Three, Clubs),
            card(Four, Hearts),
            card(Five, Spades),
            card(Six, Diamonds),
            card(Seven, Clubs),
        ],
    ]
}

/// Every permutation of `cards` (repeated card sets when the input
/// itself contains duplicates; each is still checked).
fn permutations(cards: &[Card]) -> Vec<Vec<Card>> {
    if cards.len() <= 1 {
        return vec![cards.to_vec()];
    }
    let mut out = Vec::new();
    for index in 0..cards.len() {
        let mut rest = cards.to_vec();
        let head = rest.remove(index);
        for mut tail in permutations(&rest) {
            let mut permutation = vec![head];
            permutation.append(&mut tail);
            out.push(permutation);
        }
    }
    out
}

#[test]
fn classify_surface_matches_oracle_over_pool_permutations() {
    let pool = pool();
    let mut kinds_seen: BTreeSet<String> = BTreeSet::new();
    let mut legal_seen = 0usize;
    let mut illegal_seen = 0usize;
    let mut permutations_seen = 0usize;

    for cards in &pool {
        let expected = oracle_classify(cards);
        match &expected {
            Some((kind, _, _)) => {
                legal_seen += 1;
                kinds_seen.insert(format!("{kind:?}"));
            }
            None => illegal_seen += 1,
        }
        for permutation in permutations(cards) {
            permutations_seen += 1;
            let context = format!("{permutation:?}");
            assert_eq!(
                classify(&permutation),
                expected.as_ref().map(|(kind, _, sorted)| Combination {
                    kind: *kind,
                    cards: sorted.clone(),
                }),
                "{context}: classify"
            );
            assert_eq!(
                classify_selection(&permutation),
                expected.as_ref().map(|(kind, _, _)| *kind),
                "{context}: classify_selection"
            );
            // The allocation-free path answers only for five cards.
            assert_eq!(
                classify_kind(&permutation),
                if permutation.len() == 5 {
                    expected.as_ref().map(|(kind, _, _)| *kind)
                } else {
                    None
                },
                "{context}: classify_kind"
            );
            if let Some((kind, key, _)) = &expected {
                assert_eq!(
                    kind.category(),
                    oracle_category(*kind),
                    "{context}: category"
                );
                let combination = classify(&permutation).expect("legal selection classifies");
                assert_eq!(combination.key(), *key, "{context}: key");
            }
        }
    }

    assert_eq!(
        kinds_seen.len(),
        ALL_KINDS.len(),
        "every kind occurs: {kinds_seen:?}"
    );
    assert!(
        legal_seen > 0 && illegal_seen > 0,
        "legal and illegal sets occur"
    );
    assert_eq!(
        permutations_seen, 4_661,
        "every permutation of every pool set is checked"
    );
}

#[test]
fn hand_built_combinations_match_oracle_under_every_label() {
    let pool = pool();
    // Every pool set under every label, in pool order and reversed
    // (unsorted legal cards must key and beat as their sorted form).
    let mut labelled: Vec<Combination> = Vec::new();
    for cards in &pool {
        for kind in ALL_KINDS {
            labelled.push(Combination {
                kind,
                cards: cards.clone(),
            });
            labelled.push(Combination {
                kind,
                cards: cards.iter().rev().copied().collect(),
            });
        }
    }

    let mut matching_seen = false;
    let mut mislabelled_seen = false;
    for combination in &labelled {
        let expected_key = oracle_hand_built_key(combination.kind, &combination.cards);
        assert_eq!(
            combination.key(),
            expected_key,
            "{combination:?}: hand-built key"
        );
        matching_seen |= expected_key != 0
            || oracle_classify(&combination.cards)
                .is_some_and(|(kind, _, _)| kind == combination.kind);
        mislabelled_seen |=
            oracle_classify(&combination.cards).is_none_or(|(kind, _, _)| kind != combination.kind);
    }
    assert!(
        matching_seen && mislabelled_seen,
        "both label outcomes occur"
    );

    let mut beats_seen = false;
    for new_play in &labelled {
        for current_play in &labelled {
            let expected = oracle_hand_built_beats(
                new_play.kind,
                &new_play.cards,
                current_play.kind,
                &current_play.cards,
            );
            beats_seen |= expected;
            assert_eq!(
                new_play.beats(current_play),
                expected,
                "{new_play:?} beats {current_play:?}"
            );
        }
    }
    assert!(beats_seen, "some hand-built combination beats another");

    // The free function over the same pool, each side reversed.
    for new_play in &pool {
        let new_reversed: Vec<Card> = new_play.iter().rev().copied().collect();
        for current_play in &pool {
            let current_reversed: Vec<Card> = current_play.iter().rev().copied().collect();
            assert_eq!(
                beats(&new_reversed, &current_reversed),
                oracle_beats(new_play, current_play),
                "{new_play:?} free-beats {current_play:?}"
            );
        }
    }
}

#[test]
fn duplicate_injection_makes_every_legal_set_illegal() {
    let pool = pool();
    let mut injected_seen = 0usize;
    for cards in &pool {
        if oracle_classify(cards).is_none() {
            continue;
        }
        for index in 0..cards.len() {
            // Appending or prepending a duplicate of a held card, and
            // replacing another card with that duplicate, are all
            // illegal however they are labelled.
            let mut appended = cards.clone();
            appended.push(cards[index]);
            let mut prepended = vec![cards[index]];
            prepended.extend(cards.iter().copied());
            let mut variants = vec![appended, prepended];
            if cards.len() > 1 {
                let mut replaced = cards.clone();
                replaced[(index + 1) % cards.len()] = cards[index];
                variants.push(replaced);
            }
            for variant in variants {
                injected_seen += 1;
                assert_eq!(oracle_classify(&variant), None, "{variant:?}: oracle");
                assert_eq!(classify(&variant), None, "{variant:?}: classify");
                assert_eq!(
                    classify_selection(&variant),
                    None,
                    "{variant:?}: classify_selection"
                );
                assert_eq!(classify_kind(&variant), None, "{variant:?}: classify_kind");
                assert!(!beats(&variant, cards), "{variant:?} beats the legal set");
                assert!(!beats(cards, &variant), "the legal set beats {variant:?}");
                for kind in ALL_KINDS {
                    let hand_built = Combination {
                        kind,
                        cards: variant.clone(),
                    };
                    assert_eq!(hand_built.key(), 0, "{hand_built:?}: key");
                    assert!(!hand_built.beats(&hand_built), "{hand_built:?}: self-beats");
                }
            }
        }
    }
    assert!(
        injected_seen > 100,
        "duplicate injection is substantial: {injected_seen}"
    );
}

/// Oracle low rank for one straight option.
fn oracle_straight_low(option: &[Card]) -> Option<Rank> {
    let (kind, _, sorted) = oracle_classify(option)?;
    // A suited straight classifies as a straight flush but is still
    // a straight pattern.
    matches!(
        kind,
        CombinationKind::Straight | CombinationKind::StraightFlush
    )
    .then(|| sorted[0].rank())
}

#[test]
fn hand_built_pattern_groups_match_oracle() {
    // The pattern-to-combination mapping for every pattern kind.
    assert_eq!(
        PatternGroup::combination_kind(PatternKind::Pair),
        Some(CombinationKind::Pair)
    );
    assert_eq!(
        PatternGroup::combination_kind(PatternKind::Triple),
        Some(CombinationKind::Triple)
    );
    assert_eq!(
        PatternGroup::combination_kind(PatternKind::FourOfAKind),
        None,
        "a four needs a kicker before it is a legal play"
    );
    assert_eq!(
        PatternGroup::combination_kind(PatternKind::Straight),
        Some(CombinationKind::Straight)
    );

    let pool = pool();
    let pattern_kinds = [
        PatternKind::Pair,
        PatternKind::Triple,
        PatternKind::FourOfAKind,
        PatternKind::Straight,
    ];
    // Single-option groups: every pool set (and its reverse) under
    // every pattern label, plus the empty-options group.
    for kind in pattern_kinds {
        let empty = PatternGroup {
            kind,
            options: Vec::new(),
        };
        assert_eq!(straight_low_rank(&empty), None, "{empty:?}");
        for cards in &pool {
            for option in [cards.clone(), cards.iter().rev().copied().collect()] {
                let group = PatternGroup {
                    kind,
                    options: vec![option.clone()],
                };
                let expected = if kind == PatternKind::Straight {
                    oracle_straight_low(&option)
                } else {
                    None
                };
                assert_eq!(straight_low_rank(&group), expected, "{group:?}");
            }
        }
    }
    // Two-option straight groups: the low rank survives only when
    // both options are straights starting at the same rank.
    let mut agreed_seen = false;
    let mut disagreed_seen = false;
    for first in &pool {
        for second in &pool {
            let group = PatternGroup {
                kind: PatternKind::Straight,
                options: vec![first.clone(), second.clone()],
            };
            let expected = match (oracle_straight_low(first), oracle_straight_low(second)) {
                (Some(low), Some(other)) if low == other => Some(low),
                _ => None,
            };
            agreed_seen |= expected.is_some();
            disagreed_seen |= expected.is_none()
                && oracle_straight_low(first).is_some()
                && oracle_straight_low(second).is_some();
            assert_eq!(straight_low_rank(&group), expected, "{group:?}");
        }
    }
    assert!(agreed_seen, "agreeing straight options occur");
    assert!(disagreed_seen, "disagreeing straight options occur");
}

#[test]
fn card_order_matches_oracle_over_the_deck() {
    let deck = Card::standard_deck();
    assert_eq!(deck.len(), 52);
    let mut keys: Vec<u32> = deck.iter().map(|card| oracle_card_key(*card)).collect();
    keys.sort_unstable();
    assert_eq!(
        keys,
        (0..52).collect::<Vec<u32>>(),
        "oracle keys permute 0..52"
    );

    for card in &deck {
        assert_eq!(
            usize::from(rank_value(card.rank())),
            oracle_rank(*card),
            "{card:?}: rank value"
        );
        assert_eq!(
            usize::from(suit_value(card.suit())),
            oracle_suit(*card),
            "{card:?}: suit value"
        );
        assert_eq!(
            u32::from(card_key(*card)),
            oracle_card_key(*card),
            "{card:?}: card key"
        );
    }
    assert_eq!(
        card_key(card(Rank::Three, Suit::Diamonds)),
        0,
        "3♦ is lowest"
    );
    assert_eq!(card_key(card(Rank::Two, Suit::Spades)), 51, "2♠ is highest");

    // Sorting any rearrangement of the deck gives the oracle order.
    let expected = oracle_sorted(&deck);
    let mut reversed = deck.clone();
    reversed.reverse();
    let mut rotated = deck.clone();
    rotated.rotate_left(17);
    let mut interleaved: Vec<Card> = deck
        .iter()
        .step_by(2)
        .chain(deck.iter().skip(1).step_by(2))
        .copied()
        .collect();
    for rearrangement in [&mut reversed, &mut rotated, &mut interleaved] {
        sort_cards(rearrangement);
        assert_eq!(*rearrangement, expected, "sorted deck");
    }
    // Duplicates sort beside each other and are kept.
    let mut with_duplicate = vec![
        card(Rank::Two, Suit::Spades),
        card(Rank::Three, Suit::Diamonds),
        card(Rank::Two, Suit::Spades),
    ];
    sort_cards(&mut with_duplicate);
    assert_eq!(
        with_duplicate,
        vec![
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Two, Suit::Spades),
            card(Rank::Two, Suit::Spades),
        ]
    );
}
