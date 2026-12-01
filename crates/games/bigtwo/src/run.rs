//! Run play: hands across a Big Two run, and who leads each hand.
//!
//! This is the run layer of `docs/rules/big-two.md`: hand 1 opens with
//! the 3♦ holder, and hands 2 and later are led by the previous hand's
//! 1st-place finisher, who may open with any legal combination. That
//! choice is owner decision #158, confirmed 2026-11-29 (both proposed
//! defaults accepted), so the run picks it — the caller no longer has to
//! choose an [`OpeningRule`] per hand. The single-hand rules live in
//! [`BigTwo`](crate::BigTwo); this module only chains hands and tallies
//! the run standings (hand wins, via [`tally_wins`](crate::tally_wins)).
//!
//! A Big Two run has no target score and no end: it plays hands until
//! the table stops. There is no model extension for this: the choice of
//! opening rule for a later hand selects among the two mechanisms
//! already implemented in [`BigTwo`](crate::BigTwo) and already pinned
//! in `spec/BigTwo.tla` (the single-hand model, which does not model
//! multi-hand runs), and neither game rule changed.

use dekki_rules_core::{Dealt, Entropy, GameModule, Seat};

use crate::engine::{
    BigTwo, BigTwoConfig, BigTwoError, BigTwoState, Event, HandResult, OpeningRule, SEATS,
    hand_result, tally_wins,
};
use dekki_rules_core::HandCards;

/// A Big Two run: completed hands, and the next hand to play.
///
/// The run owns nothing but the hand results: the table drives the
/// current hand through [`BigTwo`] and folds each completed hand back
/// in with [`Self::finish_hand`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BigTwoRun {
    /// Completed hands, in order.
    pub results: Vec<HandResult>,
    /// The next hand to play (1-based).
    pub hand_number: u32,
}

impl Default for BigTwoRun {
    fn default() -> Self {
        Self::new()
    }
}

impl BigTwoRun {
    /// Start a run: no completed hands, hand 1 next.
    #[must_use]
    pub fn new() -> Self {
        Self {
            results: Vec::new(),
            hand_number: 1,
        }
    }

    /// The previous hand's winner, if any hand has completed.
    #[must_use]
    pub fn previous_winner(&self) -> Option<Seat> {
        self.results.last().and_then(HandResult::winner)
    }

    /// The config for the next hand: 3♦ opens hand 1; the previous
    /// hand's 1st-place finisher leads every later hand and may open
    /// with any legal combination (owner decision #158).
    #[must_use]
    pub fn next_config(&self) -> BigTwoConfig {
        match self.previous_winner() {
            None => BigTwoConfig {
                opening: OpeningRule::ThreeOfDiamonds,
            },
            Some(winner) => BigTwoConfig {
                opening: OpeningRule::PreviousWinnerLeads(winner),
            },
        }
    }

    /// Run standings: hand wins per seat, in seat order.
    #[must_use]
    pub fn standings(&self) -> [u32; SEATS as usize] {
        tally_wins(&self.results)
    }

    /// Deal the next hand of the run, with the opening rule from
    /// [`Self::next_config`].
    ///
    /// # Errors
    ///
    /// The seat count is not four, or a card operation failed.
    pub fn start_hand(
        &self,
        entropy: &mut dyn Entropy,
    ) -> Result<Dealt<BigTwoState, Event>, BigTwoError> {
        BigTwo.deal(&self.next_config(), SEATS, entropy)
    }

    /// Fold a completed hand into the run. The run advances to the next
    /// hand and the hand's winner leads it.
    ///
    /// # Errors
    ///
    /// The hand has no full finishing order yet.
    pub fn finish_hand(
        &mut self,
        state: &BigTwoState,
        cards: &HandCards,
    ) -> Result<HandResult, BigTwoError> {
        let result = hand_result(state, cards).ok_or(BigTwoError::HandIncomplete)?;
        self.results.push(result.clone());
        self.hand_number += 1;
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dekki_rules_core::{DeterministicEntropy, Zone};

    /// Play a whole hand with the timeout fallback for every seat.
    fn play_hand(state: &BigTwoState, cards: &HandCards) -> (BigTwoState, HandCards) {
        let mut state = state.clone();
        let mut cards = cards.clone();
        while !BigTwo.is_complete(&state) {
            let seat = state.turn();
            let action = BigTwo
                .automatic_action(&state, &cards, seat)
                .unwrap_or_else(|| panic!("no fallback for seat {seat:?}"));
            let next = BigTwo
                .apply(&state, &cards, seat, &action)
                .expect("fallback applies");
            state = next.state;
            cards = next.cards;
        }
        (state, cards)
    }

    #[test]
    fn run_chains_the_previous_winner_as_next_leader() {
        let mut entropy = DeterministicEntropy::new(21);
        let mut run = BigTwoRun::new();
        assert_eq!(run.hand_number, 1);
        assert_eq!(run.previous_winner(), None);
        assert_eq!(
            run.next_config(),
            BigTwoConfig {
                opening: OpeningRule::ThreeOfDiamonds,
            }
        );

        let mut winners = Vec::new();
        for hand in 1..=5u32 {
            assert_eq!(run.hand_number, hand);
            let dealt = run.start_hand(&mut entropy).expect("next hand");
            let (state, cards) = (dealt.transition.state, dealt.transition.cards);
            let leader = state.turn();
            if hand == 1 {
                assert!(
                    cards
                        .cards_in(Zone::Hand(leader))
                        .contains(&crate::opening_card())
                );
                assert!(state.opening_card_required());
            } else {
                // The previous hand's winner leads, with no 3♦ requirement.
                assert_eq!(leader, winners[hand as usize - 2]);
                assert!(!state.opening_card_required());
            }
            let (state, cards) = play_hand(&state, &cards);
            let result = run.finish_hand(&state, &cards).expect("fold the hand");
            assert_eq!(result.finish_order.len(), SEATS as usize);
            winners.push(result.winner().expect("a winner"));
        }

        assert_eq!(run.hand_number, 6);
        assert_eq!(run.results.len(), 5);
        assert_eq!(run.previous_winner(), winners.last().copied());
        assert_eq!(run.standings(), tally_wins(&run.results));
        assert_eq!(run.standings().iter().sum::<u32>(), 5);
        // The next hand is led by the last hand's winner.
        assert_eq!(
            run.next_config(),
            BigTwoConfig {
                opening: OpeningRule::PreviousWinnerLeads(*winners.last().unwrap()),
            }
        );
    }

    #[test]
    fn finish_hand_refuses_an_incomplete_hand() {
        let mut entropy = DeterministicEntropy::new(22);
        let mut run = BigTwoRun::new();
        let dealt = run.start_hand(&mut entropy).expect("first hand");
        assert_eq!(
            run.finish_hand(&dealt.transition.state, &dealt.transition.cards),
            Err(BigTwoError::HandIncomplete)
        );
        assert_eq!(run.hand_number, 1);
        assert!(run.results.is_empty());
    }
}
