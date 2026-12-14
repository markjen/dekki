//! Card-count accessor oracle for the Big Two module.
//!
//! [`CombinationKind::category`] names a kind's five-card category,
//! but nothing named how many cards a kind holds: a caller checking
//! whether two combinations can even be compared, or whether a
//! selection is the right size for its kind, had to re-derive the
//! 1 / 2 / 3 / 5 table by matching on the kind itself.
//! [`CombinationKind::card_count`] closes that gap as `category`'s
//! sibling. This oracle pins the accessor's contract:
//!
//! * every kind reports the count `docs/rules/big-two.md` gives it,
//!   `category()` is zero exactly for the kinds under five cards,
//!   and the five-card kinds carry distinct categories 1..=5;
//! * every legally classified combination — generated across all
//!   ranks and suits for the small kinds and every five-card shape
//!   — holds exactly `kind.card_count()` cards, through `classify`,
//!   `classify_selection` and `classify_kind` alike;
//! * combinations of different counts never beat each other;
//! * a pattern group that plays as a combination kind offers
//!   options of exactly that kind's count, and the four-of-a-kind
//!   pattern maps to no kind because it needs a kicker to reach
//!   five;
//! * on a hand-built [`Combination`] whose cards do not match its
//!   kind — a shape `classify` never returns — `card_count()`
//!   reports the kind's count verbatim, like `category()`.

use dekki_game_bigtwo::{
    Combination, CombinationKind, PatternKind, beats, classify, classify_kind, classify_selection,
    group_patterns,
};
use dekki_rules_core::{Card, Rank, Suit};

const ALL_KINDS: [(CombinationKind, usize); 8] = [
    (CombinationKind::Single, 1),
    (CombinationKind::Pair, 2),
    (CombinationKind::Triple, 3),
    (CombinationKind::Straight, 5),
    (CombinationKind::Flush, 5),
    (CombinationKind::FullHouse, 5),
    (CombinationKind::FourOfAKind, 5),
    (CombinationKind::StraightFlush, 5),
];

