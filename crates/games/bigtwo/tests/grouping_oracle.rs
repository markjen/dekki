//! Pattern-grouping oracle for the Big Two hand screen.
//!
//! The unit tests pin the mockup hand from `docs/ui-design.md` and a
//! few structured cases; nothing checked `group_patterns` against an
//! independent oracle across hand shapes. This oracle derives the
//! expected groups directly from the documented rules:
//!
//! * a pair / triple / four is a rank held exactly 2 / 3 / 4 times,
//!   returned pairs first, then triples, then fours, each by rank
//!   ascending (3 low, 2 high), with the held cards as the one option;
//! * a straight is five consecutive ranks from 3-4-5-6-7 through
//!   10-J-Q-K-A (the 2 never appears, so J-Q-K-A-2 is not a straight),
//!   each rank held at least once, returned after the same-rank
//!   groups by low rank ascending, with every concrete card set
//!   realizing the pattern as an option (the cartesian product of
//!   the cards held in each rank, earlier ranks varying slowest);
//! * duplicate listings of the same physical card count once, and
//!   the input order does not matter;
//! * flushes are suit patterns, not rank patterns, so they never
//!   appear (covered implicitly: the oracle emits no flush group).
//!
//! The cross product is deliberately trimmed to stay fast: every
//! subset of a 16-card pool, every rank-count profile over each
//! five-rank window (including the J-Q-K-A-2 wraparound window),
//! all-rank present/absent and pair/absent profiles, and a
//! deterministic sample of full 13-card hands with permutation and
//! duplicate invariance. No exhaustive deck-wide case.

