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
    /// When true, 3♦ opens every hand instead of the previous hand's
    /// 1st-place finisher leading hands 2 and later. Official default: false.
    pub three_diamonds_every_hand: bool,
    /// When true, each hand stops as soon as the first player goes out and
    /// the remaining three players are ranked by cards left. Official
    /// default: false.
    pub stop_on_first_out: bool,
    /// Every hand folded into the run, so a repeated delivery of any
    /// exact completed hand is refused instead of counted twice (see
    /// [`Self::finish_hand`]) — not only the most recent, since an
    /// earlier hand can be re-delivered after later hands fold and
    /// every hand of a `three_diamonds_every_hand` run opens the same
    /// way. Empty until a hand folds; a hand-built or restored run
    /// starts without it.
    folded_hands: Vec<(BigTwoState, HandCards)>,
}

impl Default for BigTwoRun {
    fn default() -> Self {
        Self::new()
    }
}

impl BigTwoRun {
    /// Start a run with the official defaults: no completed hands, hand 1 next.
    #[must_use]
    pub fn new() -> Self {
        Self {
            results: Vec::new(),
            hand_number: 1,
            three_diamonds_every_hand: false,
            stop_on_first_out: false,
            folded_hands: Vec::new(),
        }
    }

    /// Start a run with explicit variant options (#550).
    #[must_use]
    pub fn with_options(three_diamonds_every_hand: bool, stop_on_first_out: bool) -> Self {
        Self {
            results: Vec::new(),
            hand_number: 1,
            three_diamonds_every_hand,
            stop_on_first_out,
            folded_hands: Vec::new(),
        }
    }

    /// The previous hand's winner, if any hand has completed. Any
    /// recorded result that is not genuine for this run's ending
    /// (see [`Self::recorded_results_are_genuine`]) names no winner,
    /// even when the last result is genuine: the numbering counts a
    /// hand this run never dealt, and [`Self::start_hand`] and
    /// [`Self::finish_hand`] refuse such a run outright, so its last
    /// winner must not lead a next hand dealt from
    /// [`Self::next_config`] directly. Neither does a run whose
    /// numbering disagrees with its results (see
    /// [`Self::numbering_is_consistent`]), or whose recorded results
    /// disagree with the hands it folded (see
    /// [`Self::folded_history_is_consistent`]): its numbering or its
    /// own folded record disowns the recorded hands.
    #[must_use]
    pub fn previous_winner(&self) -> Option<Seat> {
        if !self.numbering_is_consistent()
            || !self.recorded_results_are_genuine()
            || !self.folded_history_is_consistent()
        {
            return None;
        }
        self.results.last().and_then(HandResult::winner)
    }

    /// The config for the next hand: when `three_diamonds_every_hand` is
    /// false (official default), 3♦ opens hand 1 and the previous hand's
    /// 1st-place finisher leads every later hand with any legal combination;
    /// when `three_diamonds_every_hand` is true, 3♦ opens every hand. A
    /// run still numbered hand 1 opens with 3♦ even if it carries results
    /// a hand-built or restored run should not have yet, as does a run
    /// whose numbering disagrees with its results, that carries a
    /// recorded result not genuine for its ending, or whose recorded
    /// results disagree with the hands it folded (see
    /// [`Self::previous_winner`]): no recorded winner leads a hand
    /// whose predecessors the numbering skips or disowns, or that the
    /// run never dealt.
    #[must_use]
    pub fn next_config(&self) -> BigTwoConfig {
        let opening = if self.three_diamonds_every_hand || self.hand_number <= 1 {
            OpeningRule::ThreeOfDiamonds
        } else {
            match self.previous_winner() {
                None => OpeningRule::ThreeOfDiamonds,
                Some(winner) => OpeningRule::PreviousWinnerLeads(winner),
            }
        };
        BigTwoConfig {
            opening,
            three_diamonds_every_hand: self.three_diamonds_every_hand,
            stop_on_first_out: self.stop_on_first_out,
        }
    }

    /// Run standings: hand wins per seat, in seat order. Only
    /// recorded results genuine for this run's ending count (see
    /// [`Self::recorded_results_are_genuine`]); a bogus or
    /// foreign-ending result is not a hand this run dealt. A run
    /// whose numbering disagrees with its results, or whose recorded
    /// results disagree with the hands it folded (see
    /// [`Self::folded_history_is_consistent`]), counts no wins at
    /// all: its numbering or its own folded record disowns the
    /// recorded hands.
    #[must_use]
    pub fn standings(&self) -> [u32; SEATS as usize] {
        if !self.numbering_is_consistent() || !self.folded_history_is_consistent() {
            return [0; SEATS as usize];
        }
        let genuine: Vec<HandResult> = self
            .results
            .iter()
            .filter(|result| self.result_is_genuine(result))
            .cloned()
            .collect();
        tally_wins(&genuine)
    }

    /// Whether `hand_number` is the next hand after the recorded
    /// results: `hand_number == results.len() + 1`, the numbering
    /// [`Self::new`] starts and [`Self::finish_hand`] maintains. A
    /// hand-built or restored run can break it, since the fields are
    /// public.
    fn numbering_is_consistent(&self) -> bool {
        self.results
            .len()
            .checked_add(1)
            .and_then(|next| u32::try_from(next).ok())
            == Some(self.hand_number)
    }

