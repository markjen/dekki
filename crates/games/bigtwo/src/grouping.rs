//! Rank-pattern grouping for the Big Two hand screen.
//!
//! From `docs/ui-design.md` ("Big Two: group by rank pattern, not by legal
//! play"): the hand screen calculates the rank-pattern groups in the 13
//! cards and offers them as groupings. These are patterns, not legal plays:
//! grouping never plays a card, and a card sits in one group at a time.
//!
//! Groups, in the order they are returned (pairs, then triples, then fours,
//! then straights; each by rank ascending):
//!
//! * a pair: a rank held exactly twice;
//! * a triple: a rank held exactly three times;
//! * a four of a kind: a rank held exactly four times;
//! * a straight: five consecutive ranks (3-4-5-6-7 through 10-J-Q-K-A),
//!   each held at least once. The rank 2 never appears in a straight.
//!
//! A group lists every concrete card set realizing the pattern: when a rank
//! in a straight is held twice, the straight has two options. Flushes are
//! suit patterns, not rank patterns, so they are not groups.

use dekki_rules_core::{Card, Rank};

use crate::combo::CombinationKind;
use crate::order::{rank_value, sort_cards};

/// The kind of a rank-pattern group.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PatternKind {
    /// A rank held exactly twice.
    Pair,
    /// A rank held exactly three times.
    Triple,
    /// A rank held exactly four times.
    FourOfAKind,
    /// Five consecutive ranks, each held at least once.
    Straight,
}

impl PatternKind {
    /// How many cards one option of a group of this kind holds: 2 for a
    /// pair, 3 for a triple, 4 for a four of a kind, 5 for a straight.
    /// A pure function of the kind, like
    /// [`CombinationKind::card_count`]: a hand-built [`PatternGroup`]
    /// whose options do not match its kind still reports the kind's
    /// count, not an option's length. The counts agree with the
    /// combination the pattern plays as (see
    /// [`PatternGroup::combination_kind`]) except for a four of a kind:
    /// the pattern holds 4 cards and only plays as the 5-card
    /// combination once a kicker is added.
    #[must_use]
    pub const fn card_count(self) -> usize {
        match self {
            Self::Pair => 2,
            Self::Triple => 3,
            Self::FourOfAKind => 4,
            Self::Straight => 5,
        }
    }
}

/// One rank-pattern group in a hand.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PatternGroup {
    /// The kind of the pattern.
    pub kind: PatternKind,
    /// Every concrete card set realizing the pattern, each sorted ascending
    /// by Big Two order. For example, straight 8–Q in a hand holding both
    /// 8♥ and 8♠ has two options.
    pub options: Vec<Vec<Card>>,
}

impl PatternGroup {
    /// The combination kind this pattern plays as, when its cards are played
    /// together. A pair pattern plays as a pair, a triple as a triple, a
    /// four-of-a-kind pattern as a four of a kind + 1 only with a kicker
    /// added, and a straight pattern as a straight.
    #[must_use]
    pub const fn combination_kind(self_kind: PatternKind) -> Option<CombinationKind> {
        match self_kind {
            PatternKind::Pair => Some(CombinationKind::Pair),
            PatternKind::Triple => Some(CombinationKind::Triple),
            PatternKind::FourOfAKind => None,
            PatternKind::Straight => Some(CombinationKind::Straight),
        }
    }
}

