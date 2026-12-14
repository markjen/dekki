//! Combination classifier and comparator for Big Two.
//!
//! A port of the combination predicates in `spec/BigTwo.tla`
//! (`IsSingle`, `IsPair`, `IsTriple`, `IsStraight`, `IsFlush`,
//! `IsFullHouse`, `IsFourKind`, `IsStraightFlush`, `FiveCardCategory`,
//! `FiveCardKey`, `Beats`). The TLA+ model is the reference: where the
//! prose ruleset is silent, the model decides.
//!
//! Five-card precedence (low to high):
//! straight < flush < full house < four of a kind + 1 < straight flush.
//! Legal straights are the 8 consecutive sequences `3-4-5-6-7` through
//! `10-J-Q-K-A`; the rank 2 cannot appear in any straight or straight flush.
//!
//! One place the prose ruleset (`docs/rules/big-two.md`) is silent and the
//! model decides: two triples of the same rank are ordered by their highest
//! suit, because the model compares the highest card (`MaxVal`) for every
//! one-, two- and three-card combination, exactly as it does for singles
//! ("rank, then suit") and pairs ("rank, then highest suit in the pair").

use dekki_rules_core::{Card, Rank};

use crate::order::{card_key, rank_value, sort_cards, suit_value};

/// The kind of a legal Big Two combination.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CombinationKind {
    /// 1 card.
    Single,
    /// 2 cards of equal rank.
    Pair,
    /// 3 cards of equal rank.
    Triple,
    /// 5 consecutive ranks, not all the same suit.
    Straight,
    /// 5 cards of the same suit, not a straight.
    Flush,
    /// 3 cards of one rank + 2 cards of another rank.
    FullHouse,
    /// 4 cards of one rank + any 1 kicker card.
    FourOfAKind,
    /// 5 consecutive ranks of the same suit.
    StraightFlush,
}

/// A legal Big Two combination: its kind and its cards, sorted ascending by
/// Big Two order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Combination {
    /// The kind of the combination.
    pub kind: CombinationKind,
    /// The cards, sorted ascending by Big Two order (rank, then suit).
    pub cards: Vec<Card>,
}

impl CombinationKind {
    /// How many cards a combination of this kind holds: 1, 2 or 3 for
    /// a single, pair or triple, 5 for every five-card kind. A pure
    /// function of the kind, like [`CombinationKind::category`]: a
    /// hand-built [`Combination`] whose cards do not match its kind
    /// still reports the kind's count, not its cards' length. Two
    /// combinations can only beat each other when their counts match.
    #[must_use]
    pub const fn card_count(self) -> usize {
        match self {
            Self::Single => 1,
            Self::Pair => 2,
            Self::Triple => 3,
            Self::Straight
            | Self::Flush
            | Self::FullHouse
            | Self::FourOfAKind
            | Self::StraightFlush => 5,
        }
    }

    /// Five-card category, low to high: straight 1, flush 2, full house 3,
    /// four of a kind 4, straight flush 5. Zero for 1-, 2- and 3-card
    /// combinations. Matches `FiveCardCategory` in `spec/BigTwo.tla`.
    #[must_use]
    pub const fn category(self) -> u8 {
        match self {
            Self::Straight => 1,
            Self::Flush => 2,
            Self::FullHouse => 3,
            Self::FourOfAKind => 4,
            Self::StraightFlush => 5,
            Self::Single | Self::Pair | Self::Triple => 0,
        }
    }
}

impl Combination {
    /// Whether this is a genuine combination: its cards are a legal
    /// combination of exactly the labelled kind, as [`classify`] would
    /// return. The fields are public, so a hand-built value can pair a
    /// kind with cards that do not realize it; [`Combination::key`]
    /// cannot tell those apart from the legal lowest single (3♦ keys
    /// to 0, the same fallback an invalid combination gets), so
    /// callers holding a combination they did not get from
    /// [`classify`] check this instead of re-classifying. Cards merely
    /// unsorted are still valid, matching `key` and
    /// [`Combination::beats`].
    #[must_use]
    pub fn is_valid(&self) -> bool {
        self.validated().is_some()
    }