    /// Whether the recorded results are exactly the results of the
    /// hands this run folded, in order. `results` and `hand_number`
    /// are public, so a run that folded hands can have its recorded
    /// results replaced, truncated, or extended afterwards; the
    /// folded hands are the run's own record of what it dealt, and
    /// results that disagree with them name hands this run never
    /// folded. A hand-built or restored run carries no folded hands
    /// and is taken at its recorded results.
    fn folded_history_is_consistent(&self) -> bool {
        self.folded_hands.is_empty()
            || (self.folded_hands.len() == self.results.len()
                && self
                    .folded_hands
                    .iter()
                    .zip(&self.results)
                    .all(|((state, cards), result)| {
                        hand_result(state, cards).as_ref() == Some(result)
                    }))
    }

    /// Whether every recorded result is one a hand of this run could
    /// have produced: a genuine completed-hand result (see
    /// [`HandResult::winner`]) of the ending this run selected. A
    /// hand-built or restored run can carry a result no legal hand
    /// produces, or a genuine result of the other ending; either
    /// names a hand this run never dealt, yet the numbering counts
    /// it as played.
    fn recorded_results_are_genuine(&self) -> bool {
        self.results
            .iter()
            .all(|result| self.result_is_genuine(result))
    }

    /// Whether one recorded result is genuine for this run's ending
    /// (see [`Self::recorded_results_are_genuine`]).
    fn result_is_genuine(&self, result: &HandResult) -> bool {
        if result.winner().is_none() {
            return false;
        }
        let left = |seat: Seat| result.cards_left[(seat.0 - 1) as usize];
        let order = &result.finish_order;
        if self.stop_on_first_out {
            left(order[0]) == 0
                && order[1..].iter().all(|seat| left(*seat) > 0)
                && order[1..]
                    .windows(2)
                    .all(|pair| (left(pair[0]), pair[0].0) < (left(pair[1]), pair[1].0))
        } else {
            order[..3].iter().all(|seat| left(*seat) == 0) && left(order[3]) > 0
        }
    }

    /// Deal the next hand of the run, with the opening rule from
    /// [`Self::next_config`].
    ///
    /// # Errors
    ///
    /// This run's numbering disagrees with its results, a recorded
    /// result is not one a hand of this run could have produced, or
    /// the recorded results disagree with the hands this run folded
    /// (see [`Self::finish_hand`]): dealing would produce a hand
    /// `finish_hand` then refuses to fold, so its result could never
    /// enter the standings, and a skipped numbering would let an
    /// earlier winner lead a hand whose predecessors were never
    /// played. Also when a card operation failed.
    pub fn start_hand(
        &self,
        entropy: &mut dyn Entropy,
    ) -> Result<Dealt<BigTwoState, Event>, BigTwoError> {
        if !self.numbering_is_consistent()
            || !self.recorded_results_are_genuine()
            || !self.folded_history_is_consistent()
        {
            return Err(BigTwoError::HandIncomplete);
        }
        BigTwo.deal(&self.next_config(), SEATS, entropy)
    }