const RANKS: [Rank; 13] = [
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

const SUITS: [Suit; 4] = [Suit::Diamonds, Suit::Clubs, Suit::Hearts, Suit::Spades];

fn card(rank: Rank, suit: Suit) -> Card {
    Card::new(rank, suit)
}

#[test]
fn card_count_matches_the_rules_table_and_category() {
    let mut five_card_categories = Vec::new();
    for (kind, expected) in ALL_KINDS {
        assert_eq!(kind.card_count(), expected, "{kind:?} card count");
        assert_eq!(
            kind.category() == 0,
            expected < 5,
            "{kind:?}: category zero exactly under five cards"
        );
        if expected == 5 {
            five_card_categories.push(kind.category());
        }
    }
    five_card_categories.sort_unstable();
    assert_eq!(
        five_card_categories,
        [1, 2, 3, 4, 5],
        "five-card kinds carry distinct categories 1..=5"
    );
}

/// Assert a legal selection classifies to `kind` and holds exactly
/// the kind's card count through every classification entry point.
fn assert_legal(cards: &[Card], kind: CombinationKind) {
    let combination =
        classify(cards).unwrap_or_else(|| panic!("{cards:?} should classify as {kind:?}"));
    assert_eq!(combination.kind, kind, "{cards:?} kind");
    assert_eq!(
        combination.cards.len(),
        kind.card_count(),
        "{cards:?}: classified length vs card_count"
    );
    assert_eq!(cards.len(), kind.card_count(), "{cards:?} input length");
    assert_eq!(
        classify_selection(cards),
        Some(kind),
        "{cards:?} selection kind"
    );
    if kind.card_count() == 5 {
        assert_eq!(classify_kind(cards), Some(kind), "{cards:?} five-card kind");
    } else {
        assert_eq!(classify_kind(cards), None, "{cards:?} is not five cards");
    }
}

#[test]
fn classified_combinations_hold_their_kinds_card_count() {
    let mut checked = [0usize; 8];
    let mut check = |cards: &[Card], kind: CombinationKind| {
        assert_legal(cards, kind);
        let index = ALL_KINDS
            .iter()
            .position(|(candidate, _)| *candidate == kind)
            .expect("kind in table");
        checked[index] += 1;
    };

    // Singles, pairs and triples over every rank and suit choice.
    for rank in RANKS {
        for suit in SUITS {
            check(&[card(rank, suit)], CombinationKind::Single);
        }
        for (first, second) in [(0, 1), (0, 3), (1, 2), (2, 3)] {
            check(
                &[card(rank, SUITS[first]), card(rank, SUITS[second])],
                CombinationKind::Pair,
            );
        }
        for omitted in SUITS {
            let triple: Vec<Card> = SUITS
                .iter()
                .filter(|suit| **suit != omitted)
                .map(|suit| card(rank, *suit))
                .collect();
            check(&triple, CombinationKind::Triple);
        }
    }

    // Straights and straight flushes over every legal window
    // (3-4-5-6-7 through 10-J-Q-K-A; no window reaches the 2).
    for low in 0..=7usize {
        let window = &RANKS[low..low + 5];
        for suit in SUITS {
            let suited: Vec<Card> = window.iter().map(|rank| card(*rank, suit)).collect();
            check(&suited, CombinationKind::StraightFlush);
            let mut mixed = suited.clone();
            mixed[0] = card(
                window[0],
                SUITS[(SUITS.iter().position(|s| *s == suit).unwrap() + 1) % 4],
            );
            check(&mixed, CombinationKind::Straight);
        }
    }

    // Flushes that are not straights, full houses and fours with a
    // kicker, over a spread of ranks.
    for suit in SUITS {
        check(
            &[
                card(Rank::Three, suit),
                card(Rank::Five, suit),
                card(Rank::Eight, suit),
                card(Rank::Jack, suit),
                card(Rank::Two, suit),
            ],
            CombinationKind::Flush,
        );
    }
    for (triple_rank, pair_rank) in [
        (Rank::Three, Rank::Two),
        (Rank::Two, Rank::Three),
        (Rank::Ace, Rank::King),
        (Rank::Seven, Rank::Seven),
    ] {
        if triple_rank == pair_rank {
            continue;
        }
        check(
            &[
                card(triple_rank, Suit::Diamonds),
                card(triple_rank, Suit::Clubs),
                card(triple_rank, Suit::Hearts),
                card(pair_rank, Suit::Diamonds),
                card(pair_rank, Suit::Spades),
            ],
            CombinationKind::FullHouse,
        );
    }
    for quad_rank in [Rank::Three, Rank::Nine, Rank::Two] {
        for kicker in [Rank::Three, Rank::Ace, Rank::Two] {
            if kicker == quad_rank {
                continue;
            }
            let mut cards: Vec<Card> = SUITS.iter().map(|suit| card(quad_rank, *suit)).collect();
            cards.push(card(kicker, Suit::Spades));
            check(&cards, CombinationKind::FourOfAKind);
        }
    }

    assert!(
        checked.iter().all(|count| *count > 0),
        "every kind exercised: {checked:?}"
    );
}

#[test]
fn combinations_of_different_counts_never_beat_each_other() {
    // One strong legal example per kind.
    let examples: [(CombinationKind, Vec<Card>); 8] = [
        (CombinationKind::Single, vec![card(Rank::Two, Suit::Spades)]),
        (
            CombinationKind::Pair,
            vec![card(Rank::Two, Suit::Hearts), card(Rank::Two, Suit::Spades)],
        ),
        (
            CombinationKind::Triple,
            vec![
                card(Rank::Two, Suit::Clubs),
                card(Rank::Two, Suit::Hearts),
                card(Rank::Two, Suit::Spades),
            ],
        ),
        (
            CombinationKind::Straight,
            vec![
                card(Rank::Ten, Suit::Diamonds),
                card(Rank::Jack, Suit::Clubs),
                card(Rank::Queen, Suit::Hearts),
                card(Rank::King, Suit::Spades),
                card(Rank::Ace, Suit::Diamonds),
            ],
        ),
        (
            CombinationKind::Flush,
            vec![
                card(Rank::Three, Suit::Spades),
                card(Rank::Five, Suit::Spades),
                card(Rank::Eight, Suit::Spades),
                card(Rank::Jack, Suit::Spades),
                card(Rank::Two, Suit::Spades),
            ],
        ),
        (
            CombinationKind::FullHouse,
            vec![
                card(Rank::Two, Suit::Diamonds),
                card(Rank::Two, Suit::Clubs),
                card(Rank::Two, Suit::Hearts),
                card(Rank::Ace, Suit::Diamonds),
                card(Rank::Ace, Suit::Spades),
            ],
        ),
        (
            CombinationKind::FourOfAKind,
            vec![
                card(Rank::Two, Suit::Diamonds),
                card(Rank::Two, Suit::Clubs),
                card(Rank::Two, Suit::Hearts),
                card(Rank::Two, Suit::Spades),
                card(Rank::Ace, Suit::Spades),
            ],
        ),
        (
            CombinationKind::StraightFlush,
            vec![
                card(Rank::Ten, Suit::Spades),
                card(Rank::Jack, Suit::Spades),
                card(Rank::Queen, Suit::Spades),
                card(Rank::King, Suit::Spades),
                card(Rank::Ace, Suit::Spades),
            ],
        ),
    ];
    for (new_kind, new_cards) in &examples {
        assert_legal(new_cards, *new_kind);
        for (current_kind, current_cards) in &examples {
            if new_kind.card_count() != current_kind.card_count() {
                assert!(
                    !beats(new_cards, current_cards),
                    "{new_kind:?} must not beat {current_kind:?} across counts"
                );
            }
        }
    }
}

#[test]
fn pattern_group_options_match_their_combination_kinds_card_count() {
    // A hand with a pair, a triple, a four and a straight window.
    let hand = [
        card(Rank::Three, Suit::Diamonds),
        card(Rank::Three, Suit::Clubs),
        card(Rank::Four, Suit::Diamonds),
        card(Rank::Five, Suit::Diamonds),
        card(Rank::Six, Suit::Diamonds),
        card(Rank::Seven, Suit::Diamonds),
        card(Rank::Nine, Suit::Diamonds),
        card(Rank::Nine, Suit::Clubs),
        card(Rank::Nine, Suit::Hearts),
        card(Rank::Jack, Suit::Diamonds),
        card(Rank::Jack, Suit::Clubs),
        card(Rank::Jack, Suit::Hearts),
        card(Rank::Jack, Suit::Spades),
    ];
    let groups = group_patterns(&hand);
    assert!(!groups.is_empty(), "sample hand yields pattern groups");
    let mut saw_four = false;
    for group in &groups {
        match dekki_game_bigtwo::PatternGroup::combination_kind(group.kind) {
            Some(kind) => {
                for option in &group.options {
                    assert_eq!(
                        option.len(),
                        kind.card_count(),
                        "{:?} option {option:?} vs {:?} card_count",
                        group.kind,
                        kind
                    );
                }
            }
            None => {
                assert_eq!(group.kind, PatternKind::FourOfAKind);
                saw_four = true;
                // Four cards alone are no legal combination: the
                // pattern needs a kicker to reach five.
                for option in &group.options {
                    assert_eq!(option.len(), 4);
                    assert_eq!(classify(option), None);
                }
            }
        }
    }
    assert!(saw_four, "sample hand yields a four-of-a-kind pattern");
}

#[test]
fn hand_built_mismatched_combination_reports_the_kinds_count() {
    for (kind, expected) in ALL_KINDS {
        for cards in [
            Vec::new(),
            vec![card(Rank::Three, Suit::Diamonds)],
            vec![
                card(Rank::Three, Suit::Diamonds),
                card(Rank::Four, Suit::Diamonds),
                card(Rank::Five, Suit::Diamonds),
                card(Rank::Six, Suit::Diamonds),
            ],
        ] {
            let combination = Combination {
                kind,
                cards: cards.clone(),
            };
            assert_eq!(
                combination.kind.card_count(),
                expected,
                "{kind:?} with {} hand-built cards reports the kind's count",
                cards.len()
            );
        }
    }
}
