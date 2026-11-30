//! Hand scoring and match folding.
//!
//! This is `Points` / `ComputeScores` from `spec/Hearts.tla`, scaled to
//! the full 52-card deck: a hand holds 26 points (13 hearts plus the
//! queen of spades), so a moon scores −26 for the shooter and 0 for
//! everyone else, and a normal hand's scores sum to 26. The model pins
//! −16 because its bounded deck holds 16 points; the rule is the same.

use dekki_rules_core::{Card, Seat};

use crate::rules::{MOON_SCORE, TOTAL_POINTS, index_seat, points};

/// Points taken by one seat's won cards.
#[must_use]
pub fn taken_points(taken: &[Card]) -> i32 {
    taken.iter().map(|card| points(*card)).sum()
}

/// Score one hand from the cards each seat took: the raw points, with the
/// moon adjustment. Returns the scores per seat and the moon shooter, if
/// any. A shooter is a seat that took all [`TOTAL_POINTS`] points.
#[must_use]
pub fn score_hand(taken: &[Vec<Card>; 4]) -> ([i32; 4], Option<Seat>) {
    let raw: [i32; 4] = [
        taken_points(&taken[0]),
        taken_points(&taken[1]),
        taken_points(&taken[2]),
        taken_points(&taken[3]),
    ];
    if let Some(shooter) = raw.iter().position(|score| *score == TOTAL_POINTS) {
        let mut scores = [0; 4];
        scores[shooter] = MOON_SCORE;
        (scores, Some(index_seat(shooter)))
    } else {
        (raw, None)
    }
}

/// Fold one hand's scores into the cumulative match scores.
#[must_use]
pub fn fold_hand(match_scores: [i32; 4], hand_scores: [i32; 4]) -> [i32; 4] {
    [
        match_scores[0] + hand_scores[0],
        match_scores[1] + hand_scores[1],
        match_scores[2] + hand_scores[2],
        match_scores[3] + hand_scores[3],
    ]
}

/// Whether the match ends on these cumulative scores: some player has
/// reached the target.
#[must_use]
pub fn match_over(match_scores: [i32; 4], target_score: u32) -> bool {
    match_scores
        .iter()
        .any(|score| *score >= i32::try_from(target_score).unwrap_or(i32::MAX))
}

/// The winners on these cumulative scores: every seat tied for the
/// lowest score. A tie for lowest is shared, not broken by extra hands
/// (the pinned end-of-match tie rule, `spec/HeartsMatch.tla`).
#[must_use]
pub fn winners(match_scores: [i32; 4]) -> Vec<Seat> {
    let lowest = match_scores.iter().min().copied().unwrap_or(0);
    match_scores
        .iter()
        .enumerate()
        .filter(|(_, score)| **score == lowest)
        .map(|(index, _)| index_seat(index))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::{QUEEN_OF_SPADES, TWO_OF_CLUBS};
    use dekki_rules_core::{Rank, Suit};

    fn heart(rank: Rank) -> Card {
        Card::new(rank, Suit::Hearts)
    }

    #[test]
    fn normal_hand_scores_sum_to_the_hand_total() {
        let taken: [Vec<Card>; 4] = [
            vec![heart(Rank::Ace), heart(Rank::Two)],
            vec![QUEEN_OF_SPADES, heart(Rank::Three)],
            vec![heart(Rank::Four)],
            vec![TWO_OF_CLUBS],
        ];
        let (scores, moon) = score_hand(&taken);
        assert_eq!(moon, None);
        assert_eq!(scores, [2, 14, 1, 0]);
    }

    #[test]
    fn moon_scores_minus_total_for_the_shooter_and_zero_for_others() {
        let all_points: Vec<Card> = Card::standard_deck()
            .into_iter()
            .filter(|card| points(*card) > 0)
            .collect();
        assert_eq!(all_points.len(), 14); // 13 hearts + the queen of spades
        let taken: [Vec<Card>; 4] = [all_points, Vec::new(), Vec::new(), Vec::new()];
        let (scores, moon) = score_hand(&taken);
        assert_eq!(moon, Some(Seat(1)));
        assert_eq!(scores, [MOON_SCORE, 0, 0, 0]);
        assert_eq!(scores.iter().sum::<i32>(), MOON_SCORE);
    }

    #[test]
    fn match_end_and_shared_tie_for_lowest() {
        assert!(!match_over([99, 40, 30, 20], 100));
        assert!(match_over([100, 40, 30, 20], 100));
        assert!(match_over([101, 40, 30, 20], 100));
        // A tie for lowest is shared: both winners.
        assert_eq!(winners([50, 20, 20, 90]), vec![Seat(2), Seat(3)]);
        assert_eq!(winners([10, 20, 30, 40]), vec![Seat(1)]);
        assert_eq!(fold_hand([10, 20, 30, 40], [1, 2, 3, 4]), [11, 22, 33, 44]);
    }
}
