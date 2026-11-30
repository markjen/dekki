//! Match play: hands to a target score.
//!
//! This is the `NextHand` action of `spec/HeartsMatch.tla`. A match
//! plays hands until, at the end of a hand, some player's cumulative
//! score reaches the target; the winners are all players tied for the
//! lowest score. The pass direction rotates by hand number (left,
//! right, across, hold, repeating). The model bounds the match at
//! `MaxHands` hands so TLC terminates; the engine has no hand cap —
//! a real match plays until the target is reached.

use dekki_rules_core::{Dealt, Entropy, Seat};

use crate::engine::Hearts;
use crate::rules::{HeartsRules, PassDirection};
use crate::scoring::{fold_hand, match_over, winners};
use crate::state::{Error, Event, State};

/// A Hearts match: cumulative scores, the next hand number, and the
/// winners once the match is over.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HeartsMatch {
    /// The rules in force for this match.
    pub rules: HeartsRules,
    /// The cumulative match scores, per seat.
    pub scores: [i32; 4],
    /// The next hand to play (1-based).
    pub hand_number: u32,
    /// The winners, once the match is over.
    pub winners: Option<Vec<Seat>>,
}

impl HeartsMatch {
    /// Start a match with these rules: zero scores, hand 1, no winner.
    #[must_use]
    pub fn new(rules: HeartsRules) -> Self {
        Self {
            rules,
            scores: [0; 4],
            hand_number: 1,
            winners: None,
        }
    }

    /// Whether the match is over.
    #[must_use]
    pub const fn is_over(&self) -> bool {
        self.winners.is_some()
    }

    /// The pass direction for the next hand.
    #[must_use]
    pub fn next_direction(&self) -> PassDirection {
        PassDirection::for_hand(self.hand_number)
    }

    /// Deal the next hand of the match, with the rotated pass direction
    /// and the folded match scores.
    ///
    /// # Errors
    ///
    /// The match is already over, the seat count is not four, or a card
    /// operation failed.
    pub fn start_hand(&self, entropy: &mut dyn Entropy) -> Result<Dealt<State, Event>, Error> {
        if self.is_over() {
            return Err(Error::HandComplete);
        }
        Hearts.deal_hand(&self.rules, self.hand_number, self.scores, 4, entropy)
    }

    /// Fold a completed hand into the match. The hand's scores must come
    /// from a state dealt by [`Self::start_hand`] for this match; the
    /// cumulative scores advance and the winners are set when the target
    /// is reached.
    ///
    /// # Errors
    ///
    /// The hand is not complete, or it belongs to a different match
    /// (its match scores do not match this match's scores).
    pub fn finish_hand(&mut self, state: &State) -> Result<(), Error> {
        if state.phase != crate::state::Phase::Complete {
            return Err(Error::HandComplete);
        }
        let Some(hand_scores) = state.hand_scores else {
            return Err(Error::HandComplete);
        };
        if state.match_scores != self.scores {
            return Err(Error::WrongMatch);
        }
        self.scores = fold_hand(self.scores, hand_scores);
        self.hand_number += 1;
        if match_over(self.scores, self.rules.effective_target()) {
            self.winners = Some(winners(self.scores));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dekki_rules_core::{DeterministicEntropy, GameModule, HandCards};

    /// Play a whole hand with the timeout fallback for every seat.
    fn play_hand(state: &State, cards: &HandCards) -> (State, HandCards) {
        let mut state = state.clone();
        let mut cards = cards.clone();
        while !Hearts.is_complete(&state) {
            let seat = state.turn;
            let action = Hearts
                .automatic_action(&state, &cards, seat)
                .unwrap_or_else(|| panic!("no fallback for seat {seat:?}"));
            let next = Hearts
                .apply(&state, &cards, seat, &action)
                .expect("fallback applies");
            state = next.state;
            cards = next.cards;
        }
        (state, cards)
    }

    #[test]
    fn match_plays_hands_until_the_target_is_reached() {
        let mut entropy = DeterministicEntropy::new(11);
        let mut game = HeartsMatch::new(HeartsRules { target_score: 30 });
        let mut hands = 0;
        while !game.is_over() {
            let dealt = game.start_hand(&mut entropy).expect("next hand");
            assert_eq!(dealt.transition.state.hand_number, hands + 1);
            assert_eq!(
                dealt.transition.state.direction,
                PassDirection::for_hand(hands + 1)
            );
            let (state, _) = play_hand(&dealt.transition.state, &dealt.transition.cards);
            let total = state
                .hand_scores
                .map(|scores| scores.iter().sum::<i32>())
                .expect("hand scored");
            assert!(total == 26 || total == -26, "hand total is {total}");
            game.finish_hand(&state).expect("fold the hand");
            hands += 1;
            assert!(hands < 20, "a 30-point match should end quickly");
        }
        // The winner holds the lowest score, and someone reached 30.
        let winners = game.winners.clone().expect("winners set");
        assert!(!winners.is_empty());
        assert!(game.scores.iter().any(|score| *score >= 30));
        let lowest = *game.scores.iter().min().unwrap();
        assert!(
            winners
                .iter()
                .all(|seat| game.scores[crate::rules::seat_index(*seat)] == lowest)
        );
    }

    #[test]
    fn match_rotation_covers_left_right_across_hold() {
        let mut entropy = DeterministicEntropy::new(12);
        let mut game = HeartsMatch::new(HeartsRules {
            target_score: 10_000,
        });
        let mut directions = Vec::new();
        for _ in 0..4 {
            let dealt = game.start_hand(&mut entropy).expect("next hand");
            directions.push(dealt.transition.state.direction);
            let (state, _) = play_hand(&dealt.transition.state, &dealt.transition.cards);
            game.finish_hand(&state).expect("fold the hand");
        }
        assert_eq!(
            directions,
            vec![
                PassDirection::Left,
                PassDirection::Right,
                PassDirection::Across,
                PassDirection::Hold,
            ]
        );
    }

    #[test]
    fn finish_hand_refuses_an_incomplete_hand() {
        let mut entropy = DeterministicEntropy::new(13);
        let mut game = HeartsMatch::new(HeartsRules::default());
        let dealt = game.start_hand(&mut entropy).expect("first hand");
        assert_eq!(
            game.finish_hand(&dealt.transition.state),
            Err(Error::HandComplete)
        );
    }
}