    /// The tie-break key within the category. Matches `FiveCardKey` (and
    /// `MaxVal` for 1-, 2- and 3-card combinations) in `spec/BigTwo.tla`:
    ///
    /// * single, pair, triple, straight, straight flush: the highest card's
    ///   key (rank, then suit);
    /// * flush: the rank bitmask (ranks compared high-to-low in Big Two
    ///   order, 2 high and 3 low) times 4, plus the suit;
    /// * full house: the triple's rank value;
    /// * four of a kind: the four's rank value.
    ///
    /// Total even for a hand-built combination [`classify`] would never
    /// return — no cards, an illegal card set, or a kind that does not
    /// match the cards: its key is 0. A legal combination whose cards are
    /// merely unsorted keys as its sorted form.
    #[must_use]
    pub fn key(&self) -> u32 {
        match self.validated() {
            Some(combination) => combination.key_of_validated(),
            None => 0,
        }
    }

    /// This combination in canonical (sorted) form, when its cards are a
    /// legal combination of exactly the labelled kind; `None` for a
    /// hand-built combination whose kind does not match its cards.
    fn validated(&self) -> Option<Combination> {
        let combination = classify(&self.cards)?;
        (combination.kind == self.kind).then_some(combination)
    }

    /// The tie-break key of a combination already known to be legal,
    /// kind-matching and sorted (see [`Combination::validated`]).
    fn key_of_validated(&self) -> u32 {
        match self.kind {
            CombinationKind::Single
            | CombinationKind::Pair
            | CombinationKind::Triple
            | CombinationKind::Straight
            | CombinationKind::StraightFlush => u32::from(
                self.cards
                    .iter()
                    .map(|card| card_key(*card))
                    .max()
                    .unwrap_or(0),
            ),
            CombinationKind::Flush => {
                let bitmask = self
                    .cards
                    .iter()
                    .fold(0u32, |mask, card| mask | (1u32 << rank_value(card.rank())));
                let suit = self.cards.first().map_or(0, |card| suit_value(card.suit()));
                bitmask * 4 + u32::from(suit)
            }
            CombinationKind::FullHouse => {
                u32::from(rank_value(triple_rank(&self.cards).unwrap_or(Rank::Three)))
            }
            CombinationKind::FourOfAKind => {
                u32::from(rank_value(quad_rank(&self.cards).unwrap_or(Rank::Three)))
            }
        }
    }

    /// Whether this combination strictly beats `other`: same card count, and
    /// a higher category, or the same category with a higher key. Matches
    /// `Beats` in `spec/BigTwo.tla`. A hand-built combination whose kind
    /// does not match its cards (which [`classify`] never returns) neither
    /// beats nor is beaten, as with an illegal hand in the free [`beats`].
    #[must_use]
    pub fn beats(&self, other: &Self) -> bool {
        let (Some(this), Some(other)) = (self.validated(), other.validated()) else {
            return false;
        };
        if this.cards.len() != other.cards.len() {
            return false;
        }
        if this.cards.len() == 5 {
            let (this_category, other_category) = (this.kind.category(), other.kind.category());
            this_category > other_category
                || (this_category == other_category
                    && this.key_of_validated() > other.key_of_validated())
        } else {
            this.key_of_validated() > other.key_of_validated()
        }
    }
}

/// The kind of `cards` when they form a legal five-card combination, or
/// `None`. Allocation-free, for the exhaustive classifier test.
#[must_use]
pub fn classify_kind(cards: &[Card]) -> Option<CombinationKind> {
    if cards.len() != 5 {
        return None;
    }
    let mut sorted = [cards[0], cards[1], cards[2], cards[3], cards[4]];
    sorted.sort_by_key(|card| card_key(*card));
    if !distinct(&sorted) {
        return None;
    }
    classify_sorted_five(&sorted)
}

/// The kind of five sorted, distinct cards when they form a legal
/// five-card combination.
fn classify_sorted_five(sorted: &[Card; 5]) -> Option<CombinationKind> {
    let ranks: [u8; 5] = sorted.map(|card| rank_value(card.rank()));
    let flush = sorted.iter().all(|card| card.suit() == sorted[0].suit());
    let straight = is_straight_ranks(&ranks);
    if straight && flush {
        return Some(CombinationKind::StraightFlush);
    }
    if quad_rank(sorted).is_some() {
        return Some(CombinationKind::FourOfAKind);
    }
    if triple_rank(sorted).is_some() && pair_rank(sorted).is_some() {
        return Some(CombinationKind::FullHouse);
    }
    if flush {
        return Some(CombinationKind::Flush);
    }
    if straight {
        return Some(CombinationKind::Straight);
    }
    None
}