    /// Fold a completed hand into the run. The run advances to the next
    /// hand and the hand's winner leads it (unless `three_diamonds_every_hand`
    /// is enabled).
    ///
    /// # Errors
    ///
    /// The hand has no full finishing order yet, was played under the
    /// other ending than this run selected (`stop_on_first_out` differs
    /// from the state's) or opened under a different rule than this run
    /// deals its next hand with ([`Self::next_config`]'s opening — 3♦
    /// for hand 1 and every hand of a `three_diamonds_every_hand` run,
    /// the previous winner otherwise; [`Self::start_hand`] deals every
    /// hand under the run's own options, so such a hand was not dealt
    /// by this run), a recorded result is not one a hand of this run
    /// could have produced, the recorded results disagree with the
    /// hands this run folded (see
    /// [`Self::folded_history_is_consistent`]), or this run's
    /// numbering disagrees with its results: `hand_number`
    /// is the next hand to play (1-based), so a run built by
    /// [`Self::new`] and advanced here always has
    /// `hand_number == results.len() + 1`; or this exact hand (state
    /// and cards) was already folded into this run — a repeated
    /// delivery, which the opening check cannot tell from the next
    /// hand when that hand opens the same way (every hand of a
    /// `three_diamonds_every_hand` run, or a repeat winner leading
    /// again). Each is refused without
    /// mutation rather than folding a hand into standings its numbering
    /// or variant disowns, or counting one hand twice.
    pub fn finish_hand(
        &mut self,
        state: &BigTwoState,
        cards: &HandCards,
    ) -> Result<HandResult, BigTwoError> {
        let Some(next_hand_number) = self.hand_number.checked_add(1) else {
            return Err(BigTwoError::HandIncomplete);
        };
        if !self.numbering_is_consistent()
            || !self.recorded_results_are_genuine()
            || !self.folded_history_is_consistent()
            || state.stop_on_first_out() != self.stop_on_first_out
            || state.opening() != self.next_config().opening
            || self
                .folded_hands
                .iter()
                .any(|(folded_state, folded_cards)| folded_state == state && folded_cards == cards)
        {
            return Err(BigTwoError::HandIncomplete);
        }
        let result = hand_result(state, cards).ok_or(BigTwoError::HandIncomplete)?;
        self.results.push(result.clone());
        self.hand_number = next_hand_number;
        self.folded_hands.push((state.clone(), cards.clone()));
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
                three_diamonds_every_hand: false,
                stop_on_first_out: false,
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
                three_diamonds_every_hand: false,
                stop_on_first_out: false,
            }
        );
    }

    #[test]
    fn run_with_three_diamonds_every_hand_and_stop_on_first_out() {
        let mut entropy = DeterministicEntropy::new(33);
        let mut run = BigTwoRun::with_options(true, true);
        for hand in 1..=4u32 {
            assert_eq!(run.hand_number, hand);
            let dealt = run.start_hand(&mut entropy).expect("next hand");
            let (state, cards) = (dealt.transition.state, dealt.transition.cards);
            let leader = state.turn();
            assert!(
                cards
                    .cards_in(Zone::Hand(leader))
                    .contains(&crate::opening_card()),
                "hand {hand}: 3♦ holder must lead"
            );
            assert!(state.opening_card_required());
            assert!(state.stop_on_first_out());
            let (state, cards) = play_hand(&state, &cards);
            let result = run.finish_hand(&state, &cards).expect("fold the hand");
            assert_eq!(result.finish_order.len(), SEATS as usize);
            assert_eq!(
                result.cards_left[(result.finish_order[0].0 - 1) as usize],
                0
            );
            // Remaining seats must be non-empty and ranked by cards left.
            for pair in result.finish_order[1..].windows(2) {
                let a = (result.cards_left[(pair[0].0 - 1) as usize], pair[0].0);
                let b = (result.cards_left[(pair[1].0 - 1) as usize], pair[1].0);
                assert!(a.0 > 0 && b.0 > 0 && a < b);
            }
        }
    }

    #[test]
    fn bogus_previous_result_names_no_winner_or_leader() {
        // `HandResult` fields are public, so a restored or hand-built run
        // can carry a result `hand_result` would never produce. Its first
        // entry must not become a winner, a standings win, or the next
        // hand's leader — a non-seat leader would deal a hand nobody can
        // act in. The rules and `spec/BigTwo.tla` require a completed
        // hand's finish order to be a permutation of the four seats.
        for finish_order in [
            vec![Seat(9), Seat(1), Seat(2), Seat(3)],
            vec![Seat(2), Seat(2), Seat(3), Seat(4)],
            vec![Seat(2), Seat(3), Seat(4)],
            Vec::new(),
        ] {
            let result = HandResult {
                finish_order,
                cards_left: [0; SEATS as usize],
            };
            assert_eq!(result.winner(), None, "no winner for {result:?}");
            assert_eq!(tally_wins(std::slice::from_ref(&result)), [0; 4]);
            let run = BigTwoRun {
                results: vec![result],
                hand_number: 2,
                three_diamonds_every_hand: false,
                stop_on_first_out: false,
                folded_hands: Vec::new(),
            };
            assert_eq!(run.previous_winner(), None);
            assert_eq!(run.standings(), [0; 4]);
            assert_eq!(run.next_config().opening, OpeningRule::ThreeOfDiamonds);
        }
        // A genuine permutation with impossible cards left is just as
        // bogus: under either ending the winner emptied their hand and
        // the last seat still holds cards, no seat holds more than the
        // 13 it was dealt, and the middle places are either both empty
        // (standard ending) or both holding cards ranked by fewest
        // left, ties by lower seat (stop-on-first-out). Anything else
        // names no winner, counts no win, and leads no next hand.
        for cards_left in [
            [5, 0, 0, 4],  // winner still holds cards
            [0, 0, 0, 0],  // last seat empty too
            [0, 0, 0, 14], // more than a dealt hand
            [0, 3, 0, 4],  // 2nd holding, 3rd empty: neither ending
            [0, 4, 3, 5],  // stop-on-first-out places misranked
            [0, 0, 3, 4],  // 2nd empty, 3rd holding: neither ending
        ] {
            let result = HandResult {
                finish_order: vec![Seat(1), Seat(2), Seat(3), Seat(4)],
                cards_left,
            };
            assert_eq!(result.winner(), None, "no winner for {result:?}");
            assert_eq!(tally_wins(std::slice::from_ref(&result)), [0; 4]);
            let run = BigTwoRun {
                results: vec![result],
                hand_number: 2,
                three_diamonds_every_hand: false,
                stop_on_first_out: false,
                folded_hands: Vec::new(),
            };
            assert_eq!(run.previous_winner(), None);
            assert_eq!(run.standings(), [0; 4]);
            assert_eq!(run.next_config().opening, OpeningRule::ThreeOfDiamonds);
        }
        // A genuine stop-on-first-out result still names its winner:
        // winner empty, the rest holding cards ranked by fewest left.
        let run = BigTwoRun {
            results: vec![HandResult {
                finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
                cards_left: [4, 0, 5, 3],
            }],
            hand_number: 2,
            three_diamonds_every_hand: false,
            stop_on_first_out: true,
            folded_hands: Vec::new(),
        };
        assert_eq!(run.previous_winner(), Some(Seat(2)));
        assert_eq!(run.standings(), [0, 1, 0, 0]);

        // A genuine permutation still names its winner and leader.
        let run = BigTwoRun {
            results: vec![HandResult {
                finish_order: vec![Seat(3), Seat(1), Seat(4), Seat(2)],
                cards_left: [0, 4, 0, 0],
            }],
            hand_number: 2,
            three_diamonds_every_hand: false,
            stop_on_first_out: false,
            folded_hands: Vec::new(),
        };
        assert_eq!(run.previous_winner(), Some(Seat(3)));
        assert_eq!(run.standings(), [0, 0, 1, 0]);
        assert_eq!(
            run.next_config().opening,
            OpeningRule::PreviousWinnerLeads(Seat(3))
        );
    }

    #[test]
    fn foreign_recorded_result_counts_no_win_and_names_no_leader() {
        // `start_hand`/`finish_hand` refuse a run carrying a genuine
        // result of the other ending (see
        // `run_with_a_bogus_or_foreign_recorded_result_refuses_to_deal_or_fold`),
        // so the read accessors must not build on it either: it was not
        // a hand this run dealt, so it counts no win in this run's
        // standings, names no previous winner, and its winner does not
        // lead the next hand. A genuine result of the run's own ending
        // still counts and leads.
        let standard = HandResult {
            finish_order: vec![Seat(3), Seat(1), Seat(4), Seat(2)],
            cards_left: [0, 4, 0, 0],
        };
        let stop_on_first_out = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [4, 0, 5, 3],
        };
        for (result, run_stop_on_first_out) in
            [(stop_on_first_out.clone(), false), (standard.clone(), true)]
        {
            let run = BigTwoRun {
                results: vec![result],
                hand_number: 2,
                three_diamonds_every_hand: false,
                stop_on_first_out: run_stop_on_first_out,
                folded_hands: Vec::new(),
            };
            assert_eq!(run.previous_winner(), None, "run {run:?}");
            assert_eq!(run.standings(), [0; 4], "run {run:?}");
            assert_eq!(
                run.next_config().opening,
                OpeningRule::ThreeOfDiamonds,
                "run {run:?}"
            );
        }
        // Mixed history: only the result of the run's own ending counts,
        // and a foreign last result names no previous winner even when
        // an earlier genuine result does.
        let run = BigTwoRun {
            results: vec![standard.clone(), stop_on_first_out.clone()],
            hand_number: 3,
            three_diamonds_every_hand: false,
            stop_on_first_out: false,
            folded_hands: Vec::new(),
        };
        assert_eq!(run.standings(), [0, 0, 1, 0]);
        assert_eq!(run.previous_winner(), None);
        assert_eq!(run.next_config().opening, OpeningRule::ThreeOfDiamonds);
        // Genuine results of the run's own ending still count and lead.
        for (result, run_stop_on_first_out, winner) in [
            (standard, false, Seat(3)),
            (stop_on_first_out, true, Seat(2)),
        ] {
            let run = BigTwoRun {
                results: vec![result],
                hand_number: 2,
                three_diamonds_every_hand: false,
                stop_on_first_out: run_stop_on_first_out,
                folded_hands: Vec::new(),
            };
            assert_eq!(run.previous_winner(), Some(winner));
            assert_eq!(run.standings()[(winner.0 - 1) as usize], 1);
            assert_eq!(
                run.next_config().opening,
                OpeningRule::PreviousWinnerLeads(winner)
            );
        }
    }

    #[test]
    fn earlier_foreign_result_names_no_leader_even_if_last_is_genuine() {
        // `start_hand`/`finish_hand` refuse a run carrying any recorded
        // result that is not genuine for its ending, so `next_config`
        // must not name a leader for such a run either — a caller
        // dealing from the config directly would otherwise let the
        // last winner lead the next hand of a run whose numbering
        // counts an earlier hand it never dealt. Standings still
        // tally the genuine results (see
        // `foreign_recorded_result_counts_no_win_and_names_no_leader`);
        // only the leader, which derives from the whole recorded
        // sequence, is withheld. A history genuine throughout still
        // leads.
        let standard = HandResult {
            finish_order: vec![Seat(3), Seat(1), Seat(4), Seat(2)],
            cards_left: [0, 4, 0, 0],
        };
        let stop_on_first_out = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [4, 0, 5, 3],
        };
        for (foreign, genuine, run_stop_on_first_out, genuine_winner) in [
            (stop_on_first_out.clone(), standard.clone(), false, Seat(3)),
            (standard.clone(), stop_on_first_out.clone(), true, Seat(2)),
        ] {
            let run = BigTwoRun {
                results: vec![foreign, genuine],
                hand_number: 3,
                three_diamonds_every_hand: false,
                stop_on_first_out: run_stop_on_first_out,
                folded_hands: Vec::new(),
            };
            assert_eq!(run.previous_winner(), None, "run {run:?}");
            assert_eq!(
                run.next_config().opening,
                OpeningRule::ThreeOfDiamonds,
                "run {run:?}"
            );
            // The genuine last result still counts its win.
            assert_eq!(
                run.standings()[(genuine_winner.0 - 1) as usize],
                1,
                "run {run:?}"
            );
            assert_eq!(run.standings().iter().sum::<u32>(), 1, "run {run:?}");
        }
        // A history genuine throughout still names and leads its winner.
        let run = BigTwoRun {
            results: vec![standard.clone(), standard],
            hand_number: 3,
            three_diamonds_every_hand: false,
            stop_on_first_out: false,
            folded_hands: Vec::new(),
        };
        assert_eq!(run.previous_winner(), Some(Seat(3)));
        assert_eq!(
            run.next_config().opening,
            OpeningRule::PreviousWinnerLeads(Seat(3))
        );
    }

    #[test]
    fn numbering_inconsistent_run_counts_no_win_and_names_no_leader() {
        // `start_hand`/`finish_hand` refuse a run whose `hand_number`
        // is not `results.len() + 1` (see
        // `start_hand_refuses_a_run_whose_numbering_disagrees_with_its_results`),
        // so the read accessors must not build on it either: a skipped
        // numbering would let the recorded winner lead a hand whose
        // predecessors were never played, and a numbering at or behind
        // the results counts wins for hands the numbering disowns. A
        // consistent numbering still counts and leads.
        let result = HandResult {
            finish_order: vec![Seat(3), Seat(1), Seat(4), Seat(2)],
            cards_left: [0, 4, 0, 0],
        };
        for hand_number in [0, 1, 3, u32::MAX] {
            let run = BigTwoRun {
                results: vec![result.clone()],
                hand_number,
                three_diamonds_every_hand: false,
                stop_on_first_out: false,
                folded_hands: Vec::new(),
            };
            assert_eq!(run.previous_winner(), None, "run {run:?}");
            assert_eq!(run.standings(), [0; 4], "run {run:?}");
            assert_eq!(
                run.next_config().opening,
                OpeningRule::ThreeOfDiamonds,
                "run {run:?}"
            );
        }
        // No results but a numbering past hand 1 is just as
        // inconsistent: no winner, no wins, 3♦ opens.
        let run = BigTwoRun {
            results: Vec::new(),
            hand_number: 2,
            three_diamonds_every_hand: false,
            stop_on_first_out: false,
            folded_hands: Vec::new(),
        };
        assert_eq!(run.previous_winner(), None);
        assert_eq!(run.standings(), [0; 4]);
        assert_eq!(run.next_config().opening, OpeningRule::ThreeOfDiamonds);
        // The consistent numbering still counts and leads.
        let run = BigTwoRun {
            results: vec![result],
            hand_number: 2,
            three_diamonds_every_hand: false,
            stop_on_first_out: false,
            folded_hands: Vec::new(),
        };
        assert_eq!(run.previous_winner(), Some(Seat(3)));
        assert_eq!(run.standings(), [0, 0, 1, 0]);
        assert_eq!(
            run.next_config().opening,
            OpeningRule::PreviousWinnerLeads(Seat(3))
        );
    }

    #[test]
    fn finish_hand_refuses_a_run_whose_numbering_disagrees_with_its_results() {
        // `BigTwoRun` fields are public, so a restored or hand-built run
        // can carry a `hand_number` that is not `results.len() + 1` — the
        // numbering `new` starts and `finish_hand` maintains. Folding a
        // completed hand into such a run would count it in the standings
        // while advancing a numbering that already disowns it (and at
        // `u32::MAX` the advance itself overflows). Refuse without
        // mutating the run, as with a bogus completed hand.
        let mut entropy = DeterministicEntropy::new(23);
        let mut run = BigTwoRun::new();
        let dealt = run.start_hand(&mut entropy).expect("first hand");
        let (state, cards) = play_hand(&dealt.transition.state, &dealt.transition.cards);
        for hand_number in [0, 2, u32::MAX] {
            run.hand_number = hand_number;
            assert_eq!(
                run.finish_hand(&state, &cards),
                Err(BigTwoError::HandIncomplete),
                "hand_number {hand_number} with no results"
            );
            assert_eq!(run.hand_number, hand_number);
            assert!(run.results.is_empty());
        }
        // The consistent numbering still folds the same hand.
        run.hand_number = 1;
        run.finish_hand(&state, &cards).expect("fold the hand");
        assert_eq!(run.hand_number, 2);
        assert_eq!(run.results.len(), 1);
    }

    #[test]
    fn finish_hand_refuses_a_hand_played_under_the_other_ending() {
        // `start_hand` deals every hand of a run under the run's own
        // `stop_on_first_out` option, so a completed hand carrying the
        // other ending was not dealt by this run: folding it would
        // count a result ranked under a variant the run never selected
        // (standard play ranks by emptying order, stop-on-first-out by
        // cards left) and let its winner lead the next hand. Refuse
        // without mutating the run, as with an incomplete hand.
        for run_stop_on_first_out in [false, true] {
            let mut entropy = DeterministicEntropy::new(25);
            let dealing_run = BigTwoRun::with_options(false, !run_stop_on_first_out);
            let dealt = dealing_run.start_hand(&mut entropy).expect("deal a hand");
            let (state, cards) = play_hand(&dealt.transition.state, &dealt.transition.cards);
            assert_eq!(state.stop_on_first_out(), !run_stop_on_first_out);

            let mut run = BigTwoRun::with_options(false, run_stop_on_first_out);
            assert_eq!(
                run.finish_hand(&state, &cards),
                Err(BigTwoError::HandIncomplete),
                "run stop_on_first_out={run_stop_on_first_out}"
            );
            assert_eq!(run.hand_number, 1);
            assert!(run.results.is_empty());

            // The same hand still folds into a run that selected its ending.
            let mut matching = BigTwoRun::with_options(false, !run_stop_on_first_out);
            matching
                .finish_hand(&state, &cards)
                .expect("matching ending folds");
            assert_eq!(matching.hand_number, 2);
            assert_eq!(matching.results.len(), 1);
        }
    }

    #[test]
    fn finish_hand_refuses_a_hand_opened_under_a_different_rule() {
        // `start_hand` deals each hand under the opening `next_config`
        // picks for it — 3♦ for hand 1 (and every hand when
        // `three_diamonds_every_hand`), the previous hand's winner
        // otherwise — so a completed hand opened any other way was not
        // dealt by this run: folding it would count a result whose
        // leader the run never chose (a later hand's winner leading
        // hand 1, the 3♦ holder leading over the previous winner, or
        // the wrong seat leading as "previous winner") and let its
        // winner lead the next hand. Refuse without mutating the run,
        // as with the other ending.
        let result_won_by = |winner: Seat| {
            // A genuine standard-ending result: winner and the next two
            // seats empty, last seat still holding cards.
            let mut order = vec![winner];
            order.extend(all_seats_for_test().into_iter().filter(|s| *s != winner));
            let mut cards_left = [0; SEATS as usize];
            cards_left[(order[3].0 - 1) as usize] = 4;
            HandResult {
                finish_order: order,
                cards_left,
            }
        };
        let run_after = |winner: Seat, three_diamonds_every_hand: bool| BigTwoRun {
            results: vec![result_won_by(winner)],
            hand_number: 2,
            three_diamonds_every_hand,
            stop_on_first_out: false,
            folded_hands: Vec::new(),
        };
        let completed = |run: &BigTwoRun, seed: u64| {
            let mut entropy = DeterministicEntropy::new(seed);
            let dealt = run.start_hand(&mut entropy).expect("deal a hand");
            play_hand(&dealt.transition.state, &dealt.transition.cards)
        };

        // A previous-winner-led hand does not fold as hand 1, nor into
        // a run whose previous winner is a different seat, nor into a
        // `three_diamonds_every_hand` run.
        let (state, cards) = completed(&run_after(Seat(3), false), 26);
        assert_eq!(state.opening(), OpeningRule::PreviousWinnerLeads(Seat(3)));
        for mut run in [
            BigTwoRun::new(),
            run_after(Seat(1), false),
            run_after(Seat(3), true),
        ] {
            let before = run.clone();
            assert_eq!(
                run.finish_hand(&state, &cards),
                Err(BigTwoError::HandIncomplete),
                "run {before:?}"
            );
            assert_eq!(run, before);
        }
        // The same hand still folds into the run that dealt it.
        run_after(Seat(3), false)
            .finish_hand(&state, &cards)
            .expect("matching opening folds");

        // A 3♦-opened hand does not fold as a later hand the previous
        // winner should have led.
        let (state, cards) = completed(&BigTwoRun::new(), 27);
        assert_eq!(state.opening(), OpeningRule::ThreeOfDiamonds);
        let mut run = run_after(Seat(3), false);
        let before = run.clone();
        assert_eq!(
            run.finish_hand(&state, &cards),
            Err(BigTwoError::HandIncomplete)
        );
        assert_eq!(run, before);
        // It still folds as hand 1, and as a later hand of a
        // `three_diamonds_every_hand` run.
        BigTwoRun::new()
            .finish_hand(&state, &cards)
            .expect("hand 1 folds");
        run_after(Seat(3), true)
            .finish_hand(&state, &cards)
            .expect("3♦ every hand folds");
    }

    fn all_seats_for_test() -> [Seat; SEATS as usize] {
        [Seat(1), Seat(2), Seat(3), Seat(4)]
    }

    #[test]
    fn start_hand_refuses_a_run_whose_numbering_disagrees_with_its_results() {
        // The same numbering invariant `finish_hand` enforces: a
        // hand-built or restored run whose `hand_number` is not
        // `results.len() + 1` must not deal the next hand either —
        // dealing it would produce a hand `finish_hand` then refuses
        // to fold, so its result could never enter the standings, and
        // a skipped numbering would let an earlier winner lead a hand
        // whose predecessors were never played.
        let valid_result = HandResult {
            finish_order: vec![Seat(3), Seat(1), Seat(4), Seat(2)],
            cards_left: [0, 4, 0, 0],
        };
        for (results, hand_number) in [
            (Vec::new(), 0),
            (Vec::new(), 2),
            (Vec::new(), u32::MAX),
            (vec![valid_result.clone()], 1),
            (vec![valid_result.clone()], 3),
        ] {
            let run = BigTwoRun {
                results,
                hand_number,
                three_diamonds_every_hand: false,
                stop_on_first_out: false,
                folded_hands: Vec::new(),
            };
            let mut entropy = DeterministicEntropy::new(24);
            assert_eq!(
                run.start_hand(&mut entropy).map(|_| ()),
                Err(BigTwoError::HandIncomplete),
                "hand_number {hand_number} with {} results",
                run.results.len()
            );
        }
        // A consistent numbering still deals.
        let run = BigTwoRun {
            results: vec![valid_result],
            hand_number: 2,
            three_diamonds_every_hand: false,
            stop_on_first_out: false,
            folded_hands: Vec::new(),
        };
        let mut entropy = DeterministicEntropy::new(24);
        let dealt = run.start_hand(&mut entropy).expect("consistent run deals");
        assert_eq!(dealt.transition.state.turn(), Seat(3));
    }

    #[test]
    fn hand_one_opens_with_three_of_diamonds_even_if_results_are_carried() {
        // A hand-built run numbered hand 1 but already carrying a result
        // must not let that result's winner lead: hand 1 always opens
        // with the 3♦ holder (`docs/rules/big-two.md`).
        let run = BigTwoRun {
            results: vec![HandResult {
                finish_order: vec![Seat(3), Seat(1), Seat(4), Seat(2)],
                cards_left: [0, 4, 0, 0],
            }],
            hand_number: 1,
            three_diamonds_every_hand: false,
            stop_on_first_out: false,
            folded_hands: Vec::new(),
        };
        assert_eq!(run.next_config().opening, OpeningRule::ThreeOfDiamonds);
    }

    #[test]
    fn finish_hand_refuses_to_fold_the_same_hand_twice() {
        // Folding is how a completed hand enters the standings, so a
        // repeated delivery of the same completed hand must not count
        // it again. The opening check alone cannot stop that when the
        // next hand opens the same way as the hand just folded: every
        // hand of a `three_diamonds_every_hand` run opens with 3♦, and
        // a default run whose winner repeats leads the next hand just
        // as they led the one they won. Refuse without mutating the
        // run, as with a foreign hand.
        let mut entropy = DeterministicEntropy::new(28);
        let mut run = BigTwoRun::with_options(true, false);
        let dealt = run.start_hand(&mut entropy).expect("first hand");
        let (state, cards) = play_hand(&dealt.transition.state, &dealt.transition.cards);
        run.finish_hand(&state, &cards).expect("fold the hand");
        let before = run.clone();
        assert_eq!(
            run.finish_hand(&state, &cards),
            Err(BigTwoError::HandIncomplete)
        );
        assert_eq!(run, before);
        // A genuinely new hand still folds.
        let dealt = run.start_hand(&mut entropy).expect("second hand");
        let (state, cards) = play_hand(&dealt.transition.state, &dealt.transition.cards);
        run.finish_hand(&state, &cards).expect("fold the new hand");
        assert_eq!(run.hand_number, 3);
        assert_eq!(run.results.len(), 2);

        // Default run, repeat winner: hand 2 is led by hand 1's winner
        // and won by the same seat, so hand 3 opens exactly as hand 2
        // did and the opening check cannot tell a re-fold from hand 3.
        let mut repeat = None;
        for seed in 0..200u64 {
            let mut entropy = DeterministicEntropy::new(seed);
            let mut run = BigTwoRun::new();
            let dealt = run.start_hand(&mut entropy).expect("first hand");
            let (state, cards) = play_hand(&dealt.transition.state, &dealt.transition.cards);
            let first = run.finish_hand(&state, &cards).expect("fold hand 1");
            let dealt = run.start_hand(&mut entropy).expect("second hand");
            let (state, cards) = play_hand(&dealt.transition.state, &dealt.transition.cards);
            let second = run.finish_hand(&state, &cards).expect("fold hand 2");
            if first.winner() == second.winner() {
                repeat = Some((run, state, cards));
                break;
            }
        }
        let (mut run, state, cards) = repeat.expect("a repeat winner within 200 seeds");
        let before = run.clone();
        assert_eq!(
            run.finish_hand(&state, &cards),
            Err(BigTwoError::HandIncomplete)
        );
        assert_eq!(run, before);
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

    #[test]
    fn finish_hand_refuses_an_earlier_hand_redelivered_after_a_later_one() {
        // The duplicate-delivery guard must remember every hand folded
        // into the run, not only the most recent: in a
        // `three_diamonds_every_hand` run every hand opens the same
        // way, so re-delivering hand 1 after hand 2 has folded would
        // otherwise count hand 1 a second time and advance the
        // numbering past a hand never played.
        let mut entropy = DeterministicEntropy::new(29);
        let mut run = BigTwoRun::with_options(true, false);
        let dealt = run.start_hand(&mut entropy).expect("first hand");
        let first = play_hand(&dealt.transition.state, &dealt.transition.cards);
        run.finish_hand(&first.0, &first.1).expect("fold hand 1");
        let dealt = run.start_hand(&mut entropy).expect("second hand");
        let second = play_hand(&dealt.transition.state, &dealt.transition.cards);
        run.finish_hand(&second.0, &second.1).expect("fold hand 2");
        let before = run.clone();
        assert_eq!(
            run.finish_hand(&first.0, &first.1),
            Err(BigTwoError::HandIncomplete)
        );
        assert_eq!(run, before);
        // A genuinely new hand still folds.
        let dealt = run.start_hand(&mut entropy).expect("third hand");
        let (state, cards) = play_hand(&dealt.transition.state, &dealt.transition.cards);
        run.finish_hand(&state, &cards).expect("fold the new hand");
        assert_eq!(run.hand_number, 4);
        assert_eq!(run.results.len(), 3);
    }

    #[test]
    fn run_with_a_bogus_or_foreign_recorded_result_refuses_to_deal_or_fold() {
        // `results` is public, so a hand-built or restored run can carry
        // a recorded result no hand of this run produced: one no legal
        // hand could produce at all (it already names no winner and
        // counts no win), or a genuine result of the other ending than
        // the run selected. Either way the numbering treats it as a
        // hand already played, so dealing or folding the next hand
        // would build the standings and the next leader on a hand this
        // run never dealt. Refuse both without mutating the run, as
        // with inconsistent numbering.
        let standard = HandResult {
            finish_order: vec![Seat(3), Seat(1), Seat(4), Seat(2)],
            cards_left: [0, 4, 0, 0],
        };
        let stop_on_first_out = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [4, 0, 5, 3],
        };
        let bogus = HandResult {
            finish_order: vec![Seat(2), Seat(2), Seat(3), Seat(4)],
            cards_left: [0; SEATS as usize],
        };
        for (result, run_stop_on_first_out) in [
            (bogus.clone(), false),
            (bogus, true),
            // Genuine results, but of the ending this run did not select.
            (stop_on_first_out.clone(), false),
            (standard.clone(), true),
        ] {
            let mut run = BigTwoRun {
                results: vec![result],
                hand_number: 2,
                three_diamonds_every_hand: false,
                stop_on_first_out: run_stop_on_first_out,
                folded_hands: Vec::new(),
            };
            let mut entropy = DeterministicEntropy::new(30);
            assert_eq!(
                run.start_hand(&mut entropy).map(|_| ()),
                Err(BigTwoError::HandIncomplete),
                "run {run:?}"
            );
            // A completed hand matching the run's next opening and ending
            // still must not fold on top of the recorded result. Deal it
            // from a run carrying a genuine result of this run's ending
            // won by the same seat the recorded result names (or a fresh
            // run when it names no winner), so only the recorded result
            // itself can refuse the fold.
            let dealt = {
                let mut entropy = DeterministicEntropy::new(30);
                let mut dealing = BigTwoRun::with_options(false, run_stop_on_first_out);
                if let Some(winner) = run.previous_winner() {
                    let mut order = vec![winner];
                    order.extend(all_seats_for_test().into_iter().filter(|s| *s != winner));
                    let cards_left = if run_stop_on_first_out {
                        let mut left = [0; SEATS as usize];
                        for (place, seat) in order.iter().enumerate().skip(1) {
                            left[(seat.0 - 1) as usize] = place as u8 + 2;
                        }
                        left
                    } else {
                        let mut left = [0; SEATS as usize];
                        left[(order[3].0 - 1) as usize] = 4;
                        left
                    };
                    dealing.results = vec![HandResult {
                        finish_order: order,
                        cards_left,
                    }];
                    dealing.hand_number = 2;
                }
                dealing.start_hand(&mut entropy).expect("deal a hand")
            };
            let (state, cards) = play_hand(&dealt.transition.state, &dealt.transition.cards);
            let before = run.clone();
            assert_eq!(
                run.finish_hand(&state, &cards),
                Err(BigTwoError::HandIncomplete),
                "run {before:?}"
            );
            assert_eq!(run, before);
        }
        // Genuine recorded results of the run's own ending still deal.
        for (result, run_stop_on_first_out) in [(standard, false), (stop_on_first_out, true)] {
            let run = BigTwoRun {
                results: vec![result],
                hand_number: 2,
                three_diamonds_every_hand: false,
                stop_on_first_out: run_stop_on_first_out,
                folded_hands: Vec::new(),
            };
            let mut entropy = DeterministicEntropy::new(30);
            run.start_hand(&mut entropy)
                .expect("genuine recorded result deals");
        }
    }

    #[test]
    fn run_whose_results_disagree_with_its_folded_hands_is_disowned() {
        // `results` and `hand_number` are public, so a run that folded
        // a hand can have its recorded results replaced, truncated, or
        // extended afterwards. The folded hands are the run's own
        // record of what it dealt: recorded results that no longer
        // match them name hands this run never folded, so they count
        // no win, name no previous winner or leader, and neither deal
        // nor fold the next hand — as with numbering that disagrees
        // with the results. A restored run carries no folded hands
        // and is taken at its recorded results, as before.
        let mut entropy = DeterministicEntropy::new(31);
        let mut folded = BigTwoRun::new();
        let dealt = folded.start_hand(&mut entropy).expect("first hand");
        let (state, cards) = play_hand(&dealt.transition.state, &dealt.transition.cards);
        let result = folded.finish_hand(&state, &cards).expect("fold hand 1");
        let winner = result.winner().expect("a winner");
        // A genuine standard-ending result won by a different seat.
        let other = all_seats_for_test()
            .into_iter()
            .find(|seat| *seat != winner)
            .expect("another seat");
        let mut order = vec![other];
        order.extend(all_seats_for_test().into_iter().filter(|s| *s != other));
        let mut cards_left = [0; SEATS as usize];
        cards_left[(order[3].0 - 1) as usize] = 4;
        let foreign_result = HandResult {
            finish_order: order,
            cards_left,
        };

        for (results, hand_number) in [
            // Replaced: the recorded winner never won a folded hand.
            (vec![foreign_result.clone()], 2),
            // Truncated: the run is rewound past a hand it folded.
            (Vec::new(), 1),
            // Extended: a hand the run never folded is recorded.
            (vec![result.clone(), foreign_result.clone()], 3),
        ] {
            let mut run = folded.clone();
            run.results = results;
            run.hand_number = hand_number;
            assert_eq!(run.previous_winner(), None, "run {run:?}");
            assert_eq!(run.standings(), [0; 4], "run {run:?}");
            assert_eq!(
                run.next_config().opening,
                OpeningRule::ThreeOfDiamonds,
                "run {run:?}"
            );
            let mut entropy = DeterministicEntropy::new(31);
            assert_eq!(
                run.start_hand(&mut entropy).map(|_| ()),
                Err(BigTwoError::HandIncomplete),
                "run {run:?}"
            );
            // A completed hand matching the next opening still must not
            // fold on top of results the folded hands disown. Deal it
            // from a fresh run: every disowned run above opens with 3♦.
            let dealt = {
                let mut entropy = DeterministicEntropy::new(31);
                BigTwoRun::new()
                    .start_hand(&mut entropy)
                    .expect("deal a hand")
            };
            let (state, cards) = play_hand(&dealt.transition.state, &dealt.transition.cards);
            let before = run.clone();
            assert_eq!(
                run.finish_hand(&state, &cards),
                Err(BigTwoError::HandIncomplete),
                "run {before:?}"
            );
            assert_eq!(run, before);
        }
        // The unmutated run still counts, leads, and deals.
        assert_eq!(folded.previous_winner(), Some(winner));
        assert_eq!(folded.standings()[(winner.0 - 1) as usize], 1);
        assert_eq!(
            folded.next_config().opening,
            OpeningRule::PreviousWinnerLeads(winner)
        );
        let mut entropy = DeterministicEntropy::new(31);
        folded.start_hand(&mut entropy).expect("folded run deals");
        // A restored run with the same recorded result but no folded
        // hands is still taken at its word.
        let restored = BigTwoRun {
            results: vec![foreign_result],
            hand_number: 2,
            three_diamonds_every_hand: false,
            stop_on_first_out: false,
            folded_hands: Vec::new(),
        };
        assert_eq!(restored.previous_winner(), Some(other));
        assert_eq!(restored.standings()[(other.0 - 1) as usize], 1);
    }
}