use dekki_game_bigtwo::{
    CombinationKind, PatternGroup, PatternKind, classify_selection, group_patterns,
    straight_low_rank,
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

/// Oracle groups for `hand`, derived from the documented rules.
fn oracle_groups(hand: &[Card]) -> Vec<PatternGroup> {
    // A hand is a set of cards: duplicates count once, order is free.
    let mut distinct: Vec<Card> = hand.to_vec();
    distinct.sort_by_key(|card| oracle_rank(*card) * 4 + oracle_suit(*card));
    distinct.dedup();

    let mut by_rank: [Vec<Card>; 13] = std::array::from_fn(|_| Vec::new());
    for card in distinct {
        by_rank[oracle_rank(card)].push(card);
    }

    let mut groups = Vec::new();
    for (kind, count) in [
        (PatternKind::Pair, 2),
        (PatternKind::Triple, 3),
        (PatternKind::FourOfAKind, 4),
    ] {
        for cards in &by_rank {
            if cards.len() == count {
                groups.push(PatternGroup {
                    kind,
                    options: vec![cards.clone()],
                });
            }
        }
    }

    // Straight windows start at 3 (index 0) through 10 (index 7);
    // a window starting at J would need the 2, which never appears.
    for low in 0..=7 {
        let window = &by_rank[low..low + 5];
        if window.iter().any(Vec::is_empty) {
            continue;
        }
        let mut options: Vec<Vec<Card>> = vec![Vec::new()];
        for rank_cards in window {
            let mut next = Vec::with_capacity(options.len() * rank_cards.len());
            for prefix in &options {
                for card in rank_cards {
                    let mut option = prefix.clone();
                    option.push(*card);
                    next.push(option);
                }
            }
            options = next;
        }
        groups.push(PatternGroup {
            kind: PatternKind::Straight,
            options,
        });
    }
    groups
}

/// Check `group_patterns` and the group accessors against the oracle.
fn check(hand: &[Card]) -> Vec<PatternGroup> {
    let groups = group_patterns(hand);
    assert_eq!(groups, oracle_groups(hand), "hand {hand:?}");
    for group in &groups {
        let expected_low = match group.kind {
            PatternKind::Straight => Some(
                group.options[0]
                    .iter()
                    .min_by_key(|card| oracle_rank(**card))
                    .expect("a straight option has cards")
                    .rank(),
            ),
            _ => None,
        };
        assert_eq!(straight_low_rank(group), expected_low, "hand {hand:?}");
        let expected_kind = match group.kind {
            PatternKind::Pair => Some(CombinationKind::Pair),
            PatternKind::Triple => Some(CombinationKind::Triple),
            PatternKind::FourOfAKind => None,
            PatternKind::Straight => Some(CombinationKind::Straight),
        };
        assert_eq!(
            PatternGroup::combination_kind(group.kind),
            expected_kind,
            "hand {hand:?}"
        );
    }
    groups
}

fn kind_counts(groups: &[PatternGroup], counts: &mut [usize; 4]) {
    for group in groups {
        counts[group.kind as usize] += 1;
    }
}

#[test]
fn every_subset_of_a_sixteen_card_pool_matches_the_oracle() {
    // Fours and pairs at the low end, both extreme straight windows
    // (3-7 and 10-A), and the 2 that must never complete J-Q-K-A-2.
    let pool = [
        card(Rank::Three, Suit::Diamonds),
        card(Rank::Three, Suit::Clubs),
        card(Rank::Three, Suit::Hearts),
        card(Rank::Three, Suit::Spades),
        card(Rank::Four, Suit::Diamonds),
        card(Rank::Four, Suit::Clubs),
        card(Rank::Five, Suit::Diamonds),
        card(Rank::Five, Suit::Clubs),
        card(Rank::Six, Suit::Diamonds),
        card(Rank::Seven, Suit::Diamonds),
        card(Rank::Ten, Suit::Diamonds),
        card(Rank::Jack, Suit::Diamonds),
        card(Rank::Queen, Suit::Diamonds),
        card(Rank::King, Suit::Diamonds),
        card(Rank::Ace, Suit::Diamonds),
        card(Rank::Two, Suit::Diamonds),
    ];
    let mut counts = [0usize; 4];
    let mut hands = 0usize;
    for mask in 0..(1u32 << pool.len()) {
        let hand: Vec<Card> = pool
            .iter()
            .enumerate()
            .filter(|(index, _)| mask & (1 << index) != 0)
            .map(|(_, card)| *card)
            .collect();
        kind_counts(&check(&hand), &mut counts);
        hands += 1;
        // Input order must not matter (sampled to stay fast).
        if mask % 64 == 0 {
            let reversed: Vec<Card> = hand.iter().rev().copied().collect();
            assert_eq!(group_patterns(&reversed), group_patterns(&hand));
        }
    }
    assert_eq!(hands, 65_536);
    assert!(
        counts.iter().all(|count| *count > 0),
        "every pattern kind occurs: {counts:?}"
    );
}

#[test]
fn every_count_profile_over_each_five_rank_window_matches_the_oracle() {
    // Each window of five consecutive ranks (low index 0..=8, the
    // last being J-Q-K-A-2) crossed with every count 0..=4 per rank,
    // suits taken as a prefix. This pins the straight cartesian
    // product at every multiplicity and the wraparound exclusion.
    let mut counts = [0usize; 4];
    let mut hands = 0usize;
    for low in 0..=8usize {
        for profile in 0..5usize.pow(5) {
            let mut remainder = profile;
            let mut hand = Vec::new();
            for offset in 0..5 {
                let count = remainder % 5;
                remainder /= 5;
                for suit in &SUIT_ORDER[..count] {
                    hand.push(card(RANK_ORDER[low + offset], *suit));
                }
            }
            kind_counts(&check(&hand), &mut counts);
            hands += 1;
        }
    }
    assert_eq!(hands, 9 * 3_125);
    assert!(
        counts.iter().all(|count| *count > 0),
        "every pattern kind occurs: {counts:?}"
    );
}

#[test]
fn all_rank_present_absent_and_pair_absent_profiles_match_the_oracle() {
    // Every subset of the 13 ranks held once (straight windows
    // across the whole rank range, no same-rank groups) and every
    // subset held exactly twice (pair ordering across distant ranks
    // plus two-option-per-rank straight products).
    let mut counts = [0usize; 4];
    let mut hands = 0usize;
    for mask in 0..(1u32 << 13) {
        for suits in [&SUIT_ORDER[..1], &SUIT_ORDER[..2]] {
            let mut hand = Vec::new();
            for (index, rank) in RANK_ORDER.iter().enumerate() {
                if mask & (1 << index) != 0 {
                    for suit in suits {
                        hand.push(card(*rank, *suit));
                    }
                }
            }
            kind_counts(&check(&hand), &mut counts);
            hands += 1;
        }
    }
    assert_eq!(hands, 2 * 8_192);
    assert!(counts[PatternKind::Pair as usize] > 0);
    assert!(counts[PatternKind::Straight as usize] > 0);
    assert_eq!(counts[PatternKind::Triple as usize], 0);
    assert_eq!(counts[PatternKind::FourOfAKind as usize], 0);
}

#[test]
fn sampled_full_hands_match_the_oracle_and_ignore_order_and_duplicates() {
    // Deterministic sample of 13-card hands from a shuffled deck
    // (xorshift-seeded Fisher-Yates; no external entropy).
    let mut state: u64 = 0x9e37_79b9_7f4a_7c15;
    let mut next_below = |bound: usize| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        usize::try_from(state % u64::try_from(bound).expect("bound fits in u64"))
            .expect("remainder fits in usize")
    };
    let deck: Vec<Card> = RANK_ORDER
        .iter()
        .flat_map(|rank| SUIT_ORDER.iter().map(move |suit| card(*rank, *suit)))
        .collect();

    let mut counts = [0usize; 4];
    for _ in 0..2_000 {
        let mut shuffled = deck.clone();
        for index in (1..shuffled.len()).rev() {
            let swap = next_below(index + 1);
            shuffled.swap(index, swap);
        }
        let hand = &shuffled[..13];
        let groups = check(hand);
        kind_counts(&groups, &mut counts);

        // Permutations and duplicate listings change nothing.
        let reversed: Vec<Card> = hand.iter().rev().copied().collect();
        assert_eq!(group_patterns(&reversed), groups, "hand {hand:?}");
        let mut rotated = hand.to_vec();
        rotated.rotate_left(5);
        assert_eq!(group_patterns(&rotated), groups, "hand {hand:?}");
        let mut duplicated = hand.to_vec();
        duplicated.extend([hand[0], hand[5], hand[12], hand[0]]);
        assert_eq!(group_patterns(&duplicated), groups, "hand {hand:?}");

        // Every option that plays as a combination on its own is a
        // legal selection of that kind — except a suited straight
        // option, which plays as the higher straight flush.
        for group in &groups {
            if let Some(kind) = PatternGroup::combination_kind(group.kind) {
                for option in &group.options {
                    let suited = option.iter().all(|card| card.suit() == option[0].suit());
                    let expected = if kind == CombinationKind::Straight && suited {
                        CombinationKind::StraightFlush
                    } else {
                        kind
                    };
                    assert_eq!(classify_selection(option), Some(expected), "hand {hand:?}");
                }
            }
        }
    }
    assert!(
        counts[PatternKind::Pair as usize] > 100
            && counts[PatternKind::Triple as usize] > 100
            && counts[PatternKind::FourOfAKind as usize] > 0
            && counts[PatternKind::Straight as usize] > 100,
        "sample is not vacuous: {counts:?}"
    );
}