/// Classify `cards` as a legal Big Two combination, or `None` when they are
/// not one. The returned cards are sorted ascending by Big Two order.
/// Duplicate cards and 4-card plays are never legal.
#[must_use]
pub fn classify(cards: &[Card]) -> Option<Combination> {
    let mut sorted: Vec<Card> = cards.to_vec();
    sort_cards(&mut sorted);
    if !distinct(&sorted) {
        return None;
    }
    let kind = match sorted.len() {
        1 => CombinationKind::Single,
        2 if sorted[0].rank() == sorted[1].rank() => CombinationKind::Pair,
        3 if sorted.iter().all(|card| card.rank() == sorted[0].rank()) => CombinationKind::Triple,
        5 => {
            let five: &[Card; 5] = sorted.as_slice().try_into().expect("five cards");
            classify_sorted_five(five)?
        }
        _ => return None,
    };
    Some(Combination {
        kind,
        cards: sorted,
    })
}

/// Whether `new_play` strictly beats `current_play` as Big Two combinations.
/// Both must be legal combinations with the same card count.
#[must_use]
pub fn beats(new_play: &[Card], current_play: &[Card]) -> bool {
    match (classify(new_play), classify(current_play)) {
        (Some(next), Some(current)) => next.beats(&current),
        _ => false,
    }
}

/// The type of a selected combination, for the UI: `None` when the selection
/// is not a legal combination.
#[must_use]
pub fn classify_selection(cards: &[Card]) -> Option<CombinationKind> {
    classify(cards).map(|combination| combination.kind)
}

/// Whether five rank values form a legal straight: five distinct ranks,
/// consecutive, none of them a 2 (rank value 12).
fn is_straight_ranks(ranks: &[u8]) -> bool {
    if ranks.len() != 5 {
        return false;
    }
    // Sorted ascending; distinctness is `max - min == 4` plus no duplicates.
    ranks[4] - ranks[0] == 4 && ranks.windows(2).all(|pair| pair[1] > pair[0]) && ranks[4] <= 11
}

/// The rank appearing exactly 4 times in a sorted 5-card hand, if any.
fn quad_rank(sorted: &[Card]) -> Option<Rank> {
    rank_with_count(sorted, 4)
}

/// The rank appearing exactly 3 times in a sorted 5-card hand, if any.
fn triple_rank(sorted: &[Card]) -> Option<Rank> {
    rank_with_count(sorted, 3)
}

/// The rank appearing exactly 2 times in a sorted 5-card hand, if any.
fn pair_rank(sorted: &[Card]) -> Option<Rank> {
    rank_with_count(sorted, 2)
}

fn rank_with_count(sorted: &[Card], count: usize) -> Option<Rank> {
    let mut run_start = 0;
    while run_start < sorted.len() {
        let mut run_end = run_start + 1;
        while run_end < sorted.len() && sorted[run_end].rank() == sorted[run_start].rank() {
            run_end += 1;
        }
        if run_end - run_start == count {
            return Some(sorted[run_start].rank());
        }
        run_start = run_end;
    }
    None
}

fn distinct(sorted: &[Card]) -> bool {
    sorted.windows(2).all(|pair| pair[0] != pair[1])
}

#[cfg(test)]
mod tests {
    use dekki_rules_core::Suit;

    use super::*;

    fn card(rank: Rank, suit: Suit) -> Card {
        Card::new(rank, suit)
    }

    /// The five category representatives from the `ASSUME` in `BigTwo.tla`,
    /// lowest to highest: straight, flush, full house, four of a kind,
    /// straight flush.
    fn categories() -> Vec<Vec<Card>> {
        vec![
            // Seat 1's reduced-deal straight: 3♦ 4♣ 5♥ 6♠ 7♦.
            vec![
                card(Rank::Three, Suit::Diamonds),
                card(Rank::Four, Suit::Clubs),
                card(Rank::Five, Suit::Hearts),
                card(Rank::Six, Suit::Spades),
                card(Rank::Seven, Suit::Diamonds),
            ],
            // Seat 2's reduced-deal flush: 4♠ 5♠ 7♠ 8♠ 9♠.
            vec![
                card(Rank::Four, Suit::Spades),
                card(Rank::Five, Suit::Spades),
                card(Rank::Seven, Suit::Spades),
                card(Rank::Eight, Suit::Spades),
                card(Rank::Nine, Suit::Spades),
            ],
            // Low full house: 3s full of 9s.
            vec![
                card(Rank::Three, Suit::Diamonds),
                card(Rank::Three, Suit::Clubs),
                card(Rank::Three, Suit::Hearts),
                card(Rank::Nine, Suit::Diamonds),
                card(Rank::Nine, Suit::Clubs),
            ],
            // Low four of a kind: 3s + 2♠ kicker.
            vec![
                card(Rank::Three, Suit::Diamonds),
                card(Rank::Three, Suit::Clubs),
                card(Rank::Three, Suit::Hearts),
                card(Rank::Three, Suit::Spades),
                card(Rank::Two, Suit::Spades),
            ],
            // Low straight flush: 3-4-5-6-7 of spades.
            vec![
                card(Rank::Three, Suit::Spades),
                card(Rank::Four, Suit::Spades),
                card(Rank::Five, Suit::Spades),
                card(Rank::Six, Suit::Spades),
                card(Rank::Seven, Suit::Spades),
            ],
        ]
    }