/// The rank-pattern groups in `hand`, in display order: pairs, triples,
/// fours (each by rank ascending), then straights (by low rank ascending).
///
/// Duplicate listings of the same physical card count once: a hand is a
/// set of cards, and [`classify`](crate::classify) rejects duplicates, so
/// grouping must not offer a pair (or duplicate straight options) made of
/// the same card twice.
#[must_use]
pub fn group_patterns(hand: &[Card]) -> Vec<PatternGroup> {
    let mut sorted: Vec<Card> = hand.to_vec();
    sort_cards(&mut sorted);
    sorted.dedup();
    let mut groups = Vec::new();

    // Same-rank groups: ranks held exactly 2, 3 or 4 times. Collected in
    // rank order, then stable-sorted by kind so the result is pairs, then
    // triples, then fours, each by rank ascending.
    let mut same_rank = Vec::new();
    let mut index = 0;
    while index < sorted.len() {
        let mut end = index + 1;
        while end < sorted.len() && sorted[end].rank() == sorted[index].rank() {
            end += 1;
        }
        let count = end - index;
        let kind = match count {
            2 => Some(PatternKind::Pair),
            3 => Some(PatternKind::Triple),
            4 => Some(PatternKind::FourOfAKind),
            _ => None,
        };
        if let Some(kind) = kind {
            same_rank.push(PatternGroup {
                kind,
                options: vec![sorted[index..end].to_vec()],
            });
        }
        index = end;
    }
    same_rank.sort_by_key(|group| group.kind);
    groups.extend(same_rank);

    // Straight patterns: each 5-rank window from 3-4-5-6-7 to 10-J-Q-K-A
    // whose every rank is held at least once. Options are the cartesian
    // product of the cards held in each rank of the window.
    for low in 0..=7u8 {
        let window: Vec<Vec<Card>> = (low..low + 5)
            .map(|rank| {
                sorted
                    .iter()
                    .copied()
                    .filter(|card| rank_value(card.rank()) == rank)
                    .collect()
            })
            .collect();
        if window.iter().any(Vec::is_empty) {
            continue;
        }
        let mut options: Vec<Vec<Card>> = vec![Vec::new()];
        for rank_cards in &window {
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

/// The rank a straight pattern starts at, for a group whose kind is
/// [`PatternKind::Straight`]. Returns `None` for other groups, and for a
/// hand-built group [`group_patterns`] would never return: no options, an
/// option that is not a straight (five distinct consecutive ranks, no 2),
/// or options starting at different ranks. A legal option whose cards are
/// merely unsorted reports its true low rank.
#[must_use]
pub fn straight_low_rank(group: &PatternGroup) -> Option<Rank> {
    if group.kind != PatternKind::Straight || group.options.is_empty() {
        return None;
    }
    let mut low: Option<Rank> = None;
    for option in &group.options {
        let option_low = straight_option_low(option)?;
        match low {
            None => low = Some(option_low),
            Some(seen) if seen != option_low => return None,
            Some(_) => {}
        }
    }
    low
}

/// The rank a straight pattern ends at, for a group whose kind is
/// [`PatternKind::Straight`] — the high-end sibling of
/// [`straight_low_rank`], so the hand screen can label a straight's full
/// span (for example 8–Q) without digging unchecked into an option. It
/// is derived from the already-validated [`straight_low_rank`], so it
/// returns `None` for exactly the groups that function rejects: other
/// kinds, and hand-built groups [`group_patterns`] would never return.
/// The high rank is four ranks above the low rank; the highest straight
/// is 10–A, so the 2 is never a straight's high rank.
#[must_use]
pub fn straight_high_rank(group: &PatternGroup) -> Option<Rank> {
    match straight_low_rank(group)? {
        Rank::Three => Some(Rank::Seven),
        Rank::Four => Some(Rank::Eight),
        Rank::Five => Some(Rank::Nine),
        Rank::Six => Some(Rank::Ten),
        Rank::Seven => Some(Rank::Jack),
        Rank::Eight => Some(Rank::Queen),
        Rank::Nine => Some(Rank::King),
        Rank::Ten => Some(Rank::Ace),
        // Unreachable: straight_low_rank only returns Three through Ten.
        Rank::Jack | Rank::Queen | Rank::King | Rank::Ace | Rank::Two => None,
    }
}

/// The rank a same-rank pattern is made of, for a group whose kind is
/// [`PatternKind::Pair`], [`PatternKind::Triple`] or
/// [`PatternKind::FourOfAKind`] — the same-rank sibling of
/// [`straight_low_rank`], so the hand screen can label a group without
/// digging unchecked into its first option. Returns `None` for straight
/// groups (their label is [`straight_low_rank`]–[`straight_high_rank`]),
/// and for a hand-built
/// group [`group_patterns`] would never return: no options, an option
/// that is not exactly [`PatternKind::card_count`] distinct cards of one
/// rank, or options made of different ranks. A legal option whose cards
/// are merely unsorted reports its true rank.
#[must_use]
pub fn same_rank(group: &PatternGroup) -> Option<Rank> {
    if group.kind == PatternKind::Straight || group.options.is_empty() {
        return None;
    }
    let mut rank: Option<Rank> = None;
    for option in &group.options {
        let option_rank = same_rank_option(option, group.kind.card_count())?;
        match rank {
            None => rank = Some(option_rank),
            Some(seen) if seen != option_rank => return None,
            Some(_) => {}
        }
    }
    rank
}

/// The inclusive rank span a pattern group covers, for labelling it on
/// the hand screen without branching on its kind first: a same-rank
/// group reports `(rank, rank)` (see [`same_rank`]), and a straight
/// reports `(`[`straight_low_rank`]`, `[`straight_high_rank`]`)`. It is
/// derived from those already-validated accessors, so it returns `None`
/// for exactly the hand-built groups they reject: no options, an option
/// that does not realize the labelled kind, or options that disagree on
/// the rank or span.
#[must_use]
pub fn rank_span(group: &PatternGroup) -> Option<(Rank, Rank)> {
    match group.kind {
        PatternKind::Straight => Some((straight_low_rank(group)?, straight_high_rank(group)?)),
        PatternKind::Pair | PatternKind::Triple | PatternKind::FourOfAKind => {
            let rank = same_rank(group)?;
            Some((rank, rank))
        }
    }
}

/// How many concrete card sets realize a pattern group, for labelling
/// it on the hand screen (for example a straight with two options
/// when a rank in its window is held twice) without trusting a
/// hand-built group's option list unchecked. A group
/// [`group_patterns`] returns reports exactly one option for a
/// same-rank pattern and the cartesian count for a straight. It is
/// validated through [`rank_span`], so it returns `None` for exactly
/// the hand-built groups that accessor rejects: no options, an
/// option that does not realize the labelled kind, or options that
/// disagree on the rank or span. Options that agree are counted as
/// listed.
#[must_use]
pub fn option_count(group: &PatternGroup) -> Option<usize> {
    rank_span(group)?;
    Some(group.options.len())
}

/// The rank of one same-rank option, or `None` when the cards are not
/// exactly `count` distinct cards of a single rank.
fn same_rank_option(option: &[Card], count: usize) -> Option<Rank> {
    if option.len() != count {
        return None;
    }
    let mut sorted: Vec<Card> = option.to_vec();
    sort_cards(&mut sorted);
    sorted.dedup();
    if sorted.len() != count {
        return None;
    }
    let rank = sorted[0].rank();
    sorted
        .iter()
        .all(|card| card.rank() == rank)
        .then_some(rank)
}

/// The low rank of one straight option, or `None` when the cards are not
/// five distinct consecutive ranks with no 2 among them. A suited option
/// (a straight flush when played) is still a straight pattern.
fn straight_option_low(option: &[Card]) -> Option<Rank> {
    if option.len() != 5 {
        return None;
    }
    let mut sorted: Vec<Card> = option.to_vec();
    sort_cards(&mut sorted);
    sorted.dedup();
    if sorted.len() != 5 {
        return None;
    }
    let low = rank_value(sorted[0].rank());
    let consecutive = sorted
        .iter()
        .enumerate()
        .all(|(offset, card)| rank_value(card.rank()) == low + offset as u8);
    // Rank value 11 is the ace: 10-J-Q-K-A is the highest straight, and
    // the 2 (12) never appears in one.
    (consecutive && low + 4 <= 11).then(|| sorted[0].rank())
}

#[cfg(test)]
mod tests {
    use dekki_rules_core::Suit;

    use super::*;

    fn card(rank: Rank, suit: Suit) -> Card {
        Card::new(rank, suit)
    }

    /// The mockup hand from `docs/ui-mockups/index.html` (`b2-hand` /
    /// `b2-groups`): 3♦ 3♣ 5♠ 6♠ 8♥ 8♠ 9♦ 10♥ J♦ Q♣ K♠ A♥ 2♣.
    fn mockup_hand() -> Vec<Card> {
        vec![
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Three, Suit::Clubs),
            card(Rank::Five, Suit::Spades),
            card(Rank::Six, Suit::Spades),
            card(Rank::Eight, Suit::Hearts),
            card(Rank::Eight, Suit::Spades),
            card(Rank::Nine, Suit::Diamonds),
            card(Rank::Ten, Suit::Hearts),
            card(Rank::Jack, Suit::Diamonds),
            card(Rank::Queen, Suit::Clubs),
            card(Rank::King, Suit::Spades),
            card(Rank::Ace, Suit::Hearts),
            card(Rank::Two, Suit::Clubs),
        ]
    }

    #[test]
    fn mockup_hand_groups() {
        let groups = group_patterns(&mockup_hand());
        assert_eq!(groups.len(), 5);

        // Pair of 3s: 3♦ 3♣.
        assert_eq!(groups[0].kind, PatternKind::Pair);
        assert_eq!(
            groups[0].options,
            vec![vec![
                card(Rank::Three, Suit::Diamonds),
                card(Rank::Three, Suit::Clubs),
            ]]
        );

        // Pair of 8s: 8♥ 8♠.
        assert_eq!(groups[1].kind, PatternKind::Pair);
        assert_eq!(
            groups[1].options,
            vec![vec![
                card(Rank::Eight, Suit::Hearts),
                card(Rank::Eight, Suit::Spades),
            ]]
        );

        // Straight 8–Q has two card combinations (8♥ or 8♠).
        assert_eq!(groups[2].kind, PatternKind::Straight);
        assert_eq!(straight_low_rank(&groups[2]), Some(Rank::Eight));
        assert_eq!(
            groups[2].options,
            vec![
                vec![
                    card(Rank::Eight, Suit::Hearts),
                    card(Rank::Nine, Suit::Diamonds),
                    card(Rank::Ten, Suit::Hearts),
                    card(Rank::Jack, Suit::Diamonds),
                    card(Rank::Queen, Suit::Clubs),
                ],
                vec![
                    card(Rank::Eight, Suit::Spades),
                    card(Rank::Nine, Suit::Diamonds),
                    card(Rank::Ten, Suit::Hearts),
                    card(Rank::Jack, Suit::Diamonds),
                    card(Rank::Queen, Suit::Clubs),
                ],
            ]
        );

        // Straight 9–K: 9♦ 10♥ J♦ Q♣ K♠.
        assert_eq!(groups[3].kind, PatternKind::Straight);
        assert_eq!(straight_low_rank(&groups[3]), Some(Rank::Nine));
        assert_eq!(
            groups[3].options,
            vec![vec![
                card(Rank::Nine, Suit::Diamonds),
                card(Rank::Ten, Suit::Hearts),
                card(Rank::Jack, Suit::Diamonds),
                card(Rank::Queen, Suit::Clubs),
                card(Rank::King, Suit::Spades),
            ]]
        );

        // Straight 10–A: 10♥ J♦ Q♣ K♠ A♥.
        assert_eq!(groups[4].kind, PatternKind::Straight);
        assert_eq!(straight_low_rank(&groups[4]), Some(Rank::Ten));
        assert_eq!(
            groups[4].options,
            vec![vec![
                card(Rank::Ten, Suit::Hearts),
                card(Rank::Jack, Suit::Diamonds),
                card(Rank::Queen, Suit::Clubs),
                card(Rank::King, Suit::Spades),
                card(Rank::Ace, Suit::Hearts),
            ]]
        );
    }

    #[test]
    fn groups_are_ordered_by_kind_then_rank() {
        // Pair of 3s, triple of 4s, pair of 9s, four kings: the documented
        // order is pairs, then triples, then fours (each by rank
        // ascending), then straights — not same-rank groups interleaved
        // by rank, which would put the triple of 4s before the pair of 9s.
        let hand = vec![
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Three, Suit::Clubs),
            card(Rank::Four, Suit::Diamonds),
            card(Rank::Four, Suit::Clubs),
            card(Rank::Four, Suit::Hearts),
            card(Rank::Nine, Suit::Diamonds),
            card(Rank::Nine, Suit::Clubs),
            card(Rank::King, Suit::Diamonds),
            card(Rank::King, Suit::Clubs),
            card(Rank::King, Suit::Hearts),
            card(Rank::King, Suit::Spades),
        ];
        let groups = group_patterns(&hand);
        assert_eq!(
            groups
                .iter()
                .map(|group| (group.kind, group.options[0][0].rank()))
                .collect::<Vec<_>>(),
            vec![
                (PatternKind::Pair, Rank::Three),
                (PatternKind::Pair, Rank::Nine),
                (PatternKind::Triple, Rank::Four),
                (PatternKind::FourOfAKind, Rank::King),
            ]
        );
    }

    #[test]
    fn no_groups_without_a_pattern() {
        let hand = vec![
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Five, Suit::Clubs),
            card(Rank::Seven, Suit::Hearts),
            card(Rank::Nine, Suit::Spades),
            card(Rank::Jack, Suit::Diamonds),
        ];
        assert!(group_patterns(&hand).is_empty());
    }

    #[test]
    fn triples_fours_and_two_high_straights() {
        let hand = vec![
            card(Rank::Four, Suit::Diamonds),
            card(Rank::Four, Suit::Clubs),
            card(Rank::Four, Suit::Hearts),
            card(Rank::Nine, Suit::Diamonds),
            card(Rank::Nine, Suit::Clubs),
            card(Rank::Nine, Suit::Hearts),
            card(Rank::Nine, Suit::Spades),
            card(Rank::Jack, Suit::Diamonds),
            card(Rank::Queen, Suit::Clubs),
            card(Rank::King, Suit::Hearts),
            card(Rank::Ace, Suit::Spades),
            card(Rank::Two, Suit::Diamonds),
            card(Rank::Ten, Suit::Spades),
        ];
        let groups = group_patterns(&hand);
        // Triple 4s, four 9s, straight 9–K, straight 10–A. No straight
        // uses the 2: J-Q-K-A-2 is illegal.
        assert_eq!(
            groups.iter().map(|group| group.kind).collect::<Vec<_>>(),
            vec![
                PatternKind::Triple,
                PatternKind::FourOfAKind,
                PatternKind::Straight,
                PatternKind::Straight,
            ]
        );
        assert_eq!(straight_low_rank(&groups[2]), Some(Rank::Nine));
        assert_eq!(straight_low_rank(&groups[3]), Some(Rank::Ten));
    }

    #[test]
    fn straight_options_are_the_cartesian_product_of_held_ranks() {
        // Straight 3-4-5-6-7 with 3s held twice and 5s held three times:
        // every concrete card set realizing the pattern is an option
        // (2 x 3 = 6), ordered by the lower duplicated rank first, then
        // suit ascending within each rank. The pair and triple groups
        // for those ranks are returned alongside, not instead.
        let hand = vec![
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Three, Suit::Clubs),
            card(Rank::Four, Suit::Spades),
            card(Rank::Five, Suit::Diamonds),
            card(Rank::Five, Suit::Clubs),
            card(Rank::Five, Suit::Hearts),
            card(Rank::Six, Suit::Hearts),
            card(Rank::Seven, Suit::Diamonds),
        ];
        let groups = group_patterns(&hand);
        assert_eq!(
            groups.iter().map(|group| group.kind).collect::<Vec<_>>(),
            vec![
                PatternKind::Pair,
                PatternKind::Triple,
                PatternKind::Straight,
            ]
        );
        let straight = &groups[2];
        assert_eq!(straight_low_rank(straight), Some(Rank::Three));
        let expected: Vec<Vec<Card>> = [
            (Suit::Diamonds, Suit::Diamonds),
            (Suit::Diamonds, Suit::Clubs),
            (Suit::Diamonds, Suit::Hearts),
            (Suit::Clubs, Suit::Diamonds),
            (Suit::Clubs, Suit::Clubs),
            (Suit::Clubs, Suit::Hearts),
        ]
        .into_iter()
        .map(|(three_suit, five_suit)| {
            vec![
                card(Rank::Three, three_suit),
                card(Rank::Four, Suit::Spades),
                card(Rank::Five, five_suit),
                card(Rank::Six, Suit::Hearts),
                card(Rank::Seven, Suit::Diamonds),
            ]
        })
        .collect();
        assert_eq!(straight.options, expected);
        // Every offered option is a legal straight when played together.
        for option in &straight.options {
            assert_eq!(
                crate::combo::classify_selection(option),
                Some(CombinationKind::Straight)
            );
        }
    }

    #[test]
    fn a_flush_is_not_a_rank_pattern_group() {
        // Flushes are suit patterns, not rank patterns: five diamonds
        // with no pair and no straight produce no groups at all.
        let hand = vec![
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Five, Suit::Diamonds),
            card(Rank::Seven, Suit::Diamonds),
            card(Rank::Nine, Suit::Diamonds),
            card(Rank::Jack, Suit::Diamonds),
        ];
        assert!(group_patterns(&hand).is_empty());
    }

    #[test]
    fn pattern_kind_maps_to_the_combination_it_plays_as() {
        assert_eq!(
            PatternGroup::combination_kind(PatternKind::Pair),
            Some(CombinationKind::Pair)
        );
        assert_eq!(
            PatternGroup::combination_kind(PatternKind::Triple),
            Some(CombinationKind::Triple)
        );
        // A four needs a kicker added before it is a legal play.
        assert_eq!(
            PatternGroup::combination_kind(PatternKind::FourOfAKind),
            None
        );
        assert_eq!(
            PatternGroup::combination_kind(PatternKind::Straight),
            Some(CombinationKind::Straight)
        );
        // straight_low_rank is None outside straight groups.
        let pair = PatternGroup {
            kind: PatternKind::Pair,
            options: vec![vec![
                card(Rank::Three, Suit::Diamonds),
                card(Rank::Three, Suit::Clubs),
            ]],
        };
        assert_eq!(straight_low_rank(&pair), None);
    }

    #[test]
    fn pattern_card_count_matches_grouped_options_and_combination() {
        // The kind's count is pinned three ways: the literal counts,
        // every option group_patterns returns for a hand holding all
        // four kinds, and the combination each pattern plays as.
        assert_eq!(PatternKind::Pair.card_count(), 2);
        assert_eq!(PatternKind::Triple.card_count(), 3);
        assert_eq!(PatternKind::FourOfAKind.card_count(), 4);
        assert_eq!(PatternKind::Straight.card_count(), 5);

        // Pair of 3s, triple of 5s, four 2s, straight 8-Q.
        let hand = vec![
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Three, Suit::Clubs),
            card(Rank::Five, Suit::Diamonds),
            card(Rank::Five, Suit::Clubs),
            card(Rank::Five, Suit::Hearts),
            card(Rank::Eight, Suit::Hearts),
            card(Rank::Nine, Suit::Diamonds),
            card(Rank::Ten, Suit::Hearts),
            card(Rank::Jack, Suit::Diamonds),
            card(Rank::Queen, Suit::Clubs),
            card(Rank::Two, Suit::Diamonds),
            card(Rank::Two, Suit::Clubs),
            card(Rank::Two, Suit::Hearts),
            card(Rank::Two, Suit::Spades),
        ];
        let groups = group_patterns(&hand);
        assert_eq!(
            groups.iter().map(|group| group.kind).collect::<Vec<_>>(),
            vec![
                PatternKind::Pair,
                PatternKind::Triple,
                PatternKind::FourOfAKind,
                PatternKind::Straight,
            ]
        );
        for group in &groups {
            assert!(!group.options.is_empty());
            for option in &group.options {
                assert_eq!(option.len(), group.kind.card_count());
            }
            // Where the pattern plays as a combination directly, the
            // counts agree; a four is the one divergence, needing a
            // kicker to reach the 5-card combination.
            match PatternGroup::combination_kind(group.kind) {
                Some(combination) => {
                    assert_eq!(combination.card_count(), group.kind.card_count());
                }
                None => {
                    assert_eq!(group.kind, PatternKind::FourOfAKind);
                    assert_eq!(
                        group.kind.card_count() + 1,
                        CombinationKind::FourOfAKind.card_count()
                    );
                }
            }
        }

        // A hand-built group whose options disagree with its kind
        // still reports the kind's count, not an option's length.
        let mismatched = PatternGroup {
            kind: PatternKind::Straight,
            options: vec![vec![card(Rank::Three, Suit::Diamonds)]],
        };
        assert_eq!(mismatched.kind.card_count(), 5);
    }

    #[test]
    fn duplicate_cards_do_not_create_phantom_groups() {
        // The same physical card listed twice is not a pair, and must not
        // duplicate straight options: classify() rejects duplicates, so
        // grouping must not offer options classify() would refuse.
        let hand = vec![
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Four, Suit::Clubs),
            card(Rank::Five, Suit::Hearts),
            card(Rank::Six, Suit::Spades),
            card(Rank::Seven, Suit::Diamonds),
            card(Rank::Seven, Suit::Diamonds),
        ];
        let groups = group_patterns(&hand);
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].kind, PatternKind::Straight);
        assert_eq!(groups[0].options.len(), 1);
        assert_eq!(straight_low_rank(&groups[0]), Some(Rank::Three));
    }

    #[test]
    fn straight_low_rank_validates_hand_built_groups() {
        // A group merely labelled Straight whose options are not straights
        // has no low rank; a legal but unsorted option reports its true low.
        let bogus = PatternGroup {
            kind: PatternKind::Straight,
            options: vec![vec![card(Rank::Two, Suit::Spades)]],
        };
        assert_eq!(straight_low_rank(&bogus), None);
        let unsorted = PatternGroup {
            kind: PatternKind::Straight,
            options: vec![vec![
                card(Rank::Seven, Suit::Diamonds),
                card(Rank::Three, Suit::Diamonds),
                card(Rank::Five, Suit::Hearts),
                card(Rank::Four, Suit::Clubs),
                card(Rank::Six, Suit::Spades),
            ]],
        };
        assert_eq!(straight_low_rank(&unsorted), Some(Rank::Three));
        let empty = PatternGroup {
            kind: PatternKind::Straight,
            options: Vec::new(),
        };
        assert_eq!(straight_low_rank(&empty), None);
        // Options disagreeing on the low rank are not one straight pattern.
        let mixed = PatternGroup {
            kind: PatternKind::Straight,
            options: vec![
                vec![
                    card(Rank::Three, Suit::Diamonds),
                    card(Rank::Four, Suit::Clubs),
                    card(Rank::Five, Suit::Hearts),
                    card(Rank::Six, Suit::Spades),
                    card(Rank::Seven, Suit::Diamonds),
                ],
                vec![
                    card(Rank::Four, Suit::Diamonds),
                    card(Rank::Five, Suit::Clubs),
                    card(Rank::Six, Suit::Hearts),
                    card(Rank::Seven, Suit::Spades),
                    card(Rank::Eight, Suit::Diamonds),
                ],
            ],
        };
        assert_eq!(straight_low_rank(&mixed), None);
    }

    #[test]
    fn same_rank_labels_grouped_same_rank_patterns() {
        // Pair of 3s, triple of 5s, four 2s, straight 8-Q: every
        // same-rank group reports its rank, the straight reports none
        // (its label is straight_low_rank), and conversely.
        let hand = vec![
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Three, Suit::Clubs),
            card(Rank::Five, Suit::Diamonds),
            card(Rank::Five, Suit::Clubs),
            card(Rank::Five, Suit::Hearts),
            card(Rank::Eight, Suit::Hearts),
            card(Rank::Nine, Suit::Diamonds),
            card(Rank::Ten, Suit::Hearts),
            card(Rank::Jack, Suit::Diamonds),
            card(Rank::Queen, Suit::Clubs),
            card(Rank::Two, Suit::Diamonds),
            card(Rank::Two, Suit::Clubs),
            card(Rank::Two, Suit::Hearts),
            card(Rank::Two, Suit::Spades),
        ];
        let groups = group_patterns(&hand);
        assert_eq!(
            groups
                .iter()
                .map(|group| (group.kind, same_rank(group), straight_low_rank(group)))
                .collect::<Vec<_>>(),
            vec![
                (PatternKind::Pair, Some(Rank::Three), None),
                (PatternKind::Triple, Some(Rank::Five), None),
                (PatternKind::FourOfAKind, Some(Rank::Two), None),
                (PatternKind::Straight, None, Some(Rank::Eight)),
            ]
        );
        // The reported rank is the rank of every card in every option.
        for group in &groups {
            if let Some(rank) = same_rank(group) {
                assert!(
                    group
                        .options
                        .iter()
                        .flatten()
                        .all(|card| card.rank() == rank),
                    "{group:?}"
                );
            }
        }
    }

    #[test]
    fn same_rank_validates_hand_built_groups() {
        let group = |kind: PatternKind, options: Vec<Vec<Card>>| PatternGroup { kind, options };
        // No options, a straight label, wrong card count for the kind
        // (including a four with its kicker already added), mixed
        // ranks, and a duplicated physical card are all groups
        // group_patterns would never return: no rank.
        for bogus in [
            group(PatternKind::Pair, Vec::new()),
            group(
                PatternKind::Straight,
                vec![vec![
                    card(Rank::Three, Suit::Diamonds),
                    card(Rank::Three, Suit::Clubs),
                ]],
            ),
            group(
                PatternKind::Pair,
                vec![vec![
                    card(Rank::Three, Suit::Diamonds),
                    card(Rank::Three, Suit::Clubs),
                    card(Rank::Three, Suit::Hearts),
                ]],
            ),
            group(
                PatternKind::Triple,
                vec![vec![
                    card(Rank::Three, Suit::Diamonds),
                    card(Rank::Three, Suit::Clubs),
                ]],
            ),
            group(
                PatternKind::FourOfAKind,
                vec![vec![
                    card(Rank::Three, Suit::Diamonds),
                    card(Rank::Three, Suit::Clubs),
                    card(Rank::Three, Suit::Hearts),
                    card(Rank::Three, Suit::Spades),
                    card(Rank::Five, Suit::Diamonds),
                ]],
            ),
            group(
                PatternKind::Pair,
                vec![vec![
                    card(Rank::Three, Suit::Diamonds),
                    card(Rank::Four, Suit::Clubs),
                ]],
            ),
            group(
                PatternKind::Pair,
                vec![vec![
                    card(Rank::Three, Suit::Diamonds),
                    card(Rank::Three, Suit::Diamonds),
                ]],
            ),
            // Options made of different ranks are not one pattern.
            group(
                PatternKind::Pair,
                vec![
                    vec![
                        card(Rank::Three, Suit::Diamonds),
                        card(Rank::Three, Suit::Clubs),
                    ],
                    vec![
                        card(Rank::Four, Suit::Diamonds),
                        card(Rank::Four, Suit::Clubs),
                    ],
                ],
            ),
        ] {
            assert_eq!(same_rank(&bogus), None, "{bogus:?}");
        }
        // A legal but unsorted option reports its true rank, and
        // options agreeing on the rank (as straight options agree on
        // the low rank) still name it.
        let unsorted = group(
            PatternKind::Triple,
            vec![vec![
                card(Rank::Seven, Suit::Spades),
                card(Rank::Seven, Suit::Diamonds),
                card(Rank::Seven, Suit::Hearts),
            ]],
        );
        assert_eq!(same_rank(&unsorted), Some(Rank::Seven));
        let agreeing = group(
            PatternKind::Pair,
            vec![
                vec![
                    card(Rank::Three, Suit::Diamonds),
                    card(Rank::Three, Suit::Clubs),
                ],
                vec![
                    card(Rank::Three, Suit::Hearts),
                    card(Rank::Three, Suit::Spades),
                ],
            ],
        );
        assert_eq!(same_rank(&agreeing), Some(Rank::Three));
    }

    #[test]
    fn straight_high_rank_labels_every_straight_window() {
        // Every legal straight window, 3-7 through 10-A: the high rank
        // is four ranks above the low rank and is the highest rank in
        // every grouped option. The 2 is never a high rank.
        let ranks = [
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
        ];
        for low_index in 0..=7 {
            let window = &ranks[low_index..low_index + 5];
            // Mixed suits, so each option plays as a plain straight.
            let suits = [
                Suit::Diamonds,
                Suit::Clubs,
                Suit::Hearts,
                Suit::Spades,
                Suit::Diamonds,
            ];
            let hand: Vec<Card> = window
                .iter()
                .zip(suits)
                .map(|(rank, suit)| card(*rank, suit))
                .collect();
            let groups = group_patterns(&hand);
            let straight = groups
                .iter()
                .find(|group| group.kind == PatternKind::Straight)
                .expect("window hand groups a straight");
            let low = straight_low_rank(straight).expect("grouped straight has a low rank");
            let high = straight_high_rank(straight).expect("grouped straight has a high rank");
            assert_eq!(low, window[0]);
            assert_eq!(high, window[4]);
            assert_eq!(rank_value(high), rank_value(low) + 4);
            assert_ne!(high, Rank::Two);
            for option in &straight.options {
                assert_eq!(
                    option
                        .iter()
                        .map(|card| card.rank())
                        .max_by_key(|rank| rank_value(*rank)),
                    Some(high)
                );
                assert_eq!(
                    crate::combo::classify_selection(option),
                    Some(CombinationKind::Straight)
                );
            }
        }
    }

    #[test]
    fn straight_high_rank_validates_hand_built_groups() {
        let group = |kind: PatternKind, options: Vec<Vec<Card>>| PatternGroup { kind, options };
        let straight = |ranks: [Rank; 5]| {
            ranks
                .into_iter()
                .map(|rank| card(rank, Suit::Diamonds))
                .collect::<Vec<_>>()
        };
        // No options, a non-straight kind, a non-straight option, a
        // window using the 2, a duplicated physical card, and options
        // starting at different ranks are all groups group_patterns
        // would never return: no high rank, exactly where
        // straight_low_rank also reports none.
        for bogus in [
            group(PatternKind::Straight, Vec::new()),
            group(
                PatternKind::Pair,
                vec![vec![
                    card(Rank::Three, Suit::Diamonds),
                    card(Rank::Three, Suit::Clubs),
                ]],
            ),
            group(
                PatternKind::Straight,
                vec![vec![card(Rank::Two, Suit::Spades)]],
            ),
            group(
                PatternKind::Straight,
                vec![straight([
                    Rank::Jack,
                    Rank::Queen,
                    Rank::King,
                    Rank::Ace,
                    Rank::Two,
                ])],
            ),
            group(
                PatternKind::Straight,
                vec![vec![
                    card(Rank::Three, Suit::Diamonds),
                    card(Rank::Three, Suit::Diamonds),
                    card(Rank::Five, Suit::Hearts),
                    card(Rank::Six, Suit::Spades),
                    card(Rank::Seven, Suit::Diamonds),
                ]],
            ),
            group(
                PatternKind::Straight,
                vec![
                    straight([Rank::Three, Rank::Four, Rank::Five, Rank::Six, Rank::Seven]),
                    straight([Rank::Four, Rank::Five, Rank::Six, Rank::Seven, Rank::Eight]),
                ],
            ),
        ] {
            assert_eq!(straight_low_rank(&bogus), None, "{bogus:?}");
            assert_eq!(straight_high_rank(&bogus), None, "{bogus:?}");
        }
        // A legal but unsorted option reports its true high rank, and
        // options agreeing on the span (8♥ or 8♠ in an 8-Q straight)
        // still name it.
        let unsorted = group(
            PatternKind::Straight,
            vec![vec![
                card(Rank::Seven, Suit::Diamonds),
                card(Rank::Three, Suit::Diamonds),
                card(Rank::Five, Suit::Hearts),
                card(Rank::Four, Suit::Clubs),
                card(Rank::Six, Suit::Spades),
            ]],
        );
        assert_eq!(straight_high_rank(&unsorted), Some(Rank::Seven));
        let agreeing = group(
            PatternKind::Straight,
            vec![
                vec![
                    card(Rank::Eight, Suit::Hearts),
                    card(Rank::Nine, Suit::Diamonds),
                    card(Rank::Ten, Suit::Hearts),
                    card(Rank::Jack, Suit::Diamonds),
                    card(Rank::Queen, Suit::Clubs),
                ],
                vec![
                    card(Rank::Eight, Suit::Spades),
                    card(Rank::Nine, Suit::Diamonds),
                    card(Rank::Ten, Suit::Hearts),
                    card(Rank::Jack, Suit::Diamonds),
                    card(Rank::Queen, Suit::Clubs),
                ],
            ],
        );
        assert_eq!(straight_low_rank(&agreeing), Some(Rank::Eight));
        assert_eq!(straight_high_rank(&agreeing), Some(Rank::Queen));
    }

    #[test]
    fn rank_span_labels_grouped_patterns_of_every_kind() {
        // Pair of 3s, triple of 5s, four 2s, straight 8-Q: same-rank
        // groups span their one rank, the straight spans low to high.
        let hand = vec![
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Three, Suit::Clubs),
            card(Rank::Five, Suit::Diamonds),
            card(Rank::Five, Suit::Clubs),
            card(Rank::Five, Suit::Hearts),
            card(Rank::Eight, Suit::Hearts),
            card(Rank::Nine, Suit::Diamonds),
            card(Rank::Ten, Suit::Hearts),
            card(Rank::Jack, Suit::Diamonds),
            card(Rank::Queen, Suit::Clubs),
            card(Rank::Two, Suit::Diamonds),
            card(Rank::Two, Suit::Clubs),
            card(Rank::Two, Suit::Hearts),
            card(Rank::Two, Suit::Spades),
        ];
        let groups = group_patterns(&hand);
        assert_eq!(
            groups
                .iter()
                .map(|group| (group.kind, rank_span(group)))
                .collect::<Vec<_>>(),
            vec![
                (PatternKind::Pair, Some((Rank::Three, Rank::Three))),
                (PatternKind::Triple, Some((Rank::Five, Rank::Five))),
                (PatternKind::FourOfAKind, Some((Rank::Two, Rank::Two))),
                (PatternKind::Straight, Some((Rank::Eight, Rank::Queen))),
            ]
        );
        // The span agrees with the kind-specific accessors, every
        // option's ranks lie inside it, and both endpoints occur.
        for group in &groups {
            let (low, high) = rank_span(group).expect("grouped pattern has a span");
            match group.kind {
                PatternKind::Straight => {
                    assert_eq!(Some(low), straight_low_rank(group));
                    assert_eq!(Some(high), straight_high_rank(group));
                    assert_eq!(same_rank(group), None);
                }
                PatternKind::Pair | PatternKind::Triple | PatternKind::FourOfAKind => {
                    assert_eq!(low, high);
                    assert_eq!(Some(low), same_rank(group));
                    assert_eq!(straight_low_rank(group), None);
                    assert_eq!(straight_high_rank(group), None);
                }
            }
            for option in &group.options {
                assert!(
                    option.iter().all(|card| {
                        (rank_value(low)..=rank_value(high)).contains(&rank_value(card.rank()))
                    }),
                    "{group:?}"
                );
                assert!(option.iter().any(|card| card.rank() == low), "{group:?}");
                assert!(option.iter().any(|card| card.rank() == high), "{group:?}");
            }
        }
    }

    #[test]
    fn rank_span_validates_hand_built_groups() {
        let group = |kind: PatternKind, options: Vec<Vec<Card>>| PatternGroup { kind, options };
        let straight = |ranks: [Rank; 5]| {
            ranks
                .into_iter()
                .map(|rank| card(rank, Suit::Diamonds))
                .collect::<Vec<_>>()
        };
        // No options, an option that does not realize the labelled
        // kind, a straight window using the 2, and options disagreeing
        // on the rank or span are all groups group_patterns would
        // never return: no span.
        for bogus in [
            group(PatternKind::Pair, Vec::new()),
            group(PatternKind::Straight, Vec::new()),
            group(
                PatternKind::Pair,
                vec![vec![
                    card(Rank::Three, Suit::Diamonds),
                    card(Rank::Four, Suit::Clubs),
                ]],
            ),
            group(
                PatternKind::Pair,
                vec![straight([
                    Rank::Three,
                    Rank::Four,
                    Rank::Five,
                    Rank::Six,
                    Rank::Seven,
                ])],
            ),
            group(
                PatternKind::Straight,
                vec![vec![
                    card(Rank::Three, Suit::Diamonds),
                    card(Rank::Three, Suit::Clubs),
                ]],
            ),
            group(
                PatternKind::Straight,
                vec![straight([
                    Rank::Jack,
                    Rank::Queen,
                    Rank::King,
                    Rank::Ace,
                    Rank::Two,
                ])],
            ),
            group(
                PatternKind::Pair,
                vec![
                    vec![
                        card(Rank::Three, Suit::Diamonds),
                        card(Rank::Three, Suit::Clubs),
                    ],
                    vec![
                        card(Rank::Four, Suit::Diamonds),
                        card(Rank::Four, Suit::Clubs),
                    ],
                ],
            ),
            group(
                PatternKind::Straight,
                vec![
                    straight([Rank::Three, Rank::Four, Rank::Five, Rank::Six, Rank::Seven]),
                    straight([Rank::Four, Rank::Five, Rank::Six, Rank::Seven, Rank::Eight]),
                ],
            ),
        ] {
            assert_eq!(rank_span(&bogus), None, "{bogus:?}");
        }
        // Legal but unsorted options report their true span, and
        // options agreeing on the span still name it.
        let unsorted_pair = group(
            PatternKind::Triple,
            vec![vec![
                card(Rank::Seven, Suit::Spades),
                card(Rank::Seven, Suit::Diamonds),
                card(Rank::Seven, Suit::Hearts),
            ]],
        );
        assert_eq!(rank_span(&unsorted_pair), Some((Rank::Seven, Rank::Seven)));
        let agreeing_straight = group(
            PatternKind::Straight,
            vec![
                vec![
                    card(Rank::Queen, Suit::Clubs),
                    card(Rank::Eight, Suit::Hearts),
                    card(Rank::Ten, Suit::Hearts),
                    card(Rank::Nine, Suit::Diamonds),
                    card(Rank::Jack, Suit::Diamonds),
                ],
                vec![
                    card(Rank::Eight, Suit::Spades),
                    card(Rank::Nine, Suit::Diamonds),
                    card(Rank::Ten, Suit::Hearts),
                    card(Rank::Jack, Suit::Diamonds),
                    card(Rank::Queen, Suit::Clubs),
                ],
            ],
        );
        assert_eq!(
            rank_span(&agreeing_straight),
            Some((Rank::Eight, Rank::Queen))
        );
    }

    #[test]
    fn option_count_counts_grouped_pattern_options() {
        // The mockup hand: pairs of 3s and 8s, straight 8-Q with two
        // options (8♥ or 8♠), then straights 9-K and 10-A with one
        // option each.
        let groups = group_patterns(&mockup_hand());
        assert_eq!(
            groups
                .iter()
                .map(|group| (group.kind, option_count(group)))
                .collect::<Vec<_>>(),
            vec![
                (PatternKind::Pair, Some(1)),
                (PatternKind::Pair, Some(1)),
                (PatternKind::Straight, Some(2)),
                (PatternKind::Straight, Some(1)),
                (PatternKind::Straight, Some(1)),
            ]
        );

        // Straight 3-4-5-6-7 with 3s held twice and 5s held three
        // times: the straight count is the cartesian product (2 x 3),
        // while the pair and triple groups for those ranks each
        // report their one option.
        let hand = vec![
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Three, Suit::Clubs),
            card(Rank::Four, Suit::Spades),
            card(Rank::Five, Suit::Diamonds),
            card(Rank::Five, Suit::Clubs),
            card(Rank::Five, Suit::Hearts),
            card(Rank::Six, Suit::Hearts),
            card(Rank::Seven, Suit::Diamonds),
        ];
        let groups = group_patterns(&hand);
        assert_eq!(
            groups
                .iter()
                .map(|group| (group.kind, option_count(group)))
                .collect::<Vec<_>>(),
            vec![
                (PatternKind::Pair, Some(1)),
                (PatternKind::Triple, Some(1)),
                (PatternKind::Straight, Some(6)),
            ]
        );
        // Every grouped pattern is validated, and the count is its
        // option list's length.
        for group in &groups {
            assert!(rank_span(group).is_some(), "{group:?}");
            assert_eq!(option_count(group), Some(group.options.len()));
        }
    }

    #[test]
    fn option_count_validates_hand_built_groups() {
        let group = |kind: PatternKind, options: Vec<Vec<Card>>| PatternGroup { kind, options };
        let straight = |ranks: [Rank; 5]| {
            ranks
                .into_iter()
                .map(|rank| card(rank, Suit::Diamonds))
                .collect::<Vec<_>>()
        };
        // No options, an option that does not realize the labelled
        // kind, a straight window using the 2, and options
        // disagreeing on the rank or span are all groups
        // group_patterns would never return: no count, exactly where
        // rank_span also reports none.
        for bogus in [
            group(PatternKind::Pair, Vec::new()),
            group(PatternKind::Straight, Vec::new()),
            group(
                PatternKind::Pair,
                vec![vec![
                    card(Rank::Three, Suit::Diamonds),
                    card(Rank::Four, Suit::Clubs),
                ]],
            ),
            group(
                PatternKind::Straight,
                vec![vec![
                    card(Rank::Three, Suit::Diamonds),
                    card(Rank::Three, Suit::Clubs),
                ]],
            ),
            group(
                PatternKind::Straight,
                vec![straight([
                    Rank::Jack,
                    Rank::Queen,
                    Rank::King,
                    Rank::Ace,
                    Rank::Two,
                ])],
            ),
            group(
                PatternKind::Pair,
                vec![
                    vec![
                        card(Rank::Three, Suit::Diamonds),
                        card(Rank::Three, Suit::Clubs),
                    ],
                    vec![
                        card(Rank::Four, Suit::Diamonds),
                        card(Rank::Four, Suit::Clubs),
                    ],
                ],
            ),
            group(
                PatternKind::Straight,
                vec![
                    straight([Rank::Three, Rank::Four, Rank::Five, Rank::Six, Rank::Seven]),
                    straight([Rank::Four, Rank::Five, Rank::Six, Rank::Seven, Rank::Eight]),
                ],
            ),
        ] {
            assert_eq!(rank_span(&bogus), None, "{bogus:?}");
            assert_eq!(option_count(&bogus), None, "{bogus:?}");
        }
        // Legal but unsorted options still count, and options
        // agreeing on the rank or span are counted as listed.
        let unsorted_triple = group(
            PatternKind::Triple,
            vec![vec![
                card(Rank::Seven, Suit::Spades),
                card(Rank::Seven, Suit::Diamonds),
                card(Rank::Seven, Suit::Hearts),
            ]],
        );
        assert_eq!(option_count(&unsorted_triple), Some(1));
        let agreeing_pair = group(
            PatternKind::Pair,
            vec![
                vec![
                    card(Rank::Three, Suit::Diamonds),
                    card(Rank::Three, Suit::Clubs),
                ],
                vec![
                    card(Rank::Three, Suit::Hearts),
                    card(Rank::Three, Suit::Spades),
                ],
            ],
        );
        assert_eq!(option_count(&agreeing_pair), Some(2));
        let agreeing_straight = group(
            PatternKind::Straight,
            vec![
                vec![
                    card(Rank::Eight, Suit::Hearts),
                    card(Rank::Nine, Suit::Diamonds),
                    card(Rank::Ten, Suit::Hearts),
                    card(Rank::Jack, Suit::Diamonds),
                    card(Rank::Queen, Suit::Clubs),
                ],
                vec![
                    card(Rank::Eight, Suit::Spades),
                    card(Rank::Nine, Suit::Diamonds),
                    card(Rank::Ten, Suit::Hearts),
                    card(Rank::Jack, Suit::Diamonds),
                    card(Rank::Queen, Suit::Clubs),
                ],
            ],
        );
        assert_eq!(option_count(&agreeing_straight), Some(2));
    }
}