    #[test]
    fn five_card_categories_in_precedence_order() {
        let cats = categories();
        for (index, hand) in cats.iter().enumerate() {
            let combination = classify(hand).expect("category hand is legal");
            assert_eq!(combination.kind.category(), (index + 1) as u8);
        }
        for (i, first) in cats.iter().enumerate() {
            for (j, second) in cats.iter().enumerate() {
                assert_eq!(beats(first, second), i > j, "{i} beats {j}");
            }
        }
    }

    #[test]
    fn triples_houses_fours_and_straight_flushes_from_tla_assume() {
        let low_triple = [
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Three, Suit::Clubs),
            card(Rank::Three, Suit::Hearts),
        ];
        let high_triple = [
            card(Rank::Four, Suit::Diamonds),
            card(Rank::Four, Suit::Clubs),
            card(Rank::Four, Suit::Hearts),
        ];
        assert!(beats(&high_triple, &low_triple));
        assert!(!beats(&low_triple, &high_triple));

        let low_house = [
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Three, Suit::Clubs),
            card(Rank::Three, Suit::Hearts),
            card(Rank::Nine, Suit::Diamonds),
            card(Rank::Nine, Suit::Clubs),
        ];
        let high_house = [
            card(Rank::Four, Suit::Diamonds),
            card(Rank::Four, Suit::Clubs),
            card(Rank::Four, Suit::Hearts),
            card(Rank::Eight, Suit::Diamonds),
            card(Rank::Eight, Suit::Clubs),
        ];
        assert!(beats(&high_house, &low_house));
        assert!(!beats(&low_house, &high_house));

        let low_four = [
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Three, Suit::Clubs),
            card(Rank::Three, Suit::Hearts),
            card(Rank::Three, Suit::Spades),
            card(Rank::Two, Suit::Spades),
        ];
        let high_four = [
            card(Rank::Four, Suit::Diamonds),
            card(Rank::Four, Suit::Clubs),
            card(Rank::Four, Suit::Hearts),
            card(Rank::Four, Suit::Spades),
            card(Rank::Three, Suit::Diamonds),
        ];
        assert!(beats(&high_four, &low_four));
        assert!(!beats(&low_four, &high_four));

        let low_sf = [
            card(Rank::Three, Suit::Spades),
            card(Rank::Four, Suit::Spades),
            card(Rank::Five, Suit::Spades),
            card(Rank::Six, Suit::Spades),
            card(Rank::Seven, Suit::Spades),
        ];
        let high_sf = [
            card(Rank::Four, Suit::Diamonds),
            card(Rank::Five, Suit::Diamonds),
            card(Rank::Six, Suit::Diamonds),
            card(Rank::Seven, Suit::Diamonds),
            card(Rank::Eight, Suit::Diamonds),
        ];
        assert!(beats(&high_sf, &low_sf));
        assert!(!beats(&low_sf, &high_sf));
    }

    #[test]
    fn house_pair_and_four_kicker_do_not_break_ties() {
        // docs/rules/big-two.md: a full house compares by the rank of
        // the triple only, and four of a kind by the rank of the four
        // only. The pair and the kicker never break a tie, so
        // equal-triple houses and equal-quad fours beat neither way —
        // even when the pair or kicker is the highest card in the deck.
        let house_low_pair = [
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Three, Suit::Clubs),
            card(Rank::Three, Suit::Hearts),
            card(Rank::Eight, Suit::Diamonds),
            card(Rank::Eight, Suit::Clubs),
        ];
        let house_high_pair = [
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Three, Suit::Clubs),
            card(Rank::Three, Suit::Hearts),
            card(Rank::Two, Suit::Diamonds),
            card(Rank::Two, Suit::Clubs),
        ];
        assert_eq!(
            classify(&house_low_pair).expect("house").key(),
            classify(&house_high_pair).expect("house").key()
        );
        assert!(!beats(&house_high_pair, &house_low_pair));
        assert!(!beats(&house_low_pair, &house_high_pair));

        let four_low_kicker = [
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Three, Suit::Clubs),
            card(Rank::Three, Suit::Hearts),
            card(Rank::Three, Suit::Spades),
            card(Rank::Four, Suit::Diamonds),
        ];
        let four_high_kicker = [
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Three, Suit::Clubs),
            card(Rank::Three, Suit::Hearts),
            card(Rank::Three, Suit::Spades),
            card(Rank::Two, Suit::Spades),
        ];
        assert_eq!(
            classify(&four_low_kicker).expect("four").key(),
            classify(&four_high_kicker).expect("four").key()
        );
        assert!(!beats(&four_high_kicker, &four_low_kicker));
        assert!(!beats(&four_low_kicker, &four_high_kicker));
    }

    #[test]
    fn singles_pairs_and_triples_compare_by_highest_card() {
        // 2♠ is the highest single; 3♦ the lowest.
        assert!(beats(
            &[card(Rank::Two, Suit::Spades)],
            &[card(Rank::Ace, Suit::Spades)]
        ));
        assert!(!beats(
            &[card(Rank::Three, Suit::Diamonds)],
            &[card(Rank::Three, Suit::Clubs)]
        ));
        // Pair tie-break: rank, then highest suit in the pair.
        let low_pair = [
            card(Rank::Eight, Suit::Diamonds),
            card(Rank::Eight, Suit::Clubs),
        ];
        let high_pair = [
            card(Rank::Eight, Suit::Hearts),
            card(Rank::Eight, Suit::Spades),
        ];
        assert!(beats(&high_pair, &low_pair));
        assert!(!beats(&low_pair, &high_pair));
        // Same-rank triples: highest suit decides (model's MaxVal rule).
        let low_triple = [
            card(Rank::Five, Suit::Diamonds),
            card(Rank::Five, Suit::Clubs),
            card(Rank::Five, Suit::Hearts),
        ];
        let high_triple = [
            card(Rank::Five, Suit::Diamonds),
            card(Rank::Five, Suit::Clubs),
            card(Rank::Five, Suit::Spades),
        ];
        assert!(beats(&high_triple, &low_triple));
        assert!(!beats(&low_triple, &high_triple));
        // Different counts never beat each other.
        assert!(!beats(&low_pair, &[card(Rank::Two, Suit::Spades)]));
        assert!(!beats(&[card(Rank::Two, Suit::Spades)], &low_pair));
    }

    #[test]
    fn straights_with_a_two_are_illegal() {
        // A-2-3-4-5, 2-3-4-5-6 and J-Q-K-A-2 are all illegal.
        for hand in [
            vec![
                card(Rank::Ace, Suit::Diamonds),
                card(Rank::Two, Suit::Clubs),
                card(Rank::Three, Suit::Hearts),
                card(Rank::Four, Suit::Spades),
                card(Rank::Five, Suit::Diamonds),
            ],
            vec![
                card(Rank::Two, Suit::Diamonds),
                card(Rank::Three, Suit::Clubs),
                card(Rank::Four, Suit::Hearts),
                card(Rank::Five, Suit::Spades),
                card(Rank::Six, Suit::Diamonds),
            ],
            vec![
                card(Rank::Jack, Suit::Diamonds),
                card(Rank::Queen, Suit::Clubs),
                card(Rank::King, Suit::Hearts),
                card(Rank::Ace, Suit::Spades),
                card(Rank::Two, Suit::Diamonds),
            ],
        ] {
            assert_eq!(classify(&hand), None, "{hand:?} must be illegal");
        }
        // 10-J-Q-K-A is the highest legal straight.
        let high = [
            card(Rank::Ten, Suit::Diamonds),
            card(Rank::Jack, Suit::Clubs),
            card(Rank::Queen, Suit::Hearts),
            card(Rank::King, Suit::Spades),
            card(Rank::Ace, Suit::Diamonds),
        ];
        assert_eq!(
            classify(&high).map(|c| c.kind),
            Some(CombinationKind::Straight)
        );
    }

    #[test]
    fn straight_tie_break_is_highest_card_then_suit() {
        let low = [
            card(Rank::Three, Suit::Spades),
            card(Rank::Four, Suit::Spades),
            card(Rank::Five, Suit::Clubs),
            card(Rank::Six, Suit::Hearts),
            card(Rank::Seven, Suit::Diamonds),
        ];
        let high = [
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Four, Suit::Clubs),
            card(Rank::Five, Suit::Hearts),
            card(Rank::Six, Suit::Spades),
            card(Rank::Seven, Suit::Spades),
        ];
        // Same ranks: the 7♠ straight beats the 7♦ straight.
        assert!(beats(&high, &low));
        assert!(!beats(&low, &high));
    }

    #[test]
    fn flush_tie_break_compares_ranks_high_to_low_then_suit() {
        // Same suit: A-high flush beats K-high flush.
        let low = [
            card(Rank::Three, Suit::Hearts),
            card(Rank::Four, Suit::Hearts),
            card(Rank::Six, Suit::Hearts),
            card(Rank::Nine, Suit::Hearts),
            card(Rank::King, Suit::Hearts),
        ];
        let high = [
            card(Rank::Three, Suit::Hearts),
            card(Rank::Four, Suit::Hearts),
            card(Rank::Six, Suit::Hearts),
            card(Rank::Nine, Suit::Hearts),
            card(Rank::Ace, Suit::Hearts),
        ];
        assert!(beats(&high, &low));
        assert!(!beats(&low, &high));
        // Ranks compared high-to-low: a flush with a 2 beats one whose
        // second-highest card is lower, even if its top cards tie.
        let with_two = [
            card(Rank::Two, Suit::Clubs),
            card(Rank::Three, Suit::Clubs),
            card(Rank::Five, Suit::Clubs),
            card(Rank::Seven, Suit::Clubs),
            card(Rank::Nine, Suit::Clubs),
        ];
        let without_two = [
            card(Rank::Ace, Suit::Clubs),
            card(Rank::Three, Suit::Clubs),
            card(Rank::Five, Suit::Clubs),
            card(Rank::Seven, Suit::Clubs),
            card(Rank::Nine, Suit::Clubs),
        ];
        assert!(beats(&with_two, &without_two));
        // Same ranks, different suits: spades beat diamonds.
        let diamonds = [
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Five, Suit::Diamonds),
            card(Rank::Seven, Suit::Diamonds),
            card(Rank::Nine, Suit::Diamonds),
            card(Rank::Jack, Suit::Diamonds),
        ];
        let spades = [
            card(Rank::Three, Suit::Spades),
            card(Rank::Five, Suit::Spades),
            card(Rank::Seven, Suit::Spades),
            card(Rank::Nine, Suit::Spades),
            card(Rank::Jack, Suit::Spades),
        ];
        assert!(beats(&spades, &diamonds));
        assert!(!beats(&diamonds, &spades));
    }

    #[test]
    fn four_card_plays_duplicates_and_mismatches_are_illegal() {
        assert_eq!(classify(&[]), None);
        assert_eq!(
            classify(&[
                card(Rank::Three, Suit::Diamonds),
                card(Rank::Three, Suit::Clubs),
                card(Rank::Three, Suit::Hearts),
                card(Rank::Three, Suit::Spades),
            ]),
            None
        );
        assert_eq!(
            classify(&[
                card(Rank::Three, Suit::Diamonds),
                card(Rank::Three, Suit::Diamonds),
            ]),
            None
        );
        // Two pair is not a legal five-card combination.
        assert_eq!(
            classify(&[
                card(Rank::Three, Suit::Diamonds),
                card(Rank::Three, Suit::Clubs),
                card(Rank::Five, Suit::Hearts),
                card(Rank::Five, Suit::Spades),
                card(Rank::Nine, Suit::Diamonds),
            ]),
            None
        );
        // A pair does not beat a single of a different count.
        assert!(!beats(
            &[
                card(Rank::Two, Suit::Diamonds),
                card(Rank::Two, Suit::Clubs)
            ],
            &[card(Rank::Two, Suit::Spades)]
        ));
    }

    #[test]
    fn key_of_an_empty_combination_is_zero_for_every_kind() {
        // `Combination` fields are public, so a caller can construct one
        // `classify` would never return. `key` must stay total for those:
        // every kind already fell back to 0 on empty cards except Flush,
        // which indexed `cards[0]` for the suit and panicked.
        for kind in [
            CombinationKind::Single,
            CombinationKind::Pair,
            CombinationKind::Triple,
            CombinationKind::Straight,
            CombinationKind::Flush,
            CombinationKind::FullHouse,
            CombinationKind::FourOfAKind,
            CombinationKind::StraightFlush,
        ] {
            let empty = Combination {
                kind,
                cards: Vec::new(),
            };
            assert_eq!(empty.key(), 0, "{kind:?}");
            assert!(!empty.beats(&empty), "{kind:?}");
        }
    }

    #[test]
    fn hand_built_combinations_must_match_their_cards() {
        // `Combination` fields are public, so a caller can attach a kind
        // `classify` would never return for those cards. The label alone
        // must not win: an invalid or kind-mismatched combination keys to
        // 0 and neither beats nor is beaten, exactly as the free `beats`
        // treats an illegal hand.
        let legit_four = classify(&[
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Three, Suit::Clubs),
            card(Rank::Three, Suit::Hearts),
            card(Rank::Three, Suit::Spades),
            card(Rank::Two, Suit::Spades),
        ])
        .expect("four of a kind");
        // Two pair is illegal, however it is labelled.
        let labelled_straight_flush = Combination {
            kind: CombinationKind::StraightFlush,
            cards: vec![
                card(Rank::Three, Suit::Diamonds),
                card(Rank::Three, Suit::Clubs),
                card(Rank::Five, Suit::Hearts),
                card(Rank::Five, Suit::Spades),
                card(Rank::Nine, Suit::Diamonds),
            ],
        };
        assert_eq!(labelled_straight_flush.key(), 0);
        assert!(!labelled_straight_flush.beats(&legit_four));
        assert!(!legit_four.beats(&labelled_straight_flush));

        // A single card labelled as a pair, and a duplicated pair.
        let ace_single = classify(&[card(Rank::Ace, Suit::Spades)]).expect("single");
        let labelled_pair = Combination {
            kind: CombinationKind::Pair,
            cards: vec![card(Rank::Two, Suit::Spades)],
        };
        assert_eq!(labelled_pair.key(), 0);
        assert!(!labelled_pair.beats(&ace_single));
        assert!(!ace_single.beats(&labelled_pair));
        let duplicate_pair = Combination {
            kind: CombinationKind::Pair,
            cards: vec![card(Rank::Two, Suit::Spades), card(Rank::Two, Suit::Spades)],
        };
        let ace_pair = classify(&[
            card(Rank::Ace, Suit::Diamonds),
            card(Rank::Ace, Suit::Clubs),
        ])
        .expect("pair");
        assert_eq!(duplicate_pair.key(), 0);
        assert!(!duplicate_pair.beats(&ace_pair));

        // Four-card plays are never legal, even labelled as a four.
        let four_cards = Combination {
            kind: CombinationKind::FourOfAKind,
            cards: vec![
                card(Rank::Two, Suit::Diamonds),
                card(Rank::Two, Suit::Clubs),
                card(Rank::Two, Suit::Hearts),
                card(Rank::Two, Suit::Spades),
            ],
        };
        assert_eq!(four_cards.key(), 0);
        assert!(!four_cards.beats(&four_cards));

        // A legal combination whose cards are merely unsorted still
        // compares by its real kind: the interleaved 9s-full house keys
        // by its triple, not by the first run of equal ranks.
        let unsorted_house = Combination {
            kind: CombinationKind::FullHouse,
            cards: vec![
                card(Rank::Three, Suit::Diamonds),
                card(Rank::Nine, Suit::Diamonds),
                card(Rank::Three, Suit::Clubs),
                card(Rank::Nine, Suit::Clubs),
                card(Rank::Nine, Suit::Hearts),
            ],
        };
        let sorted_house = classify(&unsorted_house.cards).expect("full house");
        assert_eq!(unsorted_house.key(), sorted_house.key());
        let lower_house = classify(&[
            card(Rank::Eight, Suit::Diamonds),
            card(Rank::Eight, Suit::Clubs),
            card(Rank::Eight, Suit::Hearts),
            card(Rank::Two, Suit::Diamonds),
            card(Rank::Two, Suit::Clubs),
        ])
        .expect("full house");
        assert!(unsorted_house.beats(&lower_house));
        assert!(!lower_house.beats(&unsorted_house));
    }

    #[test]
    fn is_valid_agrees_with_classify_for_every_kind() {
        // Every combination classify returns is valid, its kind is the
        // one classify_selection reports, and reversing its cards (a
        // merely unsorted legal combination) stays valid.
        let legal: Vec<Vec<Card>> = vec![
            vec![card(Rank::Three, Suit::Diamonds)],
            vec![
                card(Rank::Three, Suit::Diamonds),
                card(Rank::Three, Suit::Clubs),
            ],
            vec![
                card(Rank::Three, Suit::Diamonds),
                card(Rank::Three, Suit::Clubs),
                card(Rank::Three, Suit::Hearts),
            ],
            vec![
                card(Rank::Three, Suit::Diamonds),
                card(Rank::Four, Suit::Clubs),
                card(Rank::Five, Suit::Hearts),
                card(Rank::Six, Suit::Spades),
                card(Rank::Seven, Suit::Diamonds),
            ],
            vec![
                card(Rank::Three, Suit::Diamonds),
                card(Rank::Five, Suit::Diamonds),
                card(Rank::Seven, Suit::Diamonds),
                card(Rank::Nine, Suit::Diamonds),
                card(Rank::Jack, Suit::Diamonds),
            ],
            vec![
                card(Rank::Nine, Suit::Diamonds),
                card(Rank::Nine, Suit::Clubs),
                card(Rank::Nine, Suit::Hearts),
                card(Rank::Three, Suit::Diamonds),
                card(Rank::Three, Suit::Clubs),
            ],
            vec![
                card(Rank::Three, Suit::Diamonds),
                card(Rank::Three, Suit::Clubs),
                card(Rank::Three, Suit::Hearts),
                card(Rank::Three, Suit::Spades),
                card(Rank::Two, Suit::Spades),
            ],
            vec![
                card(Rank::Three, Suit::Spades),
                card(Rank::Four, Suit::Spades),
                card(Rank::Five, Suit::Spades),
                card(Rank::Six, Suit::Spades),
                card(Rank::Seven, Suit::Spades),
            ],
        ];
        for cards in &legal {
            let combination = classify(cards).expect("legal combination");
            assert!(combination.is_valid(), "{combination:?}");
            assert_eq!(classify_selection(cards), Some(combination.kind));
            let mut reversed = combination.clone();
            reversed.cards.reverse();
            assert!(reversed.is_valid(), "{reversed:?}");
            assert_eq!(reversed.key(), combination.key());
        }
        // The ambiguity is_valid exists for: the legal lowest single
        // and an invalid combination both key to 0.
        let lowest = classify(&[card(Rank::Three, Suit::Diamonds)]).expect("single");
        assert_eq!(lowest.key(), 0);
        assert!(lowest.is_valid());
    }

    #[test]
    fn is_valid_rejects_hand_built_divergences() {
        // Empty, illegal, duplicated, four-card and kind-mismatched
        // values are invalid under every label they could carry, and
        // an invalid combination neither beats nor is beaten.
        let legit = classify(&[card(Rank::Ace, Suit::Spades)]).expect("single");
        let divergences = [
            Combination {
                kind: CombinationKind::Single,
                cards: Vec::new(),
            },
            Combination {
                kind: CombinationKind::Pair,
                cards: vec![card(Rank::Two, Suit::Spades)],
            },
            Combination {
                kind: CombinationKind::Pair,
                cards: vec![card(Rank::Two, Suit::Spades), card(Rank::Two, Suit::Spades)],
            },
            Combination {
                kind: CombinationKind::FourOfAKind,
                cards: vec![
                    card(Rank::Two, Suit::Diamonds),
                    card(Rank::Two, Suit::Clubs),
                    card(Rank::Two, Suit::Hearts),
                    card(Rank::Two, Suit::Spades),
                ],
            },
            // A legal pair carrying the wrong kind label.
            Combination {
                kind: CombinationKind::Triple,
                cards: vec![
                    card(Rank::Two, Suit::Diamonds),
                    card(Rank::Two, Suit::Clubs),
                ],
            },
            // Two pair labelled as a straight flush.
            Combination {
                kind: CombinationKind::StraightFlush,
                cards: vec![
                    card(Rank::Three, Suit::Diamonds),
                    card(Rank::Three, Suit::Clubs),
                    card(Rank::Five, Suit::Hearts),
                    card(Rank::Five, Suit::Spades),
                    card(Rank::Nine, Suit::Diamonds),
                ],
            },
        ];
        for divergence in &divergences {
            assert!(!divergence.is_valid(), "{divergence:?}");
            assert_eq!(divergence.key(), 0, "{divergence:?}");
            assert!(!divergence.beats(&legit), "{divergence:?}");
            assert!(!legit.beats(divergence), "{divergence:?}");
            // Re-labelling with the kind classify reports (when the
            // cards are legal at all) is the only way back to valid.
            if let Some(kind) = classify_selection(&divergence.cards) {
                let relabelled = Combination {
                    kind,
                    cards: divergence.cards.clone(),
                };
                assert!(relabelled.is_valid(), "{relabelled:?}");
            }
        }
    }

    #[test]
    fn classify_selection_reports_the_type() {
        assert_eq!(
            classify_selection(&[
                card(Rank::Three, Suit::Diamonds),
                card(Rank::Three, Suit::Clubs),
            ]),
            Some(CombinationKind::Pair)
        );
        assert_eq!(
            classify_selection(&[
                card(Rank::Three, Suit::Diamonds),
                card(Rank::Four, Suit::Clubs),
            ]),
            None
        );
    }
}
