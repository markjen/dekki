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
    hand_result, is_seat, seat_index, tally_wins,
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
    /// The recorded results that predated the first hand folded into
    /// this run — the restored prefix a hand-built or restored run
    /// was taken at its word for. `None` until a hand folds; set by
    /// the first [`Self::finish_hand`] to the recorded results at
    /// that moment, so the folded hands are checked against the
    /// recorded suffix after the prefix and the prefix itself is
    /// checked exactly (see [`Self::folded_history_is_consistent`]).
    /// Without it, folding the next hand of a restored run would
    /// disown the whole run, since the folded count trails the
    /// recorded count by exactly that prefix; with only its length
    /// remembered, replacing a prefix result afterwards would
    /// silently rewrite standings the run already counted.
    restored_prefix: Option<Vec<HandResult>>,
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
            restored_prefix: None,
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
            restored_prefix: None,
        }
    }

    /// The previous hand's winner, if any hand has completed. Any
    /// recorded result that is not genuine under either ending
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

    /// The previous hand's winner, strictly validated: the
    /// outer `Option` says whether this run's history can be
    /// trusted at all, and the inner one is exactly
    /// [`Self::previous_winner`]. That helper reports `None`
    /// both for a fresh run, where no hand has completed,
    /// and for a run whose numbering disagrees with its
    /// results, that carries a recorded result not genuine
    /// under either ending, or whose recorded results
    /// disagree with the hands it folded, so a caller
    /// rendering or persisting who leads next cannot tell
    /// "no hands yet" from "this history cannot be
    /// trusted". Like [`Self::validated_standings`], this
    /// reports no answer at all (outer `None`) for such a
    /// disowned run; a fresh run reports `Some(None)`, and
    /// a genuine run with completed hands reports
    /// `Some(Some(seat))` for the last recorded hand's
    /// winner, genuine under either ending.
    #[must_use]
    pub fn validated_previous_winner(&self) -> Option<Option<Seat>> {
        self.completed_hands()?;
        Some(self.previous_winner())
    }

    /// The config for the next hand: when `three_diamonds_every_hand` is
    /// false (official default), 3♦ opens hand 1 and the previous hand's
    /// 1st-place finisher leads every later hand with any legal combination;
    /// when `three_diamonds_every_hand` is true, 3♦ opens every hand. A
    /// run still numbered hand 1 opens with 3♦ even if it carries results
    /// a hand-built or restored run should not have yet, as does a run
    /// whose numbering disagrees with its results, that carries a
    /// recorded result not genuine under either ending, or whose recorded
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

    /// The config for the next hand, strictly validated:
    /// exactly [`Self::next_config`], or no config at all.
    /// That helper always answers, falling back to a 3♦
    /// opening when the run's numbering disagrees with its
    /// results, a recorded result is not genuine under
    /// either ending, or the recorded results disagree
    /// with the hands it folded, so its answer for a
    /// disowned run is indistinguishable from hand 1's —
    /// a caller rendering or persisting who leads next
    /// cannot tell "first hand" from "this history cannot
    /// be trusted", and dealing from it would open a hand
    /// [`Self::start_hand`] refuses to deal. Like
    /// [`Self::validated_previous_winner`], this reports
    /// no config for such a disowned run; a fresh run
    /// reports its hand-1 config, a genuine run the
    /// previous winner's lead (or 3♦ under
    /// `three_diamonds_every_hand`), with the run's
    /// variant options carried through unchanged.
    #[must_use]
    pub fn validated_next_config(&self) -> Option<BigTwoConfig> {
        self.completed_hands()?;
        Some(self.next_config())
    }

    /// Run standings: hand wins per seat, in seat order. Only
    /// recorded results genuine under either ending count (see
    /// [`Self::recorded_results_are_genuine`]); a result no legal
    /// hand could produce under either ending is not a hand this
    /// run dealt, but a result of the other ending is — the ending
    /// may be toggled between hands (#550). A run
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
            .filter(|result| Self::result_is_genuine(result))
            .cloned()
            .collect();
        tally_wins(&genuine)
    }

    /// How many hands `seat` has won in this run: exactly the
    /// `seat` entry of [`Self::standings`], with the same
    /// validation — only genuine recorded results count, and a
    /// numbering- or folded-history-inconsistent run counts zero
    /// for every seat. Indexing `standings()` by `seat.0 - 1`
    /// unchecked panics for a seat that does not exist; like
    /// [`HandResult::cards_left_for`], a `seat` that is not one
    /// of the four seats has no win count.
    #[must_use]
    pub fn wins_for(&self, seat: Seat) -> Option<u32> {
        if !is_seat(seat) {
            return None;
        }
        Some(self.standings()[seat_index(seat)])
    }

    /// Run standings, strictly validated: hand wins per seat, in
    /// seat order, or no standings at all. [`Self::standings`]
    /// filters a recorded result not genuine under either ending
    /// out of the tally and reports `[0; 4]` for a run whose
    /// numbering or folded history disowns its results, so its
    /// answer for a disowned run is indistinguishable from a
    /// fresh run's — a caller rendering or persisting the
    /// standings cannot tell "no hands yet" from "this history
    /// cannot be trusted". Like [`Self::completed_hands`], this
    /// reports no standings when the numbering disagrees with
    /// the results, when any recorded result is not genuine
    /// under either ending, or when the recorded results
    /// disagree with the hands this run folded; a fresh run
    /// reports `Some([0; 4])`, and a genuine run's standings
    /// are exactly [`Self::standings`] (every recorded result
    /// counts, so the entries sum to
    /// [`Self::completed_hands`]).
    #[must_use]
    pub fn validated_standings(&self) -> Option<[u32; SEATS as usize]> {
        self.completed_hands()?;
        Some(self.standings())
    }

    /// How many hands `seat` has won in this run, strictly
    /// validated: exactly the `seat` entry of
    /// [`Self::validated_standings`], or no count at all.
    /// [`Self::wins_for`] filters a recorded result not
    /// genuine under either ending out of the tally and
    /// reports `Some(0)` for a run whose numbering or folded
    /// history disowns its results, so its answer for a
    /// disowned run is indistinguishable from a fresh run's
    /// — a caller rendering or persisting one seat's wins
    /// cannot tell "no wins yet" from "this history cannot
    /// be trusted". Like [`Self::validated_standings`], this
    /// reports no count when the numbering disagrees with
    /// the results, when any recorded result is not genuine
    /// under either ending, or when the recorded results
    /// disagree with the hands this run folded; a fresh run
    /// reports `Some(0)` for every seat, and a genuine run's
    /// count is exactly [`Self::wins_for`]. Like
    /// [`Self::wins_for`], a `seat` that is not one of the
    /// four seats has no win count.
    #[must_use]
    pub fn validated_wins_for(&self, seat: Seat) -> Option<u32> {
        if !is_seat(seat) {
            return None;
        }
        Some(self.validated_standings()?[seat_index(seat)])
    }

    /// The recorded result of 1-based hand `hand`: hand 1 is the
    /// first completed hand, and the last recorded hand is
    /// `hand_number - 1`. The fields are public, so indexing
    /// `results` by `hand - 1` unchecked panics for hand 0 or a
    /// hand past the recorded ones and labels hands from a
    /// hand-built or restored run no sequence of dealt hands
    /// could produce. Like [`Self::previous_winner`], a run
    /// whose numbering disagrees with its results, that carries
    /// a recorded result not genuine under either ending, or
    /// whose recorded results disagree with the hands it folded
    /// reports no result for any hand: its numbering counts a
    /// hand this run never dealt, so even a genuine result
    /// cannot be trusted to be the hand its position names. A
    /// `hand` outside the recorded range likewise has no
    /// result.
    #[must_use]
    pub fn result_for_hand(&self, hand: u32) -> Option<&HandResult> {
        if !self.numbering_is_consistent()
            || !self.recorded_results_are_genuine()
            || !self.folded_history_is_consistent()
        {
            return None;
        }
        let index = usize::try_from(hand.checked_sub(1)?).ok()?;
        self.results.get(index)
    }

    /// The recorded result of 1-based hand `hand`, strictly
    /// validated: the outer `Option` says whether this
    /// run's history can be trusted at all, and the inner
    /// one is exactly [`Self::result_for_hand`]. That
    /// helper reports `None` both for a `hand` outside the
    /// recorded range of a genuine run — hand 1 of a fresh
    /// run included — and for a run whose numbering
    /// disagrees with its results, that carries a recorded
    /// result not genuine under either ending, or whose
    /// recorded results disagree with the hands it folded,
    /// so a caller rendering or persisting a hand's result
    /// cannot tell "no such hand yet" from "this history
    /// cannot be trusted". Like
    /// [`Self::validated_previous_winner`], this reports no
    /// answer at all (outer `None`) for such a disowned
    /// run; a genuine run reports `Some(Some(result))` for
    /// a recorded hand, genuine under either ending, and
    /// `Some(None)` for a `hand` outside the recorded
    /// range.
    #[must_use]
    pub fn validated_result_for_hand(&self, hand: u32) -> Option<Option<&HandResult>> {
        self.completed_hands()?;
        Some(self.result_for_hand(hand))
    }

    /// How many hands this run has completed: the trustworthy
    /// bound for iterating the recorded hands, so hands
    /// `1..=completed_hands` are exactly the hands
    /// [`Self::result_for_hand`] names. The fields are public,
    /// so neither `results.len()` nor `hand_number - 1` can be
    /// trusted unchecked: a hand-built or restored run can
    /// carry results no sequence of dealt hands could produce,
    /// or numbering that disagrees with them. Like
    /// [`Self::result_for_hand`], a run whose numbering
    /// disagrees with its results, that carries a recorded
    /// result not genuine under either ending, or whose
    /// recorded results disagree with the hands it folded
    /// reports no count at all rather than a count of hands it
    /// never dealt. A fresh run has completed no hands.
    #[must_use]
    pub fn completed_hands(&self) -> Option<u32> {
        if !self.numbering_is_consistent()
            || !self.recorded_results_are_genuine()
            || !self.folded_history_is_consistent()
        {
            return None;
        }
        u32::try_from(self.results.len()).ok()
    }

    /// The 1-based number of the next hand to play: one past
    /// [`Self::completed_hands`], so a fresh run's next hand is
    /// hand 1. The fields are public, so `hand_number` cannot
    /// be trusted unchecked: a hand-built or restored run can
    /// carry 0, a skipped number, or `u32::MAX`, or numbering
    /// its recorded or folded history disowns. Like
    /// [`Self::completed_hands`], such a run reports no next
    /// hand at all rather than a number no sequence of dealt
    /// hands could reach. A run that does report a completed
    /// count is bounded by its consistent numbering
    /// (`hand_number == results.len() + 1` fits in a `u32`), so
    /// the count is at most `u32::MAX - 1` and adding one
    /// cannot overflow; the checked add keeps that a refusal
    /// rather than a wrap if the bound ever changes.
    #[must_use]
    pub fn next_hand_number(&self) -> Option<u32> {
        self.completed_hands()?.checked_add(1)
    }

    /// The winner of 1-based recorded hand `hand`: the 1st-place
    /// finisher [`Self::result_for_hand`] names for that hand, so
    /// the winner of the last recorded hand is
    /// [`Self::previous_winner`]. The fields are public, so
    /// indexing `results` by `hand - 1` and taking its
    /// `finish_order`'s first entry unchecked panics for hand 0,
    /// a hand past the recorded ones, or an empty finish order,
    /// and labels hands from a hand-built or restored run no
    /// sequence of dealt hands could produce. Like
    /// [`Self::result_for_hand`], a run whose numbering
    /// disagrees with its results, that carries a recorded
    /// result not genuine under either ending, or whose recorded
    /// results disagree with the hands it folded reports no
    /// winner for any hand, and a `hand` outside the recorded
    /// range likewise has no winner.
    #[must_use]
    pub fn winner_for_hand(&self, hand: u32) -> Option<Seat> {
        self.result_for_hand(hand).and_then(HandResult::winner)
    }

    /// The winner of 1-based recorded hand `hand`, strictly
    /// validated: the outer `Option` says whether this
    /// run's history can be trusted at all, and the inner
    /// one is exactly [`Self::winner_for_hand`]. That
    /// helper reports `None` both for a `hand` outside the
    /// recorded range of a genuine run — hand 1 of a fresh
    /// run included — and for a run whose numbering
    /// disagrees with its results, that carries a recorded
    /// result not genuine under either ending, or whose
    /// recorded results disagree with the hands it folded,
    /// so a caller rendering or persisting a hand's winner
    /// cannot tell "no such hand yet" from "this history
    /// cannot be trusted". Like
    /// [`Self::validated_result_for_hand`], this reports no
    /// answer at all (outer `None`) for such a disowned
    /// run; a genuine run reports `Some(Some(seat))` for a
    /// recorded hand, genuine under either ending, and
    /// `Some(None)` for a `hand` outside the recorded
    /// range. The winner of the last recorded hand is
    /// [`Self::validated_previous_winner`].
    #[must_use]
    pub fn validated_winner_for_hand(&self, hand: u32) -> Option<Option<Seat>> {
        self.completed_hands()?;
        Some(self.winner_for_hand(hand))
    }

    /// The seat that finished in 1-based `position` of 1-based
    /// recorded hand `hand`: position 1 is the hand's winner
    /// (see [`Self::winner_for_hand`]), position 4 the last
    /// seat. The fields are public, so indexing `results` by
    /// `hand - 1` and its `finish_order` by `position - 1`
    /// unchecked panics for hand 0, a hand past the recorded
    /// ones, position 0, or a short finish order, and labels
    /// places from a hand-built or restored run no sequence of
    /// dealt hands could produce. Like
    /// [`Self::result_for_hand`], a run whose numbering
    /// disagrees with its results, that carries a recorded
    /// result not genuine under either ending, or whose
    /// recorded results disagree with the hands it folded
    /// reports no finisher for any hand or position, and a
    /// `hand` outside the recorded range or a `position`
    /// outside 1..=4 likewise has no finisher.
    #[must_use]
    pub fn finisher_for_hand(&self, hand: u32, position: u8) -> Option<Seat> {
        self.result_for_hand(hand)
            .and_then(|result| result.finisher_at(position))
    }

    /// The seat that finished in 1-based `position` of 1-based
    /// recorded hand `hand`, strictly validated: the outer
    /// `Option` says whether this run's history can be
    /// trusted at all, and the inner one is exactly
    /// [`Self::finisher_for_hand`]. That helper reports
    /// `None` both for a `hand` outside the recorded range
    /// or a `position` outside 1..=4 of a genuine run —
    /// hand 1 of a fresh run included — and for a run whose
    /// numbering disagrees with its results, that carries a
    /// recorded result not genuine under either ending, or
    /// whose recorded results disagree with the hands it
    /// folded, so a caller rendering or persisting a hand's
    /// places cannot tell "no such hand or place yet" from
    /// "this history cannot be trusted". Like
    /// [`Self::validated_winner_for_hand`], this reports no
    /// answer at all (outer `None`) for such a disowned
    /// run; a genuine run reports `Some(Some(seat))` for a
    /// recorded hand and position, genuine under either
    /// ending, and `Some(None)` for a `hand` outside the
    /// recorded range or a `position` outside 1..=4.
    /// Position 1 is [`Self::validated_winner_for_hand`].
    #[must_use]
    pub fn validated_finisher_for_hand(&self, hand: u32, position: u8) -> Option<Option<Seat>> {
        self.completed_hands()?;
        Some(self.finisher_for_hand(hand, position))
    }

    /// The 1-based finishing position of `seat` in 1-based
    /// recorded hand `hand`: position 1 is the hand's winner
    /// (see [`Self::winner_for_hand`]), position 4 the last
    /// seat. The inverse of [`Self::finisher_for_hand`]. The
    /// fields are public, so searching `results` by `hand - 1`
    /// and its `finish_order` for `seat` unchecked panics for
    /// hand 0 or a hand past the recorded ones, and labels
    /// places from a hand-built or restored run no sequence of
    /// dealt hands could produce. Like
    /// [`Self::result_for_hand`], a run whose numbering
    /// disagrees with its results, that carries a recorded
    /// result not genuine under either ending, or whose
    /// recorded results disagree with the hands it folded
    /// reports no position for any hand or seat, and a `hand`
    /// outside the recorded range or a `seat` that is not one
    /// of the four seats likewise has no position.
    #[must_use]
    pub fn position_for_hand(&self, hand: u32, seat: Seat) -> Option<u8> {
        self.result_for_hand(hand)
            .and_then(|result| result.position(seat))
    }

    /// The 1-based finishing position of `seat` in 1-based
    /// recorded hand `hand`, strictly validated: the outer
    /// `Option` says whether this run's history can be
    /// trusted at all, and the inner one is exactly
    /// [`Self::position_for_hand`]. That helper reports
    /// `None` both for a `hand` outside the recorded range
    /// or a `seat` that is not one of the four seats of a
    /// genuine run — hand 1 of a fresh run included — and
    /// for a run whose numbering disagrees with its
    /// results, that carries a recorded result not genuine
    /// under either ending, or whose recorded results
    /// disagree with the hands it folded, so a caller
    /// rendering or persisting a hand's places cannot tell
    /// "no such hand or seat yet" from "this history cannot
    /// be trusted". Like
    /// [`Self::validated_finisher_for_hand`], this reports
    /// no answer at all (outer `None`) for such a disowned
    /// run; a genuine run reports `Some(Some(position))`
    /// for a recorded hand and seat, genuine under either
    /// ending, and `Some(None)` for a `hand` outside the
    /// recorded range or a `seat` that is not one of the
    /// four seats. The inverse of
    /// [`Self::validated_finisher_for_hand`]; the winner's
    /// position is 1.
    #[must_use]
    pub fn validated_position_for_hand(&self, hand: u32, seat: Seat) -> Option<Option<u8>> {
        self.completed_hands()?;
        Some(self.position_for_hand(hand, seat))
    }

    /// How many cards `seat` still held when 1-based recorded
    /// hand `hand` ended: 0 for the hand's winner (see
    /// [`Self::winner_for_hand`]). The fields are public, so
    /// indexing `results` by `hand - 1` and its `cards_left`
    /// by `seat.0 - 1` unchecked panics for hand 0, a hand
    /// past the recorded ones, or a seat that does not exist,
    /// and labels counts from a hand-built or restored run no
    /// sequence of dealt hands could produce. Like
    /// [`Self::result_for_hand`], a run whose numbering
    /// disagrees with its results, that carries a recorded
    /// result not genuine under either ending, or whose
    /// recorded results disagree with the hands it folded
    /// reports no count for any hand or seat, and a `hand`
    /// outside the recorded range or a `seat` that is not one
    /// of the four seats likewise has no count.
    #[must_use]
    pub fn cards_left_for_hand(&self, hand: u32, seat: Seat) -> Option<u8> {
        self.result_for_hand(hand)
            .and_then(|result| result.cards_left_for(seat))
    }

    /// How many cards `seat` still held when 1-based
    /// recorded hand `hand` ended, strictly validated:
    /// the outer `Option` says whether this run's history
    /// can be trusted at all, and the inner one is exactly
    /// [`Self::cards_left_for_hand`]. That helper reports
    /// `None` both for a `hand` outside the recorded range
    /// or a `seat` that is not one of the four seats of a
    /// genuine run — hand 1 of a fresh run included — and
    /// for a run whose numbering disagrees with its
    /// results, that carries a recorded result not genuine
    /// under either ending, or whose recorded results
    /// disagree with the hands it folded, so a caller
    /// rendering or persisting a hand's counts cannot tell
    /// "no such hand or seat yet" from "this history cannot
    /// be trusted". Like
    /// [`Self::validated_position_for_hand`], this reports
    /// no answer at all (outer `None`) for such a disowned
    /// run; a genuine run reports `Some(Some(count))` for
    /// a recorded hand and seat, genuine under either
    /// ending, and `Some(None)` for a `hand` outside the
    /// recorded range or a `seat` that is not one of the
    /// four seats. The winner's count is 0.
    #[must_use]
    pub fn validated_cards_left_for_hand(&self, hand: u32, seat: Seat) -> Option<Option<u8>> {
        self.completed_hands()?;
        Some(self.cards_left_for_hand(hand, seat))
    }

    /// The full finishing order of 1-based recorded hand
    /// `hand`, winner first: entry 0 is the hand's winner
    /// (see [`Self::winner_for_hand`]) and entry 3 the last
    /// seat, so the order is exactly
    /// [`Self::finisher_for_hand`] at positions 1..=4. The
    /// fields are public, so copying `results[hand - 1]`'s
    /// `finish_order` unchecked panics for hand 0 or a hand
    /// past the recorded ones and labels places from a
    /// hand-built or restored run no sequence of dealt hands
    /// could produce — a short, duplicated, or non-seat order
    /// included. Like [`Self::result_for_hand`], a run whose
    /// numbering disagrees with its results, that carries a
    /// recorded result not genuine under either ending, or
    /// whose recorded results disagree with the hands it
    /// folded reports no order for any hand, and a `hand`
    /// outside the recorded range likewise has no order.
    #[must_use]
    pub fn finish_order_for_hand(&self, hand: u32) -> Option<[Seat; SEATS as usize]> {
        let result = self.result_for_hand(hand)?;
        Some([
            result.finisher_at(1)?,
            result.finisher_at(2)?,
            result.finisher_at(3)?,
            result.finisher_at(4)?,
        ])
    }

    /// The full finishing order of 1-based recorded hand
    /// `hand`, winner first, strictly validated: the outer
    /// `Option` says whether this run's history can be
    /// trusted at all, and the inner one is exactly
    /// [`Self::finish_order_for_hand`]. That helper reports
    /// `None` both for a `hand` outside the recorded range
    /// of a genuine run — hand 1 of a fresh run included —
    /// and for a run whose numbering disagrees with its
    /// results, that carries a recorded result not genuine
    /// under either ending, or whose recorded results
    /// disagree with the hands it folded, so a caller
    /// rendering or persisting a hand's order cannot tell
    /// "no such hand yet" from "this history cannot be
    /// trusted". Like
    /// [`Self::validated_cards_left_for_hand`], this
    /// reports no answer at all (outer `None`) for such a
    /// disowned run; a genuine run reports
    /// `Some(Some(order))` for a recorded hand, genuine
    /// under either ending, and `Some(None)` for a `hand`
    /// outside the recorded range. Entry 0 is the winner
    /// and entry 3 the last seat.
    #[must_use]
    pub fn validated_finish_order_for_hand(
        &self,
        hand: u32,
    ) -> Option<Option<[Seat; SEATS as usize]>> {
        self.completed_hands()?;
        Some(self.finish_order_for_hand(hand))
    }

    /// How many cards each seat still held when 1-based
    /// recorded hand `hand` ended, in seat order: entry 0 is
    /// seat 1's count and entry 3 seat 4's, so the array is
    /// exactly [`Self::cards_left_for_hand`] at seats 1..=4
    /// and the winner's entry (see
    /// [`Self::winner_for_hand`]) is 0. The fields are
    /// public, so copying `results[hand - 1]`'s `cards_left`
    /// unchecked panics for hand 0 or a hand past the
    /// recorded ones and labels counts from a hand-built or
    /// restored run no sequence of dealt hands could
    /// produce. Like [`Self::result_for_hand`], a run whose
    /// numbering disagrees with its results, that carries a
    /// recorded result not genuine under either ending, or
    /// whose recorded results disagree with the hands it
    /// folded reports no counts for any hand, and a `hand`
    /// outside the recorded range likewise has no counts.
    #[must_use]
    pub fn cards_left_by_seat_for_hand(&self, hand: u32) -> Option<[u8; SEATS as usize]> {
        let result = self.result_for_hand(hand)?;
        Some([
            result.cards_left_for(Seat(1))?,
            result.cards_left_for(Seat(2))?,
            result.cards_left_for(Seat(3))?,
            result.cards_left_for(Seat(4))?,
        ])
    }

    /// How many cards each seat still held when 1-based
    /// recorded hand `hand` ended, in seat order, strictly
    /// validated: the outer `Option` says whether this
    /// run's history can be trusted at all, and the inner
    /// one is exactly
    /// [`Self::cards_left_by_seat_for_hand`]. That helper
    /// reports `None` both for a `hand` outside the
    /// recorded range of a genuine run — hand 1 of a fresh
    /// run included — and for a run whose numbering
    /// disagrees with its results, that carries a recorded
    /// result not genuine under either ending, or whose
    /// recorded results disagree with the hands it folded,
    /// so a caller rendering or persisting a hand's counts
    /// cannot tell "no such hand yet" from "this history
    /// cannot be trusted". Like
    /// [`Self::validated_finish_order_for_hand`], this
    /// reports no answer at all (outer `None`) for such a
    /// disowned run; a genuine run reports
    /// `Some(Some(counts))` for a recorded hand, genuine
    /// under either ending, and `Some(None)` for a `hand`
    /// outside the recorded range. Entry 0 is seat 1's
    /// count, entry 3 seat 4's, and the winner's entry
    /// is 0.
    #[must_use]
    pub fn validated_cards_left_by_seat_for_hand(
        &self,
        hand: u32,
    ) -> Option<Option<[u8; SEATS as usize]>> {
        self.completed_hands()?;
        Some(self.cards_left_by_seat_for_hand(hand))
    }

    /// The 1-based finishing position of each seat in 1-based
    /// recorded hand `hand`, in seat order: entry 0 is seat
    /// 1's position and entry 3 seat 4's, so the array is
    /// exactly [`Self::position_for_hand`] at seats 1..=4,
    /// the inverse of [`Self::finish_order_for_hand`], and
    /// the winner's entry (see [`Self::winner_for_hand`])
    /// is 1. The fields are public, so deriving the array
    /// from `results[hand - 1]`'s `finish_order` unchecked
    /// panics for hand 0 or a hand past the recorded ones
    /// and labels places from a hand-built or restored run
    /// no sequence of dealt hands could produce — a short,
    /// duplicated, or non-seat order included. Like
    /// [`Self::result_for_hand`], a run whose numbering
    /// disagrees with its results, that carries a recorded
    /// result not genuine under either ending, or whose
    /// recorded results disagree with the hands it folded
    /// reports no positions for any hand, and a `hand`
    /// outside the recorded range likewise has no
    /// positions.
    #[must_use]
    pub fn positions_by_seat_for_hand(&self, hand: u32) -> Option<[u8; SEATS as usize]> {
        let result = self.result_for_hand(hand)?;
        Some([
            result.position(Seat(1))?,
            result.position(Seat(2))?,
            result.position(Seat(3))?,
            result.position(Seat(4))?,
        ])
    }

    /// The 1-based finishing position of each seat in 1-based
    /// recorded hand `hand`, in seat order, strictly
    /// validated: the outer `Option` says whether this
    /// run's history can be trusted at all, and the inner
    /// one is exactly
    /// [`Self::positions_by_seat_for_hand`]. That helper
    /// reports `None` both for a `hand` outside the
    /// recorded range of a genuine run — hand 1 of a fresh
    /// run included — and for a run whose numbering
    /// disagrees with its results, that carries a recorded
    /// result not genuine under either ending, or whose
    /// recorded results disagree with the hands it folded,
    /// so a caller rendering or persisting a hand's places
    /// cannot tell "no such hand yet" from "this history
    /// cannot be trusted". Like
    /// [`Self::validated_cards_left_by_seat_for_hand`],
    /// this reports no answer at all (outer `None`) for
    /// such a disowned run; a genuine run reports
    /// `Some(Some(positions))` for a recorded hand, genuine
    /// under either ending, and `Some(None)` for a `hand`
    /// outside the recorded range. Entry 0 is seat 1's
    /// position, entry 3 seat 4's, the entries are a
    /// permutation of 1..=4 inverse to
    /// [`Self::validated_finish_order_for_hand`], and the
    /// winner's entry is 1.
    #[must_use]
    pub fn validated_positions_by_seat_for_hand(
        &self,
        hand: u32,
    ) -> Option<Option<[u8; SEATS as usize]>> {
        self.completed_hands()?;
        Some(self.positions_by_seat_for_hand(hand))
    }

    /// How many cards the finisher in each position of
    /// 1-based recorded hand `hand` still held when the
    /// hand ended, in finishing order: entry 0 is the
    /// winner's count (see [`Self::winner_for_hand`]) and
    /// is 0, entry 3 the last seat's, so the array is
    /// exactly [`Self::cards_left_for_hand`] at
    /// [`Self::finish_order_for_hand`]'s seats — the
    /// by-position companion to
    /// [`Self::cards_left_by_seat_for_hand`]. The fields
    /// are public, so deriving the array from
    /// `results[hand - 1]`'s `finish_order` and
    /// `cards_left` unchecked panics for hand 0 or a hand
    /// past the recorded ones and labels counts from a
    /// hand-built or restored run no sequence of dealt
    /// hands could produce — a short, duplicated, or
    /// non-seat order included. Like
    /// [`Self::result_for_hand`], a run whose numbering
    /// disagrees with its results, that carries a recorded
    /// result not genuine under either ending, or whose
    /// recorded results disagree with the hands it folded
    /// reports no counts for any hand, and a `hand`
    /// outside the recorded range likewise has no counts.
    #[must_use]
    pub fn cards_left_by_position_for_hand(&self, hand: u32) -> Option<[u8; SEATS as usize]> {
        let result = self.result_for_hand(hand)?;
        Some([
            result.cards_left_for(result.finisher_at(1)?)?,
            result.cards_left_for(result.finisher_at(2)?)?,
            result.cards_left_for(result.finisher_at(3)?)?,
            result.cards_left_for(result.finisher_at(4)?)?,
        ])
    }

    /// How many cards the finisher in each position of
    /// 1-based recorded hand `hand` still held when the
    /// hand ended, in finishing order, strictly
    /// validated: the outer `Option` says whether this
    /// run's history can be trusted at all, and the inner
    /// one is exactly
    /// [`Self::cards_left_by_position_for_hand`]. That
    /// helper reports `None` both for a `hand` outside
    /// the recorded range of a genuine run — hand 1 of a
    /// fresh run included — and for a run whose numbering
    /// disagrees with its results, that carries a recorded
    /// result not genuine under either ending, or whose
    /// recorded results disagree with the hands it folded,
    /// so a caller rendering or persisting a hand's counts
    /// cannot tell "no such hand yet" from "this history
    /// cannot be trusted". Like
    /// [`Self::validated_positions_by_seat_for_hand`],
    /// this reports no answer at all (outer `None`) for
    /// such a disowned run; a genuine run reports
    /// `Some(Some(counts))` for a recorded hand, genuine
    /// under either ending, and `Some(None)` for a `hand`
    /// outside the recorded range. Entry 0 is the
    /// winner's count and is 0, entry 3 the last seat's,
    /// so the array is exactly
    /// [`Self::validated_cards_left_for_hand`] at
    /// [`Self::validated_finish_order_for_hand`]'s seats —
    /// the by-position companion to
    /// [`Self::validated_cards_left_by_seat_for_hand`].
    #[must_use]
    pub fn validated_cards_left_by_position_for_hand(
        &self,
        hand: u32,
    ) -> Option<Option<[u8; SEATS as usize]>> {
        self.completed_hands()?;
        Some(self.cards_left_by_position_for_hand(hand))
    }

    /// How many cards the finisher in 1-based `position` of
    /// 1-based recorded hand `hand` still held when the hand
    /// ended: 0 at position 1, the hand's winner (see
    /// [`Self::winner_for_hand`]), so the count is exactly
    /// [`Self::cards_left_for_hand`] at
    /// [`Self::finisher_for_hand`]'s seat — the scalar
    /// companion to
    /// [`Self::cards_left_by_position_for_hand`]. The fields
    /// are public, so indexing `results` by `hand - 1`, its
    /// `finish_order` by `position - 1`, and its `cards_left`
    /// by that seat unchecked panics for hand 0, a hand past
    /// the recorded ones, or position 0, and labels counts
    /// from a hand-built or restored run no sequence of dealt
    /// hands could produce. Like [`Self::result_for_hand`], a
    /// run whose numbering disagrees with its results, that
    /// carries a recorded result not genuine under either
    /// ending, or whose recorded results disagree with the
    /// hands it folded reports no count for any hand or
    /// position, and a `hand` outside the recorded range or a
    /// `position` outside 1..=4 likewise has no count.
    #[must_use]
    pub fn cards_left_at_position_for_hand(&self, hand: u32, position: u8) -> Option<u8> {
        let result = self.result_for_hand(hand)?;
        result.cards_left_for(result.finisher_at(position)?)
    }

    /// How many cards the finisher in 1-based `position` of
    /// 1-based recorded hand `hand` still held when the hand
    /// ended, strictly validated: the outer `Option` says
    /// whether this run's history can be trusted at all, and
    /// the inner one is exactly
    /// [`Self::cards_left_at_position_for_hand`]. That helper
    /// reports `None` both for a `hand` outside the recorded
    /// range or a `position` outside 1..=4 of a genuine run
    /// — hand 1 of a fresh run included — and for a run
    /// whose numbering disagrees with its results, that
    /// carries a recorded result not genuine under either
    /// ending, or whose recorded results disagree with the
    /// hands it folded, so a caller rendering or persisting
    /// a hand's counts cannot tell "no such hand or place
    /// yet" from "this history cannot be trusted". Like
    /// [`Self::validated_cards_left_by_position_for_hand`],
    /// this reports no answer at all (outer `None`) for such
    /// a disowned run; a genuine run reports
    /// `Some(Some(count))` for a recorded hand and position,
    /// genuine under either ending, and `Some(None)` for a
    /// `hand` outside the recorded range or a `position`
    /// outside 1..=4. Position 1's count is 0, and the count
    /// is exactly [`Self::validated_cards_left_for_hand`] at
    /// [`Self::validated_finisher_for_hand`]'s seat — the
    /// scalar companion to
    /// [`Self::validated_cards_left_by_position_for_hand`].
    #[must_use]
    pub fn validated_cards_left_at_position_for_hand(
        &self,
        hand: u32,
        position: u8,
    ) -> Option<Option<u8>> {
        self.completed_hands()?;
        Some(self.cards_left_at_position_for_hand(hand, position))
    }

    /// How many cards all four seats still held between them
    /// when 1-based recorded hand `hand` ended: the sum of
    /// [`Self::cards_left_by_seat_for_hand`], so the winner
    /// contributes 0 and the total is exactly the sum of
    /// [`Self::cards_left_by_position_for_hand`] too. The
    /// fields are public, so summing `results[hand - 1]`'s
    /// `cards_left` unchecked panics for hand 0 or a hand
    /// past the recorded ones, and labels a total from a
    /// hand-built or restored run no sequence of dealt hands
    /// could produce. Like [`Self::result_for_hand`], a run
    /// whose numbering disagrees with its results, that
    /// carries a recorded result not genuine under either
    /// ending, or whose recorded results disagree with the
    /// hands it folded reports no total for any hand, and a
    /// `hand` outside the recorded range likewise has no
    /// total.
    #[must_use]
    pub fn total_cards_left_for_hand(&self, hand: u32) -> Option<u16> {
        let counts = self.cards_left_by_seat_for_hand(hand)?;
        Some(counts.iter().map(|&count| u16::from(count)).sum())
    }

    /// How many cards all four seats still held between them
    /// when 1-based recorded hand `hand` ended, strictly
    /// validated: the outer `Option` says whether this run's
    /// history can be trusted at all, and the inner one is
    /// exactly [`Self::total_cards_left_for_hand`]. That
    /// helper reports `None` both for a `hand` outside the
    /// recorded range of a genuine run — hand 1 of a fresh
    /// run included — and for a run whose numbering
    /// disagrees with its results, that carries a recorded
    /// result not genuine under either ending, or whose
    /// recorded results disagree with the hands it folded,
    /// so a caller rendering or persisting a hand's total
    /// cannot tell "no such hand yet" from "this history
    /// cannot be trusted". Like
    /// [`Self::validated_cards_left_at_position_for_hand`],
    /// this reports no answer at all (outer `None`) for such
    /// a disowned run; a genuine run reports
    /// `Some(Some(total))` for a recorded hand, genuine
    /// under either ending, and `Some(None)` for a `hand`
    /// outside the recorded range. The total is exactly the
    /// sum of [`Self::validated_cards_left_by_seat_for_hand`]
    /// (and of [`Self::validated_cards_left_by_position_for_hand`]),
    /// the scalar companion to those arrays.
    #[must_use]
    pub fn validated_total_cards_left_for_hand(&self, hand: u32) -> Option<Option<u16>> {
        self.completed_hands()?;
        Some(self.total_cards_left_for_hand(hand))
    }

    /// The most cards any one seat still held when 1-based
    /// recorded hand `hand` ended: the maximum of
    /// [`Self::cards_left_by_seat_for_hand`], so it is
    /// exactly the maximum of
    /// [`Self::cards_left_by_position_for_hand`] too, and
    /// the winner's 0 never raises it. The fields are
    /// public, so taking the maximum of
    /// `results[hand - 1]`'s `cards_left` unchecked panics
    /// for hand 0 or a hand past the recorded ones, and
    /// labels a maximum from a hand-built or restored run
    /// no sequence of dealt hands could produce. Like
    /// [`Self::result_for_hand`], a run whose numbering
    /// disagrees with its results, that carries a recorded
    /// result not genuine under either ending, or whose
    /// recorded results disagree with the hands it folded
    /// reports no maximum for any hand, and a `hand`
    /// outside the recorded range likewise has no maximum.
    #[must_use]
    pub fn max_cards_left_for_hand(&self, hand: u32) -> Option<u8> {
        let counts = self.cards_left_by_seat_for_hand(hand)?;
        counts.into_iter().max()
    }

    /// The most cards any one seat still held when 1-based
    /// recorded hand `hand` ended, strictly validated: the
    /// outer `Option` says whether this run's history can
    /// be trusted at all, and the inner one is exactly
    /// [`Self::max_cards_left_for_hand`]. That helper
    /// reports `None` both for a `hand` outside the
    /// recorded range of a genuine run — hand 1 of a fresh
    /// run included — and for a run whose numbering
    /// disagrees with its results, that carries a recorded
    /// result not genuine under either ending, or whose
    /// recorded results disagree with the hands it folded,
    /// so a caller rendering or persisting a hand's maximum
    /// cannot tell "no such hand yet" from "this history
    /// cannot be trusted". Like
    /// [`Self::validated_total_cards_left_for_hand`], this
    /// reports no answer at all (outer `None`) for such a
    /// disowned run; a genuine run reports
    /// `Some(Some(maximum))` for a recorded hand, genuine
    /// under either ending, and `Some(None)` for a `hand`
    /// outside the recorded range. The maximum is exactly
    /// the maximum of
    /// [`Self::validated_cards_left_by_seat_for_hand`]
    /// (and of
    /// [`Self::validated_cards_left_by_position_for_hand`]),
    /// the scalar companion to those arrays alongside
    /// [`Self::validated_total_cards_left_for_hand`].
    #[must_use]
    pub fn validated_max_cards_left_for_hand(&self, hand: u32) -> Option<Option<u8>> {
        self.completed_hands()?;
        Some(self.max_cards_left_for_hand(hand))
    }

    /// The fewest cards any one seat still held when 1-based
    /// recorded hand `hand` ended: the minimum of
    /// [`Self::cards_left_by_seat_for_hand`], so it is
    /// exactly the minimum of
    /// [`Self::cards_left_by_position_for_hand`] too. The
    /// winner went out, so a genuine hand's minimum is the
    /// winner's 0 under either ending — the remaining
    /// seats' counts never lower it. The fields are public,
    /// so taking the minimum of `results[hand - 1]`'s
    /// `cards_left` unchecked panics for hand 0 or a hand
    /// past the recorded ones, and labels a minimum from a
    /// hand-built or restored run no sequence of dealt
    /// hands could produce. Like [`Self::result_for_hand`],
    /// a run whose numbering disagrees with its results,
    /// that carries a recorded result not genuine under
    /// either ending, or whose recorded results disagree
    /// with the hands it folded reports no minimum for any
    /// hand, and a `hand` outside the recorded range
    /// likewise has no minimum.
    #[must_use]
    pub fn min_cards_left_for_hand(&self, hand: u32) -> Option<u8> {
        let counts = self.cards_left_by_seat_for_hand(hand)?;
        counts.into_iter().min()
    }

    /// The fewest cards any one seat still held when 1-based
    /// recorded hand `hand` ended, strictly validated: the
    /// outer `Option` says whether this run's history can
    /// be trusted at all, and the inner one is exactly
    /// [`Self::min_cards_left_for_hand`]. That helper
    /// reports `None` both for a `hand` outside the
    /// recorded range of a genuine run — hand 1 of a fresh
    /// run included — and for a run whose numbering
    /// disagrees with its results, that carries a recorded
    /// result not genuine under either ending, or whose
    /// recorded results disagree with the hands it folded,
    /// so a caller rendering or persisting a hand's minimum
    /// cannot tell "no such hand yet" from "this history
    /// cannot be trusted". Like
    /// [`Self::validated_max_cards_left_for_hand`], this
    /// reports no answer at all (outer `None`) for such a
    /// disowned run; a genuine run reports
    /// `Some(Some(minimum))` for a recorded hand, genuine
    /// under either ending, and `Some(None)` for a `hand`
    /// outside the recorded range. The minimum is exactly
    /// the minimum of
    /// [`Self::validated_cards_left_by_seat_for_hand`]
    /// (and of
    /// [`Self::validated_cards_left_by_position_for_hand`]),
    /// the scalar companion to those arrays alongside
    /// [`Self::validated_total_cards_left_for_hand`] and
    /// [`Self::validated_max_cards_left_for_hand`].
    #[must_use]
    pub fn validated_min_cards_left_for_hand(&self, hand: u32) -> Option<Option<u8>> {
        self.completed_hands()?;
        Some(self.min_cards_left_for_hand(hand))
    }

    /// The spread between the most and fewest cards any one
    /// seat still held when 1-based recorded hand `hand`
    /// ended: the maximum of
    /// [`Self::cards_left_by_seat_for_hand`] minus its
    /// minimum, so it is exactly the spread of
    /// [`Self::cards_left_by_position_for_hand`] too, and
    /// exactly [`Self::max_cards_left_for_hand`] minus
    /// [`Self::min_cards_left_for_hand`]. The winner went
    /// out, so a genuine hand's minimum is the winner's 0
    /// under either ending and its range is its maximum.
    /// The fields are public, so taking the spread of
    /// `results[hand - 1]`'s `cards_left` unchecked panics
    /// for hand 0 or a hand past the recorded ones, and
    /// labels a range from a hand-built or restored run no
    /// sequence of dealt hands could produce. Like
    /// [`Self::result_for_hand`], a run whose numbering
    /// disagrees with its results, that carries a recorded
    /// result not genuine under either ending, or whose
    /// recorded results disagree with the hands it folded
    /// reports no range for any hand, and a `hand` outside
    /// the recorded range likewise has no range.
    #[must_use]
    pub fn range_cards_left_for_hand(&self, hand: u32) -> Option<u8> {
        let counts = self.cards_left_by_seat_for_hand(hand)?;
        let maximum = counts.into_iter().max()?;
        let minimum = counts.into_iter().min()?;
        maximum.checked_sub(minimum)
    }

    /// The spread between the most and fewest cards any one
    /// seat still held when 1-based recorded hand `hand`
    /// ended, strictly validated: the outer `Option` says
    /// whether this run's history can be trusted at all,
    /// and the inner one is exactly
    /// [`Self::range_cards_left_for_hand`]. That helper
    /// reports `None` both for a `hand` outside the
    /// recorded range of a genuine run — hand 1 of a fresh
    /// run included — and for a run whose numbering
    /// disagrees with its results, that carries a recorded
    /// result not genuine under either ending, or whose
    /// recorded results disagree with the hands it folded,
    /// so a caller rendering or persisting a hand's range
    /// cannot tell "no such hand yet" from "this history
    /// cannot be trusted". Like
    /// [`Self::validated_min_cards_left_for_hand`], this
    /// reports no answer at all (outer `None`) for such a
    /// disowned run; a genuine run reports
    /// `Some(Some(range))` for a recorded hand, genuine
    /// under either ending, and `Some(None)` for a `hand`
    /// outside the recorded range. The range is exactly
    /// [`Self::validated_max_cards_left_for_hand`] minus
    /// [`Self::validated_min_cards_left_for_hand`], the
    /// scalar companion to the by-seat and by-position
    /// arrays alongside
    /// [`Self::validated_total_cards_left_for_hand`].
    #[must_use]
    pub fn validated_range_cards_left_for_hand(&self, hand: u32) -> Option<Option<u8>> {
        self.completed_hands()?;
        Some(self.range_cards_left_for_hand(hand))
    }

    /// How many seats still held cards when 1-based recorded
    /// hand `hand` ended: the number of nonzero entries of
    /// [`Self::cards_left_by_seat_for_hand`], so it is
    /// exactly the number of nonzero entries of
    /// [`Self::cards_left_by_position_for_hand`] too. The
    /// winner went out, so a genuine hand's count is at
    /// least 1 (the last seat still holds cards) and at
    /// most `SEATS - 1`: exactly 1 under the standard
    /// ending, where every other seat also went out, and
    /// exactly `SEATS - 1` under stop-on-first-out, where
    /// no other seat did. The fields are public, so
    /// counting the nonzero entries of
    /// `results[hand - 1]`'s `cards_left` unchecked panics
    /// for hand 0 or a hand past the recorded ones, and
    /// labels a count from a hand-built or restored run no
    /// sequence of dealt hands could produce. Like
    /// [`Self::result_for_hand`], a run whose numbering
    /// disagrees with its results, that carries a recorded
    /// result not genuine under either ending, or whose
    /// recorded results disagree with the hands it folded
    /// reports no count for any hand, and a `hand` outside
    /// the recorded range likewise has no count.
    #[must_use]
    pub fn seats_with_cards_left_for_hand(&self, hand: u32) -> Option<u8> {
        let counts = self.cards_left_by_seat_for_hand(hand)?;
        u8::try_from(counts.into_iter().filter(|&count| count > 0).count()).ok()
    }

    /// How many seats still held cards when 1-based recorded
    /// hand `hand` ended, strictly validated: the outer
    /// `Option` says whether this run's history can be
    /// trusted at all, and the inner one is exactly
    /// [`Self::seats_with_cards_left_for_hand`]. That helper
    /// reports `None` both for a `hand` outside the
    /// recorded range of a genuine run — hand 1 of a fresh
    /// run included — and for a run whose numbering
    /// disagrees with its results, that carries a recorded
    /// result not genuine under either ending, or whose
    /// recorded results disagree with the hands it folded,
    /// so a caller rendering or persisting a hand's count
    /// cannot tell "no such hand yet" from "this history
    /// cannot be trusted". Like
    /// [`Self::validated_range_cards_left_for_hand`], this
    /// reports no answer at all (outer `None`) for such a
    /// disowned run; a genuine run reports
    /// `Some(Some(count))` for a recorded hand, genuine
    /// under either ending, and `Some(None)` for a `hand`
    /// outside the recorded range. The count is exactly
    /// the number of nonzero entries of
    /// [`Self::validated_cards_left_by_seat_for_hand`], the
    /// scalar companion to the by-seat and by-position
    /// arrays alongside
    /// [`Self::validated_total_cards_left_for_hand`].
    #[must_use]
    pub fn validated_seats_with_cards_left_for_hand(&self, hand: u32) -> Option<Option<u8>> {
        self.completed_hands()?;
        Some(self.seats_with_cards_left_for_hand(hand))
    }

    /// How many seats held no cards when 1-based recorded
    /// hand `hand` ended — the seats that went out: the
    /// number of zero entries of
    /// [`Self::cards_left_by_seat_for_hand`], so it is
    /// exactly the number of zero entries of
    /// [`Self::cards_left_by_position_for_hand`] too, and
    /// exactly `SEATS` minus
    /// [`Self::seats_with_cards_left_for_hand`]. The
    /// winner went out, so a genuine hand's count is at
    /// least 1 and at most `SEATS - 1` (the last seat
    /// still holds cards): exactly `SEATS - 1` under the
    /// standard ending, where every seat but the last
    /// went out, and exactly 1 under stop-on-first-out,
    /// where only the winner did. The fields are public,
    /// so counting the zero entries of
    /// `results[hand - 1]`'s `cards_left` unchecked panics
    /// for hand 0 or a hand past the recorded ones, and
    /// labels a count from a hand-built or restored run no
    /// sequence of dealt hands could produce. Like
    /// [`Self::result_for_hand`], a run whose numbering
    /// disagrees with its results, that carries a recorded
    /// result not genuine under either ending, or whose
    /// recorded results disagree with the hands it folded
    /// reports no count for any hand, and a `hand` outside
    /// the recorded range likewise has no count.
    #[must_use]
    pub fn seats_with_no_cards_left_for_hand(&self, hand: u32) -> Option<u8> {
        let counts = self.cards_left_by_seat_for_hand(hand)?;
        u8::try_from(counts.into_iter().filter(|&count| count == 0).count()).ok()
    }

    /// How many seats held no cards when 1-based recorded
    /// hand `hand` ended, strictly validated: the outer
    /// `Option` says whether this run's history can be
    /// trusted at all, and the inner one is exactly
    /// [`Self::seats_with_no_cards_left_for_hand`]. That
    /// helper reports `None` both for a `hand` outside the
    /// recorded range of a genuine run — hand 1 of a fresh
    /// run included — and for a run whose numbering
    /// disagrees with its results, that carries a recorded
    /// result not genuine under either ending, or whose
    /// recorded results disagree with the hands it folded,
    /// so a caller rendering or persisting a hand's count
    /// cannot tell "no such hand yet" from "this history
    /// cannot be trusted". Like
    /// [`Self::validated_seats_with_cards_left_for_hand`],
    /// this reports no answer at all (outer `None`) for
    /// such a disowned run; a genuine run reports
    /// `Some(Some(count))` for a recorded hand, genuine
    /// under either ending, and `Some(None)` for a `hand`
    /// outside the recorded range. The count is exactly
    /// the number of zero entries of
    /// [`Self::validated_cards_left_by_seat_for_hand`], the
    /// scalar companion to the by-seat and by-position
    /// arrays alongside
    /// [`Self::validated_seats_with_cards_left_for_hand`],
    /// and the two counts sum to `SEATS`.
    #[must_use]
    pub fn validated_seats_with_no_cards_left_for_hand(&self, hand: u32) -> Option<Option<u8>> {
        self.completed_hands()?;
        Some(self.seats_with_no_cards_left_for_hand(hand))
    }

    /// How many seats still held the most cards when 1-based
    /// recorded hand `hand` ended: the number of entries of
    /// [`Self::cards_left_by_seat_for_hand`] equal to its
    /// maximum ([`Self::max_cards_left_for_hand`]), so it is
    /// exactly that count over
    /// [`Self::cards_left_by_position_for_hand`] too. The
    /// last seat still holds cards, so a genuine hand's
    /// maximum is nonzero and its count is at least 1 and
    /// at most `SEATS - 1` (the winner went out): exactly 1
    /// under the standard ending, where only the last seat
    /// still holds cards, and between 1 and `SEATS - 1`
    /// under stop-on-first-out, where the seats still
    /// holding cards can tie for the most. The fields are
    /// public, so counting the maximum entries of
    /// `results[hand - 1]`'s `cards_left` unchecked panics
    /// for hand 0 or a hand past the recorded ones, and
    /// labels a count from a hand-built or restored run no
    /// sequence of dealt hands could produce. Like
    /// [`Self::result_for_hand`], a run whose numbering
    /// disagrees with its results, that carries a recorded
    /// result not genuine under either ending, or whose
    /// recorded results disagree with the hands it folded
    /// reports no count for any hand, and a `hand` outside
    /// the recorded range likewise has no count.
    #[must_use]
    pub fn seats_with_max_cards_left_for_hand(&self, hand: u32) -> Option<u8> {
        let counts = self.cards_left_by_seat_for_hand(hand)?;
        let maximum = counts.into_iter().max()?;
        u8::try_from(counts.into_iter().filter(|&count| count == maximum).count()).ok()
    }

    /// How many seats still held the most cards when 1-based
    /// recorded hand `hand` ended, strictly validated: the
    /// outer `Option` says whether this run's history can
    /// be trusted at all, and the inner one is exactly
    /// [`Self::seats_with_max_cards_left_for_hand`]. That
    /// helper reports `None` both for a `hand` outside the
    /// recorded range of a genuine run — hand 1 of a fresh
    /// run included — and for a run whose numbering
    /// disagrees with its results, that carries a recorded
    /// result not genuine under either ending, or whose
    /// recorded results disagree with the hands it folded,
    /// so a caller rendering or persisting a hand's count
    /// cannot tell "no such hand yet" from "this history
    /// cannot be trusted". Like
    /// [`Self::validated_seats_with_no_cards_left_for_hand`],
    /// this reports no answer at all (outer `None`) for
    /// such a disowned run; a genuine run reports
    /// `Some(Some(count))` for a recorded hand, genuine
    /// under either ending, and `Some(None)` for a `hand`
    /// outside the recorded range. The count is exactly
    /// the number of entries of
    /// [`Self::validated_cards_left_by_seat_for_hand`]
    /// equal to [`Self::validated_max_cards_left_for_hand`],
    /// the scalar companion to the by-seat and by-position
    /// arrays alongside
    /// [`Self::validated_seats_with_cards_left_for_hand`].
    #[must_use]
    pub fn validated_seats_with_max_cards_left_for_hand(&self, hand: u32) -> Option<Option<u8>> {
        self.completed_hands()?;
        Some(self.seats_with_max_cards_left_for_hand(hand))
    }

    /// How many seats still held the fewest cards when
    /// 1-based recorded hand `hand` ended: the number of
    /// entries of [`Self::cards_left_by_seat_for_hand`]
    /// equal to its minimum
    /// ([`Self::min_cards_left_for_hand`]), so it is
    /// exactly that count over
    /// [`Self::cards_left_by_position_for_hand`] too. The
    /// winner went out, so a genuine hand's minimum is
    /// the winner's 0 under either ending and its count
    /// is exactly [`Self::seats_with_no_cards_left_for_hand`],
    /// at least 1 and at most `SEATS - 1` (the last seat
    /// still holds cards): exactly `SEATS - 1` under the
    /// standard ending, where every seat but the last
    /// went out, and exactly 1 under stop-on-first-out,
    /// where only the winner did. The fields are public,
    /// so counting the minimum entries of
    /// `results[hand - 1]`'s `cards_left` unchecked
    /// panics for hand 0 or a hand past the recorded
    /// ones, and labels a count from a hand-built or
    /// restored run no sequence of dealt hands could
    /// produce. Like [`Self::result_for_hand`], a run
    /// whose numbering disagrees with its results, that
    /// carries a recorded result not genuine under either
    /// ending, or whose recorded results disagree with
    /// the hands it folded reports no count for any hand,
    /// and a `hand` outside the recorded range likewise
    /// has no count.
    #[must_use]
    pub fn seats_with_min_cards_left_for_hand(&self, hand: u32) -> Option<u8> {
        let counts = self.cards_left_by_seat_for_hand(hand)?;
        let minimum = counts.into_iter().min()?;
        u8::try_from(counts.into_iter().filter(|&count| count == minimum).count()).ok()
    }

    /// How many seats still held the fewest cards when
    /// 1-based recorded hand `hand` ended, strictly
    /// validated: the outer `Option` says whether this
    /// run's history can be trusted at all, and the inner
    /// one is exactly
    /// [`Self::seats_with_min_cards_left_for_hand`]. That
    /// helper reports `None` both for a `hand` outside
    /// the recorded range of a genuine run — hand 1 of a
    /// fresh run included — and for a run whose numbering
    /// disagrees with its results, that carries a
    /// recorded result not genuine under either ending,
    /// or whose recorded results disagree with the hands
    /// it folded, so a caller rendering or persisting a
    /// hand's count cannot tell "no such hand yet" from
    /// "this history cannot be trusted". Like
    /// [`Self::validated_seats_with_max_cards_left_for_hand`],
    /// this reports no answer at all (outer `None`) for
    /// such a disowned run; a genuine run reports
    /// `Some(Some(count))` for a recorded hand, genuine
    /// under either ending, and `Some(None)` for a `hand`
    /// outside the recorded range. The count is exactly
    /// the number of entries of
    /// [`Self::validated_cards_left_by_seat_for_hand`]
    /// equal to [`Self::validated_min_cards_left_for_hand`],
    /// and exactly
    /// [`Self::validated_seats_with_no_cards_left_for_hand`],
    /// the scalar companion to the by-seat and
    /// by-position arrays alongside
    /// [`Self::validated_seats_with_max_cards_left_for_hand`].
    #[must_use]
    pub fn validated_seats_with_min_cards_left_for_hand(&self, hand: u32) -> Option<Option<u8>> {
        self.completed_hands()?;
        Some(self.seats_with_min_cards_left_for_hand(hand))
    }

    /// How many distinct cards-left values the seats held
    /// when 1-based recorded hand `hand` ended: the number
    /// of distinct entries of
    /// [`Self::cards_left_by_seat_for_hand`], so it is
    /// exactly that count over
    /// [`Self::cards_left_by_position_for_hand`] too. The
    /// winner went out and the last seat still holds cards,
    /// so a genuine hand has at least 2 distinct values
    /// (0 and the last seat's count) and at most `SEATS`:
    /// exactly 2 under the standard ending, where every
    /// seat but the last went out, and 2 to `SEATS` under
    /// stop-on-first-out, where the seats still holding
    /// cards may tie or all differ. The fields are public,
    /// so counting the distinct entries of
    /// `results[hand - 1]`'s `cards_left` unchecked panics
    /// for hand 0 or a hand past the recorded ones, and
    /// labels a count from a hand-built or restored run no
    /// sequence of dealt hands could produce. Like
    /// [`Self::result_for_hand`], a run whose numbering
    /// disagrees with its results, that carries a recorded
    /// result not genuine under either ending, or whose
    /// recorded results disagree with the hands it folded
    /// reports no count for any hand, and a `hand` outside
    /// the recorded range likewise has no count.
    #[must_use]
    pub fn distinct_cards_left_for_hand(&self, hand: u32) -> Option<u8> {
        let counts = self.cards_left_by_seat_for_hand(hand)?;
        u8::try_from(
            counts
                .iter()
                .enumerate()
                .filter(|(index, count)| !counts[..*index].contains(count))
                .count(),
        )
        .ok()
    }

    /// How many distinct cards-left values the seats held
    /// when 1-based recorded hand `hand` ended, strictly
    /// validated: the outer `Option` says whether this
    /// run's history can be trusted at all, and the inner
    /// one is exactly
    /// [`Self::distinct_cards_left_for_hand`]. That helper
    /// reports `None` both for a `hand` outside the
    /// recorded range of a genuine run — hand 1 of a fresh
    /// run included — and for a run whose numbering
    /// disagrees with its results, that carries a recorded
    /// result not genuine under either ending, or whose
    /// recorded results disagree with the hands it folded,
    /// so a caller rendering or persisting a hand's count
    /// cannot tell "no such hand yet" from "this history
    /// cannot be trusted". Like
    /// [`Self::validated_seats_with_min_cards_left_for_hand`],
    /// this reports no answer at all (outer `None`) for
    /// such a disowned run; a genuine run reports
    /// `Some(Some(count))` for a recorded hand, genuine
    /// under either ending, and `Some(None)` for a `hand`
    /// outside the recorded range. The count is exactly
    /// the number of distinct entries of
    /// [`Self::validated_cards_left_by_seat_for_hand`]
    /// (equivalently
    /// [`Self::validated_cards_left_by_position_for_hand`]),
    /// the scalar companion to the by-seat and by-position
    /// arrays alongside
    /// [`Self::validated_seats_with_min_cards_left_for_hand`].
    #[must_use]
    pub fn validated_distinct_cards_left_for_hand(&self, hand: u32) -> Option<Option<u8>> {
        self.completed_hands()?;
        Some(self.distinct_cards_left_for_hand(hand))
    }

    /// Whether any two seats held the same number of cards
    /// when 1-based recorded hand `hand` ended: whether
    /// [`Self::distinct_cards_left_for_hand`] is below
    /// `SEATS`, so it is exactly that comparison over
    /// [`Self::cards_left_by_position_for_hand`] too. The
    /// winner went out and the last seat still holds cards,
    /// so a genuine hand is always tied under the standard
    /// ending, where every seat but the last went out and
    /// shares the winner's 0, and tied under
    /// stop-on-first-out exactly when two of the seats
    /// still holding cards hold the same count (the
    /// winner's 0 is unique there). The fields are public,
    /// so comparing the entries of
    /// `results[hand - 1]`'s `cards_left` unchecked panics
    /// for hand 0 or a hand past the recorded ones, and
    /// labels a tie from a hand-built or restored run no
    /// sequence of dealt hands could produce. Like
    /// [`Self::result_for_hand`], a run whose numbering
    /// disagrees with its results, that carries a recorded
    /// result not genuine under either ending, or whose
    /// recorded results disagree with the hands it folded
    /// reports no answer for any hand, and a `hand`
    /// outside the recorded range likewise has no answer.
    #[must_use]
    pub fn has_tied_cards_left_for_hand(&self, hand: u32) -> Option<bool> {
        Some(self.distinct_cards_left_for_hand(hand)? < SEATS)
    }

    /// Whether any two seats held the same number of cards
    /// when 1-based recorded hand `hand` ended, strictly
    /// validated: the outer `Option` says whether this
    /// run's history can be trusted at all, and the inner
    /// one is exactly
    /// [`Self::has_tied_cards_left_for_hand`]. That helper
    /// reports `None` both for a `hand` outside the
    /// recorded range of a genuine run — hand 1 of a fresh
    /// run included — and for a run whose numbering
    /// disagrees with its results, that carries a recorded
    /// result not genuine under either ending, or whose
    /// recorded results disagree with the hands it folded,
    /// so a caller rendering or persisting a hand's tie
    /// cannot tell "no such hand yet" from "this history
    /// cannot be trusted". Like
    /// [`Self::validated_distinct_cards_left_for_hand`],
    /// this reports no answer at all (outer `None`) for
    /// such a disowned run; a genuine run reports
    /// `Some(Some(tied))` for a recorded hand, genuine
    /// under either ending, and `Some(None)` for a `hand`
    /// outside the recorded range. The answer is exactly
    /// whether
    /// [`Self::validated_distinct_cards_left_for_hand`] is
    /// below `SEATS`, the boolean companion to the by-seat
    /// and by-position arrays alongside
    /// [`Self::validated_distinct_cards_left_for_hand`].
    #[must_use]
    pub fn validated_has_tied_cards_left_for_hand(&self, hand: u32) -> Option<Option<bool>> {
        self.completed_hands()?;
        Some(self.has_tied_cards_left_for_hand(hand))
    }

    /// How many seats held the same number of cards as at
    /// least one other seat when 1-based recorded hand
    /// `hand` ended: the number of entries of
    /// [`Self::cards_left_by_seat_for_hand`] that occur
    /// more than once, so it is likewise that count over
    /// [`Self::cards_left_by_position_for_hand`], and it
    /// is positive exactly when
    /// [`Self::has_tied_cards_left_for_hand`] is true.
    /// A genuine hand never reports 1 (a repeated count
    /// repeats for every seat holding it) or `SEATS` (the
    /// winner's 0 is never repeated by the last seat,
    /// which still holds cards): under the standard
    /// ending it is always `SEATS - 1`, the seats that
    /// went out sharing the winner's 0, and under
    /// stop-on-first-out it is 0 when the seats still
    /// holding cards all hold different counts, 2 when
    /// exactly two of them tie, and 3 when all three tie.
    /// The fields are public, so counting the repeats in
    /// `results[hand - 1]`'s `cards_left` unchecked
    /// panics for hand 0 or a hand past the recorded
    /// ones, and counts repeats from a hand-built or
    /// restored run no sequence of dealt hands could
    /// produce. Like [`Self::result_for_hand`], a run
    /// whose numbering disagrees with its results, that
    /// carries a recorded result not genuine under
    /// either ending, or whose recorded results disagree
    /// with the hands it folded reports no count for any
    /// hand, and a `hand` outside the recorded range
    /// likewise has no count.
    #[must_use]
    pub fn seats_with_tied_cards_left_for_hand(&self, hand: u32) -> Option<u8> {
        let counts = self.cards_left_by_seat_for_hand(hand)?;
        u8::try_from(
            counts
                .iter()
                .filter(|count| counts.iter().filter(|other| *other == *count).count() > 1)
                .count(),
        )
        .ok()
    }

    /// How many seats held the same number of cards as at
    /// least one other seat when 1-based recorded hand
    /// `hand` ended, strictly validated: the outer
    /// `Option` says whether this run's history can be
    /// trusted at all, and the inner one is exactly
    /// [`Self::seats_with_tied_cards_left_for_hand`].
    /// That helper reports `None` both for a `hand`
    /// outside the recorded range of a genuine run — hand
    /// 1 of a fresh run included — and for a run whose
    /// numbering disagrees with its results, that carries
    /// a recorded result not genuine under either ending,
    /// or whose recorded results disagree with the hands
    /// it folded, so a caller rendering or persisting a
    /// hand's count cannot tell "no such hand yet" from
    /// "this history cannot be trusted". Like
    /// [`Self::validated_has_tied_cards_left_for_hand`],
    /// this reports no answer at all (outer `None`) for
    /// such a disowned run; a genuine run reports
    /// `Some(Some(count))` for a recorded hand, genuine
    /// under either ending, and `Some(None)` for a `hand`
    /// outside the recorded range. The count is positive
    /// exactly when
    /// [`Self::validated_has_tied_cards_left_for_hand`]
    /// is true, the count companion to the by-seat and
    /// by-position arrays alongside
    /// [`Self::validated_has_tied_cards_left_for_hand`].
    #[must_use]
    pub fn validated_seats_with_tied_cards_left_for_hand(&self, hand: u32) -> Option<Option<u8>> {
        self.completed_hands()?;
        Some(self.seats_with_tied_cards_left_for_hand(hand))
    }

    /// How many seats held a number of cards no other seat
    /// held when 1-based recorded hand `hand` ended: the
    /// number of entries of
    /// [`Self::cards_left_by_seat_for_hand`] that occur
    /// exactly once, so it is likewise that count over
    /// [`Self::cards_left_by_position_for_hand`], and it
    /// is exactly `SEATS` minus
    /// [`Self::seats_with_tied_cards_left_for_hand`].
    /// A genuine hand never reports 0 (the last seat's
    /// count is never repeated by the winner's 0, so at
    /// least one count is unique) or `SEATS - 1` (a
    /// repeated count repeats for every seat holding it,
    /// so the tied seats never number 1): under the
    /// standard ending it is always 1, the last seat
    /// alone still holding cards, and under
    /// stop-on-first-out it is `SEATS` when the seats
    /// still holding cards all hold different counts, 2
    /// when exactly two of them tie, and 1 when all three
    /// tie. The fields are public, so counting the
    /// singletons in `results[hand - 1]`'s `cards_left`
    /// unchecked panics for hand 0 or a hand past the
    /// recorded ones, and counts singletons from a
    /// hand-built or restored run no sequence of dealt
    /// hands could produce. Like
    /// [`Self::result_for_hand`], a run whose numbering
    /// disagrees with its results, that carries a
    /// recorded result not genuine under either ending,
    /// or whose recorded results disagree with the hands
    /// it folded reports no count for any hand, and a
    /// `hand` outside the recorded range likewise has no
    /// count.
    #[must_use]
    pub fn seats_with_unique_cards_left_for_hand(&self, hand: u32) -> Option<u8> {
        let counts = self.cards_left_by_seat_for_hand(hand)?;
        u8::try_from(
            counts
                .iter()
                .filter(|count| counts.iter().filter(|other| *other == *count).count() == 1)
                .count(),
        )
        .ok()
    }

    /// How many seats held a number of cards no other
    /// seat held when 1-based recorded hand `hand`
    /// ended, strictly validated: the outer `Option`
    /// says whether this run's history can be trusted at
    /// all, and the inner one is exactly
    /// [`Self::seats_with_unique_cards_left_for_hand`].
    /// That helper reports `None` both for a `hand`
    /// outside the recorded range of a genuine run —
    /// hand 1 of a fresh run included — and for a run
    /// whose numbering disagrees with its results, that
    /// carries a recorded result not genuine under
    /// either ending, or whose recorded results disagree
    /// with the hands it folded, so a caller rendering
    /// or persisting a hand's count cannot tell "no such
    /// hand yet" from "this history cannot be trusted".
    /// Like
    /// [`Self::validated_seats_with_tied_cards_left_for_hand`],
    /// this reports no answer at all (outer `None`) for
    /// such a disowned run; a genuine run reports
    /// `Some(Some(count))` for a recorded hand, genuine
    /// under either ending, and `Some(None)` for a
    /// `hand` outside the recorded range. The count is
    /// exactly `SEATS` minus
    /// [`Self::validated_seats_with_tied_cards_left_for_hand`],
    /// the unique-count companion to the by-seat and
    /// by-position arrays alongside
    /// [`Self::validated_seats_with_tied_cards_left_for_hand`].
    #[must_use]
    pub fn validated_seats_with_unique_cards_left_for_hand(&self, hand: u32) -> Option<Option<u8>> {
        self.completed_hands()?;
        Some(self.seats_with_unique_cards_left_for_hand(hand))
    }

    /// Whether any seat held a number of cards no other
    /// seat held when 1-based recorded hand `hand` ended:
    /// whether
    /// [`Self::seats_with_unique_cards_left_for_hand`] is
    /// positive, so it is exactly that comparison over
    /// [`Self::cards_left_by_position_for_hand`] too. A
    /// genuine hand always reports true under either
    /// ending: under the standard ending the last seat
    /// alone still holds cards, and under
    /// stop-on-first-out the winner's 0 is unique because
    /// every other seat still holds cards. The fields are
    /// public, so comparing the entries of
    /// `results[hand - 1]`'s `cards_left` unchecked panics
    /// for hand 0 or a hand past the recorded ones, and
    /// labels a singleton from a hand-built or restored
    /// run no sequence of dealt hands could produce. Like
    /// [`Self::result_for_hand`], a run whose numbering
    /// disagrees with its results, that carries a recorded
    /// result not genuine under either ending, or whose
    /// recorded results disagree with the hands it folded
    /// reports no answer for any hand, and a `hand`
    /// outside the recorded range likewise has no answer.
    #[must_use]
    pub fn has_unique_cards_left_for_hand(&self, hand: u32) -> Option<bool> {
        Some(self.seats_with_unique_cards_left_for_hand(hand)? > 0)
    }

    /// Whether any seat held a number of cards no other
    /// seat held when 1-based recorded hand `hand` ended,
    /// strictly validated: the outer `Option` says whether
    /// this run's history can be trusted at all, and the
    /// inner one is exactly
    /// [`Self::has_unique_cards_left_for_hand`]. That
    /// helper reports `None` both for a `hand` outside
    /// the recorded range of a genuine run — hand 1 of a
    /// fresh run included — and for a run whose numbering
    /// disagrees with its results, that carries a recorded
    /// result not genuine under either ending, or whose
    /// recorded results disagree with the hands it folded,
    /// so a caller rendering or persisting a hand's answer
    /// cannot tell "no such hand yet" from "this history
    /// cannot be trusted". Like
    /// [`Self::validated_seats_with_unique_cards_left_for_hand`],
    /// this reports no answer at all (outer `None`) for
    /// such a disowned run; a genuine run reports
    /// `Some(Some(true))` for a recorded hand, genuine
    /// under either ending, and `Some(None)` for a `hand`
    /// outside the recorded range. The answer is positive
    /// exactly when
    /// [`Self::validated_seats_with_unique_cards_left_for_hand`]
    /// is, the boolean companion to the by-seat and
    /// by-position arrays alongside
    /// [`Self::validated_seats_with_unique_cards_left_for_hand`].
    #[must_use]
    pub fn validated_has_unique_cards_left_for_hand(&self, hand: u32) -> Option<Option<bool>> {
        self.completed_hands()?;
        Some(self.has_unique_cards_left_for_hand(hand))
    }

    /// Whether every seat held a number of cards no other
    /// seat held when 1-based recorded hand `hand` ended:
    /// whether
    /// [`Self::seats_with_unique_cards_left_for_hand`] is
    /// `SEATS`, so it is exactly whether
    /// [`Self::distinct_cards_left_for_hand`] is `SEATS`,
    /// whether [`Self::seats_with_tied_cards_left_for_hand`]
    /// is 0, and the negation of
    /// [`Self::has_tied_cards_left_for_hand`], over
    /// [`Self::cards_left_by_position_for_hand`] too. A
    /// genuine hand never reports true under the standard
    /// ending, where every seat but the last went out and
    /// shares the winner's 0, and reports true under
    /// stop-on-first-out exactly when the seats still
    /// holding cards all hold different counts (the
    /// winner's 0 is unique there). The fields are public,
    /// so comparing the entries of
    /// `results[hand - 1]`'s `cards_left` unchecked panics
    /// for hand 0 or a hand past the recorded ones, and
    /// labels all-unique counts from a hand-built or
    /// restored run no sequence of dealt hands could
    /// produce. Like [`Self::result_for_hand`], a run
    /// whose numbering disagrees with its results, that
    /// carries a recorded result not genuine under either
    /// ending, or whose recorded results disagree with
    /// the hands it folded reports no answer for any
    /// hand, and a `hand` outside the recorded range
    /// likewise has no answer.
    #[must_use]
    pub fn all_unique_cards_left_for_hand(&self, hand: u32) -> Option<bool> {
        Some(self.seats_with_unique_cards_left_for_hand(hand)? == SEATS)
    }

    /// Whether every seat held a number of cards no other
    /// seat held when 1-based recorded hand `hand` ended,
    /// strictly validated: the outer `Option` says whether
    /// this run's history can be trusted at all, and the
    /// inner one is exactly
    /// [`Self::all_unique_cards_left_for_hand`]. That
    /// helper reports `None` both for a `hand` outside
    /// the recorded range of a genuine run — hand 1 of a
    /// fresh run included — and for a run whose numbering
    /// disagrees with its results, that carries a recorded
    /// result not genuine under either ending, or whose
    /// recorded results disagree with the hands it folded,
    /// so a caller rendering or persisting a hand's answer
    /// cannot tell "no such hand yet" from "this history
    /// cannot be trusted". Like
    /// [`Self::validated_has_unique_cards_left_for_hand`],
    /// this reports no answer at all (outer `None`) for
    /// such a disowned run; a genuine run reports
    /// `Some(Some(all_unique))` for a recorded hand,
    /// genuine under either ending, and `Some(None)` for
    /// a `hand` outside the recorded range. The answer is
    /// true exactly when
    /// [`Self::validated_seats_with_unique_cards_left_for_hand`]
    /// is `SEATS` (equivalently
    /// [`Self::validated_distinct_cards_left_for_hand`] is
    /// `SEATS` and
    /// [`Self::validated_has_tied_cards_left_for_hand`] is
    /// false), the all-unique boolean companion to the
    /// by-seat and by-position arrays alongside
    /// [`Self::validated_has_unique_cards_left_for_hand`].
    #[must_use]
    pub fn validated_all_unique_cards_left_for_hand(&self, hand: u32) -> Option<Option<bool>> {
        self.completed_hands()?;
        Some(self.all_unique_cards_left_for_hand(hand))
    }

    /// Whether every seat held the same number of cards as
    /// at least one other seat when 1-based recorded hand
    /// `hand` ended: whether
    /// [`Self::seats_with_tied_cards_left_for_hand`] is
    /// `SEATS`, so it is exactly whether
    /// [`Self::seats_with_unique_cards_left_for_hand`] is
    /// 0 and the negation of
    /// [`Self::has_unique_cards_left_for_hand`], over
    /// [`Self::cards_left_by_position_for_hand`] too. A
    /// genuine hand never reports true under either
    /// ending: under the standard ending the last seat
    /// alone still holds cards while every other seat
    /// shares the winner's 0, and under
    /// stop-on-first-out the winner's 0 is unique because
    /// every other seat still holds cards, so at least
    /// one count is always unique even when
    /// [`Self::has_tied_cards_left_for_hand`] is true.
    /// The fields are public, so comparing the entries of
    /// `results[hand - 1]`'s `cards_left` unchecked panics
    /// for hand 0 or a hand past the recorded ones, and
    /// labels all-tied counts from a hand-built or
    /// restored run no sequence of dealt hands could
    /// produce. Like [`Self::result_for_hand`], a run
    /// whose numbering disagrees with its results, that
    /// carries a recorded result not genuine under
    /// either ending, or whose recorded results disagree
    /// with the hands it folded reports no answer for any
    /// hand, and a `hand` outside the recorded range
    /// likewise has no answer.
    #[must_use]
    pub fn all_tied_cards_left_for_hand(&self, hand: u32) -> Option<bool> {
        Some(self.seats_with_tied_cards_left_for_hand(hand)? == SEATS)
    }

    /// Whether every seat held the same number of cards as
    /// at least one other seat when 1-based recorded hand
    /// `hand` ended, strictly validated: the outer
    /// `Option` says whether this run's history can be
    /// trusted at all, and the inner one is exactly
    /// [`Self::all_tied_cards_left_for_hand`]. That helper
    /// reports `None` both for a `hand` outside the
    /// recorded range of a genuine run — hand 1 of a
    /// fresh run included — and for a run whose numbering
    /// disagrees with its results, that carries a
    /// recorded result not genuine under either ending,
    /// or whose recorded results disagree with the hands
    /// it folded, so a caller rendering or persisting a
    /// hand's answer cannot tell "no such hand yet" from
    /// "this history cannot be trusted". Like
    /// [`Self::validated_all_unique_cards_left_for_hand`],
    /// this reports no answer at all (outer `None`) for
    /// such a disowned run; a genuine run reports
    /// `Some(Some(false))` for a recorded hand, genuine
    /// under either ending, and `Some(None)` for a
    /// `hand` outside the recorded range. The answer is
    /// true exactly when
    /// [`Self::validated_seats_with_tied_cards_left_for_hand`]
    /// is `SEATS` (equivalently
    /// [`Self::validated_seats_with_unique_cards_left_for_hand`]
    /// is 0 and
    /// [`Self::validated_has_unique_cards_left_for_hand`]
    /// is false), the all-tied boolean companion to the
    /// by-seat and by-position arrays alongside
    /// [`Self::validated_all_unique_cards_left_for_hand`].
    #[must_use]
    pub fn validated_all_tied_cards_left_for_hand(&self, hand: u32) -> Option<Option<bool>> {
        self.completed_hands()?;
        Some(self.all_tied_cards_left_for_hand(hand))
    }

    /// Whether some seats shared a number of cards with
    /// another seat and some held a number no other seat
    /// held when 1-based recorded hand `hand` ended:
    /// whether [`Self::has_tied_cards_left_for_hand`] and
    /// [`Self::has_unique_cards_left_for_hand`] are both
    /// true, so it is exactly whether
    /// [`Self::seats_with_tied_cards_left_for_hand`] is
    /// between 1 and `SEATS` exclusive (equivalently
    /// [`Self::seats_with_unique_cards_left_for_hand`]
    /// is), and neither
    /// [`Self::all_unique_cards_left_for_hand`] nor
    /// [`Self::all_tied_cards_left_for_hand`] holds, over
    /// [`Self::cards_left_by_position_for_hand`] too. A
    /// genuine hand always reports true under the
    /// standard ending, where every seat but the last
    /// went out and shares the winner's 0 while the last
    /// seat's count is unique, and under
    /// stop-on-first-out reports true exactly when at
    /// least two of the seats still holding cards tie
    /// (the winner's 0 is unique there), so it is false
    /// there exactly when those seats all hold different
    /// counts. The fields are public, so comparing the
    /// entries of `results[hand - 1]`'s `cards_left`
    /// unchecked panics for hand 0 or a hand past the
    /// recorded ones, and labels mixed counts from a
    /// hand-built or restored run no sequence of dealt
    /// hands could produce. Like
    /// [`Self::result_for_hand`], a run whose numbering
    /// disagrees with its results, that carries a
    /// recorded result not genuine under either ending,
    /// or whose recorded results disagree with the hands
    /// it folded reports no answer for any hand, and a
    /// `hand` outside the recorded range likewise has no
    /// answer.
    #[must_use]
    pub fn has_mixed_cards_left_for_hand(&self, hand: u32) -> Option<bool> {
        Some(
            self.has_tied_cards_left_for_hand(hand)?
                && self.has_unique_cards_left_for_hand(hand)?,
        )
    }

    /// Whether some seats shared a number of cards with
    /// another seat and some held a number no other seat
    /// held when 1-based recorded hand `hand` ended,
    /// strictly validated: the outer `Option` says
    /// whether this run's history can be trusted at all,
    /// and the inner one is exactly
    /// [`Self::has_mixed_cards_left_for_hand`]. That
    /// helper reports `None` both for a `hand` outside
    /// the recorded range of a genuine run — hand 1 of a
    /// fresh run included — and for a run whose
    /// numbering disagrees with its results, that carries
    /// a recorded result not genuine under either ending,
    /// or whose recorded results disagree with the hands
    /// it folded, so a caller rendering or persisting a
    /// hand's answer cannot tell "no such hand yet" from
    /// "this history cannot be trusted". Like
    /// [`Self::validated_all_tied_cards_left_for_hand`],
    /// this reports no answer at all (outer `None`) for
    /// such a disowned run; a genuine run reports
    /// `Some(Some(mixed))` for a recorded hand, genuine
    /// under either ending, and `Some(None)` for a
    /// `hand` outside the recorded range. The answer is
    /// true exactly when
    /// [`Self::validated_has_tied_cards_left_for_hand`]
    /// and
    /// [`Self::validated_has_unique_cards_left_for_hand`]
    /// are both true (equivalently neither
    /// [`Self::validated_all_unique_cards_left_for_hand`]
    /// nor
    /// [`Self::validated_all_tied_cards_left_for_hand`]
    /// is), the mixed boolean companion to the by-seat
    /// and by-position arrays alongside
    /// [`Self::validated_all_tied_cards_left_for_hand`].
    #[must_use]
    pub fn validated_has_mixed_cards_left_for_hand(&self, hand: u32) -> Option<Option<bool>> {
        self.completed_hands()?;
        Some(self.has_mixed_cards_left_for_hand(hand))
    }

    /// The largest number of seats that held the same
    /// number of cards as each other when 1-based recorded
    /// hand `hand` ended: the greatest multiplicity of any
    /// entry of [`Self::cards_left_by_seat_for_hand`], so
    /// it is likewise that maximum over
    /// [`Self::cards_left_by_position_for_hand`]. It is 1
    /// exactly when [`Self::all_unique_cards_left_for_hand`]
    /// holds, above 1 exactly when
    /// [`Self::has_tied_cards_left_for_hand`] holds, and
    /// below `SEATS` exactly when
    /// [`Self::has_unique_cards_left_for_hand`] holds
    /// (equivalently, when
    /// [`Self::all_tied_cards_left_for_hand`] does not).
    /// A genuine hand always reports 3 under the standard
    /// ending, where every seat but the last went out and
    /// shares the winner's 0 while the last seat alone
    /// still holds cards, and 1 to 3 under
    /// stop-on-first-out, where the winner's 0 is unique
    /// and the seats still holding cards may all differ,
    /// one pair of them may tie, or all three may tie, so
    /// it is never `SEATS` under either ending. The
    /// fields are public, so counting multiplicities in
    /// `results[hand - 1]`'s `cards_left` unchecked
    /// panics for hand 0 or a hand past the recorded
    /// ones, and labels a tie size from a hand-built or
    /// restored run no sequence of dealt hands could
    /// produce. Like [`Self::result_for_hand`], a run
    /// whose numbering disagrees with its results, that
    /// carries a recorded result not genuine under either
    /// ending, or whose recorded results disagree with
    /// the hands it folded reports no count for any hand,
    /// and a `hand` outside the recorded range likewise
    /// has no count.
    #[must_use]
    pub fn max_tie_size_cards_left_for_hand(&self, hand: u32) -> Option<u8> {
        let counts = self.cards_left_by_seat_for_hand(hand)?;
        u8::try_from(
            counts
                .iter()
                .map(|count| counts.iter().filter(|other| *other == count).count())
                .max()?,
        )
        .ok()
    }

    /// The largest number of seats that held the same
    /// number of cards as each other when 1-based recorded
    /// hand `hand` ended, strictly validated: the outer
    /// `Option` says whether this run's history can be
    /// trusted at all, and the inner one is exactly
    /// [`Self::max_tie_size_cards_left_for_hand`]. That
    /// helper reports `None` both for a `hand` outside
    /// the recorded range of a genuine run — hand 1 of a
    /// fresh run included — and for a run whose numbering
    /// disagrees with its results, that carries a
    /// recorded result not genuine under either ending,
    /// or whose recorded results disagree with the hands
    /// it folded, so a caller rendering or persisting a
    /// hand's count cannot tell "no such hand yet" from
    /// "this history cannot be trusted". Like
    /// [`Self::validated_has_mixed_cards_left_for_hand`],
    /// this reports no answer at all (outer `None`) for
    /// such a disowned run; a genuine run reports
    /// `Some(Some(count))` for a recorded hand, genuine
    /// under either ending, and `Some(None)` for a
    /// `hand` outside the recorded range. The count is
    /// the greatest multiplicity of any entry of
    /// [`Self::validated_cards_left_by_seat_for_hand`]
    /// (equivalently
    /// [`Self::validated_cards_left_by_position_for_hand`]):
    /// 1 exactly when
    /// [`Self::validated_all_unique_cards_left_for_hand`]
    /// is true, above 1 exactly when
    /// [`Self::validated_has_tied_cards_left_for_hand`]
    /// is true, and below `SEATS` exactly when
    /// [`Self::validated_has_unique_cards_left_for_hand`]
    /// is true, the largest-tie scalar companion to the
    /// by-seat and by-position arrays alongside
    /// [`Self::validated_has_mixed_cards_left_for_hand`].
    #[must_use]
    pub fn validated_max_tie_size_cards_left_for_hand(&self, hand: u32) -> Option<Option<u8>> {
        self.completed_hands()?;
        Some(self.max_tie_size_cards_left_for_hand(hand))
    }

    /// The smallest number of seats that held the same
    /// number of cards as each other when 1-based recorded
    /// hand `hand` ended: the least multiplicity of any
    /// entry of [`Self::cards_left_by_seat_for_hand`], so
    /// it is likewise that minimum over
    /// [`Self::cards_left_by_position_for_hand`], the
    /// least-tie companion to
    /// [`Self::max_tie_size_cards_left_for_hand`]. It is 1
    /// exactly when [`Self::has_unique_cards_left_for_hand`]
    /// holds, above 1 exactly when
    /// [`Self::all_tied_cards_left_for_hand`] holds (in
    /// which case it is `SEATS`), and equal to
    /// [`Self::max_tie_size_cards_left_for_hand`] exactly
    /// when [`Self::all_unique_cards_left_for_hand`] or
    /// [`Self::all_tied_cards_left_for_hand`] holds. A
    /// genuine hand always reports 1 under either ending:
    /// under the standard ending the last seat alone still
    /// holds cards while every other seat shares the
    /// winner's 0, and under stop-on-first-out the
    /// winner's 0 is unique while the seats still holding
    /// cards may all differ, one pair of them may tie, or
    /// all three may tie, so it is never above 1 under
    /// either ending. The fields are public, so counting
    /// multiplicities in `results[hand - 1]`'s
    /// `cards_left` unchecked panics for hand 0 or a hand
    /// past the recorded ones, and labels a tie size from
    /// a hand-built or restored run no sequence of dealt
    /// hands could produce. Like [`Self::result_for_hand`],
    /// a run whose numbering disagrees with its results,
    /// that carries a recorded result not genuine under
    /// either ending, or whose recorded results disagree
    /// with the hands it folded reports no count for any
    /// hand, and a `hand` outside the recorded range
    /// likewise has no count.
    #[must_use]
    pub fn min_tie_size_cards_left_for_hand(&self, hand: u32) -> Option<u8> {
        let counts = self.cards_left_by_seat_for_hand(hand)?;
        u8::try_from(
            counts
                .iter()
                .map(|count| counts.iter().filter(|other| *other == count).count())
                .min()?,
        )
        .ok()
    }

    /// The smallest number of seats that held the same
    /// number of cards as each other when 1-based recorded
    /// hand `hand` ended, strictly validated: the outer
    /// `Option` says whether this run's history can be
    /// trusted at all, and the inner one is exactly
    /// [`Self::min_tie_size_cards_left_for_hand`]. That
    /// helper reports `None` both for a `hand` outside
    /// the recorded range of a genuine run — hand 1 of a
    /// fresh run included — and for a run whose numbering
    /// disagrees with its results, that carries a
    /// recorded result not genuine under either ending,
    /// or whose recorded results disagree with the hands
    /// it folded, so a caller rendering or persisting a
    /// hand's count cannot tell "no such hand yet" from
    /// "this history cannot be trusted". Like
    /// [`Self::validated_max_tie_size_cards_left_for_hand`],
    /// this reports no answer at all (outer `None`) for
    /// such a disowned run; a genuine run reports
    /// `Some(Some(count))` for a recorded hand, genuine
    /// under either ending, and `Some(None)` for a
    /// `hand` outside the recorded range. The count is
    /// the least multiplicity of any entry of
    /// [`Self::validated_cards_left_by_seat_for_hand`]
    /// (equivalently
    /// [`Self::validated_cards_left_by_position_for_hand`]):
    /// 1 exactly when
    /// [`Self::validated_has_unique_cards_left_for_hand`]
    /// is true, above 1 exactly when
    /// [`Self::validated_all_tied_cards_left_for_hand`]
    /// is true, and equal to
    /// [`Self::validated_max_tie_size_cards_left_for_hand`]
    /// exactly when
    /// [`Self::validated_all_unique_cards_left_for_hand`]
    /// or [`Self::validated_all_tied_cards_left_for_hand`]
    /// is true, the smallest-tie scalar companion to the
    /// by-seat and by-position arrays alongside
    /// [`Self::validated_max_tie_size_cards_left_for_hand`].
    #[must_use]
    pub fn validated_min_tie_size_cards_left_for_hand(&self, hand: u32) -> Option<Option<u8>> {
        self.completed_hands()?;
        Some(self.min_tie_size_cards_left_for_hand(hand))
    }

    /// The spread between the largest and smallest numbers
    /// of seats that held the same number of cards as each
    /// other when 1-based recorded hand `hand` ended: the
    /// greatest multiplicity of any entry of
    /// [`Self::cards_left_by_seat_for_hand`] minus the
    /// least, so it is likewise that spread over
    /// [`Self::cards_left_by_position_for_hand`], and
    /// exactly [`Self::max_tie_size_cards_left_for_hand`]
    /// minus [`Self::min_tie_size_cards_left_for_hand`],
    /// the tie-size companion to
    /// [`Self::range_cards_left_for_hand`]. It is 0
    /// exactly when
    /// [`Self::all_unique_cards_left_for_hand`] or
    /// [`Self::all_tied_cards_left_for_hand`] holds. A
    /// genuine hand always reports 2 under the standard
    /// ending, where every seat but the last went out and
    /// shares the winner's 0 while the last seat alone
    /// still holds cards, and 0 to 2 under
    /// stop-on-first-out, where the winner's 0 is unique
    /// and the seats still holding cards may all differ,
    /// one pair of them may tie, or all three may tie.
    /// The fields are public, so taking the spread of
    /// multiplicities in `results[hand - 1]`'s
    /// `cards_left` unchecked panics for hand 0 or a hand
    /// past the recorded ones, and labels a spread from
    /// a hand-built or restored run no sequence of dealt
    /// hands could produce. Like
    /// [`Self::result_for_hand`], a run whose numbering
    /// disagrees with its results, that carries a recorded
    /// result not genuine under either ending, or whose
    /// recorded results disagree with the hands it folded
    /// reports no spread for any hand, and a `hand`
    /// outside the recorded range likewise has no spread.
    #[must_use]
    pub fn range_tie_size_cards_left_for_hand(&self, hand: u32) -> Option<u8> {
        let maximum = self.max_tie_size_cards_left_for_hand(hand)?;
        let minimum = self.min_tie_size_cards_left_for_hand(hand)?;
        maximum.checked_sub(minimum)
    }

    /// The spread between the largest and smallest numbers
    /// of seats that held the same number of cards as each
    /// other when 1-based recorded hand `hand` ended,
    /// strictly validated: the outer `Option` says whether
    /// this run's history can be trusted at all, and the
    /// inner one is exactly
    /// [`Self::range_tie_size_cards_left_for_hand`]. That
    /// helper reports `None` both for a `hand` outside
    /// the recorded range of a genuine run — hand 1 of a
    /// fresh run included — and for a run whose numbering
    /// disagrees with its results, that carries a
    /// recorded result not genuine under either ending,
    /// or whose recorded results disagree with the hands
    /// it folded, so a caller rendering or persisting a
    /// hand's spread cannot tell "no such hand yet" from
    /// "this history cannot be trusted". Like
    /// [`Self::validated_min_tie_size_cards_left_for_hand`],
    /// this reports no answer at all (outer `None`) for
    /// such a disowned run; a genuine run reports
    /// `Some(Some(spread))` for a recorded hand, genuine
    /// under either ending, and `Some(None)` for a
    /// `hand` outside the recorded range. The spread is
    /// exactly
    /// [`Self::validated_max_tie_size_cards_left_for_hand`]
    /// minus
    /// [`Self::validated_min_tie_size_cards_left_for_hand`]:
    /// 0 exactly when
    /// [`Self::validated_all_unique_cards_left_for_hand`]
    /// or [`Self::validated_all_tied_cards_left_for_hand`]
    /// is true, the tie-size-spread scalar companion to
    /// the by-seat and by-position arrays alongside
    /// [`Self::validated_range_cards_left_for_hand`].
    #[must_use]
    pub fn validated_range_tie_size_cards_left_for_hand(&self, hand: u32) -> Option<Option<u8>> {
        self.completed_hands()?;
        Some(self.range_tie_size_cards_left_for_hand(hand))
    }

    /// How many distinct numbers of seats held the same
    /// number of cards as each other when 1-based recorded
    /// hand `hand` ended: the number of distinct
    /// multiplicities of the entries of
    /// [`Self::cards_left_by_seat_for_hand`], so it is
    /// likewise that count over
    /// [`Self::cards_left_by_position_for_hand`], the
    /// tie-size companion to
    /// [`Self::distinct_cards_left_for_hand`]. It is 1
    /// exactly when
    /// [`Self::range_tie_size_cards_left_for_hand`] is 0
    /// (for a genuine hand, exactly when
    /// [`Self::all_unique_cards_left_for_hand`] holds,
    /// since no genuine hand is all tied), and 2 exactly
    /// when [`Self::has_mixed_cards_left_for_hand`]
    /// holds. A genuine hand always reports 2 under the
    /// standard ending, where every seat but the last
    /// went out and shares the winner's 0 while the last
    /// seat alone still holds cards (tie sizes 3 and 1),
    /// and 1 or 2 under stop-on-first-out, where the
    /// winner's 0 is unique and the seats still holding
    /// cards may all differ (tie size 1 only), one pair
    /// of them may tie (tie sizes 2 and 1), or all three
    /// may tie (tie sizes 3 and 1). The fields are
    /// public, so counting distinct multiplicities in
    /// `results[hand - 1]`'s `cards_left` unchecked
    /// panics for hand 0 or a hand past the recorded
    /// ones, and labels a count from a hand-built or
    /// restored run no sequence of dealt hands could
    /// produce. Like [`Self::result_for_hand`], a run
    /// whose numbering disagrees with its results, that
    /// carries a recorded result not genuine under either
    /// ending, or whose recorded results disagree with
    /// the hands it folded reports no count for any hand,
    /// and a `hand` outside the recorded range likewise
    /// has no count.
    #[must_use]
    pub fn distinct_tie_sizes_cards_left_for_hand(&self, hand: u32) -> Option<u8> {
        let counts = self.cards_left_by_seat_for_hand(hand)?;
        let mut sizes: Vec<usize> = counts
            .iter()
            .map(|count| counts.iter().filter(|other| *other == count).count())
            .collect();
        sizes.sort_unstable();
        sizes.dedup();
        u8::try_from(sizes.len()).ok()
    }

    /// How many distinct numbers of seats held the same
    /// number of cards as each other when 1-based recorded
    /// hand `hand` ended, strictly validated: the outer
    /// `Option` says whether this run's history can be
    /// trusted at all, and the inner one is exactly
    /// [`Self::distinct_tie_sizes_cards_left_for_hand`].
    /// That helper reports `None` both for a `hand`
    /// outside the recorded range of a genuine run — hand
    /// 1 of a fresh run included — and for a run whose
    /// numbering disagrees with its results, that carries
    /// a recorded result not genuine under either ending,
    /// or whose recorded results disagree with the hands
    /// it folded, so a caller rendering or persisting a
    /// hand's count cannot tell "no such hand yet" from
    /// "this history cannot be trusted". Like
    /// [`Self::validated_range_tie_size_cards_left_for_hand`],
    /// this reports no answer at all (outer `None`) for
    /// such a disowned run; a genuine run reports
    /// `Some(Some(count))` for a recorded hand, genuine
    /// under either ending, and `Some(None)` for a `hand`
    /// outside the recorded range. The count is the
    /// number of distinct multiplicities of the entries
    /// of [`Self::validated_cards_left_by_seat_for_hand`]
    /// (equivalently
    /// [`Self::validated_cards_left_by_position_for_hand`]):
    /// 1 exactly when
    /// [`Self::validated_range_tie_size_cards_left_for_hand`]
    /// is 0, and 2 exactly when
    /// [`Self::validated_has_mixed_cards_left_for_hand`]
    /// is true, the distinct-tie-sizes scalar companion
    /// to the by-seat and by-position arrays alongside
    /// [`Self::validated_distinct_cards_left_for_hand`].
    #[must_use]
    pub fn validated_distinct_tie_sizes_cards_left_for_hand(
        &self,
        hand: u32,
    ) -> Option<Option<u8>> {
        self.completed_hands()?;
        Some(self.distinct_tie_sizes_cards_left_for_hand(hand))
    }

    /// How many seats belonged to a largest tie when
    /// 1-based recorded hand `hand` ended: the number of
    /// entries of [`Self::cards_left_by_seat_for_hand`]
    /// whose multiplicity equals
    /// [`Self::max_tie_size_cards_left_for_hand`], so it
    /// is likewise that count over
    /// [`Self::cards_left_by_position_for_hand`], the
    /// tie-size companion to
    /// [`Self::seats_with_max_cards_left_for_hand`]. It is
    /// `SEATS` exactly when
    /// [`Self::all_unique_cards_left_for_hand`] holds
    /// (every seat's tie size is the maximum, 1), and
    /// otherwise, for a genuine hand, exactly
    /// [`Self::max_tie_size_cards_left_for_hand`], since
    /// the largest tie is then the only tie above 1. A
    /// genuine hand always reports 3 under the standard
    /// ending, where every seat but the last went out and
    /// shares the winner's 0 while the last seat alone
    /// still holds cards, and 2, 3, or `SEATS` under
    /// stop-on-first-out, where the winner's 0 is unique
    /// and the seats still holding cards may all differ
    /// (every seat in a largest tie of 1), one pair of
    /// them may tie, or all three may tie. The fields are
    /// public, so counting multiplicities in
    /// `results[hand - 1]`'s `cards_left` unchecked
    /// panics for hand 0 or a hand past the recorded
    /// ones, and labels a count from a hand-built or
    /// restored run no sequence of dealt hands could
    /// produce. Like [`Self::result_for_hand`], a run
    /// whose numbering disagrees with its results, that
    /// carries a recorded result not genuine under either
    /// ending, or whose recorded results disagree with
    /// the hands it folded reports no count for any hand,
    /// and a `hand` outside the recorded range likewise
    /// has no count.
    #[must_use]
    pub fn seats_with_max_tie_size_cards_left_for_hand(&self, hand: u32) -> Option<u8> {
        let counts = self.cards_left_by_seat_for_hand(hand)?;
        let sizes: Vec<usize> = counts
            .iter()
            .map(|count| counts.iter().filter(|other| *other == count).count())
            .collect();
        let maximum = sizes.iter().max()?;
        u8::try_from(sizes.iter().filter(|size| *size == maximum).count()).ok()
    }

    /// How many seats belonged to a largest tie when
    /// 1-based recorded hand `hand` ended, strictly
    /// validated: the outer `Option` says whether this
    /// run's history can be trusted at all, and the inner
    /// one is exactly
    /// [`Self::seats_with_max_tie_size_cards_left_for_hand`].
    /// That helper reports `None` both for a `hand`
    /// outside the recorded range of a genuine run — hand
    /// 1 of a fresh run included — and for a run whose
    /// numbering disagrees with its results, that carries
    /// a recorded result not genuine under either ending,
    /// or whose recorded results disagree with the hands
    /// it folded, so a caller rendering or persisting a
    /// hand's count cannot tell "no such hand yet" from
    /// "this history cannot be trusted". Like
    /// [`Self::validated_distinct_tie_sizes_cards_left_for_hand`],
    /// this reports no answer at all (outer `None`) for
    /// such a disowned run; a genuine run reports
    /// `Some(Some(count))` for a recorded hand, genuine
    /// under either ending, and `Some(None)` for a `hand`
    /// outside the recorded range. The count is the
    /// number of entries of
    /// [`Self::validated_cards_left_by_seat_for_hand`]
    /// (equivalently
    /// [`Self::validated_cards_left_by_position_for_hand`])
    /// whose multiplicity equals
    /// [`Self::validated_max_tie_size_cards_left_for_hand`]:
    /// `SEATS` exactly when
    /// [`Self::validated_all_unique_cards_left_for_hand`]
    /// is true, and otherwise, for a genuine hand,
    /// exactly
    /// [`Self::validated_max_tie_size_cards_left_for_hand`],
    /// the largest-tie-seats scalar companion to the
    /// by-seat and by-position arrays alongside
    /// [`Self::validated_distinct_tie_sizes_cards_left_for_hand`].
    #[must_use]
    pub fn validated_seats_with_max_tie_size_cards_left_for_hand(
        &self,
        hand: u32,
    ) -> Option<Option<u8>> {
        self.completed_hands()?;
        Some(self.seats_with_max_tie_size_cards_left_for_hand(hand))
    }

    /// How many seats belonged to a smallest tie when
    /// 1-based recorded hand `hand` ended: the number of
    /// entries of [`Self::cards_left_by_seat_for_hand`]
    /// whose multiplicity equals
    /// [`Self::min_tie_size_cards_left_for_hand`], so it
    /// is likewise that count over
    /// [`Self::cards_left_by_position_for_hand`], the
    /// tie-size companion to
    /// [`Self::seats_with_min_cards_left_for_hand`] and
    /// the smallest-tie companion to
    /// [`Self::seats_with_max_tie_size_cards_left_for_hand`].
    /// It is `SEATS` exactly when
    /// [`Self::all_unique_cards_left_for_hand`] holds
    /// (every seat's tie size is the minimum, 1), and
    /// otherwise, for a genuine hand, exactly
    /// [`Self::seats_with_unique_cards_left_for_hand`],
    /// since the smallest tie is then 1 and its seats
    /// are exactly the unique ones. A genuine hand
    /// always reports 1 under the standard ending, where
    /// the last seat alone still holds cards while every
    /// other seat shares the winner's 0, and 1, 2, or
    /// `SEATS` under stop-on-first-out, where the
    /// winner's 0 is unique and the seats still holding
    /// cards may all differ (every seat in a smallest
    /// tie of 1), one pair of them may tie (the winner
    /// and the remaining seat are the unique ones), or
    /// all three may tie (the winner alone is unique).
    /// The fields are public, so counting multiplicities
    /// in `results[hand - 1]`'s `cards_left` unchecked
    /// panics for hand 0 or a hand past the recorded
    /// ones, and labels a count from a hand-built or
    /// restored run no sequence of dealt hands could
    /// produce. Like [`Self::result_for_hand`], a run
    /// whose numbering disagrees with its results, that
    /// carries a recorded result not genuine under
    /// either ending, or whose recorded results disagree
    /// with the hands it folded reports no count for any
    /// hand, and a `hand` outside the recorded range
    /// likewise has no count.
    #[must_use]
    pub fn seats_with_min_tie_size_cards_left_for_hand(&self, hand: u32) -> Option<u8> {
        let counts = self.cards_left_by_seat_for_hand(hand)?;
        let sizes: Vec<usize> = counts
            .iter()
            .map(|count| counts.iter().filter(|other| *other == count).count())
            .collect();
        let minimum = sizes.iter().min()?;
        u8::try_from(sizes.iter().filter(|size| *size == minimum).count()).ok()
    }

    /// How many seats belonged to a smallest tie when
    /// 1-based recorded hand `hand` ended, strictly
    /// validated: the outer `Option` says whether this
    /// run's history can be trusted at all, and the inner
    /// one is exactly
    /// [`Self::seats_with_min_tie_size_cards_left_for_hand`].
    /// That helper reports `None` both for a `hand`
    /// outside the recorded range of a genuine run — hand
    /// 1 of a fresh run included — and for a run whose
    /// numbering disagrees with its results, that carries
    /// a recorded result not genuine under either ending,
    /// or whose recorded results disagree with the hands
    /// it folded, so a caller rendering or persisting a
    /// hand's count cannot tell "no such hand yet" from
    /// "this history cannot be trusted". Like
    /// [`Self::validated_seats_with_max_tie_size_cards_left_for_hand`],
    /// this reports no answer at all (outer `None`) for
    /// such a disowned run; a genuine run reports
    /// `Some(Some(count))` for a recorded hand, genuine
    /// under either ending, and `Some(None)` for a
    /// `hand` outside the recorded range. The count is
    /// the number of entries of
    /// [`Self::validated_cards_left_by_seat_for_hand`]
    /// (equivalently
    /// [`Self::validated_cards_left_by_position_for_hand`])
    /// whose multiplicity equals
    /// [`Self::validated_min_tie_size_cards_left_for_hand`]:
    /// `SEATS` exactly when
    /// [`Self::validated_all_unique_cards_left_for_hand`]
    /// is true, and otherwise, for a genuine hand,
    /// exactly
    /// [`Self::validated_seats_with_unique_cards_left_for_hand`],
    /// the smallest-tie-seats scalar companion to the
    /// by-seat and by-position arrays alongside
    /// [`Self::validated_seats_with_max_tie_size_cards_left_for_hand`].
    #[must_use]
    pub fn validated_seats_with_min_tie_size_cards_left_for_hand(
        &self,
        hand: u32,
    ) -> Option<Option<u8>> {
        self.completed_hands()?;
        Some(self.seats_with_min_tie_size_cards_left_for_hand(hand))
    }

    /// Whether two different numbers of cards left were
    /// each held by the same number of seats when 1-based
    /// recorded hand `hand` ended: whether the distinct
    /// multiplicities of the entries of
    /// [`Self::cards_left_by_seat_for_hand`] repeat, so it
    /// is likewise that answer over
    /// [`Self::cards_left_by_position_for_hand`], and
    /// exactly whether
    /// [`Self::distinct_tie_sizes_cards_left_for_hand`] is
    /// below [`Self::distinct_cards_left_for_hand`]. A
    /// genuine hand always reports false under the
    /// standard ending, where the seats that went out
    /// form a tie of 3 on the winner's 0 and the last
    /// seat alone still holds cards (tie sizes 3 and 1),
    /// and under stop-on-first-out reports true exactly
    /// when at least two seats hold a unique count — the
    /// winner plus another seat when one pair of the
    /// seats still holding cards ties, or every seat
    /// when those seats all differ — and false when all
    /// three seats still holding cards tie (tie sizes 3
    /// and 1 again). The fields are public, so counting
    /// multiplicities in `results[hand - 1]`'s
    /// `cards_left` unchecked panics for hand 0 or a hand
    /// past the recorded ones, and labels an answer from
    /// a hand-built or restored run no sequence of dealt
    /// hands could produce. Like
    /// [`Self::result_for_hand`], a run whose numbering
    /// disagrees with its results, that carries a
    /// recorded result not genuine under either ending,
    /// or whose recorded results disagree with the hands
    /// it folded reports no answer for any hand, and a
    /// `hand` outside the recorded range likewise has no
    /// answer.
    #[must_use]
    pub fn has_repeated_tie_size_cards_left_for_hand(&self, hand: u32) -> Option<bool> {
        let counts = self.cards_left_by_seat_for_hand(hand)?;
        let mut sizes: Vec<usize> = Vec::new();
        for (index, count) in counts.iter().enumerate() {
            if counts[..index].contains(count) {
                continue;
            }
            sizes.push(counts.iter().filter(|other| *other == count).count());
        }
        let mut distinct = sizes.clone();
        distinct.sort_unstable();
        distinct.dedup();
        Some(distinct.len() < sizes.len())
    }

    /// Whether two different numbers of cards left were
    /// each held by the same number of seats when 1-based
    /// recorded hand `hand` ended, strictly validated:
    /// the outer `Option` says whether this run's history
    /// can be trusted at all, and the inner one is
    /// exactly
    /// [`Self::has_repeated_tie_size_cards_left_for_hand`].
    /// That helper reports `None` both for a `hand`
    /// outside the recorded range of a genuine run — hand
    /// 1 of a fresh run included — and for a run whose
    /// numbering disagrees with its results, that carries
    /// a recorded result not genuine under either ending,
    /// or whose recorded results disagree with the hands
    /// it folded, so a caller rendering or persisting a
    /// hand's answer cannot tell "no such hand yet" from
    /// "this history cannot be trusted". Like
    /// [`Self::validated_seats_with_min_tie_size_cards_left_for_hand`],
    /// this reports no answer at all (outer `None`) for
    /// such a disowned run; a genuine run reports
    /// `Some(Some(repeated))` for a recorded hand,
    /// genuine under either ending, and `Some(None)` for
    /// a `hand` outside the recorded range. The answer
    /// is true exactly when
    /// [`Self::validated_distinct_tie_sizes_cards_left_for_hand`]
    /// is below
    /// [`Self::validated_distinct_cards_left_for_hand`],
    /// and, for a genuine hand, exactly when
    /// [`Self::validated_seats_with_unique_cards_left_for_hand`]
    /// is at least 2, the repeated-tie-size boolean
    /// companion to the by-seat and by-position arrays
    /// alongside
    /// [`Self::validated_seats_with_min_tie_size_cards_left_for_hand`].
    #[must_use]
    pub fn validated_has_repeated_tie_size_cards_left_for_hand(
        &self,
        hand: u32,
    ) -> Option<Option<bool>> {
        self.completed_hands()?;
        Some(self.has_repeated_tie_size_cards_left_for_hand(hand))
    }

    /// Whether every distinct number of cards left was
    /// held by a different number of seats when 1-based
    /// recorded hand `hand` ended: whether the distinct
    /// multiplicities of the entries of
    /// [`Self::cards_left_by_seat_for_hand`] are all
    /// different, so it is likewise that answer over
    /// [`Self::cards_left_by_position_for_hand`], exactly
    /// whether
    /// [`Self::distinct_tie_sizes_cards_left_for_hand`]
    /// equals [`Self::distinct_cards_left_for_hand`],
    /// and the negation of
    /// [`Self::has_repeated_tie_size_cards_left_for_hand`].
    /// A genuine hand always reports true under the
    /// standard ending, where the seats that went out
    /// form a tie of 3 on the winner's 0 and the last
    /// seat alone still holds cards (tie sizes 3 and 1),
    /// and under stop-on-first-out reports true exactly
    /// when all three seats still holding cards tie (tie
    /// sizes 3 and 1 again), and false when at least two
    /// seats hold a unique count — the winner plus
    /// another seat when one pair of the seats still
    /// holding cards ties, or every seat when those
    /// seats all differ. The fields are public, so
    /// counting multiplicities in `results[hand - 1]`'s
    /// `cards_left` unchecked panics for hand 0 or a hand
    /// past the recorded ones, and labels an answer from
    /// a hand-built or restored run no sequence of dealt
    /// hands could produce. Like
    /// [`Self::result_for_hand`], a run whose numbering
    /// disagrees with its results, that carries a
    /// recorded result not genuine under either ending,
    /// or whose recorded results disagree with the hands
    /// it folded reports no answer for any hand, and a
    /// `hand` outside the recorded range likewise has no
    /// answer.
    #[must_use]
    pub fn all_tie_sizes_unique_cards_left_for_hand(&self, hand: u32) -> Option<bool> {
        Some(
            self.distinct_tie_sizes_cards_left_for_hand(hand)?
                == self.distinct_cards_left_for_hand(hand)?,
        )
    }

    /// Whether every distinct number of cards left was
    /// held by a different number of seats when 1-based
    /// recorded hand `hand` ended, strictly validated:
    /// the outer `Option` says whether this run's history
    /// can be trusted at all, and the inner one is
    /// exactly
    /// [`Self::all_tie_sizes_unique_cards_left_for_hand`].
    /// That helper reports `None` both for a `hand`
    /// outside the recorded range of a genuine run — hand
    /// 1 of a fresh run included — and for a run whose
    /// numbering disagrees with its results, that carries
    /// a recorded result not genuine under either ending,
    /// or whose recorded results disagree with the hands
    /// it folded, so a caller rendering or persisting a
    /// hand's answer cannot tell "no such hand yet" from
    /// "this history cannot be trusted". Like
    /// [`Self::validated_has_repeated_tie_size_cards_left_for_hand`],
    /// this reports no answer at all (outer `None`) for
    /// such a disowned run; a genuine run reports
    /// `Some(Some(unique))` for a recorded hand, genuine
    /// under either ending, and `Some(None)` for a
    /// `hand` outside the recorded range. The answer
    /// is true exactly when
    /// [`Self::validated_distinct_tie_sizes_cards_left_for_hand`]
    /// equals
    /// [`Self::validated_distinct_cards_left_for_hand`],
    /// and, for a genuine hand, exactly when
    /// [`Self::validated_seats_with_unique_cards_left_for_hand`]
    /// is at most 1, the all-tie-sizes-unique boolean
    /// companion to the by-seat and by-position arrays
    /// alongside
    /// [`Self::validated_has_repeated_tie_size_cards_left_for_hand`].
    #[must_use]
    pub fn validated_all_tie_sizes_unique_cards_left_for_hand(
        &self,
        hand: u32,
    ) -> Option<Option<bool>> {
        self.completed_hands()?;
        Some(self.all_tie_sizes_unique_cards_left_for_hand(hand))
    }

    /// Whether every distinct number of cards left was
    /// held by a number of seats that another distinct
    /// number of cards left was also held by when 1-based
    /// recorded hand `hand` ended: whether every distinct
    /// multiplicity of the entries of
    /// [`Self::cards_left_by_seat_for_hand`] repeats
    /// among those multiplicities, so it is likewise that
    /// answer over
    /// [`Self::cards_left_by_position_for_hand`], and
    /// the all-repeated companion to
    /// [`Self::all_tie_sizes_unique_cards_left_for_hand`]
    /// (neither is the negation of the other, nor of
    /// [`Self::has_repeated_tie_size_cards_left_for_hand`]).
    /// A genuine hand always reports false under the
    /// standard ending, where the seats that went out
    /// form a tie of 3 on the winner's 0 and the last
    /// seat alone still holds cards (tie sizes 3 and 1,
    /// each held by one distinct count), and under
    /// stop-on-first-out reports true exactly when every
    /// seat holds a unique count (tie size 1 for every
    /// distinct count), and false when all three seats
    /// still holding cards tie (tie sizes 3 and 1 again)
    /// or one pair of them ties (tie sizes 2, 1, and 1,
    /// where tie size 2 is held by one distinct count).
    /// The fields are public, so counting multiplicities
    /// in `results[hand - 1]`'s `cards_left` unchecked
    /// panics for hand 0 or a hand past the recorded
    /// ones, and labels an answer from a hand-built or
    /// restored run no sequence of dealt hands could
    /// produce. Like [`Self::result_for_hand`], a run
    /// whose numbering disagrees with its results, that
    /// carries a recorded result not genuine under
    /// either ending, or whose recorded results disagree
    /// with the hands it folded reports no answer for
    /// any hand, and a `hand` outside the recorded
    /// range likewise has no answer.
    #[must_use]
    pub fn all_tie_sizes_repeated_cards_left_for_hand(&self, hand: u32) -> Option<bool> {
        let counts = self.cards_left_by_seat_for_hand(hand)?;
        let mut sizes: Vec<usize> = Vec::new();
        for (index, count) in counts.iter().enumerate() {
            if counts[..index].contains(count) {
                continue;
            }
            sizes.push(counts.iter().filter(|other| *other == count).count());
        }
        Some(
            sizes
                .iter()
                .all(|size| sizes.iter().filter(|other| *other == size).count() >= 2),
        )
    }

    /// Whether every distinct number of cards left was
    /// held by a number of seats that another distinct
    /// number of cards left was also held by when 1-based
    /// recorded hand `hand` ended, strictly validated:
    /// the outer `Option` says whether this run's
    /// history can be trusted at all, and the inner one
    /// is exactly
    /// [`Self::all_tie_sizes_repeated_cards_left_for_hand`].
    /// That helper reports `None` both for a `hand`
    /// outside the recorded range of a genuine run —
    /// hand 1 of a fresh run included — and for a run
    /// whose numbering disagrees with its results, that
    /// carries a recorded result not genuine under
    /// either ending, or whose recorded results disagree
    /// with the hands it folded, so a caller rendering
    /// or persisting a hand's answer cannot tell "no
    /// such hand yet" from "this history cannot be
    /// trusted". Like
    /// [`Self::validated_all_tie_sizes_unique_cards_left_for_hand`],
    /// this reports no answer at all (outer `None`) for
    /// such a disowned run; a genuine run reports
    /// `Some(Some(repeated))` for a recorded hand,
    /// genuine under either ending, and `Some(None)`
    /// for a `hand` outside the recorded range. For a
    /// genuine hand the answer is true exactly when
    /// [`Self::validated_distinct_tie_sizes_cards_left_for_hand`]
    /// is 1 (equivalently
    /// [`Self::validated_all_unique_cards_left_for_hand`]
    /// is true and
    /// [`Self::validated_seats_with_unique_cards_left_for_hand`]
    /// is `SEATS`), the all-tie-sizes-repeated boolean
    /// companion to the by-seat and by-position arrays
    /// alongside
    /// [`Self::validated_all_tie_sizes_unique_cards_left_for_hand`].
    #[must_use]
    pub fn validated_all_tie_sizes_repeated_cards_left_for_hand(
        &self,
        hand: u32,
    ) -> Option<Option<bool>> {
        self.completed_hands()?;
        Some(self.all_tie_sizes_repeated_cards_left_for_hand(hand))
    }

    /// Whether some distinct number of cards left was
    /// held by a number of seats that another distinct
    /// number of cards left was also held by, and some
    /// distinct number of cards left was held by a
    /// number of seats no other distinct number was held
    /// by, when 1-based recorded hand `hand` ended:
    /// whether the multiplicities of the entries of
    /// [`Self::cards_left_by_seat_for_hand`] are mixed
    /// between repeated and unique, so it is likewise
    /// that answer over
    /// [`Self::cards_left_by_position_for_hand`], and
    /// the mixed companion to
    /// [`Self::all_tie_sizes_unique_cards_left_for_hand`]
    /// and
    /// [`Self::all_tie_sizes_repeated_cards_left_for_hand`]
    /// (true exactly when neither of those holds). A
    /// genuine hand always reports false under the
    /// standard ending, where the seats that went out
    /// form a tie of 3 on the winner's 0 and the last
    /// seat alone still holds cards (tie sizes 3 and 1,
    /// each held by one distinct count, so no tie size
    /// repeats), and under stop-on-first-out reports
    /// true exactly when one pair of the seats still
    /// holding cards ties (tie sizes 2, 1, and 1, where
    /// tie size 1 repeats and tie size 2 is held by one
    /// distinct count), and false when every seat holds
    /// a unique count (tie size 1 for every distinct
    /// count, so no tie size is unique) or all three
    /// seats still holding cards tie (tie sizes 3 and 1
    /// again). The fields are public, so counting
    /// multiplicities in `results[hand - 1]`'s
    /// `cards_left` unchecked panics for hand 0 or a
    /// hand past the recorded ones, and labels an answer
    /// from a hand-built or restored run no sequence of
    /// dealt hands could produce. Like
    /// [`Self::result_for_hand`], a run whose numbering
    /// disagrees with its results, that carries a
    /// recorded result not genuine under either ending,
    /// or whose recorded results disagree with the hands
    /// it folded reports no answer for any hand, and a
    /// `hand` outside the recorded range likewise has no
    /// answer.
    #[must_use]
    pub fn has_mixed_tie_sizes_cards_left_for_hand(&self, hand: u32) -> Option<bool> {
        Some(
            !self.all_tie_sizes_unique_cards_left_for_hand(hand)?
                && !self.all_tie_sizes_repeated_cards_left_for_hand(hand)?,
        )
    }

    /// Whether some distinct number of cards left was
    /// held by a number of seats that another distinct
    /// number of cards left was also held by, and some
    /// distinct number of cards left was held by a
    /// number of seats no other distinct number was held
    /// by, when 1-based recorded hand `hand` ended,
    /// strictly validated: the outer `Option` says
    /// whether this run's history can be trusted at all,
    /// and the inner one is exactly
    /// [`Self::has_mixed_tie_sizes_cards_left_for_hand`].
    /// That helper reports `None` both for a `hand`
    /// outside the recorded range of a genuine run —
    /// hand 1 of a fresh run included — and for a run
    /// whose numbering disagrees with its results, that
    /// carries a recorded result not genuine under
    /// either ending, or whose recorded results disagree
    /// with the hands it folded, so a caller rendering
    /// or persisting a hand's answer cannot tell "no
    /// such hand yet" from "this history cannot be
    /// trusted". Like
    /// [`Self::validated_all_tie_sizes_repeated_cards_left_for_hand`],
    /// this reports no answer at all (outer `None`) for
    /// such a disowned run; a genuine run reports
    /// `Some(Some(mixed))` for a recorded hand, genuine
    /// under either ending, and `Some(None)` for a
    /// `hand` outside the recorded range. The answer is
    /// true exactly when neither
    /// [`Self::validated_all_tie_sizes_unique_cards_left_for_hand`]
    /// nor
    /// [`Self::validated_all_tie_sizes_repeated_cards_left_for_hand`]
    /// is, the mixed-tie-sizes boolean companion to the
    /// by-seat and by-position arrays alongside
    /// [`Self::validated_all_tie_sizes_repeated_cards_left_for_hand`].
    #[must_use]
    pub fn validated_has_mixed_tie_sizes_cards_left_for_hand(
        &self,
        hand: u32,
    ) -> Option<Option<bool>> {
        self.completed_hands()?;
        Some(self.has_mixed_tie_sizes_cards_left_for_hand(hand))
    }

    /// How many seats held a number of cards left that
    /// was held by a number of seats another distinct
    /// number of cards left was also held by, when
    /// 1-based recorded hand `hand` ended: the number
    /// of entries of
    /// [`Self::cards_left_by_seat_for_hand`] whose
    /// multiplicity is itself repeated among the
    /// multiplicities of the distinct entries, so it is
    /// likewise that count over
    /// [`Self::cards_left_by_position_for_hand`], and
    /// the count companion to
    /// [`Self::has_repeated_tie_size_cards_left_for_hand`]
    /// (positive exactly when that holds). A genuine
    /// hand always reports 0 under the standard ending,
    /// where the seats that went out form a tie of 3 on
    /// the winner's 0 and the last seat alone still
    /// holds cards (tie sizes 3 and 1, each held by one
    /// distinct count), and under stop-on-first-out
    /// reports 2 exactly when one pair of the seats
    /// still holding cards ties (tie sizes 2, 1, and 1,
    /// where the two seats in a tie of 1 are counted),
    /// `SEATS` when every seat holds a unique count
    /// (tie size 1 for every distinct count), and 0
    /// when all three seats still holding cards tie
    /// (tie sizes 3 and 1 again). The fields are public,
    /// so counting multiplicities in
    /// `results[hand - 1]`'s `cards_left` unchecked
    /// panics for hand 0 or a hand past the recorded
    /// ones, and labels a count from a hand-built or
    /// restored run no sequence of dealt hands could
    /// produce. Like [`Self::result_for_hand`], a run
    /// whose numbering disagrees with its results, that
    /// carries a recorded result not genuine under
    /// either ending, or whose recorded results
    /// disagree with the hands it folded reports no
    /// count for any hand, and a `hand` outside the
    /// recorded range likewise has no count.
    #[must_use]
    pub fn seats_with_repeated_tie_size_cards_left_for_hand(&self, hand: u32) -> Option<u8> {
        let counts = self.cards_left_by_seat_for_hand(hand)?;
        let mut sizes: Vec<usize> = Vec::new();
        for (index, count) in counts.iter().enumerate() {
            if !counts[..index].contains(count) {
                sizes.push(counts.iter().filter(|other| *other == count).count());
            }
        }
        u8::try_from(
            counts
                .iter()
                .filter(|count| {
                    let size = counts.iter().filter(|other| *other == *count).count();
                    sizes.iter().filter(|other| **other == size).count() >= 2
                })
                .count(),
        )
        .ok()
    }

    /// How many seats held a number of cards left that
    /// was held by a number of seats another distinct
    /// number of cards left was also held by, when
    /// 1-based recorded hand `hand` ended, strictly
    /// validated: the outer `Option` says whether this
    /// run's history can be trusted at all, and the
    /// inner one is exactly
    /// [`Self::seats_with_repeated_tie_size_cards_left_for_hand`].
    /// That helper reports `None` both for a `hand`
    /// outside the recorded range of a genuine run —
    /// hand 1 of a fresh run included — and for a run
    /// whose numbering disagrees with its results, that
    /// carries a recorded result not genuine under
    /// either ending, or whose recorded results
    /// disagree with the hands it folded, so a caller
    /// rendering or persisting a hand's count cannot
    /// tell "no such hand yet" from "this history
    /// cannot be trusted". Like
    /// [`Self::validated_has_mixed_tie_sizes_cards_left_for_hand`],
    /// this reports no answer at all (outer `None`) for
    /// such a disowned run; a genuine run reports
    /// `Some(Some(count))` for a recorded hand, genuine
    /// under either ending, and `Some(None)` for a
    /// `hand` outside the recorded range. The count is
    /// positive exactly when
    /// [`Self::validated_has_repeated_tie_size_cards_left_for_hand`]
    /// is true, the repeated-tie-size-seats count
    /// companion to the by-seat and by-position arrays
    /// alongside
    /// [`Self::validated_has_mixed_tie_sizes_cards_left_for_hand`].
    #[must_use]
    pub fn validated_seats_with_repeated_tie_size_cards_left_for_hand(
        &self,
        hand: u32,
    ) -> Option<Option<u8>> {
        self.completed_hands()?;
        Some(self.seats_with_repeated_tie_size_cards_left_for_hand(hand))
    }

    /// How many seats held a number of cards left that
    /// was held by a number of seats no other distinct
    /// number of cards left was held by, when 1-based
    /// recorded hand `hand` ended: the number of
    /// entries of [`Self::cards_left_by_seat_for_hand`]
    /// whose multiplicity is unique among the
    /// multiplicities of the distinct entries, so it is
    /// likewise that count over
    /// [`Self::cards_left_by_position_for_hand`], and
    /// exactly `SEATS` minus
    /// [`Self::seats_with_repeated_tie_size_cards_left_for_hand`].
    /// A genuine hand always reports `SEATS` under the
    /// standard ending, where the seats that went out
    /// form a tie of 3 on the winner's 0 and the last
    /// seat alone still holds cards (tie sizes 3 and 1,
    /// each held by one distinct count), and under
    /// stop-on-first-out reports 2 exactly when one pair
    /// of the seats still holding cards ties (tie sizes
    /// 2, 1, and 1, where the two seats in the tie of 2
    /// are counted), 0 when every seat holds a unique
    /// count (tie size 1 for every distinct count), and
    /// `SEATS` when all three seats still holding cards
    /// tie (tie sizes 3 and 1 again). The fields are
    /// public, so counting multiplicities in
    /// `results[hand - 1]`'s `cards_left` unchecked
    /// panics for hand 0 or a hand past the recorded
    /// ones, and labels a count from a hand-built or
    /// restored run no sequence of dealt hands could
    /// produce. Like [`Self::result_for_hand`], a run
    /// whose numbering disagrees with its results, that
    /// carries a recorded result not genuine under
    /// either ending, or whose recorded results
    /// disagree with the hands it folded reports no
    /// count for any hand, and a `hand` outside the
    /// recorded range likewise has no count.
    #[must_use]
    pub fn seats_with_unique_tie_size_cards_left_for_hand(&self, hand: u32) -> Option<u8> {
        let counts = self.cards_left_by_seat_for_hand(hand)?;
        let mut sizes: Vec<usize> = Vec::new();
        for (index, count) in counts.iter().enumerate() {
            if !counts[..index].contains(count) {
                sizes.push(counts.iter().filter(|other| *other == count).count());
            }
        }
        u8::try_from(
            counts
                .iter()
                .filter(|count| {
                    let size = counts.iter().filter(|other| *other == *count).count();
                    sizes.iter().filter(|other| **other == size).count() == 1
                })
                .count(),
        )
        .ok()
    }

    /// How many seats held a number of cards left that
    /// was held by a number of seats no other distinct
    /// number of cards left was held by, when 1-based
    /// recorded hand `hand` ended, strictly validated:
    /// the outer `Option` says whether this run's
    /// history can be trusted at all, and the inner one
    /// is exactly
    /// [`Self::seats_with_unique_tie_size_cards_left_for_hand`].
    /// That helper reports `None` both for a `hand`
    /// outside the recorded range of a genuine run —
    /// hand 1 of a fresh run included — and for a run
    /// whose numbering disagrees with its results, that
    /// carries a recorded result not genuine under
    /// either ending, or whose recorded results
    /// disagree with the hands it folded, so a caller
    /// rendering or persisting a hand's count cannot
    /// tell "no such hand yet" from "this history
    /// cannot be trusted". Like
    /// [`Self::validated_seats_with_repeated_tie_size_cards_left_for_hand`],
    /// this reports no answer at all (outer `None`) for
    /// such a disowned run; a genuine run reports
    /// `Some(Some(count))` for a recorded hand, genuine
    /// under either ending, and `Some(None)` for a
    /// `hand` outside the recorded range. The count is
    /// positive exactly when
    /// [`Self::validated_all_tie_sizes_repeated_cards_left_for_hand`]
    /// is false, and exactly `SEATS` minus
    /// [`Self::validated_seats_with_repeated_tie_size_cards_left_for_hand`],
    /// the unique-tie-size-seats count companion to the
    /// by-seat and by-position arrays alongside
    /// [`Self::validated_seats_with_repeated_tie_size_cards_left_for_hand`].
    #[must_use]
    pub fn validated_seats_with_unique_tie_size_cards_left_for_hand(
        &self,
        hand: u32,
    ) -> Option<Option<u8>> {
        self.completed_hands()?;
        Some(self.seats_with_unique_tie_size_cards_left_for_hand(hand))
    }

    /// Whether some distinct number of cards left was
    /// held by a number of seats no other distinct
    /// number of cards left was held by, when 1-based
    /// recorded hand `hand` ended: whether some
    /// multiplicity of the entries of
    /// [`Self::cards_left_by_seat_for_hand`] is unique
    /// among the multiplicities of the distinct
    /// entries, so it is likewise that answer over
    /// [`Self::cards_left_by_position_for_hand`],
    /// exactly whether
    /// [`Self::seats_with_unique_tie_size_cards_left_for_hand`]
    /// is positive, and the negation of
    /// [`Self::all_tie_sizes_repeated_cards_left_for_hand`].
    /// A genuine hand always reports true under the
    /// standard ending, where the seats that went out
    /// form a tie of 3 on the winner's 0 and the last
    /// seat alone still holds cards (tie sizes 3 and 1,
    /// each held by one distinct count), and under
    /// stop-on-first-out reports true exactly when one
    /// pair of the seats still holding cards ties (tie
    /// sizes 2, 1, and 1, where tie size 2 is held by
    /// one distinct count) or all three seats still
    /// holding cards tie (tie sizes 3 and 1 again), and
    /// false when every seat holds a unique count (tie
    /// size 1 for every distinct count). The fields are
    /// public, so counting multiplicities in
    /// `results[hand - 1]`'s `cards_left` unchecked
    /// panics for hand 0 or a hand past the recorded
    /// ones, and labels an answer from a hand-built or
    /// restored run no sequence of dealt hands could
    /// produce. Like [`Self::result_for_hand`], a run
    /// whose numbering disagrees with its results, that
    /// carries a recorded result not genuine under
    /// either ending, or whose recorded results
    /// disagree with the hands it folded reports no
    /// answer for any hand, and a `hand` outside the
    /// recorded range likewise has no answer.
    #[must_use]
    pub fn has_unique_tie_size_cards_left_for_hand(&self, hand: u32) -> Option<bool> {
        Some(self.seats_with_unique_tie_size_cards_left_for_hand(hand)? > 0)
    }

    /// Whether some distinct number of cards left was
    /// held by a number of seats no other distinct
    /// number of cards left was held by, when 1-based
    /// recorded hand `hand` ended, strictly validated:
    /// the outer `Option` says whether this run's
    /// history can be trusted at all, and the inner one
    /// is exactly
    /// [`Self::has_unique_tie_size_cards_left_for_hand`].
    /// That helper reports `None` both for a `hand`
    /// outside the recorded range of a genuine run —
    /// hand 1 of a fresh run included — and for a run
    /// whose numbering disagrees with its results, that
    /// carries a recorded result not genuine under
    /// either ending, or whose recorded results
    /// disagree with the hands it folded, so a caller
    /// rendering or persisting a hand's answer cannot
    /// tell "no such hand yet" from "this history
    /// cannot be trusted". Like
    /// [`Self::validated_seats_with_unique_tie_size_cards_left_for_hand`],
    /// this reports no answer at all (outer `None`) for
    /// such a disowned run; a genuine run reports
    /// `Some(Some(unique))` for a recorded hand,
    /// genuine under either ending, and `Some(None)`
    /// for a `hand` outside the recorded range. The
    /// answer is true exactly when
    /// [`Self::validated_seats_with_unique_tie_size_cards_left_for_hand`]
    /// is positive, and exactly when
    /// [`Self::validated_all_tie_sizes_repeated_cards_left_for_hand`]
    /// is false, the unique-tie-size boolean companion
    /// to the by-seat and by-position arrays alongside
    /// [`Self::validated_seats_with_unique_tie_size_cards_left_for_hand`].
    #[must_use]
    pub fn validated_has_unique_tie_size_cards_left_for_hand(
        &self,
        hand: u32,
    ) -> Option<Option<bool>> {
        self.completed_hands()?;
        Some(self.has_unique_tie_size_cards_left_for_hand(hand))
    }

    /// Whether every seat held a number of cards left
    /// that was held by a number of seats no other
    /// distinct number of cards left was held by, when
    /// 1-based recorded hand `hand` ended: whether
    /// [`Self::seats_with_unique_tie_size_cards_left_for_hand`]
    /// is `SEATS`, so it is likewise that answer over
    /// [`Self::cards_left_by_position_for_hand`], true
    /// exactly when
    /// [`Self::all_tie_sizes_unique_cards_left_for_hand`]
    /// is true and exactly when
    /// [`Self::has_repeated_tie_size_cards_left_for_hand`]
    /// is false. A genuine hand always reports true
    /// under the standard ending, where the seats that
    /// went out form a tie of 3 on the winner's 0 and
    /// the last seat alone still holds cards (tie sizes
    /// 3 and 1, each held by one distinct count); under
    /// stop-on-first-out it reports true exactly when
    /// all three seats still holding cards tie (tie
    /// sizes 3 and 1 again), and false when one pair of
    /// them ties (tie sizes 2, 1, and 1) or every seat
    /// holds a unique count (tie size 1 for every
    /// distinct count). The fields are public, so
    /// answering from `results[hand - 1]`'s `cards_left`
    /// unchecked panics for hand 0 or a hand past the
    /// recorded ones, and labels an answer from a
    /// hand-built or restored run no sequence of dealt
    /// hands could produce. Like
    /// [`Self::result_for_hand`], a run whose numbering
    /// disagrees with its results, that carries a
    /// recorded result not genuine under either ending,
    /// or whose recorded results disagree with the
    /// hands it folded reports no answer for any hand,
    /// and a `hand` outside the recorded range likewise
    /// has no answer.
    #[must_use]
    pub fn all_seats_with_unique_tie_size_cards_left_for_hand(&self, hand: u32) -> Option<bool> {
        Some(self.seats_with_unique_tie_size_cards_left_for_hand(hand)? == SEATS)
    }

    /// Whether every seat held a number of cards left
    /// that was held by a number of seats no other
    /// distinct number of cards left was held by, when
    /// 1-based recorded hand `hand` ended, strictly
    /// validated: the outer `Option` says whether this
    /// run's history can be trusted at all, and the
    /// inner one is exactly
    /// [`Self::all_seats_with_unique_tie_size_cards_left_for_hand`].
    /// That helper reports `None` both for a `hand`
    /// outside the recorded range of a genuine run —
    /// hand 1 of a fresh run included — and for a run
    /// whose numbering disagrees with its results, that
    /// carries a recorded result not genuine under
    /// either ending, or whose recorded results disagree
    /// with the hands it folded, so a caller rendering
    /// or persisting a hand's answer cannot tell "no
    /// such hand yet" from "this history cannot be
    /// trusted". Like
    /// [`Self::validated_has_unique_tie_size_cards_left_for_hand`],
    /// this reports no answer at all (outer `None`) for
    /// such a disowned run; a genuine run reports
    /// `Some(Some(answer))` for a recorded hand, genuine
    /// under either ending, and `Some(None)` for a
    /// `hand` outside the recorded range. The answer is
    /// true exactly when
    /// [`Self::validated_seats_with_unique_tie_size_cards_left_for_hand`]
    /// is `SEATS`, exactly when
    /// [`Self::validated_all_tie_sizes_unique_cards_left_for_hand`]
    /// is true, and exactly when
    /// [`Self::validated_has_repeated_tie_size_cards_left_for_hand`]
    /// is false, the all-seats-with-unique-tie-size
    /// boolean companion to the by-seat and by-position
    /// arrays alongside
    /// [`Self::validated_has_unique_tie_size_cards_left_for_hand`].
    #[must_use]
    pub fn validated_all_seats_with_unique_tie_size_cards_left_for_hand(
        &self,
        hand: u32,
    ) -> Option<Option<bool>> {
        self.completed_hands()?;
        Some(self.all_seats_with_unique_tie_size_cards_left_for_hand(hand))
    }

    /// Whether every seat held a number of cards left
    /// that was held by a number of seats another
    /// distinct number of cards left was also held by,
    /// when 1-based recorded hand `hand` ended: whether
    /// [`Self::seats_with_repeated_tie_size_cards_left_for_hand`]
    /// is `SEATS`, so it is likewise that answer over
    /// [`Self::cards_left_by_position_for_hand`], true
    /// exactly when
    /// [`Self::all_tie_sizes_repeated_cards_left_for_hand`]
    /// is true and exactly when
    /// [`Self::has_unique_tie_size_cards_left_for_hand`]
    /// is false (neither this nor
    /// [`Self::all_seats_with_unique_tie_size_cards_left_for_hand`]
    /// is the negation of the other). A genuine hand
    /// always reports false under the standard ending,
    /// where the seats that went out form a tie of 3 on
    /// the winner's 0 and the last seat alone still
    /// holds cards (tie sizes 3 and 1, each held by one
    /// distinct count); under stop-on-first-out it
    /// reports true exactly when every seat holds a
    /// unique count (tie size 1 for every distinct
    /// count), and false when one pair of the seats
    /// still holding cards ties (tie sizes 2, 1, and 1)
    /// or all three of them tie (tie sizes 3 and 1
    /// again). The fields are public, so answering from
    /// `results[hand - 1]`'s `cards_left` unchecked
    /// panics for hand 0 or a hand past the recorded
    /// ones, and labels an answer from a hand-built or
    /// restored run no sequence of dealt hands could
    /// produce. Like [`Self::result_for_hand`], a run
    /// whose numbering disagrees with its results, that
    /// carries a recorded result not genuine under
    /// either ending, or whose recorded results
    /// disagree with the hands it folded reports no
    /// answer for any hand, and a `hand` outside the
    /// recorded range likewise has no answer.
    #[must_use]
    pub fn all_seats_with_repeated_tie_size_cards_left_for_hand(&self, hand: u32) -> Option<bool> {
        Some(self.seats_with_repeated_tie_size_cards_left_for_hand(hand)? == SEATS)
    }

    /// Whether every seat held a number of cards left
    /// that was held by a number of seats another
    /// distinct number of cards left was also held by,
    /// when 1-based recorded hand `hand` ended, strictly
    /// validated: the outer `Option` says whether this
    /// run's history can be trusted at all, and the
    /// inner one is exactly
    /// [`Self::all_seats_with_repeated_tie_size_cards_left_for_hand`].
    /// That helper reports `None` both for a `hand`
    /// outside the recorded range of a genuine run —
    /// hand 1 of a fresh run included — and for a run
    /// whose numbering disagrees with its results, that
    /// carries a recorded result not genuine under
    /// either ending, or whose recorded results disagree
    /// with the hands it folded, so a caller rendering
    /// or persisting a hand's answer cannot tell "no
    /// such hand yet" from "this history cannot be
    /// trusted". Like
    /// [`Self::validated_all_seats_with_unique_tie_size_cards_left_for_hand`],
    /// this reports no answer at all (outer `None`) for
    /// such a disowned run; a genuine run reports
    /// `Some(Some(answer))` for a recorded hand, genuine
    /// under either ending, and `Some(None)` for a
    /// `hand` outside the recorded range. The answer is
    /// true exactly when
    /// [`Self::validated_seats_with_repeated_tie_size_cards_left_for_hand`]
    /// is `SEATS`, exactly when
    /// [`Self::validated_all_tie_sizes_repeated_cards_left_for_hand`]
    /// is true, and exactly when
    /// [`Self::validated_has_unique_tie_size_cards_left_for_hand`]
    /// is false, the all-seats-with-repeated-tie-size
    /// boolean companion to the by-seat and by-position
    /// arrays alongside
    /// [`Self::validated_all_seats_with_unique_tie_size_cards_left_for_hand`].
    #[must_use]
    pub fn validated_all_seats_with_repeated_tie_size_cards_left_for_hand(
        &self,
        hand: u32,
    ) -> Option<Option<bool>> {
        self.completed_hands()?;
        Some(self.all_seats_with_repeated_tie_size_cards_left_for_hand(hand))
    }

    /// Whether some seat held a number of cards left
    /// that was held by a number of seats no other
    /// distinct number of cards left was held by, and
    /// some seat held a number of cards left that was
    /// held by a number of seats another distinct
    /// number of cards left was also held by, when
    /// 1-based recorded hand `hand` ended: whether both
    /// [`Self::seats_with_unique_tie_size_cards_left_for_hand`]
    /// and
    /// [`Self::seats_with_repeated_tie_size_cards_left_for_hand`]
    /// are positive, so it is likewise that answer over
    /// [`Self::cards_left_by_position_for_hand`], true
    /// exactly when
    /// [`Self::has_mixed_tie_sizes_cards_left_for_hand`]
    /// is true, and exactly when neither
    /// [`Self::all_seats_with_unique_tie_size_cards_left_for_hand`]
    /// nor
    /// [`Self::all_seats_with_repeated_tie_size_cards_left_for_hand`]
    /// is. A genuine hand always reports false under
    /// the standard ending, where the seats that went
    /// out form a tie of 3 on the winner's 0 and the
    /// last seat alone still holds cards (tie sizes 3
    /// and 1, each held by one distinct count, so every
    /// seat has a unique tie size); under
    /// stop-on-first-out it reports true exactly when
    /// one pair of the seats still holding cards ties
    /// (tie sizes 2, 1, and 1, where the paired seats
    /// have a unique tie size and the other two seats
    /// a repeated one), and false when every seat holds
    /// a unique count (tie size 1 for every distinct
    /// count, so every seat has a repeated tie size)
    /// or all three of them tie (tie sizes 3 and 1
    /// again). The fields are public, so answering from
    /// `results[hand - 1]`'s `cards_left` unchecked
    /// panics for hand 0 or a hand past the recorded
    /// ones, and labels an answer from a hand-built or
    /// restored run no sequence of dealt hands could
    /// produce. Like [`Self::result_for_hand`], a run
    /// whose numbering disagrees with its results, that
    /// carries a recorded result not genuine under
    /// either ending, or whose recorded results
    /// disagree with the hands it folded reports no
    /// answer for any hand, and a `hand` outside the
    /// recorded range likewise has no answer.
    #[must_use]
    pub fn has_mixed_seats_with_tie_size_cards_left_for_hand(&self, hand: u32) -> Option<bool> {
        Some(
            self.seats_with_unique_tie_size_cards_left_for_hand(hand)? > 0
                && self.seats_with_repeated_tie_size_cards_left_for_hand(hand)? > 0,
        )
    }

    /// Whether some seat held a number of cards left
    /// that was held by a number of seats no other
    /// distinct number of cards left was held by, and
    /// some seat held a number of cards left that was
    /// held by a number of seats another distinct
    /// number of cards left was also held by, when
    /// 1-based recorded hand `hand` ended, strictly
    /// validated: the outer `Option` says whether this
    /// run's history can be trusted at all, and the
    /// inner one is exactly
    /// [`Self::has_mixed_seats_with_tie_size_cards_left_for_hand`].
    /// That helper reports `None` both for a `hand`
    /// outside the recorded range of a genuine run —
    /// hand 1 of a fresh run included — and for a run
    /// whose numbering disagrees with its results, that
    /// carries a recorded result not genuine under
    /// either ending, or whose recorded results disagree
    /// with the hands it folded, so a caller rendering
    /// or persisting a hand's answer cannot tell "no
    /// such hand yet" from "this history cannot be
    /// trusted". Like
    /// [`Self::validated_all_seats_with_repeated_tie_size_cards_left_for_hand`],
    /// this reports no answer at all (outer `None`) for
    /// such a disowned run; a genuine run reports
    /// `Some(Some(mixed))` for a recorded hand, genuine
    /// under either ending, and `Some(None)` for a
    /// `hand` outside the recorded range. The answer is
    /// true exactly when both
    /// [`Self::validated_seats_with_unique_tie_size_cards_left_for_hand`]
    /// and
    /// [`Self::validated_seats_with_repeated_tie_size_cards_left_for_hand`]
    /// are positive, exactly when
    /// [`Self::validated_has_mixed_tie_sizes_cards_left_for_hand`]
    /// is true, and exactly when neither
    /// [`Self::validated_all_seats_with_unique_tie_size_cards_left_for_hand`]
    /// nor
    /// [`Self::validated_all_seats_with_repeated_tie_size_cards_left_for_hand`]
    /// is, the mixed-seats-with-tie-size boolean
    /// companion to the by-seat and by-position arrays
    /// alongside
    /// [`Self::validated_all_seats_with_unique_tie_size_cards_left_for_hand`]
    /// and
    /// [`Self::validated_all_seats_with_repeated_tie_size_cards_left_for_hand`].
    #[must_use]
    pub fn validated_has_mixed_seats_with_tie_size_cards_left_for_hand(
        &self,
        hand: u32,
    ) -> Option<Option<bool>> {
        self.completed_hands()?;
        Some(self.has_mixed_seats_with_tie_size_cards_left_for_hand(hand))
    }

    /// How many distinct tie sizes the numbers of cards
    /// left had that no other distinct number of cards
    /// left shared, when 1-based recorded hand `hand`
    /// ended: the number of multiplicities of the
    /// distinct entries of
    /// [`Self::cards_left_by_seat_for_hand`] that occur
    /// exactly once among those multiplicities, so it
    /// is likewise that count over
    /// [`Self::cards_left_by_position_for_hand`], at
    /// most [`Self::distinct_tie_sizes_cards_left_for_hand`],
    /// and positive exactly when
    /// [`Self::has_unique_tie_size_cards_left_for_hand`]
    /// is true. A genuine hand always reports 2 under
    /// the standard ending, where the seats that went
    /// out form a tie of 3 on the winner's 0 and the
    /// last seat alone still holds cards (tie sizes 3
    /// and 1, each held by one distinct count), and
    /// under stop-on-first-out reports 1 exactly when
    /// one pair of the seats still holding cards ties
    /// (tie sizes 2, 1, and 1, where only tie size 2 is
    /// held by one distinct count), 0 when every seat
    /// holds a unique count (tie size 1 for every
    /// distinct count), and 2 when all three seats
    /// still holding cards tie (tie sizes 3 and 1
    /// again). The fields are public, so counting
    /// multiplicities in `results[hand - 1]`'s
    /// `cards_left` unchecked panics for hand 0 or a
    /// hand past the recorded ones, and labels a count
    /// from a hand-built or restored run no sequence of
    /// dealt hands could produce. Like
    /// [`Self::result_for_hand`], a run whose numbering
    /// disagrees with its results, that carries a
    /// recorded result not genuine under either ending,
    /// or whose recorded results disagree with the
    /// hands it folded reports no count for any hand,
    /// and a `hand` outside the recorded range likewise
    /// has no count.
    #[must_use]
    pub fn distinct_unique_tie_sizes_cards_left_for_hand(&self, hand: u32) -> Option<u8> {
        let counts = self.cards_left_by_seat_for_hand(hand)?;
        let mut sizes: Vec<usize> = Vec::new();
        for (index, count) in counts.iter().enumerate() {
            if !counts[..index].contains(count) {
                sizes.push(counts.iter().filter(|other| *other == count).count());
            }
        }
        u8::try_from(
            sizes
                .iter()
                .filter(|size| sizes.iter().filter(|other| *other == *size).count() == 1)
                .count(),
        )
        .ok()
    }

    /// How many distinct tie sizes the numbers of cards
    /// left had that no other distinct number of cards
    /// left shared, when 1-based recorded hand `hand`
    /// ended, strictly validated: the outer `Option`
    /// says whether this run's history can be trusted
    /// at all, and the inner one is exactly
    /// [`Self::distinct_unique_tie_sizes_cards_left_for_hand`].
    /// That helper reports `None` both for a `hand`
    /// outside the recorded range of a genuine run —
    /// hand 1 of a fresh run included — and for a run
    /// whose numbering disagrees with its results, that
    /// carries a recorded result not genuine under
    /// either ending, or whose recorded results
    /// disagree with the hands it folded, so a caller
    /// rendering or persisting a hand's count cannot
    /// tell "no such hand yet" from "this history
    /// cannot be trusted". Like
    /// [`Self::validated_has_unique_tie_size_cards_left_for_hand`],
    /// this reports no answer at all (outer `None`) for
    /// such a disowned run; a genuine run reports
    /// `Some(Some(count))` for a recorded hand, genuine
    /// under either ending, and `Some(None)` for a
    /// `hand` outside the recorded range. The count is
    /// positive exactly when
    /// [`Self::validated_has_unique_tie_size_cards_left_for_hand`]
    /// is true, and at most
    /// [`Self::validated_distinct_tie_sizes_cards_left_for_hand`],
    /// the distinct-unique-tie-sizes count companion to
    /// the by-seat and by-position arrays alongside
    /// [`Self::validated_has_unique_tie_size_cards_left_for_hand`].
    #[must_use]
    pub fn validated_distinct_unique_tie_sizes_cards_left_for_hand(
        &self,
        hand: u32,
    ) -> Option<Option<u8>> {
        self.completed_hands()?;
        Some(self.distinct_unique_tie_sizes_cards_left_for_hand(hand))
    }

    /// How many distinct tie sizes the numbers of cards
    /// left had that another distinct number of cards
    /// left also shared, when 1-based recorded hand
    /// `hand` ended: the number of distinct
    /// multiplicities of the distinct entries of
    /// [`Self::cards_left_by_seat_for_hand`] that occur
    /// at least twice among those multiplicities, each
    /// such tie size counted once, so it is likewise
    /// that count over
    /// [`Self::cards_left_by_position_for_hand`], at
    /// most [`Self::distinct_tie_sizes_cards_left_for_hand`],
    /// positive exactly when
    /// [`Self::has_repeated_tie_size_cards_left_for_hand`]
    /// is true, and together with
    /// [`Self::distinct_unique_tie_sizes_cards_left_for_hand`]
    /// exactly
    /// [`Self::distinct_tie_sizes_cards_left_for_hand`].
    /// A genuine hand always reports 0 under the
    /// standard ending, where the seats that went out
    /// form a tie of 3 on the winner's 0 and the last
    /// seat alone still holds cards (tie sizes 3 and
    /// 1, each held by one distinct count), and under
    /// stop-on-first-out reports 1 exactly when at
    /// least two seats hold a unique count — one pair
    /// of the seats still holding cards ties (tie
    /// sizes 2, 1, and 1, where only tie size 1 is
    /// held by more than one distinct count) or every
    /// seat holds a unique count (tie size 1 for every
    /// distinct count) — and 0 when all three seats
    /// still holding cards tie (tie sizes 3 and 1
    /// again). The fields are public, so counting
    /// multiplicities in `results[hand - 1]`'s
    /// `cards_left` unchecked panics for hand 0 or a
    /// hand past the recorded ones, and labels a count
    /// from a hand-built or restored run no sequence of
    /// dealt hands could produce. Like
    /// [`Self::result_for_hand`], a run whose numbering
    /// disagrees with its results, that carries a
    /// recorded result not genuine under either ending,
    /// or whose recorded results disagree with the
    /// hands it folded reports no count for any hand,
    /// and a `hand` outside the recorded range likewise
    /// has no count.
    #[must_use]
    pub fn distinct_repeated_tie_sizes_cards_left_for_hand(&self, hand: u32) -> Option<u8> {
        let counts = self.cards_left_by_seat_for_hand(hand)?;
        let mut sizes: Vec<usize> = Vec::new();
        for (index, count) in counts.iter().enumerate() {
            if !counts[..index].contains(count) {
                sizes.push(counts.iter().filter(|other| *other == count).count());
            }
        }
        u8::try_from(
            sizes
                .iter()
                .enumerate()
                .filter(|(index, size)| {
                    !sizes[..*index].contains(size)
                        && sizes.iter().filter(|other| *other == *size).count() > 1
                })
                .count(),
        )
        .ok()
    }

    /// How many distinct tie sizes the numbers of cards
    /// left had that another distinct number of cards
    /// left also shared, when 1-based recorded hand
    /// `hand` ended, strictly validated: the outer
    /// `Option` says whether this run's history can be
    /// trusted at all, and the inner one is exactly
    /// [`Self::distinct_repeated_tie_sizes_cards_left_for_hand`].
    /// That helper reports `None` both for a `hand`
    /// outside the recorded range of a genuine run —
    /// hand 1 of a fresh run included — and for a run
    /// whose numbering disagrees with its results, that
    /// carries a recorded result not genuine under
    /// either ending, or whose recorded results
    /// disagree with the hands it folded, so a caller
    /// rendering or persisting a hand's count cannot
    /// tell "no such hand yet" from "this history
    /// cannot be trusted". Like
    /// [`Self::validated_distinct_unique_tie_sizes_cards_left_for_hand`],
    /// this reports no answer at all (outer `None`) for
    /// such a disowned run; a genuine run reports
    /// `Some(Some(count))` for a recorded hand, genuine
    /// under either ending, and `Some(None)` for a
    /// `hand` outside the recorded range. The count is
    /// positive exactly when
    /// [`Self::validated_has_repeated_tie_size_cards_left_for_hand`]
    /// is true, at most
    /// [`Self::validated_distinct_tie_sizes_cards_left_for_hand`],
    /// and together with
    /// [`Self::validated_distinct_unique_tie_sizes_cards_left_for_hand`]
    /// exactly that distinct count, the
    /// distinct-repeated-tie-sizes count companion to
    /// the by-seat and by-position arrays alongside
    /// [`Self::validated_distinct_unique_tie_sizes_cards_left_for_hand`].
    #[must_use]
    pub fn validated_distinct_repeated_tie_sizes_cards_left_for_hand(
        &self,
        hand: u32,
    ) -> Option<Option<u8>> {
        self.completed_hands()?;
        Some(self.distinct_repeated_tie_sizes_cards_left_for_hand(hand))
    }

    /// The sum of the distinct tie sizes the numbers of
    /// cards left had when 1-based recorded hand `hand`
    /// ended: the sum of the distinct multiplicities of
    /// the entries of
    /// [`Self::cards_left_by_seat_for_hand`], each such
    /// tie size counted once however many distinct
    /// numbers of cards left shared it, so it is
    /// likewise that sum over
    /// [`Self::cards_left_by_position_for_hand`], at
    /// least [`Self::distinct_tie_sizes_cards_left_for_hand`]
    /// (every distinct tie size is positive) and at
    /// most `SEATS` (the distinct tie sizes are part of
    /// the tie sizes, which sum to `SEATS`). A genuine
    /// hand always reports `SEATS` under the standard
    /// ending, where the seats that went out form a tie
    /// of 3 on the winner's 0 and the last seat alone
    /// still holds cards (distinct tie sizes 3 and 1),
    /// and under stop-on-first-out reports 3 exactly
    /// when one pair of the seats still holding cards
    /// ties (tie sizes 2, 1, and 1, whose distinct
    /// values are 2 and 1), 1 when every seat holds a
    /// unique count (tie size 1 for every distinct
    /// count), and `SEATS` when all three seats still
    /// holding cards tie (distinct tie sizes 3 and 1
    /// again). The fields are public, so summing
    /// multiplicities in `results[hand - 1]`'s
    /// `cards_left` unchecked panics for hand 0 or a
    /// hand past the recorded ones, and labels a sum
    /// from a hand-built or restored run no sequence of
    /// dealt hands could produce. Like
    /// [`Self::result_for_hand`], a run whose numbering
    /// disagrees with its results, that carries a
    /// recorded result not genuine under either ending,
    /// or whose recorded results disagree with the
    /// hands it folded reports no sum for any hand, and
    /// a `hand` outside the recorded range likewise
    /// has no sum.
    #[must_use]
    pub fn total_distinct_tie_sizes_cards_left_for_hand(&self, hand: u32) -> Option<u8> {
        let counts = self.cards_left_by_seat_for_hand(hand)?;
        let mut sizes: Vec<usize> = Vec::new();
        for (index, count) in counts.iter().enumerate() {
            if !counts[..index].contains(count) {
                let size = counts.iter().filter(|other| *other == count).count();
                if !sizes.contains(&size) {
                    sizes.push(size);
                }
            }
        }
        u8::try_from(sizes.iter().sum::<usize>()).ok()
    }

    /// The sum of the distinct tie sizes the numbers of
    /// cards left had when 1-based recorded hand `hand`
    /// ended, strictly validated: the outer `Option`
    /// says whether this run's history can be trusted
    /// at all, and the inner one is exactly
    /// [`Self::total_distinct_tie_sizes_cards_left_for_hand`].
    /// That helper reports `None` both for a `hand`
    /// outside the recorded range of a genuine run —
    /// hand 1 of a fresh run included — and for a run
    /// whose numbering disagrees with its results, that
    /// carries a recorded result not genuine under
    /// either ending, or whose recorded results
    /// disagree with the hands it folded, so a caller
    /// rendering or persisting a hand's sum cannot
    /// tell "no such hand yet" from "this history
    /// cannot be trusted". Like
    /// [`Self::validated_distinct_repeated_tie_sizes_cards_left_for_hand`],
    /// this reports no answer at all (outer `None`) for
    /// such a disowned run; a genuine run reports
    /// `Some(Some(total))` for a recorded hand, genuine
    /// under either ending, and `Some(None)` for a
    /// `hand` outside the recorded range. The sum is at
    /// least
    /// [`Self::validated_distinct_tie_sizes_cards_left_for_hand`]
    /// and at most `SEATS`, the
    /// total-distinct-tie-sizes sum companion to the
    /// by-seat and by-position arrays alongside
    /// [`Self::validated_distinct_repeated_tie_sizes_cards_left_for_hand`].
    #[must_use]
    pub fn validated_total_distinct_tie_sizes_cards_left_for_hand(
        &self,
        hand: u32,
    ) -> Option<Option<u8>> {
        self.completed_hands()?;
        Some(self.total_distinct_tie_sizes_cards_left_for_hand(hand))
    }

    /// The sum of the distinct tie sizes the numbers of
    /// cards left had that no other distinct number of
    /// cards left shared, when 1-based recorded hand
    /// `hand` ended: the sum of the multiplicities of
    /// the distinct entries of
    /// [`Self::cards_left_by_seat_for_hand`] that occur
    /// exactly once among those multiplicities, each
    /// such tie size counted once, so it is likewise
    /// that sum over
    /// [`Self::cards_left_by_position_for_hand`], at
    /// least
    /// [`Self::distinct_unique_tie_sizes_cards_left_for_hand`]
    /// (every such tie size is positive), at most
    /// [`Self::total_distinct_tie_sizes_cards_left_for_hand`]
    /// (it sums a subset of the distinct tie sizes),
    /// and positive exactly when
    /// [`Self::has_unique_tie_size_cards_left_for_hand`]
    /// is true. A genuine hand always reports `SEATS`
    /// under the standard ending, where the seats that
    /// went out form a tie of 3 on the winner's 0 and
    /// the last seat alone still holds cards (tie
    /// sizes 3 and 1, each held by one distinct
    /// count), and under stop-on-first-out reports 2
    /// exactly when one pair of the seats still
    /// holding cards ties (tie sizes 2, 1, and 1,
    /// where only tie size 2 is held by one distinct
    /// count), 0 when every seat holds a unique count
    /// (tie size 1 for every distinct count), and
    /// `SEATS` when all three seats still holding
    /// cards tie (tie sizes 3 and 1 again). The fields
    /// are public, so summing multiplicities in
    /// `results[hand - 1]`'s `cards_left` unchecked
    /// panics for hand 0 or a hand past the recorded
    /// ones, and labels a sum from a hand-built or
    /// restored run no sequence of dealt hands could
    /// produce. Like [`Self::result_for_hand`], a run
    /// whose numbering disagrees with its results,
    /// that carries a recorded result not genuine
    /// under either ending, or whose recorded results
    /// disagree with the hands it folded reports no
    /// sum for any hand, and a `hand` outside the
    /// recorded range likewise has no sum.
    #[must_use]
    pub fn total_distinct_unique_tie_sizes_cards_left_for_hand(&self, hand: u32) -> Option<u8> {
        let counts = self.cards_left_by_seat_for_hand(hand)?;
        let mut sizes: Vec<usize> = Vec::new();
        for (index, count) in counts.iter().enumerate() {
            if !counts[..index].contains(count) {
                sizes.push(counts.iter().filter(|other| *other == count).count());
            }
        }
        u8::try_from(
            sizes
                .iter()
                .filter(|size| sizes.iter().filter(|other| *other == *size).count() == 1)
                .sum::<usize>(),
        )
        .ok()
    }

    /// The sum of the distinct tie sizes the numbers of
    /// cards left had that no other distinct number of
    /// cards left shared, when 1-based recorded hand
    /// `hand` ended, strictly validated: the outer
    /// `Option` says whether this run's history can be
    /// trusted at all, and the inner one is exactly
    /// [`Self::total_distinct_unique_tie_sizes_cards_left_for_hand`].
    /// That helper reports `None` both for a `hand`
    /// outside the recorded range of a genuine run —
    /// hand 1 of a fresh run included — and for a run
    /// whose numbering disagrees with its results,
    /// that carries a recorded result not genuine
    /// under either ending, or whose recorded results
    /// disagree with the hands it folded, so a caller
    /// rendering or persisting a hand's sum cannot
    /// tell "no such hand yet" from "this history
    /// cannot be trusted". Like
    /// [`Self::validated_total_distinct_tie_sizes_cards_left_for_hand`],
    /// this reports no answer at all (outer `None`)
    /// for such a disowned run; a genuine run reports
    /// `Some(Some(total))` for a recorded hand,
    /// genuine under either ending, and `Some(None)`
    /// for a `hand` outside the recorded range. The
    /// sum is at least
    /// [`Self::validated_distinct_unique_tie_sizes_cards_left_for_hand`],
    /// at most
    /// [`Self::validated_total_distinct_tie_sizes_cards_left_for_hand`],
    /// and positive exactly when
    /// [`Self::validated_has_unique_tie_size_cards_left_for_hand`]
    /// is true, the total-distinct-unique-tie-sizes
    /// sum companion to the by-seat and by-position
    /// arrays alongside
    /// [`Self::validated_total_distinct_tie_sizes_cards_left_for_hand`].
    #[must_use]
    pub fn validated_total_distinct_unique_tie_sizes_cards_left_for_hand(
        &self,
        hand: u32,
    ) -> Option<Option<u8>> {
        self.completed_hands()?;
        Some(self.total_distinct_unique_tie_sizes_cards_left_for_hand(hand))
    }

    /// The sum of the distinct tie sizes the numbers of
    /// cards left had that another distinct number of
    /// cards left also shared, when 1-based recorded
    /// hand `hand` ended: the sum of the distinct
    /// multiplicities of the distinct entries of
    /// [`Self::cards_left_by_seat_for_hand`] that occur
    /// at least twice among those multiplicities, each
    /// such tie size counted once, so it is likewise
    /// that sum over
    /// [`Self::cards_left_by_position_for_hand`], at
    /// least
    /// [`Self::distinct_repeated_tie_sizes_cards_left_for_hand`]
    /// (every such tie size is positive), at most
    /// [`Self::total_distinct_tie_sizes_cards_left_for_hand`]
    /// (it sums a subset of the distinct tie sizes),
    /// positive exactly when
    /// [`Self::has_repeated_tie_size_cards_left_for_hand`]
    /// is true, and together with
    /// [`Self::total_distinct_unique_tie_sizes_cards_left_for_hand`]
    /// exactly
    /// [`Self::total_distinct_tie_sizes_cards_left_for_hand`].
    /// A genuine hand always reports 0 under the
    /// standard ending, where the seats that went out
    /// form a tie of 3 on the winner's 0 and the last
    /// seat alone still holds cards (tie sizes 3 and
    /// 1, each held by one distinct count), and under
    /// stop-on-first-out reports 1 exactly when at
    /// least two seats hold a unique count — one pair
    /// of the seats still holding cards ties (tie
    /// sizes 2, 1, and 1, where only tie size 1 is
    /// held by more than one distinct count) or every
    /// seat holds a unique count (tie size 1 for every
    /// distinct count) — and 0 when all three seats
    /// still holding cards tie (tie sizes 3 and 1
    /// again). The fields are public, so summing
    /// multiplicities in `results[hand - 1]`'s
    /// `cards_left` unchecked panics for hand 0 or a
    /// hand past the recorded ones, and labels a sum
    /// from a hand-built or restored run no sequence of
    /// dealt hands could produce. Like
    /// [`Self::result_for_hand`], a run whose numbering
    /// disagrees with its results, that carries a
    /// recorded result not genuine under either ending,
    /// or whose recorded results disagree with the
    /// hands it folded reports no sum for any hand, and
    /// a `hand` outside the recorded range likewise
    /// has no sum.
    #[must_use]
    pub fn total_distinct_repeated_tie_sizes_cards_left_for_hand(&self, hand: u32) -> Option<u8> {
        let counts = self.cards_left_by_seat_for_hand(hand)?;
        let mut sizes: Vec<usize> = Vec::new();
        for (index, count) in counts.iter().enumerate() {
            if !counts[..index].contains(count) {
                sizes.push(counts.iter().filter(|other| *other == count).count());
            }
        }
        u8::try_from(
            sizes
                .iter()
                .enumerate()
                .filter(|(index, size)| {
                    !sizes[..*index].contains(size)
                        && sizes.iter().filter(|other| *other == *size).count() > 1
                })
                .map(|(_, size)| *size)
                .sum::<usize>(),
        )
        .ok()
    }

    /// The sum of the distinct tie sizes the numbers of
    /// cards left had that another distinct number of
    /// cards left also shared, when 1-based recorded
    /// hand `hand` ended, strictly validated: the outer
    /// `Option` says whether this run's history can be
    /// trusted at all, and the inner one is exactly
    /// [`Self::total_distinct_repeated_tie_sizes_cards_left_for_hand`].
    /// That helper reports `None` both for a `hand`
    /// outside the recorded range of a genuine run —
    /// hand 1 of a fresh run included — and for a run
    /// whose numbering disagrees with its results, that
    /// carries a recorded result not genuine under
    /// either ending, or whose recorded results
    /// disagree with the hands it folded, so a caller
    /// rendering or persisting a hand's sum cannot
    /// tell "no such hand yet" from "this history
    /// cannot be trusted". Like
    /// [`Self::validated_total_distinct_unique_tie_sizes_cards_left_for_hand`],
    /// this reports no answer at all (outer `None`)
    /// for such a disowned run; a genuine run reports
    /// `Some(Some(total))` for a recorded hand, genuine
    /// under either ending, and `Some(None)` for a
    /// `hand` outside the recorded range. The sum is at
    /// least
    /// [`Self::validated_distinct_repeated_tie_sizes_cards_left_for_hand`],
    /// at most
    /// [`Self::validated_total_distinct_tie_sizes_cards_left_for_hand`],
    /// positive exactly when
    /// [`Self::validated_has_repeated_tie_size_cards_left_for_hand`]
    /// is true, and together with
    /// [`Self::validated_total_distinct_unique_tie_sizes_cards_left_for_hand`]
    /// exactly that total-distinct sum, the
    /// total-distinct-repeated-tie-sizes sum companion
    /// to the by-seat and by-position arrays alongside
    /// [`Self::validated_total_distinct_unique_tie_sizes_cards_left_for_hand`].
    #[must_use]
    pub fn validated_total_distinct_repeated_tie_sizes_cards_left_for_hand(
        &self,
        hand: u32,
    ) -> Option<Option<u8>> {
        self.completed_hands()?;
        Some(self.total_distinct_repeated_tie_sizes_cards_left_for_hand(hand))
    }

    /// The sum of the distinct numbers of cards left
    /// when 1-based recorded hand `hand` ended: the
    /// sum of the distinct entries of
    /// [`Self::cards_left_by_seat_for_hand`], each
    /// distinct count counted once however many seats
    /// held it, so it is likewise that sum over
    /// [`Self::cards_left_by_position_for_hand`], at
    /// least [`Self::max_cards_left_for_hand`] (the
    /// largest count is one of the distinct counts),
    /// at most [`Self::total_cards_left_for_hand`]
    /// (it sums a sub-multiset of the counts), equal
    /// to that total exactly when no positive count
    /// is held by more than one seat, and positive
    /// exactly when
    /// [`Self::seats_with_cards_left_for_hand`] is
    /// positive. A genuine hand always reports the
    /// last seat's count under the standard ending,
    /// where the seats that went out tie on the
    /// winner's 0 and only the last seat still holds
    /// cards, and under stop-on-first-out reports
    /// the sum of the distinct counts the three seats
    /// still holding cards held, the winner's 0
    /// adding nothing. The fields are public, so
    /// summing distinct entries in
    /// `results[hand - 1]`'s `cards_left` unchecked
    /// panics for hand 0 or a hand past the recorded
    /// ones, and labels a sum from a hand-built or
    /// restored run no sequence of dealt hands could
    /// produce. Like [`Self::result_for_hand`], a run
    /// whose numbering disagrees with its results,
    /// that carries a recorded result not genuine
    /// under either ending, or whose recorded results
    /// disagree with the hands it folded reports no
    /// sum for any hand, and a `hand` outside the
    /// recorded range likewise has no sum.
    #[must_use]
    pub fn total_distinct_cards_left_for_hand(&self, hand: u32) -> Option<u16> {
        let counts = self.cards_left_by_seat_for_hand(hand)?;
        Some(
            counts
                .iter()
                .enumerate()
                .filter(|(index, count)| !counts[..*index].contains(count))
                .map(|(_, count)| u16::from(*count))
                .sum(),
        )
    }

    /// The sum of the distinct numbers of cards left
    /// when 1-based recorded hand `hand` ended,
    /// strictly validated: the outer `Option` says
    /// whether this run's history can be trusted at
    /// all, and the inner one is exactly
    /// [`Self::total_distinct_cards_left_for_hand`].
    /// That helper reports `None` both for a `hand`
    /// outside the recorded range of a genuine run —
    /// hand 1 of a fresh run included — and for a run
    /// whose numbering disagrees with its results,
    /// that carries a recorded result not genuine
    /// under either ending, or whose recorded results
    /// disagree with the hands it folded, so a caller
    /// rendering or persisting a hand's sum cannot
    /// tell "no such hand yet" from "this history
    /// cannot be trusted". Like
    /// [`Self::validated_total_distinct_repeated_tie_sizes_cards_left_for_hand`],
    /// this reports no answer at all (outer `None`)
    /// for such a disowned run; a genuine run reports
    /// `Some(Some(total))` for a recorded hand,
    /// genuine under either ending, and `Some(None)`
    /// for a `hand` outside the recorded range. The
    /// sum is at least
    /// [`Self::validated_max_cards_left_for_hand`],
    /// at most
    /// [`Self::validated_total_cards_left_for_hand`],
    /// and positive exactly when
    /// [`Self::validated_seats_with_cards_left_for_hand`]
    /// is positive, the total-distinct-cards-left sum
    /// companion to the by-seat and by-position
    /// arrays alongside
    /// [`Self::validated_total_distinct_repeated_tie_sizes_cards_left_for_hand`].
    #[must_use]
    pub fn validated_total_distinct_cards_left_for_hand(&self, hand: u32) -> Option<Option<u16>> {
        self.completed_hands()?;
        Some(self.total_distinct_cards_left_for_hand(hand))
    }

    /// The sum of the distinct numbers of cards left
    /// held by exactly one seat when 1-based recorded
    /// hand `hand` ended: the sum of the distinct
    /// entries of [`Self::cards_left_by_seat_for_hand`]
    /// that occur exactly once among its entries, so
    /// it is likewise that sum over
    /// [`Self::cards_left_by_position_for_hand`], at
    /// most [`Self::total_distinct_cards_left_for_hand`]
    /// (it sums a subset of the distinct counts), at
    /// most [`Self::total_cards_left_for_hand`], equal
    /// to either exactly when no positive count is
    /// held by more than one seat, and positive
    /// exactly when some positive count is held by
    /// exactly one seat — a lone winner's 0 adds
    /// nothing. A genuine hand always reports the
    /// last seat's count under the standard ending,
    /// where the seats that went out tie on the
    /// winner's 0 and only the last seat still holds
    /// cards, and under stop-on-first-out reports
    /// the sum of the counts held by exactly one of
    /// the three seats still holding cards, the
    /// winner's 0 adding nothing whether or not it
    /// is unique. The fields are public, so summing
    /// unique entries in `results[hand - 1]`'s
    /// `cards_left` unchecked panics for hand 0 or a
    /// hand past the recorded ones, and labels a sum
    /// from a hand-built or restored run no sequence
    /// of dealt hands could produce. Like
    /// [`Self::result_for_hand`], a run whose
    /// numbering disagrees with its results, that
    /// carries a recorded result not genuine under
    /// either ending, or whose recorded results
    /// disagree with the hands it folded reports no
    /// sum for any hand, and a `hand` outside the
    /// recorded range likewise has no sum.
    #[must_use]
    pub fn total_distinct_unique_cards_left_for_hand(&self, hand: u32) -> Option<u16> {
        let counts = self.cards_left_by_seat_for_hand(hand)?;
        Some(
            counts
                .iter()
                .filter(|count| counts.iter().filter(|other| *other == *count).count() == 1)
                .map(|count| u16::from(*count))
                .sum(),
        )
    }

    /// The sum of the distinct numbers of cards left
    /// held by exactly one seat when 1-based recorded
    /// hand `hand` ended, strictly validated: the
    /// outer `Option` says whether this run's history
    /// can be trusted at all, and the inner one is
    /// exactly
    /// [`Self::total_distinct_unique_cards_left_for_hand`].
    /// That helper reports `None` both for a `hand`
    /// outside the recorded range of a genuine run —
    /// hand 1 of a fresh run included — and for a run
    /// whose numbering disagrees with its results,
    /// that carries a recorded result not genuine
    /// under either ending, or whose recorded results
    /// disagree with the hands it folded, so a caller
    /// rendering or persisting a hand's sum cannot
    /// tell "no such hand yet" from "this history
    /// cannot be trusted". Like
    /// [`Self::validated_total_distinct_cards_left_for_hand`],
    /// this reports no answer at all (outer `None`)
    /// for such a disowned run; a genuine run reports
    /// `Some(Some(total))` for a recorded hand,
    /// genuine under either ending, and `Some(None)`
    /// for a `hand` outside the recorded range. The
    /// sum is at most
    /// [`Self::validated_total_distinct_cards_left_for_hand`]
    /// and at most
    /// [`Self::validated_total_cards_left_for_hand`],
    /// equal to either exactly when no positive count
    /// is held by more than one seat, and positive
    /// exactly when some positive count is held by
    /// exactly one seat, the
    /// total-distinct-unique-cards-left sum companion
    /// to the by-seat and by-position arrays alongside
    /// [`Self::validated_total_distinct_cards_left_for_hand`].
    #[must_use]
    pub fn validated_total_distinct_unique_cards_left_for_hand(
        &self,
        hand: u32,
    ) -> Option<Option<u16>> {
        self.completed_hands()?;
        Some(self.total_distinct_unique_cards_left_for_hand(hand))
    }

    /// The sum of the distinct numbers of cards left
    /// held by more than one seat when 1-based
    /// recorded hand `hand` ended: the sum of the
    /// distinct entries of
    /// [`Self::cards_left_by_seat_for_hand`] that
    /// occur more than once among its entries, each
    /// counted once, so it is likewise that sum over
    /// [`Self::cards_left_by_position_for_hand`], at
    /// most [`Self::total_distinct_cards_left_for_hand`]
    /// (it sums a subset of the distinct counts),
    /// below [`Self::total_cards_left_for_hand`] for
    /// a genuine hand (a repeated positive count
    /// contributes at least twice itself to the
    /// total, and some seat always still holds
    /// cards), equal to the distinct sum exactly
    /// when no positive count is held by exactly one
    /// seat, and positive exactly when some positive
    /// count is held by more than one seat — the
    /// seats that went out tying on 0 add nothing.
    /// Together with
    /// [`Self::total_distinct_unique_cards_left_for_hand`]
    /// it partitions the distinct sum. A genuine
    /// hand always reports 0 under the standard
    /// ending, where the only repeated count is the
    /// 0 of the seats that went out and only the
    /// last seat still holds cards, and under
    /// stop-on-first-out reports the sum of the
    /// distinct counts held by more than one of the
    /// three seats still holding cards. The fields
    /// are public, so summing repeated entries in
    /// `results[hand - 1]`'s `cards_left` unchecked
    /// panics for hand 0 or a hand past the recorded
    /// ones, and labels a sum from a hand-built or
    /// restored run no sequence of dealt hands could
    /// produce. Like [`Self::result_for_hand`], a
    /// run whose numbering disagrees with its
    /// results, that carries a recorded result not
    /// genuine under either ending, or whose
    /// recorded results disagree with the hands it
    /// folded reports no sum for any hand, and a
    /// `hand` outside the recorded range likewise
    /// has no sum.
    #[must_use]
    pub fn total_distinct_repeated_cards_left_for_hand(&self, hand: u32) -> Option<u16> {
        let counts = self.cards_left_by_seat_for_hand(hand)?;
        Some(
            counts
                .iter()
                .enumerate()
                .filter(|(index, count)| {
                    !counts[..*index].contains(count)
                        && counts.iter().filter(|other| *other == *count).count() > 1
                })
                .map(|(_, count)| u16::from(*count))
                .sum(),
        )
    }

    /// The sum of the distinct numbers of cards left
    /// held by more than one seat when 1-based
    /// recorded hand `hand` ended, strictly
    /// validated: the outer `Option` says whether
    /// this run's history can be trusted at all, and
    /// the inner one is exactly
    /// [`Self::total_distinct_repeated_cards_left_for_hand`].
    /// That helper reports `None` both for a `hand`
    /// outside the recorded range of a genuine run —
    /// hand 1 of a fresh run included — and for a run
    /// whose numbering disagrees with its results,
    /// that carries a recorded result not genuine
    /// under either ending, or whose recorded results
    /// disagree with the hands it folded, so a caller
    /// rendering or persisting a hand's sum cannot
    /// tell "no such hand yet" from "this history
    /// cannot be trusted". Like
    /// [`Self::validated_total_distinct_unique_cards_left_for_hand`],
    /// this reports no answer at all (outer `None`)
    /// for such a disowned run; a genuine run reports
    /// `Some(Some(total))` for a recorded hand,
    /// genuine under either ending, and `Some(None)`
    /// for a `hand` outside the recorded range. The
    /// sum is at most
    /// [`Self::validated_total_distinct_cards_left_for_hand`],
    /// below
    /// [`Self::validated_total_cards_left_for_hand`]
    /// for a genuine hand, equal to the distinct sum
    /// exactly when no positive count is held by
    /// exactly one seat, and positive exactly when
    /// some positive count is held by more than one
    /// seat, the total-distinct-repeated-cards-left
    /// sum companion to the by-seat and by-position
    /// arrays alongside
    /// [`Self::validated_total_distinct_unique_cards_left_for_hand`].
    #[must_use]
    pub fn validated_total_distinct_repeated_cards_left_for_hand(
        &self,
        hand: u32,
    ) -> Option<Option<u16>> {
        self.completed_hands()?;
        Some(self.total_distinct_repeated_cards_left_for_hand(hand))
    }

    /// How many distinct numbers of cards left were held
    /// by exactly one seat when 1-based recorded hand
    /// `hand` ended: the number of distinct entries of
    /// [`Self::cards_left_by_seat_for_hand`] that occur
    /// exactly once among its entries, so it is likewise
    /// that count over
    /// [`Self::cards_left_by_position_for_hand`], at most
    /// [`Self::distinct_cards_left_for_hand`] (it counts a
    /// subset of the distinct counts), equal to it exactly
    /// when every count is held by exactly one seat, and
    /// equal to
    /// [`Self::seats_with_unique_cards_left_for_hand`],
    /// since each such distinct count is held by its one
    /// seat. A genuine hand always reports 1 under the
    /// standard ending, where the seats that went out tie
    /// on the winner's 0 and only the last seat's count
    /// is unique, and 1, 2, or `SEATS` under
    /// stop-on-first-out, where the winner's 0 is unique
    /// and the three seats still holding cards all tie,
    /// pair off with a singleton, or all differ — never 0
    /// and never `SEATS - 1`. The fields are public, so
    /// counting unique entries in
    /// `results[hand - 1]`'s `cards_left` unchecked
    /// panics for hand 0 or a hand past the recorded
    /// ones, and labels a count from a hand-built or
    /// restored run no sequence of dealt hands could
    /// produce. Like [`Self::result_for_hand`], a run
    /// whose numbering disagrees with its results, that
    /// carries a recorded result not genuine under either
    /// ending, or whose recorded results disagree with
    /// the hands it folded reports no count for any hand,
    /// and a `hand` outside the recorded range likewise
    /// has no count.
    #[must_use]
    pub fn distinct_unique_cards_left_for_hand(&self, hand: u32) -> Option<u8> {
        let counts = self.cards_left_by_seat_for_hand(hand)?;
        u8::try_from(
            counts
                .iter()
                .filter(|count| counts.iter().filter(|other| *other == *count).count() == 1)
                .count(),
        )
        .ok()
    }

    /// How many distinct numbers of cards left were held
    /// by exactly one seat when 1-based recorded hand
    /// `hand` ended, strictly validated: the outer
    /// `Option` says whether this run's history can be
    /// trusted at all, and the inner one is exactly
    /// [`Self::distinct_unique_cards_left_for_hand`].
    /// That helper reports `None` both for a `hand`
    /// outside the recorded range of a genuine run —
    /// hand 1 of a fresh run included — and for a run
    /// whose numbering disagrees with its results, that
    /// carries a recorded result not genuine under either
    /// ending, or whose recorded results disagree with
    /// the hands it folded, so a caller rendering or
    /// persisting a hand's count cannot tell "no such
    /// hand yet" from "this history cannot be trusted".
    /// Like
    /// [`Self::validated_total_distinct_repeated_cards_left_for_hand`],
    /// this reports no answer at all (outer `None`) for
    /// such a disowned run; a genuine run reports
    /// `Some(Some(count))` for a recorded hand, genuine
    /// under either ending, and `Some(None)` for a `hand`
    /// outside the recorded range. The count is at most
    /// [`Self::validated_distinct_cards_left_for_hand`],
    /// equal to it exactly when every count is held by
    /// exactly one seat, and equal to
    /// [`Self::validated_seats_with_unique_cards_left_for_hand`],
    /// the distinct-unique-cards-left count companion to
    /// the by-seat and by-position arrays alongside
    /// [`Self::validated_total_distinct_repeated_cards_left_for_hand`].
    #[must_use]
    pub fn validated_distinct_unique_cards_left_for_hand(&self, hand: u32) -> Option<Option<u8>> {
        self.completed_hands()?;
        Some(self.distinct_unique_cards_left_for_hand(hand))
    }

    /// How many distinct numbers of cards left were held
    /// by at least two seats when 1-based recorded hand
    /// `hand` ended: the number of distinct entries of
    /// [`Self::cards_left_by_seat_for_hand`] that occur
    /// more than once among its entries, so it is likewise
    /// that count over
    /// [`Self::cards_left_by_position_for_hand`], at most
    /// [`Self::distinct_cards_left_for_hand`] (it counts a
    /// subset of the distinct counts), and exactly that
    /// count minus
    /// [`Self::distinct_unique_cards_left_for_hand`],
    /// since every distinct count is held by exactly one
    /// seat or by at least two. It is positive exactly
    /// when [`Self::has_tied_cards_left_for_hand`] is
    /// true. A genuine hand always reports 1 under the
    /// standard ending, where the seats that went out tie
    /// on the winner's 0 and only the last seat's count
    /// is unique, and 0 or 1 under stop-on-first-out,
    /// where the winner's 0 is unique and the three seats
    /// still holding cards all differ, pair off with a
    /// singleton, or all tie — never 2 or more. The
    /// fields are public, so counting repeated entries in
    /// `results[hand - 1]`'s `cards_left` unchecked
    /// panics for hand 0 or a hand past the recorded
    /// ones, and labels a count from a hand-built or
    /// restored run no sequence of dealt hands could
    /// produce. Like [`Self::result_for_hand`], a run
    /// whose numbering disagrees with its results, that
    /// carries a recorded result not genuine under either
    /// ending, or whose recorded results disagree with
    /// the hands it folded reports no count for any hand,
    /// and a `hand` outside the recorded range likewise
    /// has no count.
    #[must_use]
    pub fn distinct_repeated_cards_left_for_hand(&self, hand: u32) -> Option<u8> {
        let counts = self.cards_left_by_seat_for_hand(hand)?;
        u8::try_from(
            counts
                .iter()
                .enumerate()
                .filter(|(index, count)| {
                    !counts[..*index].contains(count)
                        && counts.iter().filter(|other| *other == *count).count() > 1
                })
                .count(),
        )
        .ok()
    }

    /// How many distinct numbers of cards left were held
    /// by at least two seats when 1-based recorded hand
    /// `hand` ended, strictly validated: the outer
    /// `Option` says whether this run's history can be
    /// trusted at all, and the inner one is exactly
    /// [`Self::distinct_repeated_cards_left_for_hand`].
    /// That helper reports `None` both for a `hand`
    /// outside the recorded range of a genuine run —
    /// hand 1 of a fresh run included — and for a run
    /// whose numbering disagrees with its results, that
    /// carries a recorded result not genuine under either
    /// ending, or whose recorded results disagree with
    /// the hands it folded, so a caller rendering or
    /// persisting a hand's count cannot tell "no such
    /// hand yet" from "this history cannot be trusted".
    /// Like
    /// [`Self::validated_distinct_unique_cards_left_for_hand`],
    /// this reports no answer at all (outer `None`) for
    /// such a disowned run; a genuine run reports
    /// `Some(Some(count))` for a recorded hand, genuine
    /// under either ending, and `Some(None)` for a `hand`
    /// outside the recorded range. The count is at most
    /// [`Self::validated_distinct_cards_left_for_hand`],
    /// exactly that count minus
    /// [`Self::validated_distinct_unique_cards_left_for_hand`],
    /// and positive exactly when
    /// [`Self::validated_has_tied_cards_left_for_hand`]
    /// is true, the distinct-repeated-cards-left count
    /// companion to the by-seat and by-position arrays
    /// alongside
    /// [`Self::validated_distinct_unique_cards_left_for_hand`].
    #[must_use]
    pub fn validated_distinct_repeated_cards_left_for_hand(&self, hand: u32) -> Option<Option<u8>> {
        self.completed_hands()?;
        Some(self.distinct_repeated_cards_left_for_hand(hand))
    }

    /// Whether some distinct number of cards left was
    /// held by exactly one seat when 1-based recorded
    /// hand `hand` ended: whether
    /// [`Self::distinct_unique_cards_left_for_hand`] is
    /// positive, so it is likewise that answer over
    /// [`Self::cards_left_by_position_for_hand`], and
    /// true exactly when
    /// [`Self::has_unique_cards_left_for_hand`] is true.
    /// A genuine hand always reports true under either
    /// ending: under the standard ending only the last
    /// seat still holds cards while the rest tie on the
    /// winner's 0, so that seat's count is the one
    /// distinct unique count, and under
    /// stop-on-first-out the winner's 0 is held by no
    /// other seat. The fields are public, so answering
    /// from `results[hand - 1]`'s `cards_left` unchecked
    /// panics for hand 0 or a hand past the recorded
    /// ones, and labels an answer from a hand-built or
    /// restored run no sequence of dealt hands could
    /// produce. Like [`Self::result_for_hand`], a run
    /// whose numbering disagrees with its results, that
    /// carries a recorded result not genuine under either
    /// ending, or whose recorded results disagree with
    /// the hands it folded reports no answer for any
    /// hand, and a `hand` outside the recorded range
    /// likewise has no answer.
    #[must_use]
    pub fn has_distinct_unique_cards_left_for_hand(&self, hand: u32) -> Option<bool> {
        Some(self.distinct_unique_cards_left_for_hand(hand)? > 0)
    }

    /// Whether some distinct number of cards left was
    /// held by exactly one seat when 1-based recorded
    /// hand `hand` ended, strictly validated: the outer
    /// `Option` says whether this run's history can be
    /// trusted at all, and the inner one is exactly
    /// [`Self::has_distinct_unique_cards_left_for_hand`].
    /// That helper reports `None` both for a `hand`
    /// outside the recorded range of a genuine run —
    /// hand 1 of a fresh run included — and for a run
    /// whose numbering disagrees with its results, that
    /// carries a recorded result not genuine under either
    /// ending, or whose recorded results disagree with
    /// the hands it folded, so a caller rendering or
    /// persisting a hand's answer cannot tell "no such
    /// hand yet" from "this history cannot be trusted".
    /// Like
    /// [`Self::validated_distinct_unique_cards_left_for_hand`],
    /// this reports no answer at all (outer `None`) for
    /// such a disowned run; a genuine run reports
    /// `Some(Some(answer))` for a recorded hand, genuine
    /// under either ending, and `Some(None)` for a `hand`
    /// outside the recorded range. The answer is true
    /// exactly when
    /// [`Self::validated_distinct_unique_cards_left_for_hand`]
    /// is positive and exactly when
    /// [`Self::validated_has_unique_cards_left_for_hand`]
    /// is true, the distinct-unique boolean companion to
    /// the by-seat and by-position arrays alongside
    /// [`Self::validated_distinct_unique_cards_left_for_hand`].
    #[must_use]
    pub fn validated_has_distinct_unique_cards_left_for_hand(
        &self,
        hand: u32,
    ) -> Option<Option<bool>> {
        self.completed_hands()?;
        Some(self.has_distinct_unique_cards_left_for_hand(hand))
    }

    /// Whether some distinct number of cards left was
    /// held by at least two seats when 1-based recorded
    /// hand `hand` ended: whether
    /// [`Self::distinct_repeated_cards_left_for_hand`] is
    /// positive, so it is likewise that answer over
    /// [`Self::cards_left_by_position_for_hand`], and
    /// true exactly when
    /// [`Self::has_tied_cards_left_for_hand`] is true.
    /// A genuine hand always reports true under the
    /// standard ending, where the seats that went out tie
    /// on the winner's 0 and only the last seat still
    /// holds cards; under stop-on-first-out the winner's
    /// 0 is unique, so it reports true exactly when two
    /// of the three seats still holding cards tie, and
    /// false when all three differ. The fields are
    /// public, so answering from `results[hand - 1]`'s
    /// `cards_left` unchecked panics for hand 0 or a hand
    /// past the recorded ones, and labels an answer from
    /// a hand-built or restored run no sequence of dealt
    /// hands could produce. Like [`Self::result_for_hand`],
    /// a run whose numbering disagrees with its results,
    /// that carries a recorded result not genuine under
    /// either ending, or whose recorded results disagree
    /// with the hands it folded reports no answer for any
    /// hand, and a `hand` outside the recorded range
    /// likewise has no answer.
    #[must_use]
    pub fn has_distinct_repeated_cards_left_for_hand(&self, hand: u32) -> Option<bool> {
        Some(self.distinct_repeated_cards_left_for_hand(hand)? > 0)
    }

    /// Whether some distinct number of cards left was
    /// held by at least two seats when 1-based recorded
    /// hand `hand` ended, strictly validated: the outer
    /// `Option` says whether this run's history can be
    /// trusted at all, and the inner one is exactly
    /// [`Self::has_distinct_repeated_cards_left_for_hand`].
    /// That helper reports `None` both for a `hand`
    /// outside the recorded range of a genuine run —
    /// hand 1 of a fresh run included — and for a run
    /// whose numbering disagrees with its results, that
    /// carries a recorded result not genuine under either
    /// ending, or whose recorded results disagree with
    /// the hands it folded, so a caller rendering or
    /// persisting a hand's answer cannot tell "no such
    /// hand yet" from "this history cannot be trusted".
    /// Like
    /// [`Self::validated_distinct_repeated_cards_left_for_hand`],
    /// this reports no answer at all (outer `None`) for
    /// such a disowned run; a genuine run reports
    /// `Some(Some(answer))` for a recorded hand, genuine
    /// under either ending, and `Some(None)` for a `hand`
    /// outside the recorded range. The answer is true
    /// exactly when
    /// [`Self::validated_distinct_repeated_cards_left_for_hand`]
    /// is positive and exactly when
    /// [`Self::validated_has_tied_cards_left_for_hand`]
    /// is true, the distinct-repeated boolean companion
    /// to the by-seat and by-position arrays alongside
    /// [`Self::validated_distinct_repeated_cards_left_for_hand`]
    /// and
    /// [`Self::validated_has_distinct_unique_cards_left_for_hand`].
    #[must_use]
    pub fn validated_has_distinct_repeated_cards_left_for_hand(
        &self,
        hand: u32,
    ) -> Option<Option<bool>> {
        self.completed_hands()?;
        Some(self.has_distinct_repeated_cards_left_for_hand(hand))
    }

    /// Whether every distinct number of cards left was
    /// held by exactly one seat when 1-based recorded
    /// hand `hand` ended: whether
    /// [`Self::distinct_unique_cards_left_for_hand`]
    /// equals [`Self::distinct_cards_left_for_hand`], so
    /// it is likewise that answer over
    /// [`Self::cards_left_by_position_for_hand`], true
    /// exactly when
    /// [`Self::all_unique_cards_left_for_hand`] is true,
    /// and the negation of
    /// [`Self::has_distinct_repeated_cards_left_for_hand`].
    /// A genuine hand never reports true under the
    /// standard ending, where the seats that went out tie
    /// on the winner's 0 while only the last seat still
    /// holds cards; under stop-on-first-out the winner's
    /// 0 is unique, so it reports true exactly when the
    /// three seats still holding cards all differ, and
    /// false when any of them tie. The fields are
    /// public, so answering from `results[hand - 1]`'s
    /// `cards_left` unchecked panics for hand 0 or a hand
    /// past the recorded ones, and labels an answer from
    /// a hand-built or restored run no sequence of dealt
    /// hands could produce. Like [`Self::result_for_hand`],
    /// a run whose numbering disagrees with its results,
    /// that carries a recorded result not genuine under
    /// either ending, or whose recorded results disagree
    /// with the hands it folded reports no answer for any
    /// hand, and a `hand` outside the recorded range
    /// likewise has no answer.
    #[must_use]
    pub fn all_distinct_unique_cards_left_for_hand(&self, hand: u32) -> Option<bool> {
        Some(
            self.distinct_unique_cards_left_for_hand(hand)?
                == self.distinct_cards_left_for_hand(hand)?,
        )
    }

    /// Whether every distinct number of cards left was
    /// held by exactly one seat when 1-based recorded
    /// hand `hand` ended, strictly validated: the outer
    /// `Option` says whether this run's history can be
    /// trusted at all, and the inner one is exactly
    /// [`Self::all_distinct_unique_cards_left_for_hand`].
    /// That helper reports `None` both for a `hand`
    /// outside the recorded range of a genuine run —
    /// hand 1 of a fresh run included — and for a run
    /// whose numbering disagrees with its results, that
    /// carries a recorded result not genuine under either
    /// ending, or whose recorded results disagree with
    /// the hands it folded, so a caller rendering or
    /// persisting a hand's answer cannot tell "no such
    /// hand yet" from "this history cannot be trusted".
    /// Like
    /// [`Self::validated_has_distinct_repeated_cards_left_for_hand`],
    /// this reports no answer at all (outer `None`) for
    /// such a disowned run; a genuine run reports
    /// `Some(Some(answer))` for a recorded hand, genuine
    /// under either ending, and `Some(None)` for a `hand`
    /// outside the recorded range. The answer is true
    /// exactly when
    /// [`Self::validated_distinct_unique_cards_left_for_hand`]
    /// equals
    /// [`Self::validated_distinct_cards_left_for_hand`],
    /// exactly when
    /// [`Self::validated_all_unique_cards_left_for_hand`]
    /// is true, and exactly when
    /// [`Self::validated_has_distinct_repeated_cards_left_for_hand`]
    /// is false, the all-distinct-unique boolean
    /// companion to the by-seat and by-position arrays
    /// alongside
    /// [`Self::validated_has_distinct_repeated_cards_left_for_hand`]
    /// and
    /// [`Self::validated_has_distinct_unique_cards_left_for_hand`].
    #[must_use]
    pub fn validated_all_distinct_unique_cards_left_for_hand(
        &self,
        hand: u32,
    ) -> Option<Option<bool>> {
        self.completed_hands()?;
        Some(self.all_distinct_unique_cards_left_for_hand(hand))
    }

    /// Whether every distinct number of cards left was
    /// held by at least two seats when 1-based recorded
    /// hand `hand` ended: whether
    /// [`Self::distinct_repeated_cards_left_for_hand`]
    /// equals [`Self::distinct_cards_left_for_hand`], so
    /// it is likewise that answer over
    /// [`Self::cards_left_by_position_for_hand`], true
    /// exactly when [`Self::all_tied_cards_left_for_hand`]
    /// is true, and the negation of
    /// [`Self::has_distinct_unique_cards_left_for_hand`].
    /// A genuine hand never reports true under either
    /// ending: under the standard ending the last seat
    /// alone still holds cards while the seats that went
    /// out tie on the winner's 0, so that seat's count is
    /// a distinct unique count, and under
    /// stop-on-first-out the winner's 0 is held by no
    /// other seat. The fields are public, so answering
    /// from `results[hand - 1]`'s `cards_left` unchecked
    /// panics for hand 0 or a hand past the recorded
    /// ones, and labels an answer from a hand-built or
    /// restored run no sequence of dealt hands could
    /// produce. Like [`Self::result_for_hand`], a run
    /// whose numbering disagrees with its results, that
    /// carries a recorded result not genuine under either
    /// ending, or whose recorded results disagree with
    /// the hands it folded reports no answer for any
    /// hand, and a `hand` outside the recorded range
    /// likewise has no answer.
    #[must_use]
    pub fn all_distinct_repeated_cards_left_for_hand(&self, hand: u32) -> Option<bool> {
        Some(
            self.distinct_repeated_cards_left_for_hand(hand)?
                == self.distinct_cards_left_for_hand(hand)?,
        )
    }

    /// Whether every distinct number of cards left was
    /// held by at least two seats when 1-based recorded
    /// hand `hand` ended, strictly validated: the outer
    /// `Option` says whether this run's history can be
    /// trusted at all, and the inner one is exactly
    /// [`Self::all_distinct_repeated_cards_left_for_hand`].
    /// That helper reports `None` both for a `hand`
    /// outside the recorded range of a genuine run —
    /// hand 1 of a fresh run included — and for a run
    /// whose numbering disagrees with its results, that
    /// carries a recorded result not genuine under either
    /// ending, or whose recorded results disagree with
    /// the hands it folded, so a caller rendering or
    /// persisting a hand's answer cannot tell "no such
    /// hand yet" from "this history cannot be trusted".
    /// Like
    /// [`Self::validated_all_distinct_unique_cards_left_for_hand`],
    /// this reports no answer at all (outer `None`) for
    /// such a disowned run; a genuine run reports
    /// `Some(Some(false))` for a recorded hand, genuine
    /// under either ending, and `Some(None)` for a `hand`
    /// outside the recorded range. The answer is true
    /// exactly when
    /// [`Self::validated_distinct_repeated_cards_left_for_hand`]
    /// equals
    /// [`Self::validated_distinct_cards_left_for_hand`],
    /// exactly when
    /// [`Self::validated_all_tied_cards_left_for_hand`]
    /// is true, and exactly when
    /// [`Self::validated_has_distinct_unique_cards_left_for_hand`]
    /// is false, the all-distinct-repeated boolean
    /// companion to the by-seat and by-position arrays
    /// alongside
    /// [`Self::validated_all_distinct_unique_cards_left_for_hand`]
    /// and
    /// [`Self::validated_has_distinct_repeated_cards_left_for_hand`].
    #[must_use]
    pub fn validated_all_distinct_repeated_cards_left_for_hand(
        &self,
        hand: u32,
    ) -> Option<Option<bool>> {
        self.completed_hands()?;
        Some(self.all_distinct_repeated_cards_left_for_hand(hand))
    }

    /// Whether some distinct number of cards left was
    /// held by exactly one seat and another distinct
    /// number of cards left was held by at least two
    /// seats when 1-based recorded hand `hand` ended:
    /// whether both
    /// [`Self::has_distinct_unique_cards_left_for_hand`]
    /// and
    /// [`Self::has_distinct_repeated_cards_left_for_hand`]
    /// hold, so it is likewise that answer over
    /// [`Self::cards_left_by_position_for_hand`], true
    /// exactly when [`Self::has_mixed_cards_left_for_hand`]
    /// is true, and true exactly when neither
    /// [`Self::all_distinct_unique_cards_left_for_hand`]
    /// nor
    /// [`Self::all_distinct_repeated_cards_left_for_hand`]
    /// holds. A genuine hand always reports true under
    /// the standard ending, where the seats that went
    /// out tie on the winner's 0 while only the last
    /// seat still holds cards; under stop-on-first-out
    /// the winner's 0 is unique, so it reports true
    /// exactly when any of the three seats still holding
    /// cards tie, and false when they all differ. The
    /// fields are public, so answering from
    /// `results[hand - 1]`'s `cards_left` unchecked
    /// panics for hand 0 or a hand past the recorded
    /// ones, and labels an answer from a hand-built or
    /// restored run no sequence of dealt hands could
    /// produce. Like [`Self::result_for_hand`], a run
    /// whose numbering disagrees with its results, that
    /// carries a recorded result not genuine under either
    /// ending, or whose recorded results disagree with
    /// the hands it folded reports no answer for any
    /// hand, and a `hand` outside the recorded range
    /// likewise has no answer.
    #[must_use]
    pub fn has_mixed_distinct_cards_left_for_hand(&self, hand: u32) -> Option<bool> {
        Some(
            self.has_distinct_unique_cards_left_for_hand(hand)?
                && self.has_distinct_repeated_cards_left_for_hand(hand)?,
        )
    }

    /// Whether some distinct number of cards left was
    /// held by exactly one seat and another distinct
    /// number of cards left was held by at least two
    /// seats when 1-based recorded hand `hand` ended,
    /// strictly validated: the outer `Option` says
    /// whether this run's history can be trusted at all,
    /// and the inner one is exactly
    /// [`Self::has_mixed_distinct_cards_left_for_hand`].
    /// That helper reports `None` both for a `hand`
    /// outside the recorded range of a genuine run —
    /// hand 1 of a fresh run included — and for a run
    /// whose numbering disagrees with its results, that
    /// carries a recorded result not genuine under either
    /// ending, or whose recorded results disagree with
    /// the hands it folded, so a caller rendering or
    /// persisting a hand's answer cannot tell "no such
    /// hand yet" from "this history cannot be trusted".
    /// Like
    /// [`Self::validated_all_distinct_repeated_cards_left_for_hand`],
    /// this reports no answer at all (outer `None`) for
    /// such a disowned run; a genuine run reports
    /// `Some(Some(mixed))` for a recorded hand, genuine
    /// under either ending, and `Some(None)` for a
    /// `hand` outside the recorded range. The answer is
    /// true exactly when both
    /// [`Self::validated_has_distinct_unique_cards_left_for_hand`]
    /// and
    /// [`Self::validated_has_distinct_repeated_cards_left_for_hand`]
    /// are true, exactly when
    /// [`Self::validated_has_mixed_cards_left_for_hand`]
    /// is true, and exactly when neither
    /// [`Self::validated_all_distinct_unique_cards_left_for_hand`]
    /// nor
    /// [`Self::validated_all_distinct_repeated_cards_left_for_hand`]
    /// is, the mixed-distinct boolean companion to the
    /// by-seat and by-position arrays alongside
    /// [`Self::validated_all_distinct_unique_cards_left_for_hand`]
    /// and
    /// [`Self::validated_all_distinct_repeated_cards_left_for_hand`].
    #[must_use]
    pub fn validated_has_mixed_distinct_cards_left_for_hand(
        &self,
        hand: u32,
    ) -> Option<Option<bool>> {
        self.completed_hands()?;
        Some(self.has_mixed_distinct_cards_left_for_hand(hand))
    }

    /// How many seats held a distinct number of cards
    /// left that was held by at least two seats when
    /// 1-based recorded hand `hand` ended: the number
    /// of entries of
    /// [`Self::cards_left_by_seat_for_hand`] whose
    /// value is one of the distinct repeated values
    /// counted by
    /// [`Self::distinct_repeated_cards_left_for_hand`],
    /// so it is likewise that count over
    /// [`Self::cards_left_by_position_for_hand`],
    /// exactly
    /// [`Self::seats_with_tied_cards_left_for_hand`],
    /// exactly `SEATS` minus
    /// [`Self::seats_with_unique_cards_left_for_hand`],
    /// and positive exactly when
    /// [`Self::has_distinct_repeated_cards_left_for_hand`]
    /// holds. A genuine hand never reports 1 (a repeated
    /// count repeats for every seat holding it) or
    /// `SEATS` (the winner's 0 is never repeated by the
    /// last seat, which still holds cards): under the
    /// standard ending it is always `SEATS - 1`, the
    /// seats that went out sharing the winner's 0, and
    /// under stop-on-first-out it is 0 when the seats
    /// still holding cards all hold different counts, 2
    /// when exactly two of them tie, and 3 when all
    /// three tie. The fields are public, so counting
    /// the seats in `results[hand - 1]`'s `cards_left`
    /// unchecked panics for hand 0 or a hand past the
    /// recorded ones, and labels a count from a
    /// hand-built or restored run no sequence of dealt
    /// hands could produce. Like
    /// [`Self::result_for_hand`], a run whose numbering
    /// disagrees with its results, that carries a
    /// recorded result not genuine under either ending,
    /// or whose recorded results disagree with the hands
    /// it folded reports no count for any hand, and a
    /// `hand` outside the recorded range likewise has
    /// no count.
    #[must_use]
    pub fn seats_with_distinct_repeated_cards_left_for_hand(&self, hand: u32) -> Option<u8> {
        self.seats_with_tied_cards_left_for_hand(hand)
    }

    /// How many seats held a distinct number of cards
    /// left that was held by at least two seats when
    /// 1-based recorded hand `hand` ended, strictly
    /// validated: the outer `Option` says whether this
    /// run's history can be trusted at all, and the
    /// inner one is exactly
    /// [`Self::seats_with_distinct_repeated_cards_left_for_hand`].
    /// That helper reports `None` both for a `hand`
    /// outside the recorded range of a genuine run —
    /// hand 1 of a fresh run included — and for a run
    /// whose numbering disagrees with its results, that
    /// carries a recorded result not genuine under
    /// either ending, or whose recorded results disagree
    /// with the hands it folded, so a caller rendering
    /// or persisting a hand's count cannot tell "no
    /// such hand yet" from "this history cannot be
    /// trusted". Like
    /// [`Self::validated_has_mixed_distinct_cards_left_for_hand`],
    /// this reports no answer at all (outer `None`) for
    /// such a disowned run; a genuine run reports
    /// `Some(Some(count))` for a recorded hand, genuine
    /// under either ending, and `Some(None)` for a
    /// `hand` outside the recorded range. The count is
    /// exactly
    /// [`Self::validated_seats_with_tied_cards_left_for_hand`],
    /// exactly `SEATS` minus
    /// [`Self::validated_seats_with_unique_cards_left_for_hand`],
    /// and positive exactly when
    /// [`Self::validated_has_distinct_repeated_cards_left_for_hand`]
    /// is true, the distinct-repeated-seats count
    /// companion to the by-seat and by-position arrays
    /// alongside
    /// [`Self::validated_has_mixed_distinct_cards_left_for_hand`].
    #[must_use]
    pub fn validated_seats_with_distinct_repeated_cards_left_for_hand(
        &self,
        hand: u32,
    ) -> Option<Option<u8>> {
        self.completed_hands()?;
        Some(self.seats_with_distinct_repeated_cards_left_for_hand(hand))
    }

    /// How many seats held a distinct number of cards
    /// left that was held by exactly one seat when
    /// 1-based recorded hand `hand` ended: the number
    /// of entries of
    /// [`Self::cards_left_by_seat_for_hand`] whose
    /// value is one of the distinct unique values
    /// counted by
    /// [`Self::distinct_unique_cards_left_for_hand`],
    /// so it is likewise that count over
    /// [`Self::cards_left_by_position_for_hand`],
    /// exactly that distinct-unique count itself (each
    /// such value is held by the one seat), exactly
    /// [`Self::seats_with_unique_cards_left_for_hand`],
    /// exactly `SEATS` minus
    /// [`Self::seats_with_distinct_repeated_cards_left_for_hand`],
    /// and positive exactly when
    /// [`Self::has_distinct_unique_cards_left_for_hand`]
    /// holds. A genuine hand never reports 0 (the last
    /// seat still holding cards under the standard
    /// ending, and the winner's 0 under
    /// stop-on-first-out, are each held by one seat) or
    /// `SEATS - 1` (the remaining seat's count would
    /// repeat one of the unique ones): under the
    /// standard ending it is always 1, the last seat
    /// alone still holding cards, and under
    /// stop-on-first-out it is 4 when the seats still
    /// holding cards all hold different counts, 2 when
    /// exactly two of them tie, and 1 when all three
    /// tie. The fields are public, so counting the
    /// seats in `results[hand - 1]`'s `cards_left`
    /// unchecked panics for hand 0 or a hand past the
    /// recorded ones, and labels a count from a
    /// hand-built or restored run no sequence of dealt
    /// hands could produce. Like
    /// [`Self::result_for_hand`], a run whose numbering
    /// disagrees with its results, that carries a
    /// recorded result not genuine under either ending,
    /// or whose recorded results disagree with the hands
    /// it folded reports no count for any hand, and a
    /// `hand` outside the recorded range likewise has
    /// no count.
    #[must_use]
    pub fn seats_with_distinct_unique_cards_left_for_hand(&self, hand: u32) -> Option<u8> {
        self.seats_with_unique_cards_left_for_hand(hand)
    }

    /// How many seats held a distinct number of cards
    /// left that was held by exactly one seat when
    /// 1-based recorded hand `hand` ended, strictly
    /// validated: the outer `Option` says whether this
    /// run's history can be trusted at all, and the
    /// inner one is exactly
    /// [`Self::seats_with_distinct_unique_cards_left_for_hand`].
    /// That helper reports `None` both for a `hand`
    /// outside the recorded range of a genuine run —
    /// hand 1 of a fresh run included — and for a run
    /// whose numbering disagrees with its results, that
    /// carries a recorded result not genuine under
    /// either ending, or whose recorded results disagree
    /// with the hands it folded, so a caller rendering
    /// or persisting a hand's count cannot tell "no
    /// such hand yet" from "this history cannot be
    /// trusted". Like
    /// [`Self::validated_seats_with_distinct_repeated_cards_left_for_hand`],
    /// this reports no answer at all (outer `None`) for
    /// such a disowned run; a genuine run reports
    /// `Some(Some(count))` for a recorded hand, genuine
    /// under either ending, and `Some(None)` for a
    /// `hand` outside the recorded range. The count is
    /// exactly
    /// [`Self::validated_distinct_unique_cards_left_for_hand`],
    /// exactly
    /// [`Self::validated_seats_with_unique_cards_left_for_hand`],
    /// exactly `SEATS` minus
    /// [`Self::validated_seats_with_distinct_repeated_cards_left_for_hand`],
    /// and positive exactly when
    /// [`Self::validated_has_distinct_unique_cards_left_for_hand`]
    /// is true, the distinct-unique-seats count
    /// companion to the by-seat and by-position arrays
    /// alongside
    /// [`Self::validated_seats_with_distinct_repeated_cards_left_for_hand`].
    #[must_use]
    pub fn validated_seats_with_distinct_unique_cards_left_for_hand(
        &self,
        hand: u32,
    ) -> Option<Option<u8>> {
        self.completed_hands()?;
        Some(self.seats_with_distinct_unique_cards_left_for_hand(hand))
    }

    /// Whether every seat held a distinct number of
    /// cards left that was held by exactly one seat when
    /// 1-based recorded hand `hand` ended: whether
    /// [`Self::seats_with_distinct_unique_cards_left_for_hand`]
    /// equals `SEATS`, so it is likewise that answer over
    /// [`Self::cards_left_by_position_for_hand`], true
    /// exactly when
    /// [`Self::all_distinct_unique_cards_left_for_hand`]
    /// and [`Self::all_unique_cards_left_for_hand`] are
    /// true, exactly when
    /// [`Self::seats_with_distinct_repeated_cards_left_for_hand`]
    /// is 0, and the negation of
    /// [`Self::has_distinct_repeated_cards_left_for_hand`].
    /// A genuine hand never reports true under the
    /// standard ending, where the seats that went out
    /// tie on the winner's 0 while only the last seat
    /// still holds cards; under stop-on-first-out it
    /// reports true exactly when the three seats still
    /// holding cards all hold different counts, and
    /// false when any of them tie. The fields are
    /// public, so answering from `results[hand - 1]`'s
    /// `cards_left` unchecked panics for hand 0 or a
    /// hand past the recorded ones, and labels an answer
    /// from a hand-built or restored run no sequence of
    /// dealt hands could produce. Like
    /// [`Self::result_for_hand`], a run whose numbering
    /// disagrees with its results, that carries a
    /// recorded result not genuine under either ending,
    /// or whose recorded results disagree with the hands
    /// it folded reports no answer for any hand, and a
    /// `hand` outside the recorded range likewise has
    /// no answer.
    #[must_use]
    pub fn all_seats_with_distinct_unique_cards_left_for_hand(&self, hand: u32) -> Option<bool> {
        Some(self.seats_with_distinct_unique_cards_left_for_hand(hand)? == SEATS)
    }

    /// Whether every seat held a distinct number of
    /// cards left that was held by exactly one seat when
    /// 1-based recorded hand `hand` ended, strictly
    /// validated: the outer `Option` says whether this
    /// run's history can be trusted at all, and the
    /// inner one is exactly
    /// [`Self::all_seats_with_distinct_unique_cards_left_for_hand`].
    /// That helper reports `None` both for a `hand`
    /// outside the recorded range of a genuine run —
    /// hand 1 of a fresh run included — and for a run
    /// whose numbering disagrees with its results, that
    /// carries a recorded result not genuine under
    /// either ending, or whose recorded results disagree
    /// with the hands it folded, so a caller rendering
    /// or persisting a hand's answer cannot tell "no
    /// such hand yet" from "this history cannot be
    /// trusted". Like
    /// [`Self::validated_seats_with_distinct_unique_cards_left_for_hand`],
    /// this reports no answer at all (outer `None`) for
    /// such a disowned run; a genuine run reports
    /// `Some(Some(answer))` for a recorded hand, genuine
    /// under either ending, and `Some(None)` for a
    /// `hand` outside the recorded range. The answer is
    /// true exactly when
    /// [`Self::validated_seats_with_distinct_unique_cards_left_for_hand`]
    /// equals `SEATS`, exactly when
    /// [`Self::validated_all_distinct_unique_cards_left_for_hand`]
    /// and
    /// [`Self::validated_all_unique_cards_left_for_hand`]
    /// are true, exactly when
    /// [`Self::validated_seats_with_distinct_repeated_cards_left_for_hand`]
    /// is 0, and exactly when
    /// [`Self::validated_has_distinct_repeated_cards_left_for_hand`]
    /// is false, the all-seats-distinct-unique boolean
    /// companion to the by-seat and by-position arrays
    /// alongside
    /// [`Self::validated_seats_with_distinct_unique_cards_left_for_hand`].
    #[must_use]
    pub fn validated_all_seats_with_distinct_unique_cards_left_for_hand(
        &self,
        hand: u32,
    ) -> Option<Option<bool>> {
        self.completed_hands()?;
        Some(self.all_seats_with_distinct_unique_cards_left_for_hand(hand))
    }

    /// Whether every seat held a distinct number of
    /// cards left that was held by at least two seats
    /// when 1-based recorded hand `hand` ended: whether
    /// [`Self::seats_with_distinct_repeated_cards_left_for_hand`]
    /// equals `SEATS`, so it is likewise that answer over
    /// [`Self::cards_left_by_position_for_hand`], true
    /// exactly when
    /// [`Self::all_distinct_repeated_cards_left_for_hand`]
    /// and [`Self::all_tied_cards_left_for_hand`] are
    /// true, exactly when
    /// [`Self::seats_with_distinct_unique_cards_left_for_hand`]
    /// is 0, and the negation of
    /// [`Self::has_distinct_unique_cards_left_for_hand`].
    /// A genuine hand never reports true under either
    /// ending: under the standard ending the last seat
    /// alone still holds cards while the seats that went
    /// out tie on the winner's 0, and under
    /// stop-on-first-out the winner's 0 is held by no
    /// other seat, so one seat's count is always a
    /// distinct unique count. The fields are public, so
    /// answering from `results[hand - 1]`'s `cards_left`
    /// unchecked panics for hand 0 or a hand past the
    /// recorded ones, and labels an answer from a
    /// hand-built or restored run no sequence of dealt
    /// hands could produce. Like
    /// [`Self::result_for_hand`], a run whose numbering
    /// disagrees with its results, that carries a
    /// recorded result not genuine under either ending,
    /// or whose recorded results disagree with the hands
    /// it folded reports no answer for any hand, and a
    /// `hand` outside the recorded range likewise has
    /// no answer.
    #[must_use]
    pub fn all_seats_with_distinct_repeated_cards_left_for_hand(&self, hand: u32) -> Option<bool> {
        Some(self.seats_with_distinct_repeated_cards_left_for_hand(hand)? == SEATS)
    }

    /// Whether every seat held a distinct number of
    /// cards left that was held by at least two seats
    /// when 1-based recorded hand `hand` ended, strictly
    /// validated: the outer `Option` says whether this
    /// run's history can be trusted at all, and the
    /// inner one is exactly
    /// [`Self::all_seats_with_distinct_repeated_cards_left_for_hand`].
    /// That helper reports `None` both for a `hand`
    /// outside the recorded range of a genuine run —
    /// hand 1 of a fresh run included — and for a run
    /// whose numbering disagrees with its results, that
    /// carries a recorded result not genuine under
    /// either ending, or whose recorded results disagree
    /// with the hands it folded, so a caller rendering
    /// or persisting a hand's answer cannot tell "no
    /// such hand yet" from "this history cannot be
    /// trusted". Like
    /// [`Self::validated_all_seats_with_distinct_unique_cards_left_for_hand`],
    /// this reports no answer at all (outer `None`) for
    /// such a disowned run; a genuine run reports
    /// `Some(Some(false))` for a recorded hand, genuine
    /// under either ending, and `Some(None)` for a
    /// `hand` outside the recorded range. The answer is
    /// true exactly when
    /// [`Self::validated_seats_with_distinct_repeated_cards_left_for_hand`]
    /// equals `SEATS`, exactly when
    /// [`Self::validated_all_distinct_repeated_cards_left_for_hand`]
    /// and
    /// [`Self::validated_all_tied_cards_left_for_hand`]
    /// are true, exactly when
    /// [`Self::validated_seats_with_distinct_unique_cards_left_for_hand`]
    /// is 0, and exactly when
    /// [`Self::validated_has_distinct_unique_cards_left_for_hand`]
    /// is false, the all-seats-distinct-repeated boolean
    /// companion to the by-seat and by-position arrays
    /// alongside
    /// [`Self::validated_all_seats_with_distinct_unique_cards_left_for_hand`].
    #[must_use]
    pub fn validated_all_seats_with_distinct_repeated_cards_left_for_hand(
        &self,
        hand: u32,
    ) -> Option<Option<bool>> {
        self.completed_hands()?;
        Some(self.all_seats_with_distinct_repeated_cards_left_for_hand(hand))
    }

    /// Whether some seat held a distinct number of cards
    /// left that was held by exactly one seat and some
    /// seat held a distinct number of cards left that
    /// was held by at least two seats when 1-based
    /// recorded hand `hand` ended: whether both
    /// [`Self::seats_with_distinct_unique_cards_left_for_hand`]
    /// and
    /// [`Self::seats_with_distinct_repeated_cards_left_for_hand`]
    /// are positive, so it is likewise that answer over
    /// [`Self::cards_left_by_position_for_hand`], true
    /// exactly when
    /// [`Self::has_mixed_distinct_cards_left_for_hand`]
    /// and [`Self::has_mixed_cards_left_for_hand`] are
    /// true, and exactly when neither
    /// [`Self::all_seats_with_distinct_unique_cards_left_for_hand`]
    /// nor
    /// [`Self::all_seats_with_distinct_repeated_cards_left_for_hand`]
    /// is. A genuine hand always reports true under the
    /// standard ending, where the seats that went out
    /// tie on the winner's 0 while only the last seat
    /// still holds cards; under stop-on-first-out it
    /// reports true exactly when any of the three seats
    /// still holding cards tie, and false when they all
    /// hold different counts. The fields are public, so
    /// answering from `results[hand - 1]`'s `cards_left`
    /// unchecked panics for hand 0 or a hand past the
    /// recorded ones, and labels an answer from a
    /// hand-built or restored run no sequence of dealt
    /// hands could produce. Like
    /// [`Self::result_for_hand`], a run whose numbering
    /// disagrees with its results, that carries a
    /// recorded result not genuine under either ending,
    /// or whose recorded results disagree with the hands
    /// it folded reports no answer for any hand, and a
    /// `hand` outside the recorded range likewise has
    /// no answer.
    #[must_use]
    pub fn has_mixed_seats_with_distinct_cards_left_for_hand(&self, hand: u32) -> Option<bool> {
        Some(
            self.seats_with_distinct_unique_cards_left_for_hand(hand)? > 0
                && self.seats_with_distinct_repeated_cards_left_for_hand(hand)? > 0,
        )
    }

    /// Whether some seat held a distinct number of cards
    /// left that was held by exactly one seat and some
    /// seat held a distinct number of cards left that
    /// was held by at least two seats when 1-based
    /// recorded hand `hand` ended, strictly validated:
    /// the outer `Option` says whether this run's
    /// history can be trusted at all, and the inner one
    /// is exactly
    /// [`Self::has_mixed_seats_with_distinct_cards_left_for_hand`].
    /// That helper reports `None` both for a `hand`
    /// outside the recorded range of a genuine run —
    /// hand 1 of a fresh run included — and for a run
    /// whose numbering disagrees with its results, that
    /// carries a recorded result not genuine under
    /// either ending, or whose recorded results disagree
    /// with the hands it folded, so a caller rendering
    /// or persisting a hand's answer cannot tell "no
    /// such hand yet" from "this history cannot be
    /// trusted". Like
    /// [`Self::validated_all_seats_with_distinct_repeated_cards_left_for_hand`],
    /// this reports no answer at all (outer `None`) for
    /// such a disowned run; a genuine run reports
    /// `Some(Some(mixed))` for a recorded hand, genuine
    /// under either ending, and `Some(None)` for a
    /// `hand` outside the recorded range. The answer is
    /// true exactly when both
    /// [`Self::validated_seats_with_distinct_unique_cards_left_for_hand`]
    /// and
    /// [`Self::validated_seats_with_distinct_repeated_cards_left_for_hand`]
    /// are positive, exactly when
    /// [`Self::validated_has_mixed_distinct_cards_left_for_hand`]
    /// and
    /// [`Self::validated_has_mixed_cards_left_for_hand`]
    /// are true, and exactly when neither
    /// [`Self::validated_all_seats_with_distinct_unique_cards_left_for_hand`]
    /// nor
    /// [`Self::validated_all_seats_with_distinct_repeated_cards_left_for_hand`]
    /// is, the mixed-seats-with-distinct boolean
    /// companion to the by-seat and by-position arrays
    /// alongside
    /// [`Self::validated_all_seats_with_distinct_unique_cards_left_for_hand`]
    /// and
    /// [`Self::validated_all_seats_with_distinct_repeated_cards_left_for_hand`].
    #[must_use]
    pub fn validated_has_mixed_seats_with_distinct_cards_left_for_hand(
        &self,
        hand: u32,
    ) -> Option<Option<bool>> {
        self.completed_hands()?;
        Some(self.has_mixed_seats_with_distinct_cards_left_for_hand(hand))
    }

    /// Whether some seat held a distinct number of cards
    /// left that was held by exactly one seat when
    /// 1-based recorded hand `hand` ended: whether
    /// [`Self::seats_with_distinct_unique_cards_left_for_hand`]
    /// is positive, so it is likewise that answer over
    /// [`Self::cards_left_by_position_for_hand`], true
    /// exactly when
    /// [`Self::has_distinct_unique_cards_left_for_hand`]
    /// and [`Self::has_unique_cards_left_for_hand`] are
    /// true, and exactly when
    /// [`Self::all_seats_with_distinct_repeated_cards_left_for_hand`]
    /// is false. A genuine hand always reports true
    /// under either ending: under the standard ending
    /// only the last seat still holds cards while the
    /// seats that went out tie on the winner's 0, and
    /// under stop-on-first-out the winner's 0 is held
    /// by no other seat. The fields are public, so
    /// answering from `results[hand - 1]`'s `cards_left`
    /// unchecked panics for hand 0 or a hand past the
    /// recorded ones, and labels an answer from a
    /// hand-built or restored run no sequence of dealt
    /// hands could produce. Like
    /// [`Self::result_for_hand`], a run whose numbering
    /// disagrees with its results, that carries a
    /// recorded result not genuine under either ending,
    /// or whose recorded results disagree with the hands
    /// it folded reports no answer for any hand, and a
    /// `hand` outside the recorded range likewise has
    /// no answer.
    #[must_use]
    pub fn has_seats_with_distinct_unique_cards_left_for_hand(&self, hand: u32) -> Option<bool> {
        Some(self.seats_with_distinct_unique_cards_left_for_hand(hand)? > 0)
    }

    /// Whether some seat held a distinct number of cards
    /// left that was held by exactly one seat when
    /// 1-based recorded hand `hand` ended, strictly
    /// validated: the outer `Option` says whether this
    /// run's history can be trusted at all, and the
    /// inner one is exactly
    /// [`Self::has_seats_with_distinct_unique_cards_left_for_hand`].
    /// That helper reports `None` both for a `hand`
    /// outside the recorded range of a genuine run —
    /// hand 1 of a fresh run included — and for a run
    /// whose numbering disagrees with its results, that
    /// carries a recorded result not genuine under
    /// either ending, or whose recorded results disagree
    /// with the hands it folded, so a caller rendering
    /// or persisting a hand's answer cannot tell "no
    /// such hand yet" from "this history cannot be
    /// trusted". Like
    /// [`Self::validated_has_mixed_seats_with_distinct_cards_left_for_hand`],
    /// this reports no answer at all (outer `None`) for
    /// such a disowned run; a genuine run reports
    /// `Some(Some(true))` for a recorded hand, genuine
    /// under either ending, and `Some(None)` for a
    /// `hand` outside the recorded range. The answer is
    /// true exactly when
    /// [`Self::validated_seats_with_distinct_unique_cards_left_for_hand`]
    /// is positive, exactly when
    /// [`Self::validated_has_distinct_unique_cards_left_for_hand`]
    /// and
    /// [`Self::validated_has_unique_cards_left_for_hand`]
    /// are true, and exactly when
    /// [`Self::validated_all_seats_with_distinct_repeated_cards_left_for_hand`]
    /// is false, the has-seats-with-distinct-unique
    /// boolean companion to the by-seat and by-position
    /// arrays alongside
    /// [`Self::validated_has_mixed_seats_with_distinct_cards_left_for_hand`].
    #[must_use]
    pub fn validated_has_seats_with_distinct_unique_cards_left_for_hand(
        &self,
        hand: u32,
    ) -> Option<Option<bool>> {
        self.completed_hands()?;
        Some(self.has_seats_with_distinct_unique_cards_left_for_hand(hand))
    }

    /// Whether some seat held a distinct number of cards
    /// left that was held by at least two seats when
    /// 1-based recorded hand `hand` ended: whether
    /// [`Self::seats_with_distinct_repeated_cards_left_for_hand`]
    /// is positive, so it is likewise that answer over
    /// [`Self::cards_left_by_position_for_hand`], true
    /// exactly when
    /// [`Self::has_distinct_repeated_cards_left_for_hand`]
    /// and [`Self::has_tied_cards_left_for_hand`] are
    /// true, and exactly when
    /// [`Self::all_seats_with_distinct_unique_cards_left_for_hand`]
    /// is false. A genuine hand always reports true
    /// under the standard ending, where the seats that
    /// went out tie on the winner's 0 while only the
    /// last seat still holds cards; under
    /// stop-on-first-out it reports true exactly when
    /// any of the three seats still holding cards tie,
    /// and false when they all hold different counts.
    /// The fields are public, so answering from
    /// `results[hand - 1]`'s `cards_left` unchecked
    /// panics for hand 0 or a hand past the recorded
    /// ones, and labels an answer from a hand-built or
    /// restored run no sequence of dealt hands could
    /// produce. Like [`Self::result_for_hand`], a run
    /// whose numbering disagrees with its results, that
    /// carries a recorded result not genuine under
    /// either ending, or whose recorded results disagree
    /// with the hands it folded reports no answer for
    /// any hand, and a `hand` outside the recorded
    /// range likewise has no answer.
    #[must_use]
    pub fn has_seats_with_distinct_repeated_cards_left_for_hand(&self, hand: u32) -> Option<bool> {
        Some(self.seats_with_distinct_repeated_cards_left_for_hand(hand)? > 0)
    }

    /// Whether some seat held a distinct number of cards
    /// left that was held by at least two seats when
    /// 1-based recorded hand `hand` ended, strictly
    /// validated: the outer `Option` says whether this
    /// run's history can be trusted at all, and the
    /// inner one is exactly
    /// [`Self::has_seats_with_distinct_repeated_cards_left_for_hand`].
    /// That helper reports `None` both for a `hand`
    /// outside the recorded range of a genuine run —
    /// hand 1 of a fresh run included — and for a run
    /// whose numbering disagrees with its results, that
    /// carries a recorded result not genuine under
    /// either ending, or whose recorded results disagree
    /// with the hands it folded, so a caller rendering
    /// or persisting a hand's answer cannot tell "no
    /// such hand yet" from "this history cannot be
    /// trusted". Like
    /// [`Self::validated_has_seats_with_distinct_unique_cards_left_for_hand`],
    /// this reports no answer at all (outer `None`) for
    /// such a disowned run; a genuine run reports
    /// `Some(Some(answer))` for a recorded hand, genuine
    /// under either ending, and `Some(None)` for a
    /// `hand` outside the recorded range. The answer is
    /// true exactly when
    /// [`Self::validated_seats_with_distinct_repeated_cards_left_for_hand`]
    /// is positive, exactly when
    /// [`Self::validated_has_distinct_repeated_cards_left_for_hand`]
    /// and [`Self::validated_has_tied_cards_left_for_hand`]
    /// are true, and exactly when
    /// [`Self::validated_all_seats_with_distinct_unique_cards_left_for_hand`]
    /// is false, the has-seats-with-distinct-repeated
    /// boolean companion to the by-seat and by-position
    /// arrays alongside
    /// [`Self::validated_has_seats_with_distinct_unique_cards_left_for_hand`].
    #[must_use]
    pub fn validated_has_seats_with_distinct_repeated_cards_left_for_hand(
        &self,
        hand: u32,
    ) -> Option<Option<bool>> {
        self.completed_hands()?;
        Some(self.has_seats_with_distinct_repeated_cards_left_for_hand(hand))
    }

    /// Whether some seat held a number of cards left
    /// that was held by a number of seats no other
    /// distinct number of cards left was held by, when
    /// 1-based recorded hand `hand` ended: whether
    /// [`Self::seats_with_unique_tie_size_cards_left_for_hand`]
    /// is positive, so it is likewise that answer over
    /// [`Self::cards_left_by_position_for_hand`], true
    /// exactly when
    /// [`Self::has_unique_tie_size_cards_left_for_hand`]
    /// is true, and exactly when
    /// [`Self::all_tie_sizes_repeated_cards_left_for_hand`]
    /// and
    /// [`Self::all_seats_with_repeated_tie_size_cards_left_for_hand`]
    /// are false. A genuine hand always reports true
    /// under the standard ending, where the seats that
    /// went out form a tie of 3 on the winner's 0 and
    /// the last seat alone still holds cards (tie sizes
    /// 3 and 1, each held by one distinct count, so
    /// every seat has a unique tie size); under
    /// stop-on-first-out it reports true exactly when
    /// one pair of the seats still holding cards ties
    /// (tie sizes 2, 1, and 1, where the paired seats
    /// have the unique tie size) or all three seats
    /// still holding cards tie (tie sizes 3 and 1
    /// again), and false when every seat holds a
    /// unique count (tie size 1 for every distinct
    /// count, so no seat has a unique tie size). The
    /// fields are public, so answering from
    /// `results[hand - 1]`'s `cards_left` unchecked
    /// panics for hand 0 or a hand past the recorded
    /// ones, and labels an answer from a hand-built or
    /// restored run no sequence of dealt hands could
    /// produce. Like [`Self::result_for_hand`], a run
    /// whose numbering disagrees with its results, that
    /// carries a recorded result not genuine under
    /// either ending, or whose recorded results
    /// disagree with the hands it folded reports no
    /// answer for any hand, and a `hand` outside the
    /// recorded range likewise has no answer.
    #[must_use]
    pub fn has_seats_with_unique_tie_size_cards_left_for_hand(&self, hand: u32) -> Option<bool> {
        Some(self.seats_with_unique_tie_size_cards_left_for_hand(hand)? > 0)
    }

    /// Whether some seat held a number of cards left
    /// that was held by a number of seats no other
    /// distinct number of cards left was held by, when
    /// 1-based recorded hand `hand` ended, strictly
    /// validated: the outer `Option` says whether this
    /// run's history can be trusted at all, and the
    /// inner one is exactly
    /// [`Self::has_seats_with_unique_tie_size_cards_left_for_hand`].
    /// That helper reports `None` both for a `hand`
    /// outside the recorded range of a genuine run —
    /// hand 1 of a fresh run included — and for a run
    /// whose numbering disagrees with its results, that
    /// carries a recorded result not genuine under
    /// either ending, or whose recorded results
    /// disagree with the hands it folded, so a caller
    /// rendering or persisting a hand's answer cannot
    /// tell "no such hand yet" from "this history
    /// cannot be trusted". Like
    /// [`Self::validated_has_seats_with_distinct_repeated_cards_left_for_hand`],
    /// this reports no answer at all (outer `None`) for
    /// such a disowned run; a genuine run reports
    /// `Some(Some(answer))` for a recorded hand,
    /// genuine under either ending, and `Some(None)`
    /// for a `hand` outside the recorded range. The
    /// answer is true exactly when
    /// [`Self::validated_seats_with_unique_tie_size_cards_left_for_hand`]
    /// is positive, exactly when
    /// [`Self::validated_has_unique_tie_size_cards_left_for_hand`]
    /// is true, and exactly when
    /// [`Self::validated_all_tie_sizes_repeated_cards_left_for_hand`]
    /// and
    /// [`Self::validated_all_seats_with_repeated_tie_size_cards_left_for_hand`]
    /// are false, the has-seats-with-unique-tie-size
    /// boolean companion to the by-seat and by-position
    /// arrays alongside
    /// [`Self::validated_has_seats_with_distinct_repeated_cards_left_for_hand`].
    #[must_use]
    pub fn validated_has_seats_with_unique_tie_size_cards_left_for_hand(
        &self,
        hand: u32,
    ) -> Option<Option<bool>> {
        self.completed_hands()?;
        Some(self.has_seats_with_unique_tie_size_cards_left_for_hand(hand))
    }

    /// Whether some seat held a number of cards left
    /// that was held by a number of seats another
    /// distinct number of cards left was also held by,
    /// when 1-based recorded hand `hand` ended: whether
    /// [`Self::seats_with_repeated_tie_size_cards_left_for_hand`]
    /// is positive, so it is likewise that answer over
    /// [`Self::cards_left_by_position_for_hand`], true
    /// exactly when
    /// [`Self::has_repeated_tie_size_cards_left_for_hand`]
    /// is true, and exactly when
    /// [`Self::all_tie_sizes_unique_cards_left_for_hand`]
    /// and
    /// [`Self::all_seats_with_unique_tie_size_cards_left_for_hand`]
    /// are false. A genuine hand always reports false
    /// under the standard ending, where the seats that
    /// went out form a tie of 3 on the winner's 0 and
    /// the last seat alone still holds cards (tie sizes
    /// 3 and 1, each held by one distinct count, so no
    /// seat has a repeated tie size); under
    /// stop-on-first-out it reports true exactly when
    /// one pair of the seats still holding cards ties
    /// (tie sizes 2, 1, and 1, where the two seats in a
    /// tie of 1 have a repeated tie size) or every seat
    /// holds a unique count (tie size 1 for every
    /// distinct count, so every seat has a repeated tie
    /// size), and false when all three seats still
    /// holding cards tie (tie sizes 3 and 1 again). The
    /// fields are public, so answering from
    /// `results[hand - 1]`'s `cards_left` unchecked
    /// panics for hand 0 or a hand past the recorded
    /// ones, and labels an answer from a hand-built or
    /// restored run no sequence of dealt hands could
    /// produce. Like [`Self::result_for_hand`], a run
    /// whose numbering disagrees with its results, that
    /// carries a recorded result not genuine under
    /// either ending, or whose recorded results
    /// disagree with the hands it folded reports no
    /// answer for any hand, and a `hand` outside the
    /// recorded range likewise has no answer.
    #[must_use]
    pub fn has_seats_with_repeated_tie_size_cards_left_for_hand(&self, hand: u32) -> Option<bool> {
        Some(self.seats_with_repeated_tie_size_cards_left_for_hand(hand)? > 0)
    }

    /// Whether some seat held a number of cards left
    /// that was held by a number of seats another
    /// distinct number of cards left was also held by,
    /// when 1-based recorded hand `hand` ended, strictly
    /// validated: the outer `Option` says whether this
    /// run's history can be trusted at all, and the
    /// inner one is exactly
    /// [`Self::has_seats_with_repeated_tie_size_cards_left_for_hand`].
    /// That helper reports `None` both for a `hand`
    /// outside the recorded range of a genuine run —
    /// hand 1 of a fresh run included — and for a run
    /// whose numbering disagrees with its results, that
    /// carries a recorded result not genuine under
    /// either ending, or whose recorded results
    /// disagree with the hands it folded, so a caller
    /// rendering or persisting a hand's answer cannot
    /// tell "no such hand yet" from "this history
    /// cannot be trusted". Like
    /// [`Self::validated_has_seats_with_unique_tie_size_cards_left_for_hand`],
    /// this reports no answer at all (outer `None`) for
    /// such a disowned run; a genuine run reports
    /// `Some(Some(answer))` for a recorded hand, genuine
    /// under either ending, and `Some(None)` for a
    /// `hand` outside the recorded range. The answer is
    /// true exactly when
    /// [`Self::validated_seats_with_repeated_tie_size_cards_left_for_hand`]
    /// is positive, exactly when
    /// [`Self::validated_has_repeated_tie_size_cards_left_for_hand`]
    /// is true, and exactly when
    /// [`Self::validated_all_tie_sizes_unique_cards_left_for_hand`]
    /// and
    /// [`Self::validated_all_seats_with_unique_tie_size_cards_left_for_hand`]
    /// are false, the has-seats-with-repeated-tie-size
    /// boolean companion to the by-seat and by-position
    /// arrays alongside
    /// [`Self::validated_has_seats_with_unique_tie_size_cards_left_for_hand`].
    #[must_use]
    pub fn validated_has_seats_with_repeated_tie_size_cards_left_for_hand(
        &self,
        hand: u32,
    ) -> Option<Option<bool>> {
        self.completed_hands()?;
        Some(self.has_seats_with_repeated_tie_size_cards_left_for_hand(hand))
    }

    /// Whether every seat held a number of cards no other
    /// seat held when 1-based recorded hand `hand` ended:
    /// whether
    /// [`Self::seats_with_unique_cards_left_for_hand`] is
    /// `SEATS`, so it is likewise that answer over
    /// [`Self::cards_left_by_position_for_hand`], true
    /// exactly when [`Self::all_unique_cards_left_for_hand`]
    /// is true, exactly when
    /// [`Self::distinct_cards_left_for_hand`] is `SEATS`,
    /// and exactly when [`Self::has_tied_cards_left_for_hand`]
    /// is false (neither this nor
    /// [`Self::all_tied_cards_left_for_hand`] is the
    /// negation of the other). A genuine hand never
    /// reports true under the standard ending, where
    /// every seat but the last went out and shares the
    /// winner's 0, so only the last seat's count is
    /// unique; under stop-on-first-out it reports true
    /// exactly when the seats still holding cards all
    /// hold different counts (the winner's 0 is unique
    /// there), and false when any two of them tie. The
    /// fields are public, so answering from
    /// `results[hand - 1]`'s `cards_left` unchecked panics
    /// for hand 0 or a hand past the recorded ones, and
    /// labels an answer from a hand-built or restored run
    /// no sequence of dealt hands could produce. Like
    /// [`Self::result_for_hand`], a run whose numbering
    /// disagrees with its results, that carries a recorded
    /// result not genuine under either ending, or whose
    /// recorded results disagree with the hands it folded
    /// reports no answer for any hand, and a `hand`
    /// outside the recorded range likewise has no answer.
    #[must_use]
    pub fn all_seats_with_unique_cards_left_for_hand(&self, hand: u32) -> Option<bool> {
        Some(self.seats_with_unique_cards_left_for_hand(hand)? == SEATS)
    }

    /// Whether every seat held a number of cards no other
    /// seat held when 1-based recorded hand `hand` ended,
    /// strictly validated: the outer `Option` says whether
    /// this run's history can be trusted at all, and the
    /// inner one is exactly
    /// [`Self::all_seats_with_unique_cards_left_for_hand`].
    /// That helper reports `None` both for a `hand`
    /// outside the recorded range of a genuine run — hand
    /// 1 of a fresh run included — and for a run whose
    /// numbering disagrees with its results, that carries
    /// a recorded result not genuine under either ending,
    /// or whose recorded results disagree with the hands
    /// it folded, so a caller rendering or persisting a
    /// hand's answer cannot tell "no such hand yet" from
    /// "this history cannot be trusted". Like
    /// [`Self::validated_has_seats_with_repeated_tie_size_cards_left_for_hand`],
    /// this reports no answer at all (outer `None`) for
    /// such a disowned run; a genuine run reports
    /// `Some(Some(answer))` for a recorded hand, genuine
    /// under either ending, and `Some(None)` for a `hand`
    /// outside the recorded range. The answer is true
    /// exactly when
    /// [`Self::validated_seats_with_unique_cards_left_for_hand`]
    /// is `SEATS`, exactly when
    /// [`Self::validated_all_unique_cards_left_for_hand`]
    /// is true, and exactly when
    /// [`Self::validated_has_tied_cards_left_for_hand`] is
    /// false, the all-seats-with-unique boolean companion
    /// to the by-seat and by-position arrays alongside
    /// [`Self::validated_has_seats_with_repeated_tie_size_cards_left_for_hand`].
    #[must_use]
    pub fn validated_all_seats_with_unique_cards_left_for_hand(
        &self,
        hand: u32,
    ) -> Option<Option<bool>> {
        self.completed_hands()?;
        Some(self.all_seats_with_unique_cards_left_for_hand(hand))
    }

    /// Whether some seat held a number of cards no other
    /// seat held when 1-based recorded hand `hand` ended:
    /// whether
    /// [`Self::seats_with_unique_cards_left_for_hand`] is
    /// positive, so it is likewise that answer over
    /// [`Self::cards_left_by_position_for_hand`], true
    /// exactly when [`Self::has_unique_cards_left_for_hand`]
    /// is true, and exactly when
    /// [`Self::all_tied_cards_left_for_hand`] is false. A
    /// genuine hand always reports true: under the
    /// standard ending only the last seat still holds
    /// cards, so its count is unique, and under
    /// stop-on-first-out the winner's 0 is unique because
    /// every other seat still holds cards. The fields are
    /// public, so answering from `results[hand - 1]`'s
    /// `cards_left` unchecked panics for hand 0 or a hand
    /// past the recorded ones, and labels an answer from a
    /// hand-built or restored run no sequence of dealt
    /// hands could produce. Like [`Self::result_for_hand`],
    /// a run whose numbering disagrees with its results,
    /// that carries a recorded result not genuine under
    /// either ending, or whose recorded results disagree
    /// with the hands it folded reports no answer for any
    /// hand, and a `hand` outside the recorded range
    /// likewise has no answer.
    #[must_use]
    pub fn has_seats_with_unique_cards_left_for_hand(&self, hand: u32) -> Option<bool> {
        Some(self.seats_with_unique_cards_left_for_hand(hand)? > 0)
    }

    /// Whether some seat held a number of cards no other
    /// seat held when 1-based recorded hand `hand` ended,
    /// strictly validated: the outer `Option` says whether
    /// this run's history can be trusted at all, and the
    /// inner one is exactly
    /// [`Self::has_seats_with_unique_cards_left_for_hand`].
    /// That helper reports `None` both for a `hand`
    /// outside the recorded range of a genuine run — hand
    /// 1 of a fresh run included — and for a run whose
    /// numbering disagrees with its results, that carries a
    /// recorded result not genuine under either ending, or
    /// whose recorded results disagree with the hands it
    /// folded, so a caller rendering or persisting a
    /// hand's answer cannot tell "no such hand yet" from
    /// "this history cannot be trusted". Like
    /// [`Self::validated_all_seats_with_unique_cards_left_for_hand`],
    /// this reports no answer at all (outer `None`) for
    /// such a disowned run; a genuine run reports
    /// `Some(Some(answer))` for a recorded hand, genuine
    /// under either ending, and `Some(None)` for a `hand`
    /// outside the recorded range. The answer is true
    /// exactly when
    /// [`Self::validated_seats_with_unique_cards_left_for_hand`]
    /// is positive, exactly when
    /// [`Self::validated_has_unique_cards_left_for_hand`] is
    /// true, and exactly when
    /// [`Self::validated_all_tied_cards_left_for_hand`] is
    /// false, the has-seats-with-unique boolean companion
    /// to the by-seat and by-position arrays alongside
    /// [`Self::validated_all_seats_with_unique_cards_left_for_hand`].
    #[must_use]
    pub fn validated_has_seats_with_unique_cards_left_for_hand(
        &self,
        hand: u32,
    ) -> Option<Option<bool>> {
        self.completed_hands()?;
        Some(self.has_seats_with_unique_cards_left_for_hand(hand))
    }

    /// Whether every seat held the same number of cards as
    /// at least one other seat when 1-based recorded hand
    /// `hand` ended: whether
    /// [`Self::seats_with_tied_cards_left_for_hand`] is
    /// `SEATS`, so it is likewise that answer over
    /// [`Self::cards_left_by_position_for_hand`], true
    /// exactly when [`Self::all_tied_cards_left_for_hand`]
    /// is true, exactly when
    /// [`Self::seats_with_unique_cards_left_for_hand`] is
    /// 0, and exactly when
    /// [`Self::has_unique_cards_left_for_hand`] is false
    /// (neither this nor
    /// [`Self::all_seats_with_unique_cards_left_for_hand`]
    /// is the negation of the other). A genuine hand never
    /// reports true: under the standard ending only the
    /// last seat still holds cards, so its count is
    /// unique, and under stop-on-first-out the winner's 0
    /// is unique because every other seat still holds
    /// cards. The fields are public, so answering from
    /// `results[hand - 1]`'s `cards_left` unchecked panics
    /// for hand 0 or a hand past the recorded ones, and
    /// labels an answer from a hand-built or restored run
    /// no sequence of dealt hands could produce. Like
    /// [`Self::result_for_hand`], a run whose numbering
    /// disagrees with its results, that carries a recorded
    /// result not genuine under either ending, or whose
    /// recorded results disagree with the hands it folded
    /// reports no answer for any hand, and a `hand`
    /// outside the recorded range likewise has no answer.
    /// This is a deliberate naming alias of
    /// [`Self::all_tied_cards_left_for_hand`] and delegates
    /// to it, rather than a distinct predicate.
    #[must_use]
    pub fn all_seats_with_tied_cards_left_for_hand(&self, hand: u32) -> Option<bool> {
        self.all_tied_cards_left_for_hand(hand)
    }

    /// Whether every seat held the same number of cards as
    /// at least one other seat when 1-based recorded hand
    /// `hand` ended, strictly validated: the outer
    /// `Option` says whether this run's history can be
    /// trusted at all, and the inner one is exactly
    /// [`Self::all_seats_with_tied_cards_left_for_hand`].
    /// That helper reports `None` both for a `hand`
    /// outside the recorded range of a genuine run — hand
    /// 1 of a fresh run included — and for a run whose
    /// numbering disagrees with its results, that carries
    /// a recorded result not genuine under either ending,
    /// or whose recorded results disagree with the hands
    /// it folded, so a caller rendering or persisting a
    /// hand's answer cannot tell "no such hand yet" from
    /// "this history cannot be trusted". Like
    /// [`Self::validated_has_seats_with_unique_cards_left_for_hand`],
    /// this reports no answer at all (outer `None`) for
    /// such a disowned run; a genuine run reports
    /// `Some(Some(false))` for a recorded hand, genuine
    /// under either ending, and `Some(None)` for a `hand`
    /// outside the recorded range. The answer is true
    /// exactly when
    /// [`Self::validated_seats_with_tied_cards_left_for_hand`]
    /// is `SEATS`, exactly when
    /// [`Self::validated_all_tied_cards_left_for_hand`]
    /// is true, and exactly when
    /// [`Self::validated_has_unique_cards_left_for_hand`]
    /// is false, the all-seats-with-tied boolean companion
    /// to the by-seat and by-position arrays alongside
    /// [`Self::validated_has_seats_with_unique_cards_left_for_hand`].
    /// This is a deliberate naming alias of
    /// [`Self::validated_all_tied_cards_left_for_hand`] and
    /// delegates to it, rather than a distinct predicate.
    #[must_use]
    pub fn validated_all_seats_with_tied_cards_left_for_hand(
        &self,
        hand: u32,
    ) -> Option<Option<bool>> {
        self.validated_all_tied_cards_left_for_hand(hand)
    }

    /// Whether some seat held the same number of cards as
    /// at least one other seat when 1-based recorded hand
    /// `hand` ended: whether
    /// [`Self::seats_with_tied_cards_left_for_hand`] is
    /// positive, so it is likewise that answer over
    /// [`Self::cards_left_by_position_for_hand`], true
    /// exactly when [`Self::has_tied_cards_left_for_hand`]
    /// is true, exactly when
    /// [`Self::distinct_cards_left_for_hand`] is below
    /// `SEATS`, and exactly when
    /// [`Self::all_seats_with_unique_cards_left_for_hand`]
    /// is false. The winner went out and the last seat
    /// still holds cards, so a genuine hand is always tied
    /// under the standard ending, where every seat but the
    /// last went out and shares the winner's 0, and tied
    /// under stop-on-first-out exactly when two of the
    /// seats still holding cards hold the same count (the
    /// winner's 0 is unique there). The fields are public,
    /// so answering from `results[hand - 1]`'s
    /// `cards_left` unchecked panics for hand 0 or a hand
    /// past the recorded ones, and labels an answer from a
    /// hand-built or restored run no sequence of dealt
    /// hands could produce. Like [`Self::result_for_hand`],
    /// a run whose numbering disagrees with its results,
    /// that carries a recorded result not genuine under
    /// either ending, or whose recorded results disagree
    /// with the hands it folded reports no answer for any
    /// hand, and a `hand` outside the recorded range
    /// likewise has no answer. This is a deliberate naming
    /// alias of [`Self::has_tied_cards_left_for_hand`] and
    /// delegates to it, rather than a distinct predicate.
    #[must_use]
    pub fn has_seats_with_tied_cards_left_for_hand(&self, hand: u32) -> Option<bool> {
        self.has_tied_cards_left_for_hand(hand)
    }

    /// Whether some seat held the same number of cards as
    /// at least one other seat when 1-based recorded hand
    /// `hand` ended, strictly validated: the outer
    /// `Option` says whether this run's history can be
    /// trusted at all, and the inner one is exactly
    /// [`Self::has_seats_with_tied_cards_left_for_hand`].
    /// That helper reports `None` both for a `hand`
    /// outside the recorded range of a genuine run — hand
    /// 1 of a fresh run included — and for a run whose
    /// numbering disagrees with its results, that carries
    /// a recorded result not genuine under either ending,
    /// or whose recorded results disagree with the hands
    /// it folded, so a caller rendering or persisting a
    /// hand's answer cannot tell "no such hand yet" from
    /// "this history cannot be trusted". Like
    /// [`Self::validated_all_seats_with_tied_cards_left_for_hand`],
    /// this reports no answer at all (outer `None`) for
    /// such a disowned run; a genuine run reports
    /// `Some(Some(answer))` for a recorded hand, genuine
    /// under either ending, and `Some(None)` for a `hand`
    /// outside the recorded range. The answer is true
    /// exactly when
    /// [`Self::validated_seats_with_tied_cards_left_for_hand`]
    /// is positive, exactly when
    /// [`Self::validated_has_tied_cards_left_for_hand`] is
    /// true, and exactly when
    /// [`Self::validated_all_seats_with_unique_cards_left_for_hand`]
    /// is false, the has-seats-with-tied boolean companion
    /// to the by-seat and by-position arrays alongside
    /// [`Self::validated_all_seats_with_tied_cards_left_for_hand`].
    /// This is a deliberate naming alias of
    /// [`Self::validated_has_tied_cards_left_for_hand`] and
    /// delegates to it, rather than a distinct predicate.
    #[must_use]
    pub fn validated_has_seats_with_tied_cards_left_for_hand(
        &self,
        hand: u32,
    ) -> Option<Option<bool>> {
        self.validated_has_tied_cards_left_for_hand(hand)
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

    /// Whether the recorded results are exactly the restored prefix
    /// followed by the results of the hands this run folded, in
    /// order. `results` and `hand_number` are public, so a run that
    /// folded hands can have its recorded results replaced,
    /// truncated, or extended afterwards; the folded hands are the
    /// run's own record of what it dealt, and results that disagree
    /// with them name hands this run never folded. A hand-built or
    /// restored run carries no folded hands and is taken at its
    /// recorded results; once it folds a hand, the results that
    /// predated that fold are its restored prefix
    /// ([`Self::restored_prefix`]), remembered exactly as they were
    /// counted, while every result from the first fold on must
    /// match the folded hands exactly — dropping or replacing a
    /// prefix result, replacing a folded hand's result, or
    /// appending a hand never folded all disagree.
    fn folded_history_is_consistent(&self) -> bool {
        let Some(prefix) = &self.restored_prefix else {
            return self.folded_hands.is_empty();
        };
        prefix
            .len()
            .checked_add(self.folded_hands.len())
            .is_some_and(|total| total == self.results.len())
            && self.results[..prefix.len()] == *prefix
            && self
                .folded_hands
                .iter()
                .zip(&self.results[prefix.len()..])
                .all(|((state, cards), result)| hand_result(state, cards).as_ref() == Some(result))
    }

    /// Whether every recorded result is one a hand of this run could
    /// have produced: a genuine completed-hand result under either
    /// ending (see [`HandResult::winner`]). The ending is not fixed
    /// for the run — the owner or leader may toggle
    /// `stop_on_first_out` between hands and the change applies to
    /// the next hand (#550, `docs/rules/big-two.md`) — so a result
    /// of the other ending than the one currently selected is a
    /// legitimate earlier hand, not a foreign one. A hand-built or
    /// restored run can still carry a result no legal hand produces
    /// under either ending; that names a hand this run never dealt,
    /// yet the numbering counts it as played.
    fn recorded_results_are_genuine(&self) -> bool {
        self.results.iter().all(Self::result_is_genuine)
    }

    /// Whether one recorded result is genuine under either ending
    /// (see [`Self::recorded_results_are_genuine`]).
    /// [`HandResult::winner`] already requires exactly that: a
    /// finish order that is a permutation of the seats with cards
    /// left legal for the standard ending or for stop-on-first-out.
    fn result_is_genuine(result: &HandResult) -> bool {
        result.winner().is_some()
    }

    /// Deal the next hand of the run, with the opening rule from
    /// [`Self::next_config`].
    ///
    /// # Errors
    ///
    /// This run's numbering disagrees with its results, a recorded
    /// result is not one a hand could have produced under either
    /// ending, or the recorded results disagree with the hands this
    /// run folded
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
    /// by this run), a recorded result is not one a hand could have
    /// produced under either ending, the recorded results disagree
    /// with the hands this run folded (see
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
        if self.restored_prefix.is_none() {
            self.restored_prefix = Some(self.results.clone());
        }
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
                restored_prefix: None,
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
                restored_prefix: None,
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
            restored_prefix: None,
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
            restored_prefix: None,
        };
        assert_eq!(run.previous_winner(), Some(Seat(3)));
        assert_eq!(run.standings(), [0, 0, 1, 0]);
        assert_eq!(
            run.next_config().opening,
            OpeningRule::PreviousWinnerLeads(Seat(3))
        );
    }

    #[test]
    fn toggling_the_ending_between_hands_keeps_the_recorded_history() {
        // `docs/rules/big-two.md` (#550): the table owner or acting
        // leader may toggle "Stop on first player out" between hands,
        // and the change applies to the next hand. A run whose earlier
        // hands were folded under the other ending therefore carries a
        // legitimate mixed-ending history: toggling must not drop the
        // recorded wins, un-name the previous winner, or refuse to
        // deal and fold the next hand under the new ending.
        let mut entropy = DeterministicEntropy::new(34);
        let mut run = BigTwoRun::new();
        let dealt = run.start_hand(&mut entropy).expect("first hand");
        let (state, cards) = play_hand(&dealt.transition.state, &dealt.transition.cards);
        let first = run.finish_hand(&state, &cards).expect("fold hand 1");
        let first_winner = first.winner().expect("a winner");

        run.stop_on_first_out = true;
        assert_eq!(run.previous_winner(), Some(first_winner));
        assert_eq!(run.standings().iter().sum::<u32>(), 1);
        assert_eq!(run.standings()[(first_winner.0 - 1) as usize], 1);
        assert_eq!(
            run.next_config(),
            BigTwoConfig {
                opening: OpeningRule::PreviousWinnerLeads(first_winner),
                three_diamonds_every_hand: false,
                stop_on_first_out: true,
            }
        );
        let dealt = run.start_hand(&mut entropy).expect("deal hand 2");
        assert!(dealt.transition.state.stop_on_first_out());
        assert_eq!(dealt.transition.state.turn(), first_winner);
        let (state, cards) = play_hand(&dealt.transition.state, &dealt.transition.cards);
        let second = run.finish_hand(&state, &cards).expect("fold hand 2");
        let second_winner = second.winner().expect("a winner");
        assert_eq!(run.standings().iter().sum::<u32>(), 2);

        // Toggling back keeps both recorded hands too.
        run.stop_on_first_out = false;
        assert_eq!(run.previous_winner(), Some(second_winner));
        assert_eq!(run.standings().iter().sum::<u32>(), 2);
        let dealt = run.start_hand(&mut entropy).expect("deal hand 3");
        assert!(!dealt.transition.state.stop_on_first_out());
        assert_eq!(dealt.transition.state.turn(), second_winner);
        let (state, cards) = play_hand(&dealt.transition.state, &dealt.transition.cards);
        run.finish_hand(&state, &cards).expect("fold hand 3");
        assert_eq!(run.hand_number, 4);
        assert_eq!(run.results.len(), 3);
        assert_eq!(run.standings().iter().sum::<u32>(), 3);
    }

    #[test]
    fn other_ending_recorded_result_counts_and_leads() {
        // The ending may be toggled between hands (#550), so a genuine
        // result of the other ending than the one currently selected
        // is a legitimate earlier hand of this run: it counts in the
        // standings, names the previous winner, and its winner leads
        // the next hand. Only a result bogus under either ending is
        // disowned (see `bogus_previous_result_names_no_winner_or_leader`).
        let standard = HandResult {
            finish_order: vec![Seat(3), Seat(1), Seat(4), Seat(2)],
            cards_left: [0, 4, 0, 0],
        };
        let stop_on_first_out = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [4, 0, 5, 3],
        };
        for (result, run_stop_on_first_out, winner) in [
            (stop_on_first_out.clone(), false, Seat(2)),
            (standard.clone(), true, Seat(3)),
            (standard.clone(), false, Seat(3)),
            (stop_on_first_out.clone(), true, Seat(2)),
        ] {
            let run = BigTwoRun {
                results: vec![result],
                hand_number: 2,
                three_diamonds_every_hand: false,
                stop_on_first_out: run_stop_on_first_out,
                folded_hands: Vec::new(),
                restored_prefix: None,
            };
            assert_eq!(run.previous_winner(), Some(winner), "run {run:?}");
            assert_eq!(run.standings()[(winner.0 - 1) as usize], 1, "run {run:?}");
            assert_eq!(run.standings().iter().sum::<u32>(), 1, "run {run:?}");
            assert_eq!(
                run.next_config().opening,
                OpeningRule::PreviousWinnerLeads(winner),
                "run {run:?}"
            );
        }
        // Mixed history, either order and either current ending: both
        // hands count and the last winner leads.
        for (results, run_stop_on_first_out, last_winner) in [
            (
                vec![standard.clone(), stop_on_first_out.clone()],
                false,
                Seat(2),
            ),
            (
                vec![standard.clone(), stop_on_first_out.clone()],
                true,
                Seat(2),
            ),
            (
                vec![stop_on_first_out.clone(), standard.clone()],
                false,
                Seat(3),
            ),
            (vec![stop_on_first_out, standard], true, Seat(3)),
        ] {
            let run = BigTwoRun {
                results,
                hand_number: 3,
                three_diamonds_every_hand: false,
                stop_on_first_out: run_stop_on_first_out,
                folded_hands: Vec::new(),
                restored_prefix: None,
            };
            assert_eq!(run.standings(), [0, 1, 1, 0], "run {run:?}");
            assert_eq!(run.previous_winner(), Some(last_winner), "run {run:?}");
            assert_eq!(
                run.next_config().opening,
                OpeningRule::PreviousWinnerLeads(last_winner),
                "run {run:?}"
            );
        }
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
                restored_prefix: None,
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
            restored_prefix: None,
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
            restored_prefix: None,
        };
        assert_eq!(run.previous_winner(), Some(Seat(3)));
        assert_eq!(run.standings(), [0, 0, 1, 0]);
        assert_eq!(
            run.next_config().opening,
            OpeningRule::PreviousWinnerLeads(Seat(3))
        );
    }

    #[test]
    fn wins_for_mirrors_standings_and_refuses_non_seats() {
        // `wins_for` is the per-seat form of `standings`: indexing
        // `standings()` by `seat.0 - 1` unchecked panics for a
        // non-seat, so a non-seat reports no count, while every
        // real seat mirrors the standings entry exactly — genuine
        // wins of either ending count, a bogus recorded result
        // counts for nobody, and a numbering-inconsistent run
        // counts zero for all.
        let standard = HandResult {
            finish_order: vec![Seat(3), Seat(1), Seat(4), Seat(2)],
            cards_left: [0, 4, 0, 0],
        };
        let stop_on_first_out = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [4, 0, 5, 3],
        };
        let bogus = HandResult {
            finish_order: vec![Seat(1), Seat(1), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        let run_with = |results: Vec<HandResult>, hand_number: u32| BigTwoRun {
            results,
            hand_number,
            three_diamonds_every_hand: false,
            stop_on_first_out: false,
            folded_hands: Vec::new(),
            restored_prefix: None,
        };
        for run in [
            BigTwoRun::new(),
            run_with(vec![standard.clone()], 2),
            run_with(vec![standard.clone(), stop_on_first_out.clone()], 3),
            run_with(vec![standard.clone(), bogus], 3),
            run_with(vec![standard, stop_on_first_out], 2),
        ] {
            for seat in [Seat(1), Seat(2), Seat(3), Seat(4)] {
                assert_eq!(
                    run.wins_for(seat),
                    Some(run.standings()[seat_index(seat)]),
                    "seat {seat:?} of run {run:?}"
                );
            }
            for seat in [Seat(0), Seat(5), Seat(u8::MAX)] {
                assert_eq!(run.wins_for(seat), None, "seat {seat:?} of run {run:?}");
            }
        }
        // Spot-check the counts themselves, not only the mirror:
        // the mixed-ending run credits each winner once, and the
        // numbering-inconsistent run credits nobody.
        let mixed = run_with(
            vec![
                HandResult {
                    finish_order: vec![Seat(3), Seat(1), Seat(4), Seat(2)],
                    cards_left: [0, 4, 0, 0],
                },
                HandResult {
                    finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
                    cards_left: [4, 0, 5, 3],
                },
            ],
            3,
        );
        assert_eq!(mixed.wins_for(Seat(2)), Some(1));
        assert_eq!(mixed.wins_for(Seat(3)), Some(1));
        assert_eq!(mixed.wins_for(Seat(1)), Some(0));
        let inconsistent = run_with(mixed.results.clone(), 2);
        assert_eq!(inconsistent.wins_for(Seat(2)), Some(0));
        assert_eq!(inconsistent.wins_for(Seat(3)), Some(0));
    }

    #[test]
    fn wins_for_counts_folded_hands_until_the_record_is_replaced() {
        // A run that folded real hands credits their winners; if
        // the recorded results are then replaced, the folded
        // history disowns the run and every seat counts zero —
        // `wins_for` must follow `standings` through both.
        let mut entropy = DeterministicEntropy::new(21);
        let mut run = BigTwoRun::new();
        let mut winners = Vec::new();
        for _ in 0..2 {
            let dealt = run.start_hand(&mut entropy).expect("next hand");
            let (state, cards) = play_hand(&dealt.transition.state, &dealt.transition.cards);
            let result = run.finish_hand(&state, &cards).expect("fold the hand");
            winners.push(result.winner().expect("a winner"));
        }
        for seat in [Seat(1), Seat(2), Seat(3), Seat(4)] {
            let expected = u32::try_from(winners.iter().filter(|winner| **winner == seat).count())
                .expect("win count fits");
            assert_eq!(run.wins_for(seat), Some(expected), "seat {seat:?}");
        }
        run.results[0] = HandResult {
            finish_order: vec![Seat(1), Seat(2), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        // The replacement is genuine on its own, so only the
        // folded-history check can zero the counts.
        assert_eq!(run.standings(), [0; 4]);
        for seat in [Seat(1), Seat(2), Seat(3), Seat(4)] {
            assert_eq!(run.wins_for(seat), Some(0), "seat {seat:?}");
        }
        assert_eq!(run.wins_for(Seat(0)), None);
    }

    #[test]
    fn result_for_hand_names_recorded_hands_and_refuses_the_rest() {
        // `result_for_hand` is the per-hand form of the recorded
        // results: indexing `results` by `hand - 1` unchecked
        // panics for hand 0 or past the recorded hands, so those
        // report no result, while every recorded hand of a
        // consistent run names its result exactly — genuine
        // results of either ending included. A bogus recorded
        // result, or numbering that disagrees with the results,
        // disowns the whole history: no hand reports a result,
        // matching `previous_winner`.
        let standard = HandResult {
            finish_order: vec![Seat(3), Seat(1), Seat(4), Seat(2)],
            cards_left: [0, 4, 0, 0],
        };
        let stop_on_first_out = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [4, 0, 5, 3],
        };
        let bogus = HandResult {
            finish_order: vec![Seat(1), Seat(1), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        let run_with = |results: Vec<HandResult>, hand_number: u32| BigTwoRun {
            results,
            hand_number,
            three_diamonds_every_hand: false,
            stop_on_first_out: false,
            folded_hands: Vec::new(),
            restored_prefix: None,
        };
        let empty = BigTwoRun::new();
        for hand in [0, 1, 2, u32::MAX] {
            assert_eq!(empty.result_for_hand(hand), None, "hand {hand}");
        }
        let mixed = run_with(vec![standard.clone(), stop_on_first_out.clone()], 3);
        assert_eq!(mixed.result_for_hand(1), Some(&standard));
        assert_eq!(mixed.result_for_hand(2), Some(&stop_on_first_out));
        // Spot-check the results themselves, not only the mirror:
        // each hand names its own winner.
        assert_eq!(
            mixed.result_for_hand(1).and_then(HandResult::winner),
            Some(Seat(3))
        );
        assert_eq!(
            mixed.result_for_hand(2).and_then(HandResult::winner),
            Some(Seat(2))
        );
        for hand in [0, 3, 4, u32::MAX] {
            assert_eq!(mixed.result_for_hand(hand), None, "hand {hand}");
        }
        // One bogus result disowns every hand, including the
        // genuine one recorded before it.
        let with_bogus = run_with(vec![standard.clone(), bogus], 3);
        for hand in [1, 2] {
            assert_eq!(with_bogus.result_for_hand(hand), None, "hand {hand}");
        }
        // Numbering that disagrees with the results disowns
        // every hand too, in either direction.
        for hand_number in [1, 2, 4, u32::MAX] {
            let inconsistent = run_with(mixed.results.clone(), hand_number);
            for hand in [1, 2] {
                assert_eq!(
                    inconsistent.result_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
            }
        }
    }

    #[test]
    fn result_for_hand_counts_folded_hands_until_the_record_is_replaced() {
        // A run that folded real hands names each folded hand's
        // result; if the recorded results are then replaced, the
        // folded history disowns the run and no hand reports a
        // result — `result_for_hand` must follow
        // `previous_winner` through both.
        let mut entropy = DeterministicEntropy::new(21);
        let mut run = BigTwoRun::new();
        let mut folded = Vec::new();
        for _ in 0..2 {
            let dealt = run.start_hand(&mut entropy).expect("next hand");
            let (state, cards) = play_hand(&dealt.transition.state, &dealt.transition.cards);
            folded.push(run.finish_hand(&state, &cards).expect("fold the hand"));
        }
        assert_eq!(run.result_for_hand(1), Some(&folded[0]));
        assert_eq!(run.result_for_hand(2), Some(&folded[1]));
        assert_eq!(run.result_for_hand(3), None);
        run.results[0] = HandResult {
            finish_order: vec![Seat(1), Seat(2), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        // The replacement is genuine on its own, so only the
        // folded-history check can refuse the hands.
        assert_eq!(run.previous_winner(), None);
        for hand in [1, 2] {
            assert_eq!(run.result_for_hand(hand), None, "hand {hand}");
        }
    }

    #[test]
    fn completed_hands_counts_recorded_hands_and_refuses_the_rest() {
        // `completed_hands` is the bound for iterating the
        // recorded hands: trusting public `results.len()` or
        // `hand_number - 1` unchecked counts hands a hand-built
        // or restored run never dealt, so a bogus recorded
        // result or numbering that disagrees with the results
        // reports no count, matching `result_for_hand`. A
        // consistent run counts its recorded hands exactly,
        // genuine results of either ending included, and the
        // count bounds `result_for_hand` exactly.
        let standard = HandResult {
            finish_order: vec![Seat(3), Seat(1), Seat(4), Seat(2)],
            cards_left: [0, 4, 0, 0],
        };
        let stop_on_first_out = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [4, 0, 5, 3],
        };
        let bogus = HandResult {
            finish_order: vec![Seat(1), Seat(1), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        let run_with = |results: Vec<HandResult>, hand_number: u32| BigTwoRun {
            results,
            hand_number,
            three_diamonds_every_hand: false,
            stop_on_first_out: false,
            folded_hands: Vec::new(),
            restored_prefix: None,
        };
        assert_eq!(BigTwoRun::new().completed_hands(), Some(0));
        let mixed = run_with(vec![standard, stop_on_first_out], 3);
        assert_eq!(mixed.completed_hands(), Some(2));
        // Spot-check the bound itself, not only the mirror:
        // hands 1..=2 name a result, hand 3 does not, and the
        // standings count exactly the completed hands.
        for hand in 1..=2 {
            assert!(mixed.result_for_hand(hand).is_some(), "hand {hand}");
        }
        assert_eq!(mixed.result_for_hand(3), None);
        assert_eq!(mixed.standings().iter().sum::<u32>(), 2);
        // One bogus result disowns the count, including the
        // genuine hand recorded before it.
        let with_bogus = run_with(vec![mixed.results[0].clone(), bogus], 3);
        assert_eq!(with_bogus.completed_hands(), None);
        // Numbering that disagrees with the results disowns
        // the count too, in either direction.
        for hand_number in [1, 2, 4, u32::MAX] {
            let inconsistent = run_with(mixed.results.clone(), hand_number);
            assert_eq!(
                inconsistent.completed_hands(),
                None,
                "run numbered {hand_number}"
            );
        }
    }

    #[test]
    fn completed_hands_counts_folded_hands_until_the_record_is_replaced() {
        // A run that folded real hands counts them; if the
        // recorded results are then replaced, the folded
        // history disowns the run and no count is reported —
        // `completed_hands` must follow `result_for_hand`
        // through both.
        let mut entropy = DeterministicEntropy::new(21);
        let mut run = BigTwoRun::new();
        assert_eq!(run.completed_hands(), Some(0));
        for completed in 1..=2 {
            let dealt = run.start_hand(&mut entropy).expect("next hand");
            let (state, cards) = play_hand(&dealt.transition.state, &dealt.transition.cards);
            run.finish_hand(&state, &cards).expect("fold the hand");
            assert_eq!(run.completed_hands(), Some(completed));
        }
        run.results[0] = HandResult {
            finish_order: vec![Seat(1), Seat(2), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        // The replacement is genuine on its own, so only the
        // folded-history check can refuse the count.
        assert_eq!(run.previous_winner(), None);
        assert_eq!(run.completed_hands(), None);
    }

    #[test]
    fn next_hand_number_names_the_next_hand_and_refuses_the_rest() {
        // `next_hand_number` is the validated form of the public
        // `hand_number` field: trusting it unchecked names hand
        // 0, a skipped hand, or `u32::MAX` for a hand-built or
        // restored run, so a bogus recorded result or numbering
        // that disagrees with the results reports no next hand,
        // matching `completed_hands`. A consistent run names
        // the hand after its recorded ones exactly, genuine
        // results of either ending included.
        let standard = HandResult {
            finish_order: vec![Seat(3), Seat(1), Seat(4), Seat(2)],
            cards_left: [0, 4, 0, 0],
        };
        let stop_on_first_out = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [4, 0, 5, 3],
        };
        let bogus = HandResult {
            finish_order: vec![Seat(1), Seat(1), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        let run_with = |results: Vec<HandResult>, hand_number: u32| BigTwoRun {
            results,
            hand_number,
            three_diamonds_every_hand: false,
            stop_on_first_out: false,
            folded_hands: Vec::new(),
            restored_prefix: None,
        };
        assert_eq!(BigTwoRun::new().next_hand_number(), Some(1));
        // An empty run numbered anything but hand 1 has no next
        // hand, in either direction.
        for hand_number in [0, 2, u32::MAX] {
            let inconsistent = run_with(Vec::new(), hand_number);
            assert_eq!(
                inconsistent.next_hand_number(),
                None,
                "empty run numbered {hand_number}"
            );
        }
        let mixed = run_with(vec![standard, stop_on_first_out], 3);
        assert_eq!(mixed.next_hand_number(), Some(3));
        // Spot-check the number itself, not only the mirror: it
        // is one past the completed count, the hand before it
        // names a result, and it does not yet.
        assert_eq!(
            mixed.next_hand_number(),
            mixed.completed_hands().map(|completed| completed + 1)
        );
        assert!(mixed.result_for_hand(2).is_some());
        assert_eq!(mixed.result_for_hand(3), None);
        // One bogus result disowns the next hand, including the
        // genuine hand recorded before it.
        let with_bogus = run_with(vec![mixed.results[0].clone(), bogus], 3);
        assert_eq!(with_bogus.next_hand_number(), None);
        // Numbering that disagrees with the results disowns
        // the next hand too, in either direction.
        for hand_number in [0, 1, 2, 4, u32::MAX] {
            let inconsistent = run_with(mixed.results.clone(), hand_number);
            assert_eq!(
                inconsistent.next_hand_number(),
                None,
                "run numbered {hand_number}"
            );
        }
    }

    #[test]
    fn next_hand_number_counts_folded_hands_until_the_record_is_replaced() {
        // A run that folded real hands names the hand after
        // them; if the recorded results are then replaced, the
        // folded history disowns the run and no next hand is
        // reported — `next_hand_number` must follow
        // `completed_hands` through both.
        let mut entropy = DeterministicEntropy::new(21);
        let mut run = BigTwoRun::new();
        assert_eq!(run.next_hand_number(), Some(1));
        for completed in 1..=2 {
            let dealt = run.start_hand(&mut entropy).expect("next hand");
            let (state, cards) = play_hand(&dealt.transition.state, &dealt.transition.cards);
            run.finish_hand(&state, &cards).expect("fold the hand");
            assert_eq!(run.next_hand_number(), Some(completed + 1));
            assert_eq!(run.next_hand_number(), Some(run.hand_number));
        }
        run.results[0] = HandResult {
            finish_order: vec![Seat(1), Seat(2), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        // The replacement is genuine on its own, so only the
        // folded-history check can refuse the next hand.
        assert_eq!(run.previous_winner(), None);
        assert_eq!(run.completed_hands(), None);
        assert_eq!(run.next_hand_number(), None);
    }

    #[test]
    fn winner_for_hand_names_recorded_winners_and_refuses_the_rest() {
        // `winner_for_hand` is the per-hand form of
        // `previous_winner`: indexing `results` by `hand - 1`
        // and taking `finish_order[0]` unchecked panics for
        // hand 0, past the recorded hands, or an empty finish
        // order, so those report no winner, while every
        // recorded hand of a consistent run names its winner
        // exactly — genuine results of either ending included.
        // A bogus recorded result, or numbering that disagrees
        // with the results, disowns the whole history: no hand
        // reports a winner, matching `result_for_hand`.
        let standard = HandResult {
            finish_order: vec![Seat(3), Seat(1), Seat(4), Seat(2)],
            cards_left: [0, 4, 0, 0],
        };
        let stop_on_first_out = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [4, 0, 5, 3],
        };
        let bogus = HandResult {
            finish_order: vec![Seat(1), Seat(1), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        let run_with = |results: Vec<HandResult>, hand_number: u32| BigTwoRun {
            results,
            hand_number,
            three_diamonds_every_hand: false,
            stop_on_first_out: false,
            folded_hands: Vec::new(),
            restored_prefix: None,
        };
        let empty = BigTwoRun::new();
        for hand in [0, 1, 2, u32::MAX] {
            assert_eq!(empty.winner_for_hand(hand), None, "hand {hand}");
        }
        let mixed = run_with(vec![standard, stop_on_first_out], 3);
        assert_eq!(mixed.winner_for_hand(1), Some(Seat(3)));
        assert_eq!(mixed.winner_for_hand(2), Some(Seat(2)));
        // Spot-check the winners themselves, not only the
        // mirror: the last recorded hand's winner is the
        // previous winner, and each winner holds exactly the
        // win `wins_for` credits.
        assert_eq!(mixed.winner_for_hand(2), mixed.previous_winner());
        assert_eq!(mixed.wins_for(Seat(3)), Some(1));
        assert_eq!(mixed.wins_for(Seat(2)), Some(1));
        for hand in [0, 3, 4, u32::MAX] {
            assert_eq!(mixed.winner_for_hand(hand), None, "hand {hand}");
        }
        // One bogus result disowns every hand, including the
        // genuine one recorded before it.
        let with_bogus = run_with(vec![mixed.results[0].clone(), bogus], 3);
        for hand in [1, 2] {
            assert_eq!(with_bogus.winner_for_hand(hand), None, "hand {hand}");
        }
        // Numbering that disagrees with the results disowns
        // every hand too, in either direction.
        for hand_number in [0, 1, 2, 4, u32::MAX] {
            let inconsistent = run_with(mixed.results.clone(), hand_number);
            for hand in [1, 2] {
                assert_eq!(
                    inconsistent.winner_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
            }
        }
    }

    #[test]
    fn winner_for_hand_counts_folded_hands_until_the_record_is_replaced() {
        // A run that folded real hands names each folded
        // hand's winner; if the recorded results are then
        // replaced, the folded history disowns the run and no
        // hand reports a winner — `winner_for_hand` must
        // follow `result_for_hand` through both.
        let mut entropy = DeterministicEntropy::new(21);
        let mut run = BigTwoRun::new();
        let mut winners = Vec::new();
        for _ in 0..2 {
            let dealt = run.start_hand(&mut entropy).expect("next hand");
            let (state, cards) = play_hand(&dealt.transition.state, &dealt.transition.cards);
            let result = run.finish_hand(&state, &cards).expect("fold the hand");
            winners.push(result.winner().expect("a winner"));
        }
        assert_eq!(run.winner_for_hand(1), Some(winners[0]));
        assert_eq!(run.winner_for_hand(2), Some(winners[1]));
        assert_eq!(run.winner_for_hand(2), run.previous_winner());
        assert_eq!(run.winner_for_hand(3), None);
        run.results[0] = HandResult {
            finish_order: vec![Seat(1), Seat(2), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        // The replacement is genuine on its own, so only the
        // folded-history check can refuse the winners.
        assert_eq!(run.previous_winner(), None);
        for hand in [1, 2] {
            assert_eq!(run.winner_for_hand(hand), None, "hand {hand}");
        }
    }

    #[test]
    fn finisher_for_hand_names_recorded_finishers_and_refuses_the_rest() {
        // `finisher_for_hand` generalizes `winner_for_hand` to
        // every place: indexing `results` by `hand - 1` and
        // `finish_order` by `position - 1` unchecked panics for
        // hand 0, past the recorded hands, position 0, or a
        // short finish order, so those report no finisher,
        // while every place of every recorded hand of a
        // consistent run names its seat exactly — genuine
        // results of either ending included. A bogus recorded
        // result, or numbering that disagrees with the results,
        // disowns the whole history: no hand reports a
        // finisher, matching `result_for_hand`.
        let standard = HandResult {
            finish_order: vec![Seat(3), Seat(1), Seat(4), Seat(2)],
            cards_left: [0, 4, 0, 0],
        };
        let stop_on_first_out = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [4, 0, 5, 3],
        };
        let bogus = HandResult {
            finish_order: vec![Seat(1), Seat(1), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        let run_with = |results: Vec<HandResult>, hand_number: u32| BigTwoRun {
            results,
            hand_number,
            three_diamonds_every_hand: false,
            stop_on_first_out: false,
            folded_hands: Vec::new(),
            restored_prefix: None,
        };
        let empty = BigTwoRun::new();
        for hand in [0, 1, 2, u32::MAX] {
            for position in [0, 1, 4, 5, u8::MAX] {
                assert_eq!(
                    empty.finisher_for_hand(hand, position),
                    None,
                    "hand {hand} position {position}"
                );
            }
        }
        let mixed = run_with(vec![standard, stop_on_first_out], 3);
        for (hand, order) in [(1, [3, 1, 4, 2]), (2, [2, 4, 1, 3])] {
            for (index, seat) in order.into_iter().enumerate() {
                let position = u8::try_from(index + 1).expect("position fits");
                assert_eq!(
                    mixed.finisher_for_hand(hand, position),
                    Some(Seat(seat)),
                    "hand {hand} position {position}"
                );
                // Spot-check against the inverse: the named
                // finisher's own position in that hand's result
                // is the position asked for.
                assert_eq!(
                    mixed
                        .result_for_hand(hand)
                        .and_then(|result| result.position(Seat(seat))),
                    Some(position),
                    "hand {hand} seat {seat}"
                );
            }
        }
        // Position 1 is the winner, and the last recorded
        // hand's winner is the previous winner.
        for hand in [1, 2] {
            assert_eq!(
                mixed.finisher_for_hand(hand, 1),
                mixed.winner_for_hand(hand)
            );
        }
        assert_eq!(mixed.finisher_for_hand(2, 1), mixed.previous_winner());
        for hand in [0, 3, 4, u32::MAX] {
            for position in [1, 4] {
                assert_eq!(
                    mixed.finisher_for_hand(hand, position),
                    None,
                    "hand {hand} position {position}"
                );
            }
        }
        for position in [0, 5, 6, u8::MAX] {
            for hand in [1, 2] {
                assert_eq!(
                    mixed.finisher_for_hand(hand, position),
                    None,
                    "hand {hand} position {position}"
                );
            }
        }
        // One bogus result disowns every hand, including the
        // genuine one recorded before it.
        let with_bogus = run_with(vec![mixed.results[0].clone(), bogus], 3);
        for hand in [1, 2] {
            for position in 1..=4 {
                assert_eq!(
                    with_bogus.finisher_for_hand(hand, position),
                    None,
                    "hand {hand} position {position}"
                );
            }
        }
        // Numbering that disagrees with the results disowns
        // every hand too, in either direction.
        for hand_number in [0, 1, 2, 4, u32::MAX] {
            let inconsistent = run_with(mixed.results.clone(), hand_number);
            for hand in [1, 2] {
                for position in 1..=4 {
                    assert_eq!(
                        inconsistent.finisher_for_hand(hand, position),
                        None,
                        "hand {hand} position {position} of run numbered {hand_number}"
                    );
                }
            }
        }
    }

    #[test]
    fn finisher_for_hand_counts_folded_hands_until_the_record_is_replaced() {
        // A run that folded real hands names each folded
        // hand's finishers in order; if the recorded results
        // are then replaced, the folded history disowns the
        // run and no hand reports a finisher —
        // `finisher_for_hand` must follow `result_for_hand`
        // through both.
        let mut entropy = DeterministicEntropy::new(21);
        let mut run = BigTwoRun::new();
        let mut orders = Vec::new();
        for _ in 0..2 {
            let dealt = run.start_hand(&mut entropy).expect("next hand");
            let (state, cards) = play_hand(&dealt.transition.state, &dealt.transition.cards);
            let result = run.finish_hand(&state, &cards).expect("fold the hand");
            orders.push(result.finish_order.clone());
        }
        for (index, order) in orders.iter().enumerate() {
            let hand = u32::try_from(index + 1).expect("hand fits");
            for (place, seat) in order.iter().enumerate() {
                let position = u8::try_from(place + 1).expect("position fits");
                assert_eq!(
                    run.finisher_for_hand(hand, position),
                    Some(*seat),
                    "hand {hand} position {position}"
                );
            }
        }
        assert_eq!(run.finisher_for_hand(2, 1), run.previous_winner());
        assert_eq!(run.finisher_for_hand(3, 1), None);
        run.results[0] = HandResult {
            finish_order: vec![Seat(1), Seat(2), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        // The replacement is genuine on its own, so only the
        // folded-history check can refuse the finishers.
        assert_eq!(run.previous_winner(), None);
        for hand in [1, 2] {
            for position in 1..=4 {
                assert_eq!(
                    run.finisher_for_hand(hand, position),
                    None,
                    "hand {hand} position {position}"
                );
            }
        }
    }

    #[test]
    fn position_for_hand_names_recorded_positions_and_refuses_the_rest() {
        // `position_for_hand` is the inverse of
        // `finisher_for_hand`: searching `results` by
        // `hand - 1` and its `finish_order` for a seat
        // unchecked panics for hand 0 or past the recorded
        // hands, so those report no position, while every
        // seat of every recorded hand of a consistent run
        // names its place exactly — genuine results of
        // either ending included. A bogus recorded result,
        // or numbering that disagrees with the results,
        // disowns the whole history: no hand reports a
        // position, matching `result_for_hand`.
        let standard = HandResult {
            finish_order: vec![Seat(3), Seat(1), Seat(4), Seat(2)],
            cards_left: [0, 4, 0, 0],
        };
        let stop_on_first_out = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [4, 0, 5, 3],
        };
        let bogus = HandResult {
            finish_order: vec![Seat(1), Seat(1), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        let run_with = |results: Vec<HandResult>, hand_number: u32| BigTwoRun {
            results,
            hand_number,
            three_diamonds_every_hand: false,
            stop_on_first_out: false,
            folded_hands: Vec::new(),
            restored_prefix: None,
        };
        let empty = BigTwoRun::new();
        for hand in [0, 1, 2, u32::MAX] {
            for seat in [Seat(0), Seat(1), Seat(4), Seat(5), Seat(u8::MAX)] {
                assert_eq!(
                    empty.position_for_hand(hand, seat),
                    None,
                    "hand {hand} seat {seat:?}"
                );
            }
        }
        let mixed = run_with(vec![standard, stop_on_first_out], 3);
        for (hand, order) in [(1, [3, 1, 4, 2]), (2, [2, 4, 1, 3])] {
            for (index, seat) in order.into_iter().enumerate() {
                let position = u8::try_from(index + 1).expect("position fits");
                assert_eq!(
                    mixed.position_for_hand(hand, Seat(seat)),
                    Some(position),
                    "hand {hand} seat {seat}"
                );
                // Spot-check against the inverse: the seat at
                // that position in that hand is the seat asked
                // about.
                assert_eq!(
                    mixed.finisher_for_hand(hand, position),
                    Some(Seat(seat)),
                    "hand {hand} position {position}"
                );
            }
        }
        // Position 1 is the winner, and the last recorded
        // hand's winner is the previous winner.
        for hand in [1, 2] {
            let winner = mixed.winner_for_hand(hand).expect("a winner");
            assert_eq!(mixed.position_for_hand(hand, winner), Some(1));
        }
        let previous = mixed.previous_winner().expect("a previous winner");
        assert_eq!(mixed.position_for_hand(2, previous), Some(1));
        for hand in [0, 3, 4, u32::MAX] {
            for seat in [Seat(1), Seat(4)] {
                assert_eq!(
                    mixed.position_for_hand(hand, seat),
                    None,
                    "hand {hand} seat {seat:?}"
                );
            }
        }
        for seat in [Seat(0), Seat(5), Seat(6), Seat(u8::MAX)] {
            for hand in [1, 2] {
                assert_eq!(
                    mixed.position_for_hand(hand, seat),
                    None,
                    "hand {hand} seat {seat:?}"
                );
            }
        }
        // One bogus result disowns every hand, including the
        // genuine one recorded before it.
        let with_bogus = run_with(vec![mixed.results[0].clone(), bogus], 3);
        for hand in [1, 2] {
            for seat in 1..=4 {
                assert_eq!(
                    with_bogus.position_for_hand(hand, Seat(seat)),
                    None,
                    "hand {hand} seat {seat}"
                );
            }
        }
        // Numbering that disagrees with the results disowns
        // every hand too, in either direction.
        for hand_number in [0, 1, 2, 4, u32::MAX] {
            let inconsistent = run_with(mixed.results.clone(), hand_number);
            for hand in [1, 2] {
                for seat in 1..=4 {
                    assert_eq!(
                        inconsistent.position_for_hand(hand, Seat(seat)),
                        None,
                        "hand {hand} seat {seat} of run numbered {hand_number}"
                    );
                }
            }
        }
    }

    #[test]
    fn position_for_hand_counts_folded_hands_until_the_record_is_replaced() {
        // A run that folded real hands names each folded
        // hand's positions; if the recorded results are then
        // replaced, the folded history disowns the run and no
        // hand reports a position — `position_for_hand` must
        // follow `result_for_hand` through both.
        let mut entropy = DeterministicEntropy::new(21);
        let mut run = BigTwoRun::new();
        let mut orders = Vec::new();
        for _ in 0..2 {
            let dealt = run.start_hand(&mut entropy).expect("next hand");
            let (state, cards) = play_hand(&dealt.transition.state, &dealt.transition.cards);
            let result = run.finish_hand(&state, &cards).expect("fold the hand");
            orders.push(result.finish_order.clone());
        }
        for (index, order) in orders.iter().enumerate() {
            let hand = u32::try_from(index + 1).expect("hand fits");
            for (place, seat) in order.iter().enumerate() {
                let position = u8::try_from(place + 1).expect("position fits");
                assert_eq!(
                    run.position_for_hand(hand, *seat),
                    Some(position),
                    "hand {hand} seat {seat:?}"
                );
            }
        }
        let previous = run.previous_winner().expect("a previous winner");
        assert_eq!(run.position_for_hand(2, previous), Some(1));
        assert_eq!(run.position_for_hand(3, previous), None);
        run.results[0] = HandResult {
            finish_order: vec![Seat(1), Seat(2), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        // The replacement is genuine on its own, so only the
        // folded-history check can refuse the positions.
        assert_eq!(run.previous_winner(), None);
        for hand in [1, 2] {
            for seat in 1..=4 {
                assert_eq!(
                    run.position_for_hand(hand, Seat(seat)),
                    None,
                    "hand {hand} seat {seat}"
                );
            }
        }
    }

    #[test]
    fn cards_left_for_hand_names_recorded_counts_and_refuses_the_rest() {
        // `cards_left_for_hand` completes the per-hand
        // accessors alongside `winner_for_hand`,
        // `finisher_for_hand`, and `position_for_hand`:
        // indexing `results` by `hand - 1` and its
        // `cards_left` by `seat.0 - 1` unchecked panics for
        // hand 0, past the recorded hands, or a seat that
        // does not exist, so those report no count, while
        // every seat of every recorded hand of a consistent
        // run names its count exactly — genuine results of
        // either ending included. A bogus recorded result,
        // or numbering that disagrees with the results,
        // disowns the whole history: no hand reports a
        // count, matching `result_for_hand`.
        let standard = HandResult {
            finish_order: vec![Seat(3), Seat(1), Seat(4), Seat(2)],
            cards_left: [0, 4, 0, 0],
        };
        let stop_on_first_out = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [4, 0, 5, 3],
        };
        let bogus = HandResult {
            finish_order: vec![Seat(1), Seat(1), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        let run_with = |results: Vec<HandResult>, hand_number: u32| BigTwoRun {
            results,
            hand_number,
            three_diamonds_every_hand: false,
            stop_on_first_out: false,
            folded_hands: Vec::new(),
            restored_prefix: None,
        };
        let empty = BigTwoRun::new();
        for hand in [0, 1, 2, u32::MAX] {
            for seat in [Seat(0), Seat(1), Seat(4), Seat(5), Seat(u8::MAX)] {
                assert_eq!(
                    empty.cards_left_for_hand(hand, seat),
                    None,
                    "hand {hand} seat {seat:?}"
                );
            }
        }
        let mixed = run_with(vec![standard, stop_on_first_out], 3);
        for (hand, counts) in [(1, [0, 4, 0, 0]), (2, [4, 0, 5, 3])] {
            for (index, count) in counts.into_iter().enumerate() {
                let seat = Seat(u8::try_from(index + 1).expect("seat fits"));
                assert_eq!(
                    mixed.cards_left_for_hand(hand, seat),
                    Some(count),
                    "hand {hand} seat {seat:?}"
                );
                // Spot-check against the hand's own result:
                // the validated count there is the count
                // asked for.
                assert_eq!(
                    mixed
                        .result_for_hand(hand)
                        .and_then(|result| result.cards_left_for(seat)),
                    Some(count),
                    "hand {hand} seat {seat:?}"
                );
            }
        }
        // The winner held no cards, and the last recorded
        // hand's winner is the previous winner.
        for hand in [1, 2] {
            let winner = mixed.winner_for_hand(hand).expect("a winner");
            assert_eq!(mixed.cards_left_for_hand(hand, winner), Some(0));
        }
        let previous = mixed.previous_winner().expect("a previous winner");
        assert_eq!(mixed.cards_left_for_hand(2, previous), Some(0));
        for hand in [0, 3, 4, u32::MAX] {
            for seat in [Seat(1), Seat(4)] {
                assert_eq!(
                    mixed.cards_left_for_hand(hand, seat),
                    None,
                    "hand {hand} seat {seat:?}"
                );
            }
        }
        for seat in [Seat(0), Seat(5), Seat(6), Seat(u8::MAX)] {
            for hand in [1, 2] {
                assert_eq!(
                    mixed.cards_left_for_hand(hand, seat),
                    None,
                    "hand {hand} seat {seat:?}"
                );
            }
        }
        // One bogus result disowns every hand, including the
        // genuine one recorded before it.
        let with_bogus = run_with(vec![mixed.results[0].clone(), bogus], 3);
        for hand in [1, 2] {
            for seat in 1..=4 {
                assert_eq!(
                    with_bogus.cards_left_for_hand(hand, Seat(seat)),
                    None,
                    "hand {hand} seat {seat}"
                );
            }
        }
        // Numbering that disagrees with the results disowns
        // every hand too, in either direction.
        for hand_number in [0, 1, 2, 4, u32::MAX] {
            let inconsistent = run_with(mixed.results.clone(), hand_number);
            for hand in [1, 2] {
                for seat in 1..=4 {
                    assert_eq!(
                        inconsistent.cards_left_for_hand(hand, Seat(seat)),
                        None,
                        "hand {hand} seat {seat} of run numbered {hand_number}"
                    );
                }
            }
        }
    }

    #[test]
    fn cards_left_for_hand_counts_folded_hands_until_the_record_is_replaced() {
        // A run that folded real hands names each folded
        // hand's cards-left counts; if the recorded results
        // are then replaced, the folded history disowns the
        // run and no hand reports a count —
        // `cards_left_for_hand` must follow
        // `result_for_hand` through both.
        let mut entropy = DeterministicEntropy::new(21);
        let mut run = BigTwoRun::new();
        let mut counts = Vec::new();
        for _ in 0..2 {
            let dealt = run.start_hand(&mut entropy).expect("next hand");
            let (state, cards) = play_hand(&dealt.transition.state, &dealt.transition.cards);
            let result = run.finish_hand(&state, &cards).expect("fold the hand");
            counts.push(result.cards_left);
        }
        for (index, hand_counts) in counts.iter().enumerate() {
            let hand = u32::try_from(index + 1).expect("hand fits");
            for (seat_index, count) in hand_counts.iter().enumerate() {
                let seat = Seat(u8::try_from(seat_index + 1).expect("seat fits"));
                assert_eq!(
                    run.cards_left_for_hand(hand, seat),
                    Some(*count),
                    "hand {hand} seat {seat:?}"
                );
            }
        }
        let previous = run.previous_winner().expect("a previous winner");
        assert_eq!(run.cards_left_for_hand(2, previous), Some(0));
        assert_eq!(run.cards_left_for_hand(3, previous), None);
        run.results[0] = HandResult {
            finish_order: vec![Seat(1), Seat(2), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        // The replacement is genuine on its own, so only the
        // folded-history check can refuse the counts.
        assert_eq!(run.previous_winner(), None);
        for hand in [1, 2] {
            for seat in 1..=4 {
                assert_eq!(
                    run.cards_left_for_hand(hand, Seat(seat)),
                    None,
                    "hand {hand} seat {seat}"
                );
            }
        }
    }

    #[test]
    fn finish_order_for_hand_names_recorded_orders_and_refuses_the_rest() {
        // `finish_order_for_hand` completes the per-hand
        // accessors alongside `winner_for_hand`,
        // `finisher_for_hand`, `position_for_hand`, and
        // `cards_left_for_hand`: copying
        // `results[hand - 1].finish_order` unchecked panics
        // for hand 0 or past the recorded hands and labels
        // places from an order no legal hand could produce,
        // so those report no order, while every recorded
        // hand of a consistent run names its full order
        // exactly — genuine results of either ending
        // included. A bogus recorded result, or numbering
        // that disagrees with the results, disowns the whole
        // history: no hand reports an order, matching
        // `result_for_hand`.
        let standard = HandResult {
            finish_order: vec![Seat(3), Seat(1), Seat(4), Seat(2)],
            cards_left: [0, 4, 0, 0],
        };
        let stop_on_first_out = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [4, 0, 5, 3],
        };
        let bogus = HandResult {
            finish_order: vec![Seat(1), Seat(1), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        let run_with = |results: Vec<HandResult>, hand_number: u32| BigTwoRun {
            results,
            hand_number,
            three_diamonds_every_hand: false,
            stop_on_first_out: false,
            folded_hands: Vec::new(),
            restored_prefix: None,
        };
        let empty = BigTwoRun::new();
        for hand in [0, 1, 2, u32::MAX] {
            assert_eq!(empty.finish_order_for_hand(hand), None, "hand {hand}");
        }
        let mixed = run_with(vec![standard, stop_on_first_out], 3);
        for (hand, order) in [
            (1, [Seat(3), Seat(1), Seat(4), Seat(2)]),
            (2, [Seat(2), Seat(4), Seat(1), Seat(3)]),
        ] {
            assert_eq!(
                mixed.finish_order_for_hand(hand),
                Some(order),
                "hand {hand}"
            );
            // The order is exactly the per-position
            // finishers, its first entry the winner, and
            // each seat's position its index in the order.
            for (index, seat) in order.into_iter().enumerate() {
                let position = u8::try_from(index + 1).expect("position fits");
                assert_eq!(mixed.finisher_for_hand(hand, position), Some(seat));
                assert_eq!(mixed.position_for_hand(hand, seat), Some(position));
            }
            assert_eq!(mixed.winner_for_hand(hand), Some(order[0]));
        }
        // The last recorded hand's order starts with the
        // previous winner.
        let previous = mixed.previous_winner().expect("a previous winner");
        assert_eq!(
            mixed.finish_order_for_hand(2).map(|order| order[0]),
            Some(previous)
        );
        for hand in [0, 3, 4, u32::MAX] {
            assert_eq!(mixed.finish_order_for_hand(hand), None, "hand {hand}");
        }
        // One bogus result disowns every hand, including the
        // genuine one recorded before it.
        let with_bogus = run_with(vec![mixed.results[0].clone(), bogus], 3);
        for hand in [1, 2] {
            assert_eq!(with_bogus.finish_order_for_hand(hand), None, "hand {hand}");
        }
        // Numbering that disagrees with the results disowns
        // every hand too, in either direction.
        for hand_number in [0, 1, 2, 4, u32::MAX] {
            let inconsistent = run_with(mixed.results.clone(), hand_number);
            for hand in [1, 2] {
                assert_eq!(
                    inconsistent.finish_order_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
            }
        }
    }

    #[test]
    fn finish_order_for_hand_counts_folded_hands_until_the_record_is_replaced() {
        // A run that folded real hands names each folded
        // hand's full finishing order; if the recorded
        // results are then replaced, the folded history
        // disowns the run and no hand reports an order —
        // `finish_order_for_hand` must follow
        // `result_for_hand` through both.
        let mut entropy = DeterministicEntropy::new(21);
        let mut run = BigTwoRun::new();
        let mut orders = Vec::new();
        for _ in 0..2 {
            let dealt = run.start_hand(&mut entropy).expect("next hand");
            let (state, cards) = play_hand(&dealt.transition.state, &dealt.transition.cards);
            let result = run.finish_hand(&state, &cards).expect("fold the hand");
            orders.push(result.finish_order);
        }
        for (index, order) in orders.iter().enumerate() {
            let hand = u32::try_from(index + 1).expect("hand fits");
            let expected: [Seat; SEATS as usize] =
                order.clone().try_into().expect("four finishers");
            assert_eq!(
                run.finish_order_for_hand(hand),
                Some(expected),
                "hand {hand}"
            );
        }
        let previous = run.previous_winner().expect("a previous winner");
        assert_eq!(
            run.finish_order_for_hand(2).map(|order| order[0]),
            Some(previous)
        );
        assert_eq!(run.finish_order_for_hand(3), None);
        run.results[0] = HandResult {
            finish_order: vec![Seat(1), Seat(2), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        // The replacement is genuine on its own, so only the
        // folded-history check can refuse the orders.
        assert_eq!(run.previous_winner(), None);
        for hand in [1, 2] {
            assert_eq!(run.finish_order_for_hand(hand), None, "hand {hand}");
        }
    }

    #[test]
    fn cards_left_by_seat_for_hand_names_recorded_counts_and_refuses_the_rest() {
        // `cards_left_by_seat_for_hand` completes the
        // per-hand accessors alongside `cards_left_for_hand`
        // and `finish_order_for_hand`: copying
        // `results[hand - 1].cards_left` unchecked panics
        // for hand 0 or past the recorded hands and labels
        // counts from a result no legal hand could produce,
        // so those report no counts, while every recorded
        // hand of a consistent run names its counts exactly,
        // in seat order — genuine results of either ending
        // included. A bogus recorded result, or numbering
        // that disagrees with the results, disowns the whole
        // history: no hand reports counts, matching
        // `result_for_hand`.
        let standard = HandResult {
            finish_order: vec![Seat(3), Seat(1), Seat(4), Seat(2)],
            cards_left: [0, 4, 0, 0],
        };
        let stop_on_first_out = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [4, 0, 5, 3],
        };
        let bogus = HandResult {
            finish_order: vec![Seat(1), Seat(1), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        let run_with = |results: Vec<HandResult>, hand_number: u32| BigTwoRun {
            results,
            hand_number,
            three_diamonds_every_hand: false,
            stop_on_first_out: false,
            folded_hands: Vec::new(),
            restored_prefix: None,
        };
        let empty = BigTwoRun::new();
        for hand in [0, 1, 2, u32::MAX] {
            assert_eq!(empty.cards_left_by_seat_for_hand(hand), None, "hand {hand}");
        }
        let mixed = run_with(vec![standard, stop_on_first_out], 3);
        for (hand, counts) in [(1, [0, 4, 0, 0]), (2, [4, 0, 5, 3])] {
            assert_eq!(
                mixed.cards_left_by_seat_for_hand(hand),
                Some(counts),
                "hand {hand}"
            );
            // The array is exactly the per-seat counts, and
            // the winner's entry is 0.
            for (index, count) in counts.into_iter().enumerate() {
                let seat = Seat(u8::try_from(index + 1).expect("seat fits"));
                assert_eq!(mixed.cards_left_for_hand(hand, seat), Some(count));
            }
            let winner = mixed.winner_for_hand(hand).expect("a winner");
            assert_eq!(counts[(winner.0 - 1) as usize], 0);
        }
        for hand in [0, 3, 4, u32::MAX] {
            assert_eq!(mixed.cards_left_by_seat_for_hand(hand), None, "hand {hand}");
        }
        // One bogus result disowns every hand, including the
        // genuine one recorded before it.
        let with_bogus = run_with(vec![mixed.results[0].clone(), bogus], 3);
        for hand in [1, 2] {
            assert_eq!(
                with_bogus.cards_left_by_seat_for_hand(hand),
                None,
                "hand {hand}"
            );
        }
        // Numbering that disagrees with the results disowns
        // every hand too, in either direction.
        for hand_number in [0, 1, 2, 4, u32::MAX] {
            let inconsistent = run_with(mixed.results.clone(), hand_number);
            for hand in [1, 2] {
                assert_eq!(
                    inconsistent.cards_left_by_seat_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
            }
        }
    }

    #[test]
    fn cards_left_by_seat_for_hand_counts_folded_hands_until_the_record_is_replaced() {
        // A run that folded real hands names each folded
        // hand's cards left by seat; if the recorded results
        // are then replaced, the folded history disowns the
        // run and no hand reports counts —
        // `cards_left_by_seat_for_hand` must follow
        // `result_for_hand` through both.
        let mut entropy = DeterministicEntropy::new(21);
        let mut run = BigTwoRun::new();
        let mut counts = Vec::new();
        for _ in 0..2 {
            let dealt = run.start_hand(&mut entropy).expect("next hand");
            let (state, cards) = play_hand(&dealt.transition.state, &dealt.transition.cards);
            let result = run.finish_hand(&state, &cards).expect("fold the hand");
            counts.push(result.cards_left);
        }
        for (index, expected) in counts.iter().enumerate() {
            let hand = u32::try_from(index + 1).expect("hand fits");
            assert_eq!(
                run.cards_left_by_seat_for_hand(hand),
                Some(*expected),
                "hand {hand}"
            );
        }
        assert_eq!(run.cards_left_by_seat_for_hand(3), None);
        run.results[0] = HandResult {
            finish_order: vec![Seat(1), Seat(2), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        // The replacement is genuine on its own, so only the
        // folded-history check can refuse the counts.
        assert_eq!(run.previous_winner(), None);
        for hand in [1, 2] {
            assert_eq!(run.cards_left_by_seat_for_hand(hand), None, "hand {hand}");
        }
    }

    #[test]
    fn positions_by_seat_for_hand_names_recorded_positions_and_refuses_the_rest() {
        // `positions_by_seat_for_hand` completes the
        // per-hand accessors alongside `position_for_hand`,
        // `finish_order_for_hand`, and
        // `cards_left_by_seat_for_hand`: deriving positions
        // from `results[hand - 1].finish_order` unchecked
        // panics for hand 0 or past the recorded hands and
        // labels places from an order no legal hand could
        // produce, so those report no positions, while every
        // recorded hand of a consistent run names its
        // positions exactly, in seat order — genuine results
        // of either ending included. A bogus recorded
        // result, or numbering that disagrees with the
        // results, disowns the whole history: no hand
        // reports positions, matching `result_for_hand`.
        let standard = HandResult {
            finish_order: vec![Seat(3), Seat(1), Seat(4), Seat(2)],
            cards_left: [0, 4, 0, 0],
        };
        let stop_on_first_out = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [4, 0, 5, 3],
        };
        let bogus = HandResult {
            finish_order: vec![Seat(1), Seat(1), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        let run_with = |results: Vec<HandResult>, hand_number: u32| BigTwoRun {
            results,
            hand_number,
            three_diamonds_every_hand: false,
            stop_on_first_out: false,
            folded_hands: Vec::new(),
            restored_prefix: None,
        };
        let empty = BigTwoRun::new();
        for hand in [0, 1, 2, u32::MAX] {
            assert_eq!(empty.positions_by_seat_for_hand(hand), None, "hand {hand}");
        }
        let mixed = run_with(vec![standard, stop_on_first_out], 3);
        for (hand, positions) in [(1, [2, 4, 1, 3]), (2, [3, 1, 4, 2])] {
            assert_eq!(
                mixed.positions_by_seat_for_hand(hand),
                Some(positions),
                "hand {hand}"
            );
            // The array is exactly the per-seat positions,
            // its entries are a permutation of 1..=4, the
            // winner's entry is 1, and each position names
            // its seat back through the finish order.
            let mut sorted = positions;
            sorted.sort_unstable();
            assert_eq!(sorted, [1, 2, 3, 4], "hand {hand}");
            for (index, position) in positions.into_iter().enumerate() {
                let seat = Seat(u8::try_from(index + 1).expect("seat fits"));
                assert_eq!(mixed.position_for_hand(hand, seat), Some(position));
                assert_eq!(mixed.finisher_for_hand(hand, position), Some(seat));
            }
            let winner = mixed.winner_for_hand(hand).expect("a winner");
            assert_eq!(positions[(winner.0 - 1) as usize], 1);
        }
        // The last recorded hand gives the previous winner
        // position 1.
        let previous = mixed.previous_winner().expect("a previous winner");
        assert_eq!(
            mixed
                .positions_by_seat_for_hand(2)
                .map(|positions| positions[(previous.0 - 1) as usize]),
            Some(1)
        );
        for hand in [0, 3, 4, u32::MAX] {
            assert_eq!(mixed.positions_by_seat_for_hand(hand), None, "hand {hand}");
        }
        // One bogus result disowns every hand, including the
        // genuine one recorded before it.
        let with_bogus = run_with(vec![mixed.results[0].clone(), bogus], 3);
        for hand in [1, 2] {
            assert_eq!(
                with_bogus.positions_by_seat_for_hand(hand),
                None,
                "hand {hand}"
            );
        }
        // Numbering that disagrees with the results disowns
        // every hand too, in either direction.
        for hand_number in [0, 1, 2, 4, u32::MAX] {
            let inconsistent = run_with(mixed.results.clone(), hand_number);
            for hand in [1, 2] {
                assert_eq!(
                    inconsistent.positions_by_seat_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
            }
        }
    }

    #[test]
    fn positions_by_seat_for_hand_counts_folded_hands_until_the_record_is_replaced() {
        // A run that folded real hands names each folded
        // hand's positions by seat; if the recorded results
        // are then replaced, the folded history disowns the
        // run and no hand reports positions —
        // `positions_by_seat_for_hand` must follow
        // `result_for_hand` through both.
        let mut entropy = DeterministicEntropy::new(21);
        let mut run = BigTwoRun::new();
        let mut expected = Vec::new();
        for _ in 0..2 {
            let dealt = run.start_hand(&mut entropy).expect("next hand");
            let (state, cards) = play_hand(&dealt.transition.state, &dealt.transition.cards);
            let result = run.finish_hand(&state, &cards).expect("fold the hand");
            let mut positions = [0u8; SEATS as usize];
            for (index, seat) in result.finish_order.iter().enumerate() {
                positions[(seat.0 - 1) as usize] = u8::try_from(index + 1).expect("position fits");
            }
            expected.push(positions);
        }
        for (index, positions) in expected.iter().enumerate() {
            let hand = u32::try_from(index + 1).expect("hand fits");
            assert_eq!(
                run.positions_by_seat_for_hand(hand),
                Some(*positions),
                "hand {hand}"
            );
        }
        let previous = run.previous_winner().expect("a previous winner");
        assert_eq!(
            run.positions_by_seat_for_hand(2)
                .map(|positions| positions[(previous.0 - 1) as usize]),
            Some(1)
        );
        assert_eq!(run.positions_by_seat_for_hand(3), None);
        run.results[0] = HandResult {
            finish_order: vec![Seat(1), Seat(2), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        // The replacement is genuine on its own, so only the
        // folded-history check can refuse the positions.
        assert_eq!(run.previous_winner(), None);
        for hand in [1, 2] {
            assert_eq!(run.positions_by_seat_for_hand(hand), None, "hand {hand}");
        }
    }

    #[test]
    fn cards_left_by_position_for_hand_names_recorded_counts_and_refuses_the_rest() {
        // `cards_left_by_position_for_hand` completes the
        // per-hand accessors alongside
        // `cards_left_by_seat_for_hand` and
        // `finish_order_for_hand`: deriving counts by
        // position from `results[hand - 1]` unchecked
        // panics for hand 0 or past the recorded hands and
        // labels counts from an order no legal hand could
        // produce, so those report no counts, while every
        // recorded hand of a consistent run names its
        // counts exactly, in finishing order — genuine
        // results of either ending included. A bogus
        // recorded result, or numbering that disagrees
        // with the results, disowns the whole history: no
        // hand reports counts, matching `result_for_hand`.
        let standard = HandResult {
            finish_order: vec![Seat(3), Seat(1), Seat(4), Seat(2)],
            cards_left: [0, 4, 0, 0],
        };
        let stop_on_first_out = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [4, 0, 5, 3],
        };
        let bogus = HandResult {
            finish_order: vec![Seat(1), Seat(1), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        let run_with = |results: Vec<HandResult>, hand_number: u32| BigTwoRun {
            results,
            hand_number,
            three_diamonds_every_hand: false,
            stop_on_first_out: false,
            folded_hands: Vec::new(),
            restored_prefix: None,
        };
        let empty = BigTwoRun::new();
        for hand in [0, 1, 2, u32::MAX] {
            assert_eq!(
                empty.cards_left_by_position_for_hand(hand),
                None,
                "hand {hand}"
            );
        }
        let mixed = run_with(vec![standard, stop_on_first_out], 3);
        for (hand, counts) in [(1, [0, 0, 0, 4]), (2, [0, 3, 4, 5])] {
            assert_eq!(
                mixed.cards_left_by_position_for_hand(hand),
                Some(counts),
                "hand {hand}"
            );
            // The winner's entry is 0, and each entry is
            // exactly the cards left of that position's
            // finisher — the by-seat counts permuted by
            // the finish order.
            assert_eq!(counts[0], 0, "hand {hand}");
            let by_seat = mixed
                .cards_left_by_seat_for_hand(hand)
                .expect("recorded counts");
            for (index, count) in counts.into_iter().enumerate() {
                let position = u8::try_from(index + 1).expect("position fits");
                let seat = mixed.finisher_for_hand(hand, position).expect("a finisher");
                assert_eq!(mixed.cards_left_for_hand(hand, seat), Some(count));
                assert_eq!(by_seat[(seat.0 - 1) as usize], count);
            }
        }
        for hand in [0, 3, 4, u32::MAX] {
            assert_eq!(
                mixed.cards_left_by_position_for_hand(hand),
                None,
                "hand {hand}"
            );
        }
        // One bogus result disowns every hand, including
        // the genuine one recorded before it.
        let with_bogus = run_with(vec![mixed.results[0].clone(), bogus], 3);
        for hand in [1, 2] {
            assert_eq!(
                with_bogus.cards_left_by_position_for_hand(hand),
                None,
                "hand {hand}"
            );
        }
        // Numbering that disagrees with the results
        // disowns every hand too, in either direction.
        for hand_number in [0, 1, 2, 4, u32::MAX] {
            let inconsistent = run_with(mixed.results.clone(), hand_number);
            for hand in [1, 2] {
                assert_eq!(
                    inconsistent.cards_left_by_position_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
            }
        }
    }

    #[test]
    fn cards_left_by_position_for_hand_counts_folded_hands_until_the_record_is_replaced() {
        // A run that folded real hands names each folded
        // hand's cards left by position; if the recorded
        // results are then replaced, the folded history
        // disowns the run and no hand reports counts —
        // `cards_left_by_position_for_hand` must follow
        // `result_for_hand` through both.
        let mut entropy = DeterministicEntropy::new(21);
        let mut run = BigTwoRun::new();
        let mut expected = Vec::new();
        for _ in 0..2 {
            let dealt = run.start_hand(&mut entropy).expect("next hand");
            let (state, cards) = play_hand(&dealt.transition.state, &dealt.transition.cards);
            let result = run.finish_hand(&state, &cards).expect("fold the hand");
            let mut counts = [0u8; SEATS as usize];
            for (index, seat) in result.finish_order.iter().enumerate() {
                counts[index] = result.cards_left[(seat.0 - 1) as usize];
            }
            expected.push(counts);
        }
        for (index, counts) in expected.iter().enumerate() {
            let hand = u32::try_from(index + 1).expect("hand fits");
            assert_eq!(
                run.cards_left_by_position_for_hand(hand),
                Some(*counts),
                "hand {hand}"
            );
            assert_eq!(counts[0], 0, "hand {hand}");
        }
        assert_eq!(run.cards_left_by_position_for_hand(3), None);
        run.results[0] = HandResult {
            finish_order: vec![Seat(1), Seat(2), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        // The replacement is genuine on its own, so only
        // the folded-history check can refuse the counts.
        assert_eq!(run.previous_winner(), None);
        for hand in [1, 2] {
            assert_eq!(
                run.cards_left_by_position_for_hand(hand),
                None,
                "hand {hand}"
            );
        }
    }

    #[test]
    fn validated_standings_names_genuine_standings_and_refuses_the_rest() {
        // `standings` filters a non-genuine recorded result
        // out of the tally and reports `[0; 4]` for a
        // disowned run, indistinguishable from a fresh run.
        // `validated_standings` must instead name the
        // standings of every genuine run exactly — genuine
        // results of either ending included, entries summing
        // to `completed_hands` — and refuse a run with a
        // bogus recorded result or numbering that disagrees
        // with the results, matching `completed_hands`.
        let standard = HandResult {
            finish_order: vec![Seat(3), Seat(1), Seat(4), Seat(2)],
            cards_left: [0, 4, 0, 0],
        };
        let stop_on_first_out = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [4, 0, 5, 3],
        };
        let bogus = HandResult {
            finish_order: vec![Seat(1), Seat(1), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        let run_with = |results: Vec<HandResult>, hand_number: u32| BigTwoRun {
            results,
            hand_number,
            three_diamonds_every_hand: false,
            stop_on_first_out: false,
            folded_hands: Vec::new(),
            restored_prefix: None,
        };
        // A fresh run has genuine (empty) standings, distinct
        // from a disowned run's refusal.
        assert_eq!(BigTwoRun::new().validated_standings(), Some([0; 4]));
        let mixed = run_with(vec![standard, stop_on_first_out], 3);
        assert_eq!(mixed.validated_standings(), Some([0, 1, 1, 0]));
        assert_eq!(mixed.validated_standings(), Some(mixed.standings()));
        assert_eq!(
            mixed
                .validated_standings()
                .expect("genuine standings")
                .iter()
                .sum::<u32>(),
            mixed.completed_hands().expect("completed hands")
        );
        for seat in all_seats_for_test() {
            assert_eq!(
                mixed.validated_standings().expect("genuine standings")[(seat.0 - 1) as usize],
                mixed.wins_for(seat).expect("a seat"),
                "seat {seat:?}"
            );
        }
        // One bogus result disowns the standings, including
        // the genuine win recorded before it, where
        // `standings` alone would still count that win.
        let with_bogus = run_with(vec![mixed.results[0].clone(), bogus], 3);
        assert_eq!(with_bogus.standings(), [0, 0, 1, 0]);
        assert_eq!(with_bogus.validated_standings(), None);
        // Numbering that disagrees with the results disowns
        // the standings too, in either direction.
        for hand_number in [0, 1, 2, 4, u32::MAX] {
            let inconsistent = run_with(mixed.results.clone(), hand_number);
            assert_eq!(
                inconsistent.validated_standings(),
                None,
                "run numbered {hand_number}"
            );
        }
    }

    #[test]
    fn validated_standings_counts_folded_hands_until_the_record_is_replaced() {
        // A run that folded real hands names its standings;
        // if the recorded results are then replaced, the
        // folded history disowns the run and it reports no
        // standings — `validated_standings` must follow
        // `completed_hands` through both.
        let mut entropy = DeterministicEntropy::new(21);
        let mut run = BigTwoRun::new();
        for _ in 0..2 {
            let dealt = run.start_hand(&mut entropy).expect("next hand");
            let (state, cards) = play_hand(&dealt.transition.state, &dealt.transition.cards);
            run.finish_hand(&state, &cards).expect("fold the hand");
        }
        assert_eq!(run.validated_standings(), Some(run.standings()));
        assert_eq!(
            run.validated_standings()
                .expect("genuine standings")
                .iter()
                .sum::<u32>(),
            2
        );
        run.results[0] = HandResult {
            finish_order: vec![Seat(1), Seat(2), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        // The replacement is genuine on its own, so only
        // the folded-history check can refuse the standings.
        assert_eq!(run.previous_winner(), None);
        assert_eq!(run.validated_standings(), None);
    }

    #[test]
    fn validated_wins_for_names_genuine_wins_and_refuses_the_rest() {
        // `wins_for` filters a non-genuine recorded result
        // out of the tally and reports `Some(0)` for a
        // disowned run, indistinguishable from a fresh run.
        // `validated_wins_for` must instead name every seat's
        // wins on a genuine run exactly — genuine results of
        // either ending included, matching `wins_for` and
        // `validated_standings` — and refuse a run with a
        // bogus recorded result or numbering that disagrees
        // with the results, matching `validated_standings`,
        // as well as a seat that does not exist.
        let standard = HandResult {
            finish_order: vec![Seat(3), Seat(1), Seat(4), Seat(2)],
            cards_left: [0, 4, 0, 0],
        };
        let stop_on_first_out = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [4, 0, 5, 3],
        };
        let bogus = HandResult {
            finish_order: vec![Seat(1), Seat(1), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        let run_with = |results: Vec<HandResult>, hand_number: u32| BigTwoRun {
            results,
            hand_number,
            three_diamonds_every_hand: false,
            stop_on_first_out: false,
            folded_hands: Vec::new(),
            restored_prefix: None,
        };
        // A fresh run has genuine (zero) wins for every
        // seat, distinct from a disowned run's refusal.
        for seat in all_seats_for_test() {
            assert_eq!(
                BigTwoRun::new().validated_wins_for(seat),
                Some(0),
                "seat {seat:?}"
            );
        }
        let mixed = run_with(vec![standard, stop_on_first_out], 3);
        assert_eq!(mixed.validated_wins_for(Seat(2)), Some(1));
        assert_eq!(mixed.validated_wins_for(Seat(3)), Some(1));
        assert_eq!(mixed.validated_wins_for(Seat(1)), Some(0));
        for seat in all_seats_for_test() {
            assert_eq!(
                mixed.validated_wins_for(seat),
                mixed.wins_for(seat),
                "seat {seat:?}"
            );
            assert_eq!(
                mixed.validated_wins_for(seat),
                Some(
                    mixed.validated_standings().expect("genuine standings")[(seat.0 - 1) as usize]
                ),
                "seat {seat:?}"
            );
        }
        // One bogus result disowns every seat's wins,
        // including the genuine win recorded before it,
        // where `wins_for` alone would still count that win.
        let with_bogus = run_with(vec![mixed.results[0].clone(), bogus], 3);
        assert_eq!(with_bogus.wins_for(Seat(3)), Some(1));
        for seat in all_seats_for_test() {
            assert_eq!(with_bogus.validated_wins_for(seat), None, "seat {seat:?}");
        }
        // Numbering that disagrees with the results disowns
        // every seat's wins too, in either direction, where
        // `wins_for` alone would report `Some(0)`.
        for hand_number in [0, 1, 2, 4, u32::MAX] {
            let inconsistent = run_with(mixed.results.clone(), hand_number);
            for seat in all_seats_for_test() {
                assert_eq!(inconsistent.wins_for(seat), Some(0), "seat {seat:?}");
                assert_eq!(
                    inconsistent.validated_wins_for(seat),
                    None,
                    "seat {seat:?} of run numbered {hand_number}"
                );
            }
        }
        // A seat that does not exist has no validated win
        // count, genuine run or not.
        for seat in [Seat(0), Seat(5), Seat(u8::MAX)] {
            assert_eq!(mixed.validated_wins_for(seat), None, "seat {seat:?}");
            assert_eq!(
                BigTwoRun::new().validated_wins_for(seat),
                None,
                "seat {seat:?}"
            );
        }
    }

    #[test]
    fn validated_wins_for_counts_folded_hands_until_the_record_is_replaced() {
        // A run that folded real hands names every seat's
        // wins; if the recorded results are then replaced,
        // the folded history disowns the run and it reports
        // no wins — `validated_wins_for` must follow
        // `validated_standings` through both.
        let mut entropy = DeterministicEntropy::new(21);
        let mut run = BigTwoRun::new();
        for _ in 0..2 {
            let dealt = run.start_hand(&mut entropy).expect("next hand");
            let (state, cards) = play_hand(&dealt.transition.state, &dealt.transition.cards);
            run.finish_hand(&state, &cards).expect("fold the hand");
        }
        for seat in all_seats_for_test() {
            assert_eq!(
                run.validated_wins_for(seat),
                run.wins_for(seat),
                "seat {seat:?}"
            );
        }
        assert_eq!(
            all_seats_for_test()
                .iter()
                .map(|seat| run.validated_wins_for(*seat).expect("genuine wins"))
                .sum::<u32>(),
            2
        );
        run.results[0] = HandResult {
            finish_order: vec![Seat(1), Seat(2), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        // The replacement is genuine on its own, so only
        // the folded-history check can refuse the wins.
        assert_eq!(run.previous_winner(), None);
        for seat in all_seats_for_test() {
            assert_eq!(run.validated_wins_for(seat), None, "seat {seat:?}");
        }
        assert_eq!(run.validated_wins_for(Seat(0)), None);
    }

    #[test]
    fn validated_previous_winner_names_genuine_winner_and_refuses_the_rest() {
        // `previous_winner` reports `None` both for a fresh
        // run and for a disowned one, indistinguishable.
        // `validated_previous_winner` must instead name the
        // last winner of every genuine run exactly —
        // genuine results of either ending included,
        // matching `previous_winner` and `winner_for_hand`
        // of the last completed hand, with `Some(None)` for
        // a fresh run — and refuse a run with a bogus
        // recorded result or numbering that disagrees with
        // the results, matching `completed_hands`.
        let standard = HandResult {
            finish_order: vec![Seat(3), Seat(1), Seat(4), Seat(2)],
            cards_left: [0, 4, 0, 0],
        };
        let stop_on_first_out = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [4, 0, 5, 3],
        };
        let bogus = HandResult {
            finish_order: vec![Seat(1), Seat(1), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        let run_with = |results: Vec<HandResult>, hand_number: u32| BigTwoRun {
            results,
            hand_number,
            three_diamonds_every_hand: false,
            stop_on_first_out: false,
            folded_hands: Vec::new(),
            restored_prefix: None,
        };
        // A fresh run genuinely has no previous winner,
        // distinct from a disowned run's refusal.
        assert_eq!(BigTwoRun::new().previous_winner(), None);
        assert_eq!(BigTwoRun::new().validated_previous_winner(), Some(None));
        let mixed = run_with(vec![standard, stop_on_first_out], 3);
        assert_eq!(mixed.validated_previous_winner(), Some(Some(Seat(2))));
        assert_eq!(
            mixed.validated_previous_winner(),
            Some(mixed.previous_winner())
        );
        assert_eq!(
            mixed.validated_previous_winner(),
            Some(mixed.winner_for_hand(mixed.completed_hands().expect("completed hands")))
        );
        // One bogus result disowns the previous winner,
        // including when the last recorded result is the
        // genuine one, where `previous_winner` alone
        // already reports the same `None` as a fresh run.
        for results in [
            vec![mixed.results[0].clone(), bogus.clone()],
            vec![bogus, mixed.results[1].clone()],
        ] {
            let with_bogus = run_with(results, 3);
            assert_eq!(with_bogus.previous_winner(), None);
            assert_eq!(with_bogus.validated_previous_winner(), None);
        }
        // Numbering that disagrees with the results
        // disowns the previous winner too, in either
        // direction.
        for hand_number in [0, 1, 2, 4, u32::MAX] {
            let inconsistent = run_with(mixed.results.clone(), hand_number);
            assert_eq!(inconsistent.previous_winner(), None);
            assert_eq!(
                inconsistent.validated_previous_winner(),
                None,
                "run numbered {hand_number}"
            );
        }
    }

    #[test]
    fn validated_previous_winner_counts_folded_hands_until_the_record_is_replaced() {
        // A run that folded real hands names its previous
        // winner; if the recorded results are then
        // replaced, the folded history disowns the run and
        // it reports no answer at all —
        // `validated_previous_winner` must follow
        // `completed_hands` through both, where
        // `previous_winner` alone would report the same
        // `None` as a fresh run.
        let mut entropy = DeterministicEntropy::new(21);
        let mut run = BigTwoRun::new();
        assert_eq!(run.validated_previous_winner(), Some(None));
        for _ in 0..2 {
            let dealt = run.start_hand(&mut entropy).expect("next hand");
            let (state, cards) = play_hand(&dealt.transition.state, &dealt.transition.cards);
            run.finish_hand(&state, &cards).expect("fold the hand");
            assert_eq!(run.validated_previous_winner(), Some(run.previous_winner()));
            assert!(matches!(run.validated_previous_winner(), Some(Some(_))));
        }
        run.results[0] = HandResult {
            finish_order: vec![Seat(1), Seat(2), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        // The replacement is genuine on its own, so only
        // the folded-history check can refuse the winner.
        assert_eq!(run.previous_winner(), None);
        assert_eq!(run.validated_previous_winner(), None);
    }

    #[test]
    fn validated_next_config_names_genuine_config_and_refuses_the_rest() {
        // `next_config` always answers, falling back to a
        // 3♦ opening for a disowned run, indistinguishable
        // from hand 1. `validated_next_config` must instead
        // name the next config of every genuine run exactly
        // — genuine results of either ending included,
        // matching `next_config`, with the previous winner
        // leading and the variant options carried through —
        // and refuse a run with a bogus recorded result or
        // numbering that disagrees with the results,
        // matching `completed_hands`.
        let standard = HandResult {
            finish_order: vec![Seat(3), Seat(1), Seat(4), Seat(2)],
            cards_left: [0, 4, 0, 0],
        };
        let stop_on_first_out = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [4, 0, 5, 3],
        };
        let bogus = HandResult {
            finish_order: vec![Seat(1), Seat(1), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        let run_with = |results: Vec<HandResult>, hand_number: u32| BigTwoRun {
            results,
            hand_number,
            three_diamonds_every_hand: false,
            stop_on_first_out: false,
            folded_hands: Vec::new(),
            restored_prefix: None,
        };
        // A fresh run genuinely opens hand 1 with 3♦,
        // distinct from a disowned run's refusal.
        assert_eq!(
            BigTwoRun::new().validated_next_config(),
            Some(BigTwoRun::new().next_config())
        );
        assert_eq!(
            BigTwoRun::new()
                .validated_next_config()
                .expect("fresh config")
                .opening,
            OpeningRule::ThreeOfDiamonds
        );
        let mixed = run_with(vec![standard, stop_on_first_out], 3);
        assert_eq!(
            mixed.validated_next_config(),
            Some(BigTwoConfig {
                opening: OpeningRule::PreviousWinnerLeads(Seat(2)),
                three_diamonds_every_hand: false,
                stop_on_first_out: false,
            })
        );
        assert_eq!(mixed.validated_next_config(), Some(mixed.next_config()));
        // The variant options ride through unchanged, and
        // 3♦-every-hand still opens with 3♦ on a genuine run.
        let mut variant = run_with(mixed.results.clone(), 3);
        variant.three_diamonds_every_hand = true;
        variant.stop_on_first_out = true;
        assert_eq!(
            variant.validated_next_config(),
            Some(BigTwoConfig {
                opening: OpeningRule::ThreeOfDiamonds,
                three_diamonds_every_hand: true,
                stop_on_first_out: true,
            })
        );
        // One bogus result disowns the next config,
        // including when the last recorded result is the
        // genuine one, where `next_config` alone already
        // falls back to the same 3♦ opening as hand 1.
        for results in [
            vec![mixed.results[0].clone(), bogus.clone()],
            vec![bogus, mixed.results[1].clone()],
        ] {
            let with_bogus = run_with(results, 3);
            assert_eq!(
                with_bogus.next_config().opening,
                OpeningRule::ThreeOfDiamonds
            );
            assert_eq!(with_bogus.validated_next_config(), None);
        }
        // Numbering that disagrees with the results
        // disowns the next config too, in either direction.
        for hand_number in [0, 1, 2, 4, u32::MAX] {
            let inconsistent = run_with(mixed.results.clone(), hand_number);
            assert_eq!(
                inconsistent.validated_next_config(),
                None,
                "run numbered {hand_number}"
            );
        }
    }

    #[test]
    fn validated_next_config_counts_folded_hands_until_the_record_is_replaced() {
        // A run that folded real hands names its next
        // config, led by the previous winner; if the
        // recorded results are then replaced, the folded
        // history disowns the run and it reports no config
        // at all — `validated_next_config` must follow
        // `completed_hands` through both, where
        // `next_config` alone would fall back to the same
        // 3♦ opening as hand 1.
        let mut entropy = DeterministicEntropy::new(21);
        let mut run = BigTwoRun::new();
        assert_eq!(run.validated_next_config(), Some(run.next_config()));
        for _ in 0..2 {
            let dealt = run.start_hand(&mut entropy).expect("next hand");
            let (state, cards) = play_hand(&dealt.transition.state, &dealt.transition.cards);
            run.finish_hand(&state, &cards).expect("fold the hand");
            assert_eq!(run.validated_next_config(), Some(run.next_config()));
            assert_eq!(
                run.validated_next_config().expect("genuine config").opening,
                OpeningRule::PreviousWinnerLeads(run.previous_winner().expect("previous winner"))
            );
        }
        run.results[0] = HandResult {
            finish_order: vec![Seat(1), Seat(2), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        // The replacement is genuine on its own, so only
        // the folded-history check can refuse the config.
        assert_eq!(run.next_config().opening, OpeningRule::ThreeOfDiamonds);
        assert_eq!(run.validated_next_config(), None);
    }

    #[test]
    fn validated_result_for_hand_names_genuine_results_and_refuses_the_rest() {
        // `result_for_hand` reports `None` both for a hand
        // outside the recorded range of a genuine run and
        // for a disowned one, indistinguishable.
        // `validated_result_for_hand` must instead name
        // every recorded result of a genuine run exactly —
        // genuine results of either ending included,
        // matching `result_for_hand`, with `Some(None)` for
        // a hand outside the recorded range — and refuse a
        // run with a bogus recorded result or numbering
        // that disagrees with the results, matching
        // `completed_hands`.
        let standard = HandResult {
            finish_order: vec![Seat(3), Seat(1), Seat(4), Seat(2)],
            cards_left: [0, 4, 0, 0],
        };
        let stop_on_first_out = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [4, 0, 5, 3],
        };
        let bogus = HandResult {
            finish_order: vec![Seat(1), Seat(1), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        let run_with = |results: Vec<HandResult>, hand_number: u32| BigTwoRun {
            results,
            hand_number,
            three_diamonds_every_hand: false,
            stop_on_first_out: false,
            folded_hands: Vec::new(),
            restored_prefix: None,
        };
        // A fresh run genuinely has no recorded hand,
        // distinct from a disowned run's refusal.
        for hand in [0, 1, u32::MAX] {
            assert_eq!(BigTwoRun::new().result_for_hand(hand), None, "hand {hand}");
            assert_eq!(
                BigTwoRun::new().validated_result_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        let mixed = run_with(vec![standard, stop_on_first_out], 3);
        for hand in [1, 2] {
            assert_eq!(
                mixed.validated_result_for_hand(hand),
                Some(Some(&mixed.results[(hand - 1) as usize])),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_result_for_hand(hand),
                Some(mixed.result_for_hand(hand)),
                "hand {hand}"
            );
        }
        // A hand outside the recorded range of a genuine
        // run is `Some(None)`, not a refusal.
        for hand in [0, 3, u32::MAX] {
            assert_eq!(mixed.result_for_hand(hand), None, "hand {hand}");
            assert_eq!(
                mixed.validated_result_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        // One bogus result disowns every hand's result,
        // including the genuine one recorded beside it,
        // where `result_for_hand` alone already reports
        // the same `None` as a hand not yet played.
        for results in [
            vec![mixed.results[0].clone(), bogus.clone()],
            vec![bogus, mixed.results[1].clone()],
        ] {
            let with_bogus = run_with(results, 3);
            for hand in [0, 1, 2, 3] {
                assert_eq!(with_bogus.result_for_hand(hand), None, "hand {hand}");
                assert_eq!(
                    with_bogus.validated_result_for_hand(hand),
                    None,
                    "hand {hand}"
                );
            }
        }
        // Numbering that disagrees with the results
        // disowns every hand's result too, in either
        // direction.
        for hand_number in [0, 1, 2, 4, u32::MAX] {
            let inconsistent = run_with(mixed.results.clone(), hand_number);
            for hand in [1, 2] {
                assert_eq!(inconsistent.result_for_hand(hand), None, "hand {hand}");
                assert_eq!(
                    inconsistent.validated_result_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
            }
        }
    }

    #[test]
    fn validated_result_for_hand_counts_folded_hands_until_the_record_is_replaced() {
        // A run that folded real hands names each folded
        // hand's result; if the recorded results are then
        // replaced, the folded history disowns the run and
        // it reports no answer at all —
        // `validated_result_for_hand` must follow
        // `completed_hands` through both, where
        // `result_for_hand` alone would report the same
        // `None` as a hand not yet played.
        let mut entropy = DeterministicEntropy::new(21);
        let mut run = BigTwoRun::new();
        assert_eq!(run.validated_result_for_hand(1), Some(None));
        for completed in 1..=2u32 {
            let dealt = run.start_hand(&mut entropy).expect("next hand");
            let (state, cards) = play_hand(&dealt.transition.state, &dealt.transition.cards);
            run.finish_hand(&state, &cards).expect("fold the hand");
            for hand in 1..=completed {
                assert_eq!(
                    run.validated_result_for_hand(hand),
                    Some(Some(&run.results[(hand - 1) as usize])),
                    "hand {hand}"
                );
                assert_eq!(
                    run.validated_result_for_hand(hand),
                    Some(run.result_for_hand(hand)),
                    "hand {hand}"
                );
            }
            assert_eq!(run.validated_result_for_hand(completed + 1), Some(None));
        }
        run.results[0] = HandResult {
            finish_order: vec![Seat(1), Seat(2), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        // The replacement is genuine on its own, so only
        // the folded-history check can refuse the results.
        assert_eq!(run.previous_winner(), None);
        for hand in [1, 2, 3] {
            assert_eq!(run.result_for_hand(hand), None, "hand {hand}");
            assert_eq!(run.validated_result_for_hand(hand), None, "hand {hand}");
        }
    }

    #[test]
    fn validated_winner_for_hand_names_genuine_winners_and_refuses_the_rest() {
        // `winner_for_hand` reports `None` both for a hand
        // outside the recorded range of a genuine run and
        // for a disowned one, indistinguishable.
        // `validated_winner_for_hand` must instead name
        // every recorded hand's winner of a genuine run
        // exactly — genuine results of either ending
        // included, matching `winner_for_hand`, with
        // `Some(None)` for a hand outside the recorded
        // range — and refuse a run with a bogus recorded
        // result or numbering that disagrees with the
        // results, matching `completed_hands`.
        let standard = HandResult {
            finish_order: vec![Seat(3), Seat(1), Seat(4), Seat(2)],
            cards_left: [0, 4, 0, 0],
        };
        let stop_on_first_out = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [4, 0, 5, 3],
        };
        let bogus = HandResult {
            finish_order: vec![Seat(1), Seat(1), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        let run_with = |results: Vec<HandResult>, hand_number: u32| BigTwoRun {
            results,
            hand_number,
            three_diamonds_every_hand: false,
            stop_on_first_out: false,
            folded_hands: Vec::new(),
            restored_prefix: None,
        };
        // A fresh run genuinely has no recorded hand,
        // distinct from a disowned run's refusal.
        for hand in [0, 1, u32::MAX] {
            assert_eq!(BigTwoRun::new().winner_for_hand(hand), None, "hand {hand}");
            assert_eq!(
                BigTwoRun::new().validated_winner_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        let mixed = run_with(vec![standard, stop_on_first_out], 3);
        for (hand, winner) in [(1, Seat(3)), (2, Seat(2))] {
            assert_eq!(
                mixed.validated_winner_for_hand(hand),
                Some(Some(winner)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_winner_for_hand(hand),
                Some(mixed.winner_for_hand(hand)),
                "hand {hand}"
            );
        }
        // The last recorded hand's winner is the previous
        // winner, strictly validated the same way.
        assert_eq!(
            mixed.validated_winner_for_hand(2),
            mixed.validated_previous_winner()
        );
        // A hand outside the recorded range of a genuine
        // run is `Some(None)`, not a refusal.
        for hand in [0, 3, u32::MAX] {
            assert_eq!(mixed.winner_for_hand(hand), None, "hand {hand}");
            assert_eq!(
                mixed.validated_winner_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        // One bogus result disowns every hand's winner,
        // including the genuine one recorded beside it,
        // where `winner_for_hand` alone already reports
        // the same `None` as a hand not yet played.
        for results in [
            vec![mixed.results[0].clone(), bogus.clone()],
            vec![bogus, mixed.results[1].clone()],
        ] {
            let with_bogus = run_with(results, 3);
            for hand in [0, 1, 2, 3] {
                assert_eq!(with_bogus.winner_for_hand(hand), None, "hand {hand}");
                assert_eq!(
                    with_bogus.validated_winner_for_hand(hand),
                    None,
                    "hand {hand}"
                );
            }
        }
        // Numbering that disagrees with the results
        // disowns every hand's winner too, in either
        // direction.
        for hand_number in [0, 1, 2, 4, u32::MAX] {
            let inconsistent = run_with(mixed.results.clone(), hand_number);
            for hand in [1, 2] {
                assert_eq!(inconsistent.winner_for_hand(hand), None, "hand {hand}");
                assert_eq!(
                    inconsistent.validated_winner_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
            }
        }
    }

    #[test]
    fn validated_winner_for_hand_counts_folded_hands_until_the_record_is_replaced() {
        // A run that folded real hands names each folded
        // hand's winner; if the recorded results are then
        // replaced, the folded history disowns the run and
        // it reports no answer at all —
        // `validated_winner_for_hand` must follow
        // `completed_hands` through both, where
        // `winner_for_hand` alone would report the same
        // `None` as a hand not yet played.
        let mut entropy = DeterministicEntropy::new(21);
        let mut run = BigTwoRun::new();
        assert_eq!(run.validated_winner_for_hand(1), Some(None));
        for completed in 1..=2u32 {
            let dealt = run.start_hand(&mut entropy).expect("next hand");
            let (state, cards) = play_hand(&dealt.transition.state, &dealt.transition.cards);
            run.finish_hand(&state, &cards).expect("fold the hand");
            for hand in 1..=completed {
                assert_eq!(
                    run.validated_winner_for_hand(hand),
                    Some(Some(run.results[(hand - 1) as usize].finish_order[0])),
                    "hand {hand}"
                );
                assert_eq!(
                    run.validated_winner_for_hand(hand),
                    Some(run.winner_for_hand(hand)),
                    "hand {hand}"
                );
            }
            assert_eq!(run.validated_winner_for_hand(completed + 1), Some(None));
            assert_eq!(
                run.validated_winner_for_hand(completed),
                run.validated_previous_winner()
            );
        }
        run.results[0] = HandResult {
            finish_order: vec![Seat(1), Seat(2), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        // The replacement is genuine on its own, so only
        // the folded-history check can refuse the winners.
        assert_eq!(run.previous_winner(), None);
        for hand in [1, 2, 3] {
            assert_eq!(run.winner_for_hand(hand), None, "hand {hand}");
            assert_eq!(run.validated_winner_for_hand(hand), None, "hand {hand}");
        }
    }

    #[test]
    fn validated_finisher_for_hand_names_genuine_finishers_and_refuses_the_rest() {
        // `finisher_for_hand` reports `None` both for a hand
        // or position outside the recorded range of a
        // genuine run and for a disowned one,
        // indistinguishable. `validated_finisher_for_hand`
        // must instead name every place of every recorded
        // hand of a genuine run exactly — genuine results of
        // either ending included, matching
        // `finisher_for_hand`, with `Some(None)` for a hand
        // or position outside the recorded range — and
        // refuse a run with a bogus recorded result or
        // numbering that disagrees with the results,
        // matching `completed_hands`.
        let standard = HandResult {
            finish_order: vec![Seat(3), Seat(1), Seat(4), Seat(2)],
            cards_left: [0, 4, 0, 0],
        };
        let stop_on_first_out = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [4, 0, 5, 3],
        };
        let bogus = HandResult {
            finish_order: vec![Seat(1), Seat(1), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        let run_with = |results: Vec<HandResult>, hand_number: u32| BigTwoRun {
            results,
            hand_number,
            three_diamonds_every_hand: false,
            stop_on_first_out: false,
            folded_hands: Vec::new(),
            restored_prefix: None,
        };
        // A fresh run genuinely has no recorded hand,
        // distinct from a disowned run's refusal.
        for hand in [0, 1, u32::MAX] {
            for position in [0, 1, 4, 5, u8::MAX] {
                assert_eq!(
                    BigTwoRun::new().finisher_for_hand(hand, position),
                    None,
                    "hand {hand} position {position}"
                );
                assert_eq!(
                    BigTwoRun::new().validated_finisher_for_hand(hand, position),
                    Some(None),
                    "hand {hand} position {position}"
                );
            }
        }
        let mixed = run_with(vec![standard, stop_on_first_out], 3);
        for (hand, order) in [(1, [3, 1, 4, 2]), (2, [2, 4, 1, 3])] {
            for (index, seat) in order.into_iter().enumerate() {
                let position = u8::try_from(index + 1).expect("position fits");
                assert_eq!(
                    mixed.validated_finisher_for_hand(hand, position),
                    Some(Some(Seat(seat))),
                    "hand {hand} position {position}"
                );
                assert_eq!(
                    mixed.validated_finisher_for_hand(hand, position),
                    Some(mixed.finisher_for_hand(hand, position)),
                    "hand {hand} position {position}"
                );
            }
            // Position 1 is the winner, strictly validated
            // the same way.
            assert_eq!(
                mixed.validated_finisher_for_hand(hand, 1),
                mixed.validated_winner_for_hand(hand),
                "hand {hand}"
            );
        }
        assert_eq!(
            mixed.validated_finisher_for_hand(2, 1),
            mixed.validated_previous_winner()
        );
        // A hand or position outside the recorded range of
        // a genuine run is `Some(None)`, not a refusal.
        for hand in [0, 3, u32::MAX] {
            for position in [1, 4] {
                assert_eq!(
                    mixed.finisher_for_hand(hand, position),
                    None,
                    "hand {hand} position {position}"
                );
                assert_eq!(
                    mixed.validated_finisher_for_hand(hand, position),
                    Some(None),
                    "hand {hand} position {position}"
                );
            }
        }
        for position in [0, 5, 6, u8::MAX] {
            for hand in [1, 2] {
                assert_eq!(
                    mixed.finisher_for_hand(hand, position),
                    None,
                    "hand {hand} position {position}"
                );
                assert_eq!(
                    mixed.validated_finisher_for_hand(hand, position),
                    Some(None),
                    "hand {hand} position {position}"
                );
            }
        }
        // One bogus result disowns every hand's finishers,
        // including the genuine one recorded beside it,
        // where `finisher_for_hand` alone already reports
        // the same `None` as a hand not yet played.
        for results in [
            vec![mixed.results[0].clone(), bogus.clone()],
            vec![bogus, mixed.results[1].clone()],
        ] {
            let with_bogus = run_with(results, 3);
            for hand in [0, 1, 2, 3] {
                for position in [0, 1, 4, 5] {
                    assert_eq!(
                        with_bogus.finisher_for_hand(hand, position),
                        None,
                        "hand {hand} position {position}"
                    );
                    assert_eq!(
                        with_bogus.validated_finisher_for_hand(hand, position),
                        None,
                        "hand {hand} position {position}"
                    );
                }
            }
        }
        // Numbering that disagrees with the results
        // disowns every hand's finishers too, in either
        // direction.
        for hand_number in [0, 1, 2, 4, u32::MAX] {
            let inconsistent = run_with(mixed.results.clone(), hand_number);
            for hand in [1, 2] {
                for position in 1..=4 {
                    assert_eq!(
                        inconsistent.finisher_for_hand(hand, position),
                        None,
                        "hand {hand} position {position} of run numbered {hand_number}"
                    );
                    assert_eq!(
                        inconsistent.validated_finisher_for_hand(hand, position),
                        None,
                        "hand {hand} position {position} of run numbered {hand_number}"
                    );
                }
            }
        }
    }

    #[test]
    fn validated_finisher_for_hand_counts_folded_hands_until_the_record_is_replaced() {
        // A run that folded real hands names each folded
        // hand's finishers in order; if the recorded
        // results are then replaced, the folded history
        // disowns the run and it reports no answer at all —
        // `validated_finisher_for_hand` must follow
        // `completed_hands` through both, where
        // `finisher_for_hand` alone would report the same
        // `None` as a hand not yet played.
        let mut entropy = DeterministicEntropy::new(21);
        let mut run = BigTwoRun::new();
        assert_eq!(run.validated_finisher_for_hand(1, 1), Some(None));
        let mut orders = Vec::new();
        for completed in 1..=2u32 {
            let dealt = run.start_hand(&mut entropy).expect("next hand");
            let (state, cards) = play_hand(&dealt.transition.state, &dealt.transition.cards);
            let result = run.finish_hand(&state, &cards).expect("fold the hand");
            orders.push(result.finish_order.clone());
            for (index, order) in orders.iter().enumerate() {
                let hand = u32::try_from(index + 1).expect("hand fits");
                for (place, seat) in order.iter().enumerate() {
                    let position = u8::try_from(place + 1).expect("position fits");
                    assert_eq!(
                        run.validated_finisher_for_hand(hand, position),
                        Some(Some(*seat)),
                        "hand {hand} position {position}"
                    );
                    assert_eq!(
                        run.validated_finisher_for_hand(hand, position),
                        Some(run.finisher_for_hand(hand, position)),
                        "hand {hand} position {position}"
                    );
                }
            }
            assert_eq!(
                run.validated_finisher_for_hand(completed + 1, 1),
                Some(None)
            );
            assert_eq!(
                run.validated_finisher_for_hand(completed, 1),
                run.validated_previous_winner()
            );
        }
        run.results[0] = HandResult {
            finish_order: vec![Seat(1), Seat(2), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        // The replacement is genuine on its own, so only
        // the folded-history check can refuse the finishers.
        assert_eq!(run.previous_winner(), None);
        for hand in [1, 2, 3] {
            for position in 1..=4 {
                assert_eq!(
                    run.finisher_for_hand(hand, position),
                    None,
                    "hand {hand} position {position}"
                );
                assert_eq!(
                    run.validated_finisher_for_hand(hand, position),
                    None,
                    "hand {hand} position {position}"
                );
            }
        }
    }

    #[test]
    fn validated_position_for_hand_names_genuine_positions_and_refuses_the_rest() {
        // `position_for_hand` reports `None` both for a hand
        // or seat outside the recorded range of a genuine
        // run and for a disowned one, indistinguishable.
        // `validated_position_for_hand` must instead name
        // every seat's place in every recorded hand of a
        // genuine run exactly — genuine results of either
        // ending included, matching `position_for_hand`,
        // with `Some(None)` for a hand or seat outside the
        // recorded range — and refuse a run with a bogus
        // recorded result or numbering that disagrees with
        // the results, matching `completed_hands`.
        let standard = HandResult {
            finish_order: vec![Seat(3), Seat(1), Seat(4), Seat(2)],
            cards_left: [0, 4, 0, 0],
        };
        let stop_on_first_out = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [4, 0, 5, 3],
        };
        let bogus = HandResult {
            finish_order: vec![Seat(1), Seat(1), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        let run_with = |results: Vec<HandResult>, hand_number: u32| BigTwoRun {
            results,
            hand_number,
            three_diamonds_every_hand: false,
            stop_on_first_out: false,
            folded_hands: Vec::new(),
            restored_prefix: None,
        };
        // A fresh run genuinely has no recorded hand,
        // distinct from a disowned run's refusal.
        for hand in [0, 1, u32::MAX] {
            for seat in [0, 1, 4, 5, u8::MAX] {
                assert_eq!(
                    BigTwoRun::new().position_for_hand(hand, Seat(seat)),
                    None,
                    "hand {hand} seat {seat}"
                );
                assert_eq!(
                    BigTwoRun::new().validated_position_for_hand(hand, Seat(seat)),
                    Some(None),
                    "hand {hand} seat {seat}"
                );
            }
        }
        let mixed = run_with(vec![standard, stop_on_first_out], 3);
        for (hand, order) in [(1, [3, 1, 4, 2]), (2, [2, 4, 1, 3])] {
            for (index, seat) in order.into_iter().enumerate() {
                let position = u8::try_from(index + 1).expect("position fits");
                assert_eq!(
                    mixed.validated_position_for_hand(hand, Seat(seat)),
                    Some(Some(position)),
                    "hand {hand} seat {seat}"
                );
                assert_eq!(
                    mixed.validated_position_for_hand(hand, Seat(seat)),
                    Some(mixed.position_for_hand(hand, Seat(seat))),
                    "hand {hand} seat {seat}"
                );
                // The inverse of the strictly validated
                // finisher at that position.
                assert_eq!(
                    mixed.validated_finisher_for_hand(hand, position),
                    Some(Some(Seat(seat))),
                    "hand {hand} position {position}"
                );
            }
            // The winner's position is 1, strictly
            // validated the same way.
            let winner = mixed
                .validated_winner_for_hand(hand)
                .expect("genuine run")
                .expect("a winner");
            assert_eq!(
                mixed.validated_position_for_hand(hand, winner),
                Some(Some(1)),
                "hand {hand}"
            );
        }
        let previous = mixed
            .validated_previous_winner()
            .expect("genuine run")
            .expect("a previous winner");
        assert_eq!(
            mixed.validated_position_for_hand(2, previous),
            Some(Some(1))
        );
        // A hand or seat outside the recorded range of a
        // genuine run is `Some(None)`, not a refusal.
        for hand in [0, 3, u32::MAX] {
            for seat in [1, 4] {
                assert_eq!(
                    mixed.position_for_hand(hand, Seat(seat)),
                    None,
                    "hand {hand} seat {seat}"
                );
                assert_eq!(
                    mixed.validated_position_for_hand(hand, Seat(seat)),
                    Some(None),
                    "hand {hand} seat {seat}"
                );
            }
        }
        for seat in [0, 5, 6, u8::MAX] {
            for hand in [1, 2] {
                assert_eq!(
                    mixed.position_for_hand(hand, Seat(seat)),
                    None,
                    "hand {hand} seat {seat}"
                );
                assert_eq!(
                    mixed.validated_position_for_hand(hand, Seat(seat)),
                    Some(None),
                    "hand {hand} seat {seat}"
                );
            }
        }
        // One bogus result disowns every hand's positions,
        // including the genuine one recorded beside it,
        // where `position_for_hand` alone already reports
        // the same `None` as a hand not yet played.
        for results in [
            vec![mixed.results[0].clone(), bogus.clone()],
            vec![bogus, mixed.results[1].clone()],
        ] {
            let with_bogus = run_with(results, 3);
            for hand in [0, 1, 2, 3] {
                for seat in [0, 1, 4, 5] {
                    assert_eq!(
                        with_bogus.position_for_hand(hand, Seat(seat)),
                        None,
                        "hand {hand} seat {seat}"
                    );
                    assert_eq!(
                        with_bogus.validated_position_for_hand(hand, Seat(seat)),
                        None,
                        "hand {hand} seat {seat}"
                    );
                }
            }
        }
        // Numbering that disagrees with the results
        // disowns every hand's positions too, in either
        // direction.
        for hand_number in [0, 1, 2, 4, u32::MAX] {
            let inconsistent = run_with(mixed.results.clone(), hand_number);
            for hand in [1, 2] {
                for seat in 1..=4 {
                    assert_eq!(
                        inconsistent.position_for_hand(hand, Seat(seat)),
                        None,
                        "hand {hand} seat {seat} of run numbered {hand_number}"
                    );
                    assert_eq!(
                        inconsistent.validated_position_for_hand(hand, Seat(seat)),
                        None,
                        "hand {hand} seat {seat} of run numbered {hand_number}"
                    );
                }
            }
        }
    }

    #[test]
    fn validated_position_for_hand_counts_folded_hands_until_the_record_is_replaced() {
        // A run that folded real hands names each seat's
        // position in each folded hand in order; if the
        // recorded results are then replaced, the folded
        // history disowns the run and it reports no answer
        // at all — `validated_position_for_hand` must
        // follow `completed_hands` through both, where
        // `position_for_hand` alone would report the same
        // `None` as a hand not yet played.
        let mut entropy = DeterministicEntropy::new(21);
        let mut run = BigTwoRun::new();
        assert_eq!(run.validated_position_for_hand(1, Seat(1)), Some(None));
        let mut orders = Vec::new();
        for completed in 1..=2u32 {
            let dealt = run.start_hand(&mut entropy).expect("next hand");
            let (state, cards) = play_hand(&dealt.transition.state, &dealt.transition.cards);
            let result = run.finish_hand(&state, &cards).expect("fold the hand");
            orders.push(result.finish_order.clone());
            for (index, order) in orders.iter().enumerate() {
                let hand = u32::try_from(index + 1).expect("hand fits");
                for (place, seat) in order.iter().enumerate() {
                    let position = u8::try_from(place + 1).expect("position fits");
                    assert_eq!(
                        run.validated_position_for_hand(hand, *seat),
                        Some(Some(position)),
                        "hand {hand} seat {seat:?}"
                    );
                    assert_eq!(
                        run.validated_position_for_hand(hand, *seat),
                        Some(run.position_for_hand(hand, *seat)),
                        "hand {hand} seat {seat:?}"
                    );
                }
            }
            assert_eq!(
                run.validated_position_for_hand(completed + 1, Seat(1)),
                Some(None)
            );
            let previous = run
                .validated_previous_winner()
                .expect("genuine run")
                .expect("a previous winner");
            assert_eq!(
                run.validated_position_for_hand(completed, previous),
                Some(Some(1))
            );
        }
        run.results[0] = HandResult {
            finish_order: vec![Seat(1), Seat(2), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        // The replacement is genuine on its own, so only
        // the folded-history check can refuse the positions.
        assert_eq!(run.previous_winner(), None);
        for hand in [1, 2, 3] {
            for seat in 1..=4 {
                assert_eq!(
                    run.position_for_hand(hand, Seat(seat)),
                    None,
                    "hand {hand} seat {seat}"
                );
                assert_eq!(
                    run.validated_position_for_hand(hand, Seat(seat)),
                    None,
                    "hand {hand} seat {seat}"
                );
            }
        }
    }

    #[test]
    fn validated_cards_left_for_hand_names_genuine_counts_and_refuses_the_rest() {
        // `cards_left_for_hand` reports `None` both for a
        // hand or seat outside the recorded range of a
        // genuine run and for a disowned one,
        // indistinguishable. `validated_cards_left_for_hand`
        // must instead name every seat's count in every
        // recorded hand of a genuine run exactly — genuine
        // results of either ending included, matching
        // `cards_left_for_hand`, with `Some(None)` for a
        // hand or seat outside the recorded range — and
        // refuse a run with a bogus recorded result or
        // numbering that disagrees with the results,
        // matching `completed_hands`.
        let standard = HandResult {
            finish_order: vec![Seat(3), Seat(1), Seat(4), Seat(2)],
            cards_left: [0, 4, 0, 0],
        };
        let stop_on_first_out = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [4, 0, 5, 3],
        };
        let bogus = HandResult {
            finish_order: vec![Seat(1), Seat(1), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        let run_with = |results: Vec<HandResult>, hand_number: u32| BigTwoRun {
            results,
            hand_number,
            three_diamonds_every_hand: false,
            stop_on_first_out: false,
            folded_hands: Vec::new(),
            restored_prefix: None,
        };
        // A fresh run genuinely has no recorded hand,
        // distinct from a disowned run's refusal.
        for hand in [0, 1, u32::MAX] {
            for seat in [0, 1, 4, 5, u8::MAX] {
                assert_eq!(
                    BigTwoRun::new().cards_left_for_hand(hand, Seat(seat)),
                    None,
                    "hand {hand} seat {seat}"
                );
                assert_eq!(
                    BigTwoRun::new().validated_cards_left_for_hand(hand, Seat(seat)),
                    Some(None),
                    "hand {hand} seat {seat}"
                );
            }
        }
        let mixed = run_with(vec![standard, stop_on_first_out], 3);
        for (hand, counts) in [(1, [0, 4, 0, 0]), (2, [4, 0, 5, 3])] {
            for (index, count) in counts.into_iter().enumerate() {
                let seat = u8::try_from(index + 1).expect("seat fits");
                assert_eq!(
                    mixed.validated_cards_left_for_hand(hand, Seat(seat)),
                    Some(Some(count)),
                    "hand {hand} seat {seat}"
                );
                assert_eq!(
                    mixed.validated_cards_left_for_hand(hand, Seat(seat)),
                    Some(mixed.cards_left_for_hand(hand, Seat(seat))),
                    "hand {hand} seat {seat}"
                );
            }
            // The winner held no cards, strictly validated
            // the same way.
            let winner = mixed
                .validated_winner_for_hand(hand)
                .expect("genuine run")
                .expect("a winner");
            assert_eq!(
                mixed.validated_cards_left_for_hand(hand, winner),
                Some(Some(0)),
                "hand {hand}"
            );
            // Every finisher's count, by strictly
            // validated position.
            for position in 1..=4 {
                let finisher = mixed
                    .validated_finisher_for_hand(hand, position)
                    .expect("genuine run")
                    .expect("a finisher");
                assert_eq!(
                    mixed.validated_cards_left_for_hand(hand, finisher),
                    Some(Some(counts[usize::from(finisher.0 - 1)])),
                    "hand {hand} position {position}"
                );
            }
        }
        let previous = mixed
            .validated_previous_winner()
            .expect("genuine run")
            .expect("a previous winner");
        assert_eq!(
            mixed.validated_cards_left_for_hand(2, previous),
            Some(Some(0))
        );
        // A hand or seat outside the recorded range of a
        // genuine run is `Some(None)`, not a refusal.
        for hand in [0, 3, u32::MAX] {
            for seat in [1, 4] {
                assert_eq!(
                    mixed.cards_left_for_hand(hand, Seat(seat)),
                    None,
                    "hand {hand} seat {seat}"
                );
                assert_eq!(
                    mixed.validated_cards_left_for_hand(hand, Seat(seat)),
                    Some(None),
                    "hand {hand} seat {seat}"
                );
            }
        }
        for seat in [0, 5, 6, u8::MAX] {
            for hand in [1, 2] {
                assert_eq!(
                    mixed.cards_left_for_hand(hand, Seat(seat)),
                    None,
                    "hand {hand} seat {seat}"
                );
                assert_eq!(
                    mixed.validated_cards_left_for_hand(hand, Seat(seat)),
                    Some(None),
                    "hand {hand} seat {seat}"
                );
            }
        }
        // One bogus result disowns every hand's counts,
        // including the genuine one recorded beside it,
        // where `cards_left_for_hand` alone already reports
        // the same `None` as a hand not yet played.
        for results in [
            vec![mixed.results[0].clone(), bogus.clone()],
            vec![bogus, mixed.results[1].clone()],
        ] {
            let with_bogus = run_with(results, 3);
            for hand in [0, 1, 2, 3] {
                for seat in [0, 1, 4, 5] {
                    assert_eq!(
                        with_bogus.cards_left_for_hand(hand, Seat(seat)),
                        None,
                        "hand {hand} seat {seat}"
                    );
                    assert_eq!(
                        with_bogus.validated_cards_left_for_hand(hand, Seat(seat)),
                        None,
                        "hand {hand} seat {seat}"
                    );
                }
            }
        }
        // Numbering that disagrees with the results
        // disowns every hand's counts too, in either
        // direction.
        for hand_number in [0, 1, 2, 4, u32::MAX] {
            let inconsistent = run_with(mixed.results.clone(), hand_number);
            for hand in [1, 2] {
                for seat in 1..=4 {
                    assert_eq!(
                        inconsistent.cards_left_for_hand(hand, Seat(seat)),
                        None,
                        "hand {hand} seat {seat} of run numbered {hand_number}"
                    );
                    assert_eq!(
                        inconsistent.validated_cards_left_for_hand(hand, Seat(seat)),
                        None,
                        "hand {hand} seat {seat} of run numbered {hand_number}"
                    );
                }
            }
        }
    }

    #[test]
    fn validated_cards_left_for_hand_counts_folded_hands_until_the_record_is_replaced() {
        // A run that folded real hands names each seat's
        // count in each folded hand in order; if the
        // recorded results are then replaced, the folded
        // history disowns the run and it reports no answer
        // at all — `validated_cards_left_for_hand` must
        // follow `completed_hands` through both, where
        // `cards_left_for_hand` alone would report the same
        // `None` as a hand not yet played.
        let mut entropy = DeterministicEntropy::new(21);
        let mut run = BigTwoRun::new();
        assert_eq!(run.validated_cards_left_for_hand(1, Seat(1)), Some(None));
        let mut recorded = Vec::new();
        for completed in 1..=2u32 {
            let dealt = run.start_hand(&mut entropy).expect("next hand");
            let (state, cards) = play_hand(&dealt.transition.state, &dealt.transition.cards);
            let result = run.finish_hand(&state, &cards).expect("fold the hand");
            recorded.push(result.cards_left);
            for (index, counts) in recorded.iter().enumerate() {
                let hand = u32::try_from(index + 1).expect("hand fits");
                for (seat_index, count) in counts.iter().enumerate() {
                    let seat = Seat(u8::try_from(seat_index + 1).expect("seat fits"));
                    assert_eq!(
                        run.validated_cards_left_for_hand(hand, seat),
                        Some(Some(*count)),
                        "hand {hand} seat {seat:?}"
                    );
                    assert_eq!(
                        run.validated_cards_left_for_hand(hand, seat),
                        Some(run.cards_left_for_hand(hand, seat)),
                        "hand {hand} seat {seat:?}"
                    );
                }
            }
            assert_eq!(
                run.validated_cards_left_for_hand(completed + 1, Seat(1)),
                Some(None)
            );
            let previous = run
                .validated_previous_winner()
                .expect("genuine run")
                .expect("a previous winner");
            assert_eq!(
                run.validated_cards_left_for_hand(completed, previous),
                Some(Some(0))
            );
        }
        run.results[0] = HandResult {
            finish_order: vec![Seat(1), Seat(2), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        // The replacement is genuine on its own, so only
        // the folded-history check can refuse the counts.
        assert_eq!(run.previous_winner(), None);
        for hand in [1, 2, 3] {
            for seat in 1..=4 {
                assert_eq!(
                    run.cards_left_for_hand(hand, Seat(seat)),
                    None,
                    "hand {hand} seat {seat}"
                );
                assert_eq!(
                    run.validated_cards_left_for_hand(hand, Seat(seat)),
                    None,
                    "hand {hand} seat {seat}"
                );
            }
        }
    }

    #[test]
    fn validated_finish_order_for_hand_names_genuine_orders_and_refuses_the_rest() {
        // `finish_order_for_hand` reports `None` both for a
        // hand outside the recorded range of a genuine run
        // and for a disowned one, indistinguishable.
        // `validated_finish_order_for_hand` must instead
        // name every recorded hand's order of a genuine run
        // exactly — genuine results of either ending
        // included, matching `finish_order_for_hand`, with
        // `Some(None)` for a hand outside the recorded
        // range — and refuse a run with a bogus recorded
        // result or numbering that disagrees with the
        // results, matching `completed_hands`.
        let standard = HandResult {
            finish_order: vec![Seat(3), Seat(1), Seat(4), Seat(2)],
            cards_left: [0, 4, 0, 0],
        };
        let stop_on_first_out = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [4, 0, 5, 3],
        };
        let bogus = HandResult {
            finish_order: vec![Seat(1), Seat(1), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        let run_with = |results: Vec<HandResult>, hand_number: u32| BigTwoRun {
            results,
            hand_number,
            three_diamonds_every_hand: false,
            stop_on_first_out: false,
            folded_hands: Vec::new(),
            restored_prefix: None,
        };
        for hand in [0, 1, u32::MAX] {
            assert_eq!(BigTwoRun::new().finish_order_for_hand(hand), None);
            assert_eq!(
                BigTwoRun::new().validated_finish_order_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        let mixed = run_with(vec![standard, stop_on_first_out], 3);
        for (hand, order) in [
            (1, [Seat(3), Seat(1), Seat(4), Seat(2)]),
            (2, [Seat(2), Seat(4), Seat(1), Seat(3)]),
        ] {
            assert_eq!(
                mixed.validated_finish_order_for_hand(hand),
                Some(Some(order)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_finish_order_for_hand(hand),
                Some(mixed.finish_order_for_hand(hand)),
                "hand {hand}"
            );
            // Entry 0 is the strictly validated winner and
            // each entry matches the strictly validated
            // finisher at that position, whose strictly
            // validated position is its index plus one.
            assert_eq!(
                mixed.validated_winner_for_hand(hand),
                Some(Some(order[0])),
                "hand {hand}"
            );
            for (index, seat) in order.into_iter().enumerate() {
                let position = u8::try_from(index + 1).expect("position fits");
                assert_eq!(
                    mixed.validated_finisher_for_hand(hand, position),
                    Some(Some(seat)),
                    "hand {hand} position {position}"
                );
                assert_eq!(
                    mixed.validated_position_for_hand(hand, seat),
                    Some(Some(position)),
                    "hand {hand} seat {seat:?}"
                );
            }
        }
        let previous = mixed
            .validated_previous_winner()
            .expect("genuine run")
            .expect("a previous winner");
        assert_eq!(
            mixed.validated_finish_order_for_hand(2),
            Some(Some([previous, Seat(4), Seat(1), Seat(3)]))
        );
        for hand in [0, 3, u32::MAX] {
            assert_eq!(mixed.finish_order_for_hand(hand), None, "hand {hand}");
            assert_eq!(
                mixed.validated_finish_order_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        for results in [
            vec![mixed.results[0].clone(), bogus.clone()],
            vec![bogus, mixed.results[1].clone()],
        ] {
            let with_bogus = run_with(results, 3);
            for hand in [0, 1, 2, 3] {
                assert_eq!(with_bogus.finish_order_for_hand(hand), None);
                assert_eq!(
                    with_bogus.validated_finish_order_for_hand(hand),
                    None,
                    "hand {hand}"
                );
            }
        }
        for hand_number in [0, 1, 2, 4, u32::MAX] {
            let inconsistent = run_with(mixed.results.clone(), hand_number);
            for hand in [1, 2] {
                assert_eq!(inconsistent.finish_order_for_hand(hand), None);
                assert_eq!(
                    inconsistent.validated_finish_order_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
            }
        }
    }

    #[test]
    fn validated_finish_order_for_hand_counts_folded_hands_until_the_record_is_replaced() {
        // A run that folded real hands names each folded
        // hand's order in order; if the recorded results
        // are then replaced, the folded history disowns
        // the run and it reports no answer at all.
        let mut entropy = DeterministicEntropy::new(21);
        let mut run = BigTwoRun::new();
        assert_eq!(run.validated_finish_order_for_hand(1), Some(None));
        let mut recorded = Vec::new();
        for completed in 1..=2u32 {
            let dealt = run.start_hand(&mut entropy).expect("next hand");
            let (state, cards) = play_hand(&dealt.transition.state, &dealt.transition.cards);
            let result = run.finish_hand(&state, &cards).expect("fold the hand");
            let order: [Seat; SEATS as usize] = result
                .finish_order
                .clone()
                .try_into()
                .expect("four finishers");
            recorded.push(order);
            for (index, order) in recorded.iter().enumerate() {
                let hand = u32::try_from(index + 1).expect("hand fits");
                assert_eq!(
                    run.validated_finish_order_for_hand(hand),
                    Some(Some(*order)),
                    "hand {hand}"
                );
                assert_eq!(
                    run.validated_finish_order_for_hand(hand),
                    Some(run.finish_order_for_hand(hand)),
                    "hand {hand}"
                );
            }
            assert_eq!(
                run.validated_finish_order_for_hand(completed + 1),
                Some(None)
            );
            let previous = run
                .validated_previous_winner()
                .expect("genuine run")
                .expect("a previous winner");
            assert_eq!(
                run.validated_finish_order_for_hand(completed),
                Some(Some(
                    recorded[usize::try_from(completed - 1).expect("index fits")]
                ))
            );
            assert_eq!(
                recorded[usize::try_from(completed - 1).expect("index fits")][0],
                previous
            );
        }
        run.results[0] = HandResult {
            finish_order: vec![Seat(1), Seat(2), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        assert_eq!(run.previous_winner(), None);
        for hand in [1, 2, 3] {
            assert_eq!(run.finish_order_for_hand(hand), None, "hand {hand}");
            assert_eq!(
                run.validated_finish_order_for_hand(hand),
                None,
                "hand {hand}"
            );
        }
    }

    #[test]
    fn validated_cards_left_by_seat_for_hand_names_genuine_counts_and_refuses_the_rest() {
        // `cards_left_by_seat_for_hand` reports `None` both
        // for a hand outside the recorded range of a
        // genuine run and for a disowned one,
        // indistinguishable.
        // `validated_cards_left_by_seat_for_hand` must
        // instead name every recorded hand's counts of a
        // genuine run exactly — genuine results of either
        // ending included, matching
        // `cards_left_by_seat_for_hand`, with `Some(None)`
        // for a hand outside the recorded range — and
        // refuse a run with a bogus recorded result or
        // numbering that disagrees with the results,
        // matching `completed_hands`.
        let standard = HandResult {
            finish_order: vec![Seat(3), Seat(1), Seat(4), Seat(2)],
            cards_left: [0, 4, 0, 0],
        };
        let stop_on_first_out = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [4, 0, 5, 3],
        };
        let bogus = HandResult {
            finish_order: vec![Seat(1), Seat(1), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        let run_with = |results: Vec<HandResult>, hand_number: u32| BigTwoRun {
            results,
            hand_number,
            three_diamonds_every_hand: false,
            stop_on_first_out: false,
            folded_hands: Vec::new(),
            restored_prefix: None,
        };
        for hand in [0, 1, u32::MAX] {
            assert_eq!(BigTwoRun::new().cards_left_by_seat_for_hand(hand), None);
            assert_eq!(
                BigTwoRun::new().validated_cards_left_by_seat_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        let mixed = run_with(vec![standard, stop_on_first_out], 3);
        for (hand, counts) in [(1, [0, 4, 0, 0]), (2, [4, 0, 5, 3])] {
            assert_eq!(
                mixed.validated_cards_left_by_seat_for_hand(hand),
                Some(Some(counts)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_cards_left_by_seat_for_hand(hand),
                Some(mixed.cards_left_by_seat_for_hand(hand)),
                "hand {hand}"
            );
            // Each entry matches the strictly validated
            // per-seat count, and the strictly validated
            // winner's entry is 0.
            for (index, count) in counts.into_iter().enumerate() {
                let seat = Seat(u8::try_from(index + 1).expect("seat fits"));
                assert_eq!(
                    mixed.validated_cards_left_for_hand(hand, seat),
                    Some(Some(count)),
                    "hand {hand} seat {seat:?}"
                );
            }
            let winner = mixed
                .validated_winner_for_hand(hand)
                .expect("genuine run")
                .expect("a winner");
            assert_eq!(counts[(winner.0 - 1) as usize], 0, "hand {hand}");
        }
        for hand in [0, 3, u32::MAX] {
            assert_eq!(mixed.cards_left_by_seat_for_hand(hand), None, "hand {hand}");
            assert_eq!(
                mixed.validated_cards_left_by_seat_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        for results in [
            vec![mixed.results[0].clone(), bogus.clone()],
            vec![bogus, mixed.results[1].clone()],
        ] {
            let with_bogus = run_with(results, 3);
            for hand in [0, 1, 2, 3] {
                assert_eq!(with_bogus.cards_left_by_seat_for_hand(hand), None);
                assert_eq!(
                    with_bogus.validated_cards_left_by_seat_for_hand(hand),
                    None,
                    "hand {hand}"
                );
            }
        }
        for hand_number in [0, 1, 2, 4, u32::MAX] {
            let inconsistent = run_with(mixed.results.clone(), hand_number);
            for hand in [1, 2] {
                assert_eq!(inconsistent.cards_left_by_seat_for_hand(hand), None);
                assert_eq!(
                    inconsistent.validated_cards_left_by_seat_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
            }
        }
    }

    #[test]
    fn validated_cards_left_by_seat_for_hand_counts_folded_hands_until_the_record_is_replaced() {
        // A run that folded real hands names each folded
        // hand's counts in order; if the recorded results
        // are then replaced, the folded history disowns
        // the run and it reports no answer at all.
        let mut entropy = DeterministicEntropy::new(21);
        let mut run = BigTwoRun::new();
        assert_eq!(run.validated_cards_left_by_seat_for_hand(1), Some(None));
        let mut recorded = Vec::new();
        for completed in 1..=2u32 {
            let dealt = run.start_hand(&mut entropy).expect("next hand");
            let (state, cards) = play_hand(&dealt.transition.state, &dealt.transition.cards);
            let result = run.finish_hand(&state, &cards).expect("fold the hand");
            recorded.push(result.cards_left);
            for (index, counts) in recorded.iter().enumerate() {
                let hand = u32::try_from(index + 1).expect("hand fits");
                assert_eq!(
                    run.validated_cards_left_by_seat_for_hand(hand),
                    Some(Some(*counts)),
                    "hand {hand}"
                );
                assert_eq!(
                    run.validated_cards_left_by_seat_for_hand(hand),
                    Some(run.cards_left_by_seat_for_hand(hand)),
                    "hand {hand}"
                );
            }
            assert_eq!(
                run.validated_cards_left_by_seat_for_hand(completed + 1),
                Some(None)
            );
        }
        run.results[0] = HandResult {
            finish_order: vec![Seat(1), Seat(2), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        assert_eq!(run.previous_winner(), None);
        for hand in [1, 2, 3] {
            assert_eq!(run.cards_left_by_seat_for_hand(hand), None, "hand {hand}");
            assert_eq!(
                run.validated_cards_left_by_seat_for_hand(hand),
                None,
                "hand {hand}"
            );
        }
    }

    #[test]
    fn validated_positions_by_seat_for_hand_names_genuine_places_and_refuses_the_rest() {
        // `positions_by_seat_for_hand` reports `None` both
        // for a hand outside the recorded range of a
        // genuine run and for a disowned one,
        // indistinguishable.
        // `validated_positions_by_seat_for_hand` must
        // instead name every recorded hand's places of a
        // genuine run exactly — genuine results of either
        // ending included, matching
        // `positions_by_seat_for_hand`, with `Some(None)`
        // for a hand outside the recorded range — and
        // refuse a run with a bogus recorded result or
        // numbering that disagrees with the results,
        // matching `completed_hands`.
        let standard = HandResult {
            finish_order: vec![Seat(3), Seat(1), Seat(4), Seat(2)],
            cards_left: [0, 4, 0, 0],
        };
        let stop_on_first_out = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [4, 0, 5, 3],
        };
        let bogus = HandResult {
            finish_order: vec![Seat(1), Seat(1), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        let run_with = |results: Vec<HandResult>, hand_number: u32| BigTwoRun {
            results,
            hand_number,
            three_diamonds_every_hand: false,
            stop_on_first_out: false,
            folded_hands: Vec::new(),
            restored_prefix: None,
        };
        for hand in [0, 1, u32::MAX] {
            assert_eq!(BigTwoRun::new().positions_by_seat_for_hand(hand), None);
            assert_eq!(
                BigTwoRun::new().validated_positions_by_seat_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        let mixed = run_with(vec![standard, stop_on_first_out], 3);
        for (hand, positions) in [(1, [2, 4, 1, 3]), (2, [3, 1, 4, 2])] {
            assert_eq!(
                mixed.validated_positions_by_seat_for_hand(hand),
                Some(Some(positions)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_positions_by_seat_for_hand(hand),
                Some(mixed.positions_by_seat_for_hand(hand)),
                "hand {hand}"
            );
            // Each entry matches the strictly validated
            // per-seat position, the entries are a
            // permutation of 1..=4 inverse to the strictly
            // validated finish order, and the strictly
            // validated winner's entry is 1.
            let mut sorted = positions;
            sorted.sort_unstable();
            assert_eq!(sorted, [1, 2, 3, 4], "hand {hand}");
            let order = mixed
                .validated_finish_order_for_hand(hand)
                .expect("genuine run")
                .expect("an order");
            for (index, position) in positions.into_iter().enumerate() {
                let seat = Seat(u8::try_from(index + 1).expect("seat fits"));
                assert_eq!(
                    mixed.validated_position_for_hand(hand, seat),
                    Some(Some(position)),
                    "hand {hand} seat {seat:?}"
                );
                assert_eq!(
                    order[(position - 1) as usize],
                    seat,
                    "hand {hand} seat {seat:?}"
                );
            }
            let winner = mixed
                .validated_winner_for_hand(hand)
                .expect("genuine run")
                .expect("a winner");
            assert_eq!(positions[(winner.0 - 1) as usize], 1, "hand {hand}");
        }
        for hand in [0, 3, u32::MAX] {
            assert_eq!(mixed.positions_by_seat_for_hand(hand), None, "hand {hand}");
            assert_eq!(
                mixed.validated_positions_by_seat_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        for results in [
            vec![mixed.results[0].clone(), bogus.clone()],
            vec![bogus, mixed.results[1].clone()],
        ] {
            let with_bogus = run_with(results, 3);
            for hand in [0, 1, 2, 3] {
                assert_eq!(with_bogus.positions_by_seat_for_hand(hand), None);
                assert_eq!(
                    with_bogus.validated_positions_by_seat_for_hand(hand),
                    None,
                    "hand {hand}"
                );
            }
        }
        for hand_number in [0, 1, 2, 4, u32::MAX] {
            let inconsistent = run_with(mixed.results.clone(), hand_number);
            for hand in [1, 2] {
                assert_eq!(inconsistent.positions_by_seat_for_hand(hand), None);
                assert_eq!(
                    inconsistent.validated_positions_by_seat_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
            }
        }
    }

    #[test]
    fn validated_positions_by_seat_for_hand_counts_folded_hands_until_the_record_is_replaced() {
        // A run that folded real hands names each folded
        // hand's places in order; if the recorded results
        // are then replaced, the folded history disowns
        // the run and it reports no answer at all.
        let mut entropy = DeterministicEntropy::new(21);
        let mut run = BigTwoRun::new();
        assert_eq!(run.validated_positions_by_seat_for_hand(1), Some(None));
        let mut recorded = Vec::new();
        for completed in 1..=2u32 {
            let dealt = run.start_hand(&mut entropy).expect("next hand");
            let (state, cards) = play_hand(&dealt.transition.state, &dealt.transition.cards);
            let result = run.finish_hand(&state, &cards).expect("fold the hand");
            recorded.push(
                [Seat(1), Seat(2), Seat(3), Seat(4)]
                    .map(|seat| result.position(seat).expect("a recorded place")),
            );
            for (index, positions) in recorded.iter().enumerate() {
                let hand = u32::try_from(index + 1).expect("hand fits");
                assert_eq!(
                    run.validated_positions_by_seat_for_hand(hand),
                    Some(Some(*positions)),
                    "hand {hand}"
                );
                assert_eq!(
                    run.validated_positions_by_seat_for_hand(hand),
                    Some(run.positions_by_seat_for_hand(hand)),
                    "hand {hand}"
                );
            }
            assert_eq!(
                run.validated_positions_by_seat_for_hand(completed + 1),
                Some(None)
            );
        }
        run.results[0] = HandResult {
            finish_order: vec![Seat(1), Seat(2), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        assert_eq!(run.previous_winner(), None);
        for hand in [1, 2, 3] {
            assert_eq!(run.positions_by_seat_for_hand(hand), None, "hand {hand}");
            assert_eq!(
                run.validated_positions_by_seat_for_hand(hand),
                None,
                "hand {hand}"
            );
        }
    }

    #[test]
    fn validated_cards_left_by_position_for_hand_names_genuine_counts_and_refuses_the_rest() {
        // `cards_left_by_position_for_hand` reports `None`
        // both for a hand outside the recorded range of a
        // genuine run and for a disowned one,
        // indistinguishable.
        // `validated_cards_left_by_position_for_hand` must
        // instead name every recorded hand's counts of a
        // genuine run exactly — genuine results of either
        // ending included, matching
        // `cards_left_by_position_for_hand`, with
        // `Some(None)` for a hand outside the recorded
        // range — and refuse a run with a bogus recorded
        // result or numbering that disagrees with the
        // results, matching `completed_hands`.
        let standard = HandResult {
            finish_order: vec![Seat(3), Seat(1), Seat(4), Seat(2)],
            cards_left: [0, 4, 0, 0],
        };
        let stop_on_first_out = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [4, 0, 5, 3],
        };
        let bogus = HandResult {
            finish_order: vec![Seat(1), Seat(1), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        let run_with = |results: Vec<HandResult>, hand_number: u32| BigTwoRun {
            results,
            hand_number,
            three_diamonds_every_hand: false,
            stop_on_first_out: false,
            folded_hands: Vec::new(),
            restored_prefix: None,
        };
        for hand in [0, 1, u32::MAX] {
            assert_eq!(BigTwoRun::new().cards_left_by_position_for_hand(hand), None);
            assert_eq!(
                BigTwoRun::new().validated_cards_left_by_position_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        let mixed = run_with(vec![standard, stop_on_first_out], 3);
        for (hand, counts) in [(1, [0, 0, 0, 4]), (2, [0, 3, 4, 5])] {
            assert_eq!(
                mixed.validated_cards_left_by_position_for_hand(hand),
                Some(Some(counts)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_cards_left_by_position_for_hand(hand),
                Some(mixed.cards_left_by_position_for_hand(hand)),
                "hand {hand}"
            );
            // The winner's entry is 0, and each entry is
            // exactly the strictly validated cards left of
            // that position's strictly validated finisher —
            // the strictly validated by-seat counts permuted
            // by the strictly validated finish order.
            assert_eq!(counts[0], 0, "hand {hand}");
            let by_seat = mixed
                .validated_cards_left_by_seat_for_hand(hand)
                .expect("genuine run")
                .expect("recorded counts");
            let order = mixed
                .validated_finish_order_for_hand(hand)
                .expect("genuine run")
                .expect("an order");
            for (index, count) in counts.into_iter().enumerate() {
                let position = u8::try_from(index + 1).expect("position fits");
                let seat = mixed
                    .validated_finisher_for_hand(hand, position)
                    .expect("genuine run")
                    .expect("a finisher");
                assert_eq!(order[index], seat, "hand {hand} position {position}");
                assert_eq!(
                    mixed.validated_cards_left_for_hand(hand, seat),
                    Some(Some(count)),
                    "hand {hand} position {position}"
                );
                assert_eq!(by_seat[(seat.0 - 1) as usize], count);
            }
            let winner = mixed
                .validated_winner_for_hand(hand)
                .expect("genuine run")
                .expect("a winner");
            assert_eq!(order[0], winner, "hand {hand}");
        }
        for hand in [0, 3, u32::MAX] {
            assert_eq!(
                mixed.cards_left_by_position_for_hand(hand),
                None,
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_cards_left_by_position_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        for results in [
            vec![mixed.results[0].clone(), bogus.clone()],
            vec![bogus, mixed.results[1].clone()],
        ] {
            let with_bogus = run_with(results, 3);
            for hand in [0, 1, 2, 3] {
                assert_eq!(with_bogus.cards_left_by_position_for_hand(hand), None);
                assert_eq!(
                    with_bogus.validated_cards_left_by_position_for_hand(hand),
                    None,
                    "hand {hand}"
                );
            }
        }
        for hand_number in [0, 1, 2, 4, u32::MAX] {
            let inconsistent = run_with(mixed.results.clone(), hand_number);
            for hand in [1, 2] {
                assert_eq!(inconsistent.cards_left_by_position_for_hand(hand), None);
                assert_eq!(
                    inconsistent.validated_cards_left_by_position_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
            }
        }
    }

    #[test]
    fn validated_cards_left_by_position_for_hand_counts_folded_hands_until_the_record_is_replaced()
    {
        // A run that folded real hands names each folded
        // hand's counts in finishing order; if the recorded
        // results are then replaced, the folded history
        // disowns the run and it reports no answer at all.
        let mut entropy = DeterministicEntropy::new(21);
        let mut run = BigTwoRun::new();
        assert_eq!(run.validated_cards_left_by_position_for_hand(1), Some(None));
        let mut recorded = Vec::new();
        for completed in 1..=2u32 {
            let dealt = run.start_hand(&mut entropy).expect("next hand");
            let (state, cards) = play_hand(&dealt.transition.state, &dealt.transition.cards);
            let result = run.finish_hand(&state, &cards).expect("fold the hand");
            let mut counts = [0u8; SEATS as usize];
            for (index, seat) in result.finish_order.iter().enumerate() {
                counts[index] = result.cards_left[(seat.0 - 1) as usize];
            }
            recorded.push(counts);
            for (index, counts) in recorded.iter().enumerate() {
                let hand = u32::try_from(index + 1).expect("hand fits");
                assert_eq!(
                    run.validated_cards_left_by_position_for_hand(hand),
                    Some(Some(*counts)),
                    "hand {hand}"
                );
                assert_eq!(
                    run.validated_cards_left_by_position_for_hand(hand),
                    Some(run.cards_left_by_position_for_hand(hand)),
                    "hand {hand}"
                );
                assert_eq!(counts[0], 0, "hand {hand}");
            }
            assert_eq!(
                run.validated_cards_left_by_position_for_hand(completed + 1),
                Some(None)
            );
        }
        run.results[0] = HandResult {
            finish_order: vec![Seat(1), Seat(2), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        assert_eq!(run.previous_winner(), None);
        for hand in [1, 2, 3] {
            assert_eq!(
                run.cards_left_by_position_for_hand(hand),
                None,
                "hand {hand}"
            );
            assert_eq!(
                run.validated_cards_left_by_position_for_hand(hand),
                None,
                "hand {hand}"
            );
        }
    }

    #[test]
    fn validated_cards_left_at_position_for_hand_names_genuine_counts_and_refuses_the_rest() {
        // `cards_left_at_position_for_hand` reports `None`
        // both for a hand or position outside the recorded
        // range of a genuine run and for a disowned one,
        // indistinguishable.
        // `validated_cards_left_at_position_for_hand` must
        // instead name every recorded hand's count at every
        // position of a genuine run exactly — genuine results
        // of either ending included, matching
        // `cards_left_at_position_for_hand`, with `Some(None)`
        // for a hand or position outside the recorded range —
        // and refuse a run with a bogus recorded result or
        // numbering that disagrees with the results, matching
        // `completed_hands`.
        let standard = HandResult {
            finish_order: vec![Seat(3), Seat(1), Seat(4), Seat(2)],
            cards_left: [0, 4, 0, 0],
        };
        let stop_on_first_out = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [4, 0, 5, 3],
        };
        let bogus = HandResult {
            finish_order: vec![Seat(1), Seat(1), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        let run_with = |results: Vec<HandResult>, hand_number: u32| BigTwoRun {
            results,
            hand_number,
            three_diamonds_every_hand: false,
            stop_on_first_out: false,
            folded_hands: Vec::new(),
            restored_prefix: None,
        };
        for hand in [0, 1, u32::MAX] {
            for position in [0, 1, 4, 5, u8::MAX] {
                assert_eq!(
                    BigTwoRun::new().cards_left_at_position_for_hand(hand, position),
                    None
                );
                assert_eq!(
                    BigTwoRun::new().validated_cards_left_at_position_for_hand(hand, position),
                    Some(None),
                    "hand {hand} position {position}"
                );
            }
        }
        let mixed = run_with(vec![standard, stop_on_first_out], 3);
        for (hand, counts) in [(1, [0, 0, 0, 4]), (2, [0, 3, 4, 5])] {
            // Position 1 is the winner's count and is 0, and
            // each position's count is exactly the strictly
            // validated by-position array's entry and the
            // strictly validated cards left of that position's
            // strictly validated finisher.
            assert_eq!(counts[0], 0, "hand {hand}");
            let by_position = mixed
                .validated_cards_left_by_position_for_hand(hand)
                .expect("genuine run")
                .expect("recorded counts");
            assert_eq!(by_position, counts, "hand {hand}");
            for (index, count) in counts.into_iter().enumerate() {
                let position = u8::try_from(index + 1).expect("position fits");
                assert_eq!(
                    mixed.validated_cards_left_at_position_for_hand(hand, position),
                    Some(Some(count)),
                    "hand {hand} position {position}"
                );
                assert_eq!(
                    mixed.validated_cards_left_at_position_for_hand(hand, position),
                    Some(mixed.cards_left_at_position_for_hand(hand, position)),
                    "hand {hand} position {position}"
                );
                let seat = mixed
                    .validated_finisher_for_hand(hand, position)
                    .expect("genuine run")
                    .expect("a finisher");
                assert_eq!(
                    mixed.validated_cards_left_for_hand(hand, seat),
                    Some(Some(count)),
                    "hand {hand} position {position}"
                );
            }
            for position in [0, 5, u8::MAX] {
                assert_eq!(
                    mixed.cards_left_at_position_for_hand(hand, position),
                    None,
                    "hand {hand} position {position}"
                );
                assert_eq!(
                    mixed.validated_cards_left_at_position_for_hand(hand, position),
                    Some(None),
                    "hand {hand} position {position}"
                );
            }
        }
        for hand in [0, 3, u32::MAX] {
            for position in [0, 1, 4, 5] {
                assert_eq!(
                    mixed.cards_left_at_position_for_hand(hand, position),
                    None,
                    "hand {hand} position {position}"
                );
                assert_eq!(
                    mixed.validated_cards_left_at_position_for_hand(hand, position),
                    Some(None),
                    "hand {hand} position {position}"
                );
            }
        }
        for results in [
            vec![mixed.results[0].clone(), bogus.clone()],
            vec![bogus, mixed.results[1].clone()],
        ] {
            let with_bogus = run_with(results, 3);
            for hand in [0, 1, 2, 3] {
                for position in [0, 1, 4, 5] {
                    assert_eq!(
                        with_bogus.cards_left_at_position_for_hand(hand, position),
                        None
                    );
                    assert_eq!(
                        with_bogus.validated_cards_left_at_position_for_hand(hand, position),
                        None,
                        "hand {hand} position {position}"
                    );
                }
            }
        }
        for hand_number in [0, 1, 2, 4, u32::MAX] {
            let inconsistent = run_with(mixed.results.clone(), hand_number);
            for hand in [1, 2] {
                for position in [1, 4] {
                    assert_eq!(
                        inconsistent.cards_left_at_position_for_hand(hand, position),
                        None
                    );
                    assert_eq!(
                        inconsistent.validated_cards_left_at_position_for_hand(hand, position),
                        None,
                        "hand {hand} position {position} of run numbered {hand_number}"
                    );
                }
            }
        }
    }

    #[test]
    fn validated_cards_left_at_position_for_hand_counts_folded_hands_until_the_record_is_replaced()
    {
        // A run that folded real hands names each folded
        // hand's count at every position; if the recorded
        // results are then replaced, the folded history
        // disowns the run and it reports no answer at all.
        let mut entropy = DeterministicEntropy::new(21);
        let mut run = BigTwoRun::new();
        assert_eq!(
            run.validated_cards_left_at_position_for_hand(1, 1),
            Some(None)
        );
        let mut recorded = Vec::new();
        for completed in 1..=2u32 {
            let dealt = run.start_hand(&mut entropy).expect("next hand");
            let (state, cards) = play_hand(&dealt.transition.state, &dealt.transition.cards);
            let result = run.finish_hand(&state, &cards).expect("fold the hand");
            let mut counts = [0u8; SEATS as usize];
            for (index, seat) in result.finish_order.iter().enumerate() {
                counts[index] = result.cards_left[(seat.0 - 1) as usize];
            }
            recorded.push(counts);
            for (index, counts) in recorded.iter().enumerate() {
                let hand = u32::try_from(index + 1).expect("hand fits");
                assert_eq!(counts[0], 0, "hand {hand}");
                for (index, count) in counts.iter().enumerate() {
                    let position = u8::try_from(index + 1).expect("position fits");
                    assert_eq!(
                        run.validated_cards_left_at_position_for_hand(hand, position),
                        Some(Some(*count)),
                        "hand {hand} position {position}"
                    );
                    assert_eq!(
                        run.validated_cards_left_at_position_for_hand(hand, position),
                        Some(run.cards_left_at_position_for_hand(hand, position)),
                        "hand {hand} position {position}"
                    );
                }
            }
            assert_eq!(
                run.validated_cards_left_at_position_for_hand(completed + 1, 1),
                Some(None)
            );
        }
        run.results[0] = HandResult {
            finish_order: vec![Seat(1), Seat(2), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        assert_eq!(run.previous_winner(), None);
        for hand in [1, 2, 3] {
            for position in [1, 4] {
                assert_eq!(
                    run.cards_left_at_position_for_hand(hand, position),
                    None,
                    "hand {hand} position {position}"
                );
                assert_eq!(
                    run.validated_cards_left_at_position_for_hand(hand, position),
                    None,
                    "hand {hand} position {position}"
                );
            }
        }
    }

    #[test]
    fn validated_total_cards_left_for_hand_names_genuine_totals_and_refuses_the_rest() {
        // `total_cards_left_for_hand` reports `None` both for
        // a hand outside the recorded range of a genuine run
        // and for a disowned one, indistinguishable.
        // `validated_total_cards_left_for_hand` must instead
        // name every recorded hand's total of a genuine run
        // exactly — genuine results of either ending
        // included, matching `total_cards_left_for_hand`,
        // with `Some(None)` for a hand outside the recorded
        // range — and refuse a run with a bogus recorded
        // result or numbering that disagrees with the
        // results, matching `completed_hands`.
        let standard = HandResult {
            finish_order: vec![Seat(3), Seat(1), Seat(4), Seat(2)],
            cards_left: [0, 4, 0, 0],
        };
        let stop_on_first_out = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [4, 0, 5, 3],
        };
        let bogus = HandResult {
            finish_order: vec![Seat(1), Seat(1), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        let run_with = |results: Vec<HandResult>, hand_number: u32| BigTwoRun {
            results,
            hand_number,
            three_diamonds_every_hand: false,
            stop_on_first_out: false,
            folded_hands: Vec::new(),
            restored_prefix: None,
        };
        for hand in [0, 1, u32::MAX] {
            assert_eq!(BigTwoRun::new().total_cards_left_for_hand(hand), None);
            assert_eq!(
                BigTwoRun::new().validated_total_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        let mixed = run_with(vec![standard, stop_on_first_out], 3);
        for (hand, total) in [(1, 4u16), (2, 12u16)] {
            // The total is exactly the sum of the strictly
            // validated by-seat and by-position arrays, and of
            // the strictly validated count at every position.
            let by_seat = mixed
                .validated_cards_left_by_seat_for_hand(hand)
                .expect("genuine run")
                .expect("recorded counts");
            let by_position = mixed
                .validated_cards_left_by_position_for_hand(hand)
                .expect("genuine run")
                .expect("recorded counts");
            assert_eq!(
                by_seat.iter().map(|&count| u16::from(count)).sum::<u16>(),
                total,
                "hand {hand}"
            );
            assert_eq!(
                by_position
                    .iter()
                    .map(|&count| u16::from(count))
                    .sum::<u16>(),
                total,
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_total_cards_left_for_hand(hand),
                Some(Some(total)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_total_cards_left_for_hand(hand),
                Some(mixed.total_cards_left_for_hand(hand)),
                "hand {hand}"
            );
        }
        for hand in [0, 3, u32::MAX] {
            assert_eq!(mixed.total_cards_left_for_hand(hand), None, "hand {hand}");
            assert_eq!(
                mixed.validated_total_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        for results in [
            vec![mixed.results[0].clone(), bogus.clone()],
            vec![bogus, mixed.results[1].clone()],
        ] {
            let with_bogus = run_with(results, 3);
            for hand in [0, 1, 2, 3] {
                assert_eq!(with_bogus.total_cards_left_for_hand(hand), None);
                assert_eq!(
                    with_bogus.validated_total_cards_left_for_hand(hand),
                    None,
                    "hand {hand}"
                );
            }
        }
        for hand_number in [0, 1, 2, 4, u32::MAX] {
            let inconsistent = run_with(mixed.results.clone(), hand_number);
            for hand in [1, 2] {
                assert_eq!(inconsistent.total_cards_left_for_hand(hand), None);
                assert_eq!(
                    inconsistent.validated_total_cards_left_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
            }
        }
    }

    #[test]
    fn validated_total_cards_left_for_hand_counts_folded_hands_until_the_record_is_replaced() {
        // A run that folded real hands names each folded
        // hand's total; if the recorded results are then
        // replaced, the folded history disowns the run and
        // it reports no answer at all.
        let mut entropy = DeterministicEntropy::new(21);
        let mut run = BigTwoRun::new();
        assert_eq!(run.validated_total_cards_left_for_hand(1), Some(None));
        let mut recorded = Vec::new();
        for completed in 1..=2u32 {
            let dealt = run.start_hand(&mut entropy).expect("next hand");
            let (state, cards) = play_hand(&dealt.transition.state, &dealt.transition.cards);
            let result = run.finish_hand(&state, &cards).expect("fold the hand");
            recorded.push(
                result
                    .cards_left
                    .iter()
                    .map(|&count| u16::from(count))
                    .sum::<u16>(),
            );
            for (index, total) in recorded.iter().enumerate() {
                let hand = u32::try_from(index + 1).expect("hand fits");
                assert_eq!(
                    run.validated_total_cards_left_for_hand(hand),
                    Some(Some(*total)),
                    "hand {hand}"
                );
                assert_eq!(
                    run.validated_total_cards_left_for_hand(hand),
                    Some(run.total_cards_left_for_hand(hand)),
                    "hand {hand}"
                );
            }
            assert_eq!(
                run.validated_total_cards_left_for_hand(completed + 1),
                Some(None)
            );
        }
        run.results[0] = HandResult {
            finish_order: vec![Seat(1), Seat(2), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        assert_eq!(run.previous_winner(), None);
        for hand in [1, 2, 3] {
            assert_eq!(run.total_cards_left_for_hand(hand), None, "hand {hand}");
            assert_eq!(
                run.validated_total_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
        }
    }

    #[test]
    fn validated_max_cards_left_for_hand_names_genuine_maxima_and_refuses_the_rest() {
        // `max_cards_left_for_hand` reports `None` both for
        // a hand outside the recorded range of a genuine run
        // and for a disowned one, indistinguishable.
        // `validated_max_cards_left_for_hand` must instead
        // name every recorded hand's maximum of a genuine
        // run exactly — genuine results of either ending
        // included, matching `max_cards_left_for_hand`,
        // with `Some(None)` for a hand outside the recorded
        // range — and refuse a run with a bogus recorded
        // result or numbering that disagrees with the
        // results, matching `completed_hands`.
        let standard = HandResult {
            finish_order: vec![Seat(3), Seat(1), Seat(4), Seat(2)],
            cards_left: [0, 4, 0, 0],
        };
        let stop_on_first_out = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [4, 0, 5, 3],
        };
        let bogus = HandResult {
            finish_order: vec![Seat(1), Seat(1), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        let run_with = |results: Vec<HandResult>, hand_number: u32| BigTwoRun {
            results,
            hand_number,
            three_diamonds_every_hand: false,
            stop_on_first_out: false,
            folded_hands: Vec::new(),
            restored_prefix: None,
        };
        for hand in [0, 1, u32::MAX] {
            assert_eq!(BigTwoRun::new().max_cards_left_for_hand(hand), None);
            assert_eq!(
                BigTwoRun::new().validated_max_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        let mixed = run_with(vec![standard, stop_on_first_out], 3);
        for (hand, maximum) in [(1, 4u8), (2, 5u8)] {
            // The maximum is exactly the maximum of the
            // strictly validated by-seat and by-position
            // arrays, and no strictly validated count at any
            // position exceeds it.
            let by_seat = mixed
                .validated_cards_left_by_seat_for_hand(hand)
                .expect("genuine run")
                .expect("recorded counts");
            let by_position = mixed
                .validated_cards_left_by_position_for_hand(hand)
                .expect("genuine run")
                .expect("recorded counts");
            assert_eq!(by_seat.into_iter().max(), Some(maximum), "hand {hand}");
            assert_eq!(by_position.into_iter().max(), Some(maximum), "hand {hand}");
            assert_eq!(
                mixed.validated_max_cards_left_for_hand(hand),
                Some(Some(maximum)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_max_cards_left_for_hand(hand),
                Some(mixed.max_cards_left_for_hand(hand)),
                "hand {hand}"
            );
        }
        for hand in [0, 3, u32::MAX] {
            assert_eq!(mixed.max_cards_left_for_hand(hand), None, "hand {hand}");
            assert_eq!(
                mixed.validated_max_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        for results in [
            vec![mixed.results[0].clone(), bogus.clone()],
            vec![bogus, mixed.results[1].clone()],
        ] {
            let with_bogus = run_with(results, 3);
            for hand in [0, 1, 2, 3] {
                assert_eq!(with_bogus.max_cards_left_for_hand(hand), None);
                assert_eq!(
                    with_bogus.validated_max_cards_left_for_hand(hand),
                    None,
                    "hand {hand}"
                );
            }
        }
        for hand_number in [0, 1, 2, 4, u32::MAX] {
            let inconsistent = run_with(mixed.results.clone(), hand_number);
            for hand in [1, 2] {
                assert_eq!(inconsistent.max_cards_left_for_hand(hand), None);
                assert_eq!(
                    inconsistent.validated_max_cards_left_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
            }
        }
    }

    #[test]
    fn validated_max_cards_left_for_hand_counts_folded_hands_until_the_record_is_replaced() {
        // A run that folded real hands names each folded
        // hand's maximum; if the recorded results are then
        // replaced, the folded history disowns the run and
        // it reports no answer at all.
        let mut entropy = DeterministicEntropy::new(21);
        let mut run = BigTwoRun::new();
        assert_eq!(run.validated_max_cards_left_for_hand(1), Some(None));
        let mut recorded = Vec::new();
        for completed in 1..=2u32 {
            let dealt = run.start_hand(&mut entropy).expect("next hand");
            let (state, cards) = play_hand(&dealt.transition.state, &dealt.transition.cards);
            let result = run.finish_hand(&state, &cards).expect("fold the hand");
            recorded.push(result.cards_left.iter().copied().max().expect("four seats"));
            for (index, maximum) in recorded.iter().enumerate() {
                let hand = u32::try_from(index + 1).expect("hand fits");
                assert_eq!(
                    run.validated_max_cards_left_for_hand(hand),
                    Some(Some(*maximum)),
                    "hand {hand}"
                );
                assert_eq!(
                    run.validated_max_cards_left_for_hand(hand),
                    Some(run.max_cards_left_for_hand(hand)),
                    "hand {hand}"
                );
            }
            assert_eq!(
                run.validated_max_cards_left_for_hand(completed + 1),
                Some(None)
            );
        }
        run.results[0] = HandResult {
            finish_order: vec![Seat(1), Seat(2), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        assert_eq!(run.previous_winner(), None);
        for hand in [1, 2, 3] {
            assert_eq!(run.max_cards_left_for_hand(hand), None, "hand {hand}");
            assert_eq!(
                run.validated_max_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
        }
    }

    #[test]
    fn validated_min_cards_left_for_hand_names_genuine_minima_and_refuses_the_rest() {
        // `min_cards_left_for_hand` reports `None` both for
        // a hand outside the recorded range of a genuine run
        // and for a disowned one, indistinguishable.
        // `validated_min_cards_left_for_hand` must instead
        // name every recorded hand's minimum of a genuine
        // run exactly — genuine results of either ending
        // included, matching `min_cards_left_for_hand`,
        // with `Some(None)` for a hand outside the recorded
        // range — and refuse a run with a bogus recorded
        // result or numbering that disagrees with the
        // results, matching `completed_hands`.
        let standard = HandResult {
            finish_order: vec![Seat(3), Seat(1), Seat(4), Seat(2)],
            cards_left: [0, 4, 0, 0],
        };
        let stop_on_first_out = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [4, 0, 5, 3],
        };
        let bogus = HandResult {
            finish_order: vec![Seat(1), Seat(1), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        let run_with = |results: Vec<HandResult>, hand_number: u32| BigTwoRun {
            results,
            hand_number,
            three_diamonds_every_hand: false,
            stop_on_first_out: false,
            folded_hands: Vec::new(),
            restored_prefix: None,
        };
        for hand in [0, 1, u32::MAX] {
            assert_eq!(BigTwoRun::new().min_cards_left_for_hand(hand), None);
            assert_eq!(
                BigTwoRun::new().validated_min_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        let mixed = run_with(vec![standard, stop_on_first_out], 3);
        for (hand, minimum) in [(1, 0u8), (2, 0u8)] {
            // The minimum is exactly the minimum of the
            // strictly validated by-seat and by-position
            // arrays: the winner went out, so it is 0 under
            // either ending even though the other seats
            // still hold cards.
            let by_seat = mixed
                .validated_cards_left_by_seat_for_hand(hand)
                .expect("genuine run")
                .expect("recorded counts");
            let by_position = mixed
                .validated_cards_left_by_position_for_hand(hand)
                .expect("genuine run")
                .expect("recorded counts");
            assert_eq!(by_seat.into_iter().min(), Some(minimum), "hand {hand}");
            assert_eq!(by_position.into_iter().min(), Some(minimum), "hand {hand}");
            assert_eq!(
                mixed.validated_min_cards_left_for_hand(hand),
                Some(Some(minimum)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_min_cards_left_for_hand(hand),
                Some(mixed.min_cards_left_for_hand(hand)),
                "hand {hand}"
            );
        }
        for hand in [0, 3, u32::MAX] {
            assert_eq!(mixed.min_cards_left_for_hand(hand), None, "hand {hand}");
            assert_eq!(
                mixed.validated_min_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        for results in [
            vec![mixed.results[0].clone(), bogus.clone()],
            vec![bogus, mixed.results[1].clone()],
        ] {
            let with_bogus = run_with(results, 3);
            for hand in [0, 1, 2, 3] {
                assert_eq!(with_bogus.min_cards_left_for_hand(hand), None);
                assert_eq!(
                    with_bogus.validated_min_cards_left_for_hand(hand),
                    None,
                    "hand {hand}"
                );
            }
        }
        for hand_number in [0, 1, 2, 4, u32::MAX] {
            let inconsistent = run_with(mixed.results.clone(), hand_number);
            for hand in [1, 2] {
                assert_eq!(inconsistent.min_cards_left_for_hand(hand), None);
                assert_eq!(
                    inconsistent.validated_min_cards_left_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
            }
        }
    }

    #[test]
    fn validated_min_cards_left_for_hand_counts_folded_hands_until_the_record_is_replaced() {
        // A run that folded real hands names each folded
        // hand's minimum; if the recorded results are then
        // replaced, the folded history disowns the run and
        // it reports no answer at all.
        let mut entropy = DeterministicEntropy::new(21);
        let mut run = BigTwoRun::new();
        assert_eq!(run.validated_min_cards_left_for_hand(1), Some(None));
        let mut recorded = Vec::new();
        for completed in 1..=2u32 {
            let dealt = run.start_hand(&mut entropy).expect("next hand");
            let (state, cards) = play_hand(&dealt.transition.state, &dealt.transition.cards);
            let result = run.finish_hand(&state, &cards).expect("fold the hand");
            recorded.push(result.cards_left.iter().copied().min().expect("four seats"));
            for (index, minimum) in recorded.iter().enumerate() {
                let hand = u32::try_from(index + 1).expect("hand fits");
                assert_eq!(
                    run.validated_min_cards_left_for_hand(hand),
                    Some(Some(*minimum)),
                    "hand {hand}"
                );
                assert_eq!(
                    run.validated_min_cards_left_for_hand(hand),
                    Some(run.min_cards_left_for_hand(hand)),
                    "hand {hand}"
                );
            }
            assert_eq!(
                run.validated_min_cards_left_for_hand(completed + 1),
                Some(None)
            );
        }
        run.results[0] = HandResult {
            finish_order: vec![Seat(1), Seat(2), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        assert_eq!(run.previous_winner(), None);
        for hand in [1, 2, 3] {
            assert_eq!(run.min_cards_left_for_hand(hand), None, "hand {hand}");
            assert_eq!(
                run.validated_min_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
        }
    }

    #[test]
    fn validated_range_cards_left_for_hand_names_genuine_ranges_and_refuses_the_rest() {
        // `range_cards_left_for_hand` reports `None` both for
        // a hand outside the recorded range of a genuine run
        // and for a disowned one, indistinguishable.
        // `validated_range_cards_left_for_hand` must instead
        // name every recorded hand's range of a genuine
        // run exactly — genuine results of either ending
        // included, matching `range_cards_left_for_hand`,
        // with `Some(None)` for a hand outside the recorded
        // range — and refuse a run with a bogus recorded
        // result or numbering that disagrees with the
        // results, matching `completed_hands`.
        let standard = HandResult {
            finish_order: vec![Seat(3), Seat(1), Seat(4), Seat(2)],
            cards_left: [0, 4, 0, 0],
        };
        let stop_on_first_out = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [4, 0, 5, 3],
        };
        let bogus = HandResult {
            finish_order: vec![Seat(1), Seat(1), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        let run_with = |results: Vec<HandResult>, hand_number: u32| BigTwoRun {
            results,
            hand_number,
            three_diamonds_every_hand: false,
            stop_on_first_out: false,
            folded_hands: Vec::new(),
            restored_prefix: None,
        };
        for hand in [0, 1, u32::MAX] {
            assert_eq!(BigTwoRun::new().range_cards_left_for_hand(hand), None);
            assert_eq!(
                BigTwoRun::new().validated_range_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        let mixed = run_with(vec![standard, stop_on_first_out], 3);
        for (hand, range) in [(1, 4u8), (2, 5u8)] {
            // The range is exactly the spread of the
            // strictly validated by-seat and by-position
            // arrays, and the validated maximum minus the
            // validated minimum: the winner went out, so
            // the minimum is 0 and the range is the maximum
            // under either ending.
            let by_seat = mixed
                .validated_cards_left_by_seat_for_hand(hand)
                .expect("genuine run")
                .expect("recorded counts");
            let by_position = mixed
                .validated_cards_left_by_position_for_hand(hand)
                .expect("genuine run")
                .expect("recorded counts");
            assert_eq!(
                by_seat.into_iter().max().expect("four seats")
                    - by_seat.into_iter().min().expect("four seats"),
                range,
                "hand {hand}"
            );
            assert_eq!(
                by_position.into_iter().max().expect("four seats")
                    - by_position.into_iter().min().expect("four seats"),
                range,
                "hand {hand}"
            );
            assert_eq!(
                mixed
                    .validated_max_cards_left_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded maximum")
                    - mixed
                        .validated_min_cards_left_for_hand(hand)
                        .expect("genuine run")
                        .expect("recorded minimum"),
                range,
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_range_cards_left_for_hand(hand),
                Some(Some(range)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_range_cards_left_for_hand(hand),
                Some(mixed.range_cards_left_for_hand(hand)),
                "hand {hand}"
            );
        }
        for hand in [0, 3, u32::MAX] {
            assert_eq!(mixed.range_cards_left_for_hand(hand), None, "hand {hand}");
            assert_eq!(
                mixed.validated_range_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        for results in [
            vec![mixed.results[0].clone(), bogus.clone()],
            vec![bogus, mixed.results[1].clone()],
        ] {
            let with_bogus = run_with(results, 3);
            for hand in [0, 1, 2, 3] {
                assert_eq!(with_bogus.range_cards_left_for_hand(hand), None);
                assert_eq!(
                    with_bogus.validated_range_cards_left_for_hand(hand),
                    None,
                    "hand {hand}"
                );
            }
        }
        for hand_number in [0, 1, 2, 4, u32::MAX] {
            let inconsistent = run_with(mixed.results.clone(), hand_number);
            for hand in [1, 2] {
                assert_eq!(inconsistent.range_cards_left_for_hand(hand), None);
                assert_eq!(
                    inconsistent.validated_range_cards_left_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
            }
        }
    }

    #[test]
    fn validated_range_cards_left_for_hand_counts_folded_hands_until_the_record_is_replaced() {
        // A run that folded real hands names each folded
        // hand's range; if the recorded results are then
        // replaced, the folded history disowns the run and
        // it reports no answer at all.
        let mut entropy = DeterministicEntropy::new(21);
        let mut run = BigTwoRun::new();
        assert_eq!(run.validated_range_cards_left_for_hand(1), Some(None));
        let mut recorded = Vec::new();
        for completed in 1..=2u32 {
            let dealt = run.start_hand(&mut entropy).expect("next hand");
            let (state, cards) = play_hand(&dealt.transition.state, &dealt.transition.cards);
            let result = run.finish_hand(&state, &cards).expect("fold the hand");
            recorded.push(
                result.cards_left.iter().copied().max().expect("four seats")
                    - result.cards_left.iter().copied().min().expect("four seats"),
            );
            for (index, range) in recorded.iter().enumerate() {
                let hand = u32::try_from(index + 1).expect("hand fits");
                assert_eq!(
                    run.validated_range_cards_left_for_hand(hand),
                    Some(Some(*range)),
                    "hand {hand}"
                );
                assert_eq!(
                    run.validated_range_cards_left_for_hand(hand),
                    Some(run.range_cards_left_for_hand(hand)),
                    "hand {hand}"
                );
            }
            assert_eq!(
                run.validated_range_cards_left_for_hand(completed + 1),
                Some(None)
            );
        }
        run.results[0] = HandResult {
            finish_order: vec![Seat(1), Seat(2), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        assert_eq!(run.previous_winner(), None);
        for hand in [1, 2, 3] {
            assert_eq!(run.range_cards_left_for_hand(hand), None, "hand {hand}");
            assert_eq!(
                run.validated_range_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
        }
    }

    #[test]
    fn validated_seats_with_cards_left_for_hand_names_genuine_counts_and_refuses_the_rest() {
        // `seats_with_cards_left_for_hand` reports `None`
        // both for a hand outside the recorded range of a
        // genuine run and for a disowned one,
        // indistinguishable.
        // `validated_seats_with_cards_left_for_hand` must
        // instead name every recorded hand's count of a
        // genuine run exactly — genuine results of either
        // ending included, matching
        // `seats_with_cards_left_for_hand`, with
        // `Some(None)` for a hand outside the recorded
        // range — and refuse a run with a bogus recorded
        // result or numbering that disagrees with the
        // results, matching `completed_hands`.
        let standard = HandResult {
            finish_order: vec![Seat(3), Seat(1), Seat(4), Seat(2)],
            cards_left: [0, 4, 0, 0],
        };
        let stop_on_first_out = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [4, 0, 5, 3],
        };
        let bogus = HandResult {
            finish_order: vec![Seat(1), Seat(1), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        let run_with = |results: Vec<HandResult>, hand_number: u32| BigTwoRun {
            results,
            hand_number,
            three_diamonds_every_hand: false,
            stop_on_first_out: false,
            folded_hands: Vec::new(),
            restored_prefix: None,
        };
        for hand in [0, 1, u32::MAX] {
            assert_eq!(BigTwoRun::new().seats_with_cards_left_for_hand(hand), None);
            assert_eq!(
                BigTwoRun::new().validated_seats_with_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        let mixed = run_with(vec![standard, stop_on_first_out], 3);
        // Exactly one seat still holds cards under the
        // standard ending, and every seat but the winner
        // does under stop-on-first-out.
        for (hand, count) in [(1, 1u8), (2, 3u8)] {
            // The count is exactly the number of nonzero
            // entries of the strictly validated by-seat and
            // by-position arrays.
            let by_seat = mixed
                .validated_cards_left_by_seat_for_hand(hand)
                .expect("genuine run")
                .expect("recorded counts");
            let by_position = mixed
                .validated_cards_left_by_position_for_hand(hand)
                .expect("genuine run")
                .expect("recorded counts");
            assert_eq!(
                u8::try_from(by_seat.into_iter().filter(|&left| left > 0).count())
                    .expect("four seats"),
                count,
                "hand {hand}"
            );
            assert_eq!(
                u8::try_from(by_position.into_iter().filter(|&left| left > 0).count())
                    .expect("four seats"),
                count,
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_seats_with_cards_left_for_hand(hand),
                Some(Some(count)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_seats_with_cards_left_for_hand(hand),
                Some(mixed.seats_with_cards_left_for_hand(hand)),
                "hand {hand}"
            );
        }
        for hand in [0, 3, u32::MAX] {
            assert_eq!(
                mixed.seats_with_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_seats_with_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        for results in [
            vec![mixed.results[0].clone(), bogus.clone()],
            vec![bogus, mixed.results[1].clone()],
        ] {
            let with_bogus = run_with(results, 3);
            for hand in [0, 1, 2, 3] {
                assert_eq!(with_bogus.seats_with_cards_left_for_hand(hand), None);
                assert_eq!(
                    with_bogus.validated_seats_with_cards_left_for_hand(hand),
                    None,
                    "hand {hand}"
                );
            }
        }
        for hand_number in [0, 1, 2, 4, u32::MAX] {
            let inconsistent = run_with(mixed.results.clone(), hand_number);
            for hand in [1, 2] {
                assert_eq!(inconsistent.seats_with_cards_left_for_hand(hand), None);
                assert_eq!(
                    inconsistent.validated_seats_with_cards_left_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
            }
        }
    }

    #[test]
    fn validated_seats_with_cards_left_for_hand_counts_folded_hands_until_the_record_is_replaced() {
        // A run that folded real hands names each folded
        // hand's count; if the recorded results are then
        // replaced, the folded history disowns the run and
        // it reports no answer at all.
        let mut entropy = DeterministicEntropy::new(21);
        let mut run = BigTwoRun::new();
        assert_eq!(run.validated_seats_with_cards_left_for_hand(1), Some(None));
        let mut recorded = Vec::new();
        for completed in 1..=2u32 {
            let dealt = run.start_hand(&mut entropy).expect("next hand");
            let (state, cards) = play_hand(&dealt.transition.state, &dealt.transition.cards);
            let result = run.finish_hand(&state, &cards).expect("fold the hand");
            recorded.push(
                u8::try_from(result.cards_left.iter().filter(|&&left| left > 0).count())
                    .expect("four seats"),
            );
            for (index, count) in recorded.iter().enumerate() {
                let hand = u32::try_from(index + 1).expect("hand fits");
                assert_eq!(
                    run.validated_seats_with_cards_left_for_hand(hand),
                    Some(Some(*count)),
                    "hand {hand}"
                );
                assert_eq!(
                    run.validated_seats_with_cards_left_for_hand(hand),
                    Some(run.seats_with_cards_left_for_hand(hand)),
                    "hand {hand}"
                );
            }
            assert_eq!(
                run.validated_seats_with_cards_left_for_hand(completed + 1),
                Some(None)
            );
        }
        run.results[0] = HandResult {
            finish_order: vec![Seat(1), Seat(2), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        assert_eq!(run.previous_winner(), None);
        for hand in [1, 2, 3] {
            assert_eq!(
                run.seats_with_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
            assert_eq!(
                run.validated_seats_with_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
        }
    }

    #[test]
    fn validated_seats_with_no_cards_left_for_hand_names_genuine_counts_and_refuses_the_rest() {
        // `seats_with_no_cards_left_for_hand` reports `None`
        // both for a hand outside the recorded range of a
        // genuine run and for a disowned one,
        // indistinguishable.
        // `validated_seats_with_no_cards_left_for_hand` must
        // instead name every recorded hand's count of a
        // genuine run exactly — genuine results of either
        // ending included, matching
        // `seats_with_no_cards_left_for_hand`, with
        // `Some(None)` for a hand outside the recorded
        // range — and refuse a run with a bogus recorded
        // result or numbering that disagrees with the
        // results, matching `completed_hands`.
        let standard = HandResult {
            finish_order: vec![Seat(3), Seat(1), Seat(4), Seat(2)],
            cards_left: [0, 4, 0, 0],
        };
        let stop_on_first_out = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [4, 0, 5, 3],
        };
        let bogus = HandResult {
            finish_order: vec![Seat(1), Seat(1), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        let run_with = |results: Vec<HandResult>, hand_number: u32| BigTwoRun {
            results,
            hand_number,
            three_diamonds_every_hand: false,
            stop_on_first_out: false,
            folded_hands: Vec::new(),
            restored_prefix: None,
        };
        for hand in [0, 1, u32::MAX] {
            assert_eq!(
                BigTwoRun::new().seats_with_no_cards_left_for_hand(hand),
                None
            );
            assert_eq!(
                BigTwoRun::new().validated_seats_with_no_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        let mixed = run_with(vec![standard, stop_on_first_out], 3);
        // Every seat but the last went out under the
        // standard ending, and only the winner did under
        // stop-on-first-out.
        for (hand, count) in [(1, 3u8), (2, 1u8)] {
            // The count is exactly the number of zero
            // entries of the strictly validated by-seat and
            // by-position arrays, and it complements the
            // seats-with-cards-left count to every seat.
            let by_seat = mixed
                .validated_cards_left_by_seat_for_hand(hand)
                .expect("genuine run")
                .expect("recorded counts");
            let by_position = mixed
                .validated_cards_left_by_position_for_hand(hand)
                .expect("genuine run")
                .expect("recorded counts");
            assert_eq!(
                u8::try_from(by_seat.into_iter().filter(|&left| left == 0).count())
                    .expect("four seats"),
                count,
                "hand {hand}"
            );
            assert_eq!(
                u8::try_from(by_position.into_iter().filter(|&left| left == 0).count())
                    .expect("four seats"),
                count,
                "hand {hand}"
            );
            assert_eq!(
                mixed
                    .validated_seats_with_cards_left_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded count")
                    + count,
                SEATS,
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_seats_with_no_cards_left_for_hand(hand),
                Some(Some(count)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_seats_with_no_cards_left_for_hand(hand),
                Some(mixed.seats_with_no_cards_left_for_hand(hand)),
                "hand {hand}"
            );
        }
        for hand in [0, 3, u32::MAX] {
            assert_eq!(
                mixed.seats_with_no_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_seats_with_no_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        for results in [
            vec![mixed.results[0].clone(), bogus.clone()],
            vec![bogus, mixed.results[1].clone()],
        ] {
            let with_bogus = run_with(results, 3);
            for hand in [0, 1, 2, 3] {
                assert_eq!(with_bogus.seats_with_no_cards_left_for_hand(hand), None);
                assert_eq!(
                    with_bogus.validated_seats_with_no_cards_left_for_hand(hand),
                    None,
                    "hand {hand}"
                );
            }
        }
        for hand_number in [0, 1, 2, 4, u32::MAX] {
            let inconsistent = run_with(mixed.results.clone(), hand_number);
            for hand in [1, 2] {
                assert_eq!(inconsistent.seats_with_no_cards_left_for_hand(hand), None);
                assert_eq!(
                    inconsistent.validated_seats_with_no_cards_left_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
            }
        }
    }

    #[test]
    fn validated_seats_with_no_cards_left_for_hand_counts_folded_hands_until_the_record_is_replaced()
     {
        // A run that folded real hands names each folded
        // hand's count; if the recorded results are then
        // replaced, the folded history disowns the run and
        // it reports no answer at all.
        let mut entropy = DeterministicEntropy::new(21);
        let mut run = BigTwoRun::new();
        assert_eq!(
            run.validated_seats_with_no_cards_left_for_hand(1),
            Some(None)
        );
        let mut recorded = Vec::new();
        for completed in 1..=2u32 {
            let dealt = run.start_hand(&mut entropy).expect("next hand");
            let (state, cards) = play_hand(&dealt.transition.state, &dealt.transition.cards);
            let result = run.finish_hand(&state, &cards).expect("fold the hand");
            recorded.push(
                u8::try_from(result.cards_left.iter().filter(|&&left| left == 0).count())
                    .expect("four seats"),
            );
            for (index, count) in recorded.iter().enumerate() {
                let hand = u32::try_from(index + 1).expect("hand fits");
                assert_eq!(
                    run.validated_seats_with_no_cards_left_for_hand(hand),
                    Some(Some(*count)),
                    "hand {hand}"
                );
                assert_eq!(
                    run.validated_seats_with_no_cards_left_for_hand(hand),
                    Some(run.seats_with_no_cards_left_for_hand(hand)),
                    "hand {hand}"
                );
            }
            assert_eq!(
                run.validated_seats_with_no_cards_left_for_hand(completed + 1),
                Some(None)
            );
        }
        run.results[0] = HandResult {
            finish_order: vec![Seat(1), Seat(2), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        assert_eq!(run.previous_winner(), None);
        for hand in [1, 2, 3] {
            assert_eq!(
                run.seats_with_no_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
            assert_eq!(
                run.validated_seats_with_no_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
        }
    }

    #[test]
    fn validated_seats_with_max_cards_left_for_hand_names_genuine_counts_and_refuses_the_rest() {
        // `seats_with_max_cards_left_for_hand` reports `None`
        // both for a hand outside the recorded range of a
        // genuine run and for a disowned one,
        // indistinguishable.
        // `validated_seats_with_max_cards_left_for_hand`
        // must instead name every recorded hand's count of
        // a genuine run exactly — genuine results of either
        // ending included, matching
        // `seats_with_max_cards_left_for_hand`, with
        // `Some(None)` for a hand outside the recorded
        // range — and refuse a run with a bogus recorded
        // result or numbering that disagrees with the
        // results, matching `completed_hands`.
        let standard = HandResult {
            finish_order: vec![Seat(3), Seat(1), Seat(4), Seat(2)],
            cards_left: [0, 4, 0, 0],
        };
        // Two seats tie for the most cards left.
        let stop_on_first_out_tied = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [5, 0, 5, 3],
        };
        let stop_on_first_out_unique = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [4, 0, 5, 3],
        };
        let bogus = HandResult {
            finish_order: vec![Seat(1), Seat(1), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        let run_with = |results: Vec<HandResult>, hand_number: u32| BigTwoRun {
            results,
            hand_number,
            three_diamonds_every_hand: false,
            stop_on_first_out: false,
            folded_hands: Vec::new(),
            restored_prefix: None,
        };
        for hand in [0, 1, u32::MAX] {
            assert_eq!(
                BigTwoRun::new().seats_with_max_cards_left_for_hand(hand),
                None
            );
            assert_eq!(
                BigTwoRun::new().validated_seats_with_max_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        let mixed = run_with(
            vec![standard, stop_on_first_out_tied, stop_on_first_out_unique],
            4,
        );
        // Only the last seat still holds cards under the
        // standard ending; under stop-on-first-out the
        // seats still holding cards can tie for the most.
        for (hand, count) in [(1, 1u8), (2, 2u8), (3, 1u8)] {
            // The count is exactly the number of entries of
            // the strictly validated by-seat and by-position
            // arrays equal to the strictly validated maximum.
            let maximum = mixed
                .validated_max_cards_left_for_hand(hand)
                .expect("genuine run")
                .expect("recorded maximum");
            for counts in [
                mixed
                    .validated_cards_left_by_seat_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded counts"),
                mixed
                    .validated_cards_left_by_position_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded counts"),
            ] {
                assert_eq!(
                    u8::try_from(counts.into_iter().filter(|&left| left == maximum).count())
                        .expect("four seats"),
                    count,
                    "hand {hand}"
                );
            }
            assert_eq!(
                mixed.validated_seats_with_max_cards_left_for_hand(hand),
                Some(Some(count)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_seats_with_max_cards_left_for_hand(hand),
                Some(mixed.seats_with_max_cards_left_for_hand(hand)),
                "hand {hand}"
            );
        }
        for hand in [0, 4, u32::MAX] {
            assert_eq!(
                mixed.seats_with_max_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_seats_with_max_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        for results in [
            vec![mixed.results[0].clone(), bogus.clone()],
            vec![bogus, mixed.results[1].clone()],
        ] {
            let with_bogus = run_with(results, 3);
            for hand in [0, 1, 2, 3] {
                assert_eq!(with_bogus.seats_with_max_cards_left_for_hand(hand), None);
                assert_eq!(
                    with_bogus.validated_seats_with_max_cards_left_for_hand(hand),
                    None,
                    "hand {hand}"
                );
            }
        }
        for hand_number in [0, 1, 2, 3, 5, u32::MAX] {
            let inconsistent = run_with(mixed.results.clone(), hand_number);
            for hand in [1, 2, 3] {
                assert_eq!(inconsistent.seats_with_max_cards_left_for_hand(hand), None);
                assert_eq!(
                    inconsistent.validated_seats_with_max_cards_left_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
            }
        }
    }

    #[test]
    fn validated_seats_with_max_cards_left_for_hand_counts_folded_hands_until_the_record_is_replaced()
     {
        // A run that folded real hands names each folded
        // hand's count; if the recorded results are then
        // replaced, the folded history disowns the run and
        // it reports no answer at all.
        let mut entropy = DeterministicEntropy::new(21);
        let mut run = BigTwoRun::new();
        assert_eq!(
            run.validated_seats_with_max_cards_left_for_hand(1),
            Some(None)
        );
        let mut recorded = Vec::new();
        for completed in 1..=2u32 {
            let dealt = run.start_hand(&mut entropy).expect("next hand");
            let (state, cards) = play_hand(&dealt.transition.state, &dealt.transition.cards);
            let result = run.finish_hand(&state, &cards).expect("fold the hand");
            let maximum = result.cards_left.into_iter().max().expect("four seats");
            recorded.push(
                u8::try_from(
                    result
                        .cards_left
                        .into_iter()
                        .filter(|&left| left == maximum)
                        .count(),
                )
                .expect("four seats"),
            );
            for (index, count) in recorded.iter().enumerate() {
                let hand = u32::try_from(index + 1).expect("hand fits");
                assert_eq!(
                    run.validated_seats_with_max_cards_left_for_hand(hand),
                    Some(Some(*count)),
                    "hand {hand}"
                );
                assert_eq!(
                    run.validated_seats_with_max_cards_left_for_hand(hand),
                    Some(run.seats_with_max_cards_left_for_hand(hand)),
                    "hand {hand}"
                );
            }
            assert_eq!(
                run.validated_seats_with_max_cards_left_for_hand(completed + 1),
                Some(None)
            );
        }
        run.results[0] = HandResult {
            finish_order: vec![Seat(1), Seat(2), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        assert_eq!(run.previous_winner(), None);
        for hand in [1, 2, 3] {
            assert_eq!(
                run.seats_with_max_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
            assert_eq!(
                run.validated_seats_with_max_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
        }
    }

    #[test]
    fn validated_seats_with_min_cards_left_for_hand_names_genuine_counts_and_refuses_the_rest() {
        // `seats_with_min_cards_left_for_hand` reports `None`
        // both for a hand outside the recorded range of a
        // genuine run and for a disowned one,
        // indistinguishable.
        // `validated_seats_with_min_cards_left_for_hand`
        // must instead name every recorded hand's count of
        // a genuine run exactly — genuine results of either
        // ending included, matching
        // `seats_with_min_cards_left_for_hand`, with
        // `Some(None)` for a hand outside the recorded
        // range — and refuse a run with a bogus recorded
        // result or numbering that disagrees with the
        // results, matching `completed_hands`.
        let standard = HandResult {
            finish_order: vec![Seat(3), Seat(1), Seat(4), Seat(2)],
            cards_left: [0, 4, 0, 0],
        };
        // Only the winner went out under stop-on-first-out,
        // so exactly one seat holds the fewest (zero) cards.
        let stop_on_first_out_tied = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [5, 0, 5, 3],
        };
        let stop_on_first_out_unique = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [4, 0, 5, 3],
        };
        let bogus = HandResult {
            finish_order: vec![Seat(1), Seat(1), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        let run_with = |results: Vec<HandResult>, hand_number: u32| BigTwoRun {
            results,
            hand_number,
            three_diamonds_every_hand: false,
            stop_on_first_out: false,
            folded_hands: Vec::new(),
            restored_prefix: None,
        };
        for hand in [0, 1, u32::MAX] {
            assert_eq!(
                BigTwoRun::new().seats_with_min_cards_left_for_hand(hand),
                None
            );
            assert_eq!(
                BigTwoRun::new().validated_seats_with_min_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        let mixed = run_with(
            vec![standard, stop_on_first_out_tied, stop_on_first_out_unique],
            4,
        );
        // Every seat but the last went out under the
        // standard ending; under stop-on-first-out only
        // the winner did, so the minimum count is exactly
        // the strictly validated no-cards-left count.
        for (hand, count) in [(1, 3u8), (2, 1u8), (3, 1u8)] {
            assert_eq!(
                mixed.validated_seats_with_no_cards_left_for_hand(hand),
                Some(Some(count)),
                "hand {hand}"
            );
            // The count is exactly the number of entries of
            // the strictly validated by-seat and by-position
            // arrays equal to the strictly validated minimum.
            let minimum = mixed
                .validated_min_cards_left_for_hand(hand)
                .expect("genuine run")
                .expect("recorded minimum");
            for counts in [
                mixed
                    .validated_cards_left_by_seat_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded counts"),
                mixed
                    .validated_cards_left_by_position_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded counts"),
            ] {
                assert_eq!(
                    u8::try_from(counts.into_iter().filter(|&left| left == minimum).count())
                        .expect("four seats"),
                    count,
                    "hand {hand}"
                );
            }
            assert_eq!(
                mixed.validated_seats_with_min_cards_left_for_hand(hand),
                Some(Some(count)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_seats_with_min_cards_left_for_hand(hand),
                Some(mixed.seats_with_min_cards_left_for_hand(hand)),
                "hand {hand}"
            );
        }
        for hand in [0, 4, u32::MAX] {
            assert_eq!(
                mixed.seats_with_min_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_seats_with_min_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        for results in [
            vec![mixed.results[0].clone(), bogus.clone()],
            vec![bogus, mixed.results[1].clone()],
        ] {
            let with_bogus = run_with(results, 3);
            for hand in [0, 1, 2, 3] {
                assert_eq!(with_bogus.seats_with_min_cards_left_for_hand(hand), None);
                assert_eq!(
                    with_bogus.validated_seats_with_min_cards_left_for_hand(hand),
                    None,
                    "hand {hand}"
                );
            }
        }
        for hand_number in [0, 1, 2, 3, 5, u32::MAX] {
            let inconsistent = run_with(mixed.results.clone(), hand_number);
            for hand in [1, 2, 3] {
                assert_eq!(inconsistent.seats_with_min_cards_left_for_hand(hand), None);
                assert_eq!(
                    inconsistent.validated_seats_with_min_cards_left_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
            }
        }
    }

    #[test]
    fn validated_seats_with_min_cards_left_for_hand_counts_folded_hands_until_the_record_is_replaced()
     {
        // A run that folded real hands names each folded
        // hand's count; if the recorded results are then
        // replaced, the folded history disowns the run and
        // it reports no answer at all.
        let mut entropy = DeterministicEntropy::new(21);
        let mut run = BigTwoRun::new();
        assert_eq!(
            run.validated_seats_with_min_cards_left_for_hand(1),
            Some(None)
        );
        let mut recorded = Vec::new();
        for completed in 1..=2u32 {
            let dealt = run.start_hand(&mut entropy).expect("next hand");
            let (state, cards) = play_hand(&dealt.transition.state, &dealt.transition.cards);
            let result = run.finish_hand(&state, &cards).expect("fold the hand");
            let minimum = result.cards_left.into_iter().min().expect("four seats");
            recorded.push(
                u8::try_from(
                    result
                        .cards_left
                        .into_iter()
                        .filter(|&left| left == minimum)
                        .count(),
                )
                .expect("four seats"),
            );
            for (index, count) in recorded.iter().enumerate() {
                let hand = u32::try_from(index + 1).expect("hand fits");
                assert_eq!(
                    run.validated_seats_with_min_cards_left_for_hand(hand),
                    Some(Some(*count)),
                    "hand {hand}"
                );
                assert_eq!(
                    run.validated_seats_with_min_cards_left_for_hand(hand),
                    Some(run.seats_with_min_cards_left_for_hand(hand)),
                    "hand {hand}"
                );
            }
            assert_eq!(
                run.validated_seats_with_min_cards_left_for_hand(completed + 1),
                Some(None)
            );
        }
        run.results[0] = HandResult {
            finish_order: vec![Seat(1), Seat(2), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        assert_eq!(run.previous_winner(), None);
        for hand in [1, 2, 3] {
            assert_eq!(
                run.seats_with_min_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
            assert_eq!(
                run.validated_seats_with_min_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
        }
    }

    #[test]
    fn validated_distinct_cards_left_for_hand_names_genuine_counts_and_refuses_the_rest() {
        // `distinct_cards_left_for_hand` reports `None`
        // both for a hand outside the recorded range of a
        // genuine run and for a disowned one,
        // indistinguishable.
        // `validated_distinct_cards_left_for_hand` must
        // instead name every recorded hand's distinct-value
        // count of a genuine run exactly — genuine results
        // of either ending included, matching
        // `distinct_cards_left_for_hand`, with `Some(None)`
        // for a hand outside the recorded range — and refuse
        // a run with a bogus recorded result or numbering
        // that disagrees with the results, matching
        // `completed_hands`.
        let standard = HandResult {
            finish_order: vec![Seat(3), Seat(1), Seat(4), Seat(2)],
            cards_left: [0, 4, 0, 0],
        };
        // Two seats tie under stop-on-first-out, so three
        // distinct values remain.
        let stop_on_first_out_tied = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [5, 0, 5, 3],
        };
        let stop_on_first_out_unique = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [4, 0, 5, 3],
        };
        let bogus = HandResult {
            finish_order: vec![Seat(1), Seat(1), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        let run_with = |results: Vec<HandResult>, hand_number: u32| BigTwoRun {
            results,
            hand_number,
            three_diamonds_every_hand: false,
            stop_on_first_out: false,
            folded_hands: Vec::new(),
            restored_prefix: None,
        };
        for hand in [0, 1, u32::MAX] {
            assert_eq!(BigTwoRun::new().distinct_cards_left_for_hand(hand), None);
            assert_eq!(
                BigTwoRun::new().validated_distinct_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        let mixed = run_with(
            vec![standard, stop_on_first_out_tied, stop_on_first_out_unique],
            4,
        );
        // Exactly two distinct values under the standard
        // ending; a tie and all-different counts under
        // stop-on-first-out.
        for (hand, count) in [(1, 2u8), (2, 3u8), (3, 4u8)] {
            // The count is exactly the number of distinct
            // entries of the strictly validated by-seat and
            // by-position arrays.
            for counts in [
                mixed
                    .validated_cards_left_by_seat_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded counts"),
                mixed
                    .validated_cards_left_by_position_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded counts"),
            ] {
                let mut distinct = counts.to_vec();
                distinct.sort_unstable();
                distinct.dedup();
                assert_eq!(
                    u8::try_from(distinct.len()).expect("four seats"),
                    count,
                    "hand {hand}"
                );
            }
            assert_eq!(
                mixed.validated_distinct_cards_left_for_hand(hand),
                Some(Some(count)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_distinct_cards_left_for_hand(hand),
                Some(mixed.distinct_cards_left_for_hand(hand)),
                "hand {hand}"
            );
        }
        for hand in [0, 4, u32::MAX] {
            assert_eq!(
                mixed.distinct_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_distinct_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        for results in [
            vec![mixed.results[0].clone(), bogus.clone()],
            vec![bogus, mixed.results[1].clone()],
        ] {
            let with_bogus = run_with(results, 3);
            for hand in [0, 1, 2, 3] {
                assert_eq!(with_bogus.distinct_cards_left_for_hand(hand), None);
                assert_eq!(
                    with_bogus.validated_distinct_cards_left_for_hand(hand),
                    None,
                    "hand {hand}"
                );
            }
        }
        for hand_number in [0, 1, 2, 3, 5, u32::MAX] {
            let inconsistent = run_with(mixed.results.clone(), hand_number);
            for hand in [1, 2, 3] {
                assert_eq!(inconsistent.distinct_cards_left_for_hand(hand), None);
                assert_eq!(
                    inconsistent.validated_distinct_cards_left_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
            }
        }
    }

    #[test]
    fn validated_distinct_cards_left_for_hand_counts_folded_hands_until_the_record_is_replaced() {
        // A run that folded real hands names each folded
        // hand's count; if the recorded results are then
        // replaced, the folded history disowns the run and
        // it reports no answer at all.
        let mut entropy = DeterministicEntropy::new(21);
        let mut run = BigTwoRun::new();
        assert_eq!(run.validated_distinct_cards_left_for_hand(1), Some(None));
        let mut recorded = Vec::new();
        for completed in 1..=2u32 {
            let dealt = run.start_hand(&mut entropy).expect("next hand");
            let (state, cards) = play_hand(&dealt.transition.state, &dealt.transition.cards);
            let result = run.finish_hand(&state, &cards).expect("fold the hand");
            let mut distinct = result.cards_left.to_vec();
            distinct.sort_unstable();
            distinct.dedup();
            recorded.push(u8::try_from(distinct.len()).expect("four seats"));
            for (index, count) in recorded.iter().enumerate() {
                let hand = u32::try_from(index + 1).expect("hand fits");
                assert_eq!(
                    run.validated_distinct_cards_left_for_hand(hand),
                    Some(Some(*count)),
                    "hand {hand}"
                );
                assert_eq!(
                    run.validated_distinct_cards_left_for_hand(hand),
                    Some(run.distinct_cards_left_for_hand(hand)),
                    "hand {hand}"
                );
            }
            assert_eq!(
                run.validated_distinct_cards_left_for_hand(completed + 1),
                Some(None)
            );
        }
        run.results[0] = HandResult {
            finish_order: vec![Seat(1), Seat(2), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        assert_eq!(run.previous_winner(), None);
        for hand in [1, 2, 3] {
            assert_eq!(run.distinct_cards_left_for_hand(hand), None, "hand {hand}");
            assert_eq!(
                run.validated_distinct_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
        }
    }

    #[test]
    fn validated_has_tied_cards_left_for_hand_names_genuine_ties_and_refuses_the_rest() {
        // `has_tied_cards_left_for_hand` reports `None`
        // both for a hand outside the recorded range of a
        // genuine run and for a disowned one,
        // indistinguishable.
        // `validated_has_tied_cards_left_for_hand` must
        // instead name every recorded hand's tie of a
        // genuine run exactly — genuine results of either
        // ending included, matching
        // `has_tied_cards_left_for_hand`, with `Some(None)`
        // for a hand outside the recorded range — and refuse
        // a run with a bogus recorded result or numbering
        // that disagrees with the results, matching
        // `completed_hands`.
        let standard = HandResult {
            finish_order: vec![Seat(3), Seat(1), Seat(4), Seat(2)],
            cards_left: [0, 4, 0, 0],
        };
        // Two seats tie under stop-on-first-out.
        let stop_on_first_out_tied = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [5, 0, 5, 3],
        };
        let stop_on_first_out_unique = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [4, 0, 5, 3],
        };
        let bogus = HandResult {
            finish_order: vec![Seat(1), Seat(1), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        let run_with = |results: Vec<HandResult>, hand_number: u32| BigTwoRun {
            results,
            hand_number,
            three_diamonds_every_hand: false,
            stop_on_first_out: false,
            folded_hands: Vec::new(),
            restored_prefix: None,
        };
        for hand in [0, 1, u32::MAX] {
            assert_eq!(BigTwoRun::new().has_tied_cards_left_for_hand(hand), None);
            assert_eq!(
                BigTwoRun::new().validated_has_tied_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        let mixed = run_with(
            vec![standard, stop_on_first_out_tied, stop_on_first_out_unique],
            4,
        );
        // Always tied under the standard ending; a tie and
        // all-different counts under stop-on-first-out.
        for (hand, tied) in [(1, true), (2, true), (3, false)] {
            // The answer is exactly whether the strictly
            // validated distinct count is below `SEATS`, and
            // whether either strictly validated array holds
            // a repeated entry.
            assert_eq!(
                mixed
                    .validated_distinct_cards_left_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded count")
                    < SEATS,
                tied,
                "hand {hand}"
            );
            for counts in [
                mixed
                    .validated_cards_left_by_seat_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded counts"),
                mixed
                    .validated_cards_left_by_position_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded counts"),
            ] {
                let mut distinct = counts.to_vec();
                distinct.sort_unstable();
                distinct.dedup();
                assert_eq!(distinct.len() < counts.len(), tied, "hand {hand}");
            }
            assert_eq!(
                mixed.validated_has_tied_cards_left_for_hand(hand),
                Some(Some(tied)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_has_tied_cards_left_for_hand(hand),
                Some(mixed.has_tied_cards_left_for_hand(hand)),
                "hand {hand}"
            );
        }
        for hand in [0, 4, u32::MAX] {
            assert_eq!(
                mixed.has_tied_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_has_tied_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        for results in [
            vec![mixed.results[0].clone(), bogus.clone()],
            vec![bogus, mixed.results[1].clone()],
        ] {
            let with_bogus = run_with(results, 3);
            for hand in [0, 1, 2, 3] {
                assert_eq!(with_bogus.has_tied_cards_left_for_hand(hand), None);
                assert_eq!(
                    with_bogus.validated_has_tied_cards_left_for_hand(hand),
                    None,
                    "hand {hand}"
                );
            }
        }
        for hand_number in [0, 1, 2, 3, 5, u32::MAX] {
            let inconsistent = run_with(mixed.results.clone(), hand_number);
            for hand in [1, 2, 3] {
                assert_eq!(inconsistent.has_tied_cards_left_for_hand(hand), None);
                assert_eq!(
                    inconsistent.validated_has_tied_cards_left_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
            }
        }
    }

    #[test]
    fn validated_has_tied_cards_left_for_hand_counts_folded_hands_until_the_record_is_replaced() {
        // A run that folded real hands names each folded
        // hand's tie; if the recorded results are then
        // replaced, the folded history disowns the run and
        // it reports no answer at all.
        let mut entropy = DeterministicEntropy::new(21);
        let mut run = BigTwoRun::new();
        assert_eq!(run.validated_has_tied_cards_left_for_hand(1), Some(None));
        let mut recorded = Vec::new();
        for completed in 1..=2u32 {
            let dealt = run.start_hand(&mut entropy).expect("next hand");
            let (state, cards) = play_hand(&dealt.transition.state, &dealt.transition.cards);
            let result = run.finish_hand(&state, &cards).expect("fold the hand");
            let mut distinct = result.cards_left.to_vec();
            distinct.sort_unstable();
            distinct.dedup();
            recorded.push(distinct.len() < result.cards_left.len());
            for (index, tied) in recorded.iter().enumerate() {
                let hand = u32::try_from(index + 1).expect("hand fits");
                assert_eq!(
                    run.validated_has_tied_cards_left_for_hand(hand),
                    Some(Some(*tied)),
                    "hand {hand}"
                );
                assert_eq!(
                    run.validated_has_tied_cards_left_for_hand(hand),
                    Some(run.has_tied_cards_left_for_hand(hand)),
                    "hand {hand}"
                );
            }
            assert_eq!(
                run.validated_has_tied_cards_left_for_hand(completed + 1),
                Some(None)
            );
        }
        run.results[0] = HandResult {
            finish_order: vec![Seat(1), Seat(2), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        assert_eq!(run.previous_winner(), None);
        for hand in [1, 2, 3] {
            assert_eq!(run.has_tied_cards_left_for_hand(hand), None, "hand {hand}");
            assert_eq!(
                run.validated_has_tied_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
        }
    }

    #[test]
    fn validated_seats_with_tied_cards_left_for_hand_names_genuine_counts_and_refuses_the_rest() {
        // `seats_with_tied_cards_left_for_hand` reports
        // `None` both for a hand outside the recorded
        // range of a genuine run and for a disowned one,
        // indistinguishable.
        // `validated_seats_with_tied_cards_left_for_hand`
        // must instead name every recorded hand's count of
        // a genuine run exactly — genuine results of
        // either ending included, matching
        // `seats_with_tied_cards_left_for_hand`, with
        // `Some(None)` for a hand outside the recorded
        // range — and refuse a run with a bogus recorded
        // result or numbering that disagrees with the
        // results, matching `completed_hands`.
        let standard = HandResult {
            finish_order: vec![Seat(3), Seat(1), Seat(4), Seat(2)],
            cards_left: [0, 4, 0, 0],
        };
        // Two seats tie under stop-on-first-out.
        let stop_on_first_out_pair = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [5, 0, 5, 3],
        };
        let stop_on_first_out_unique = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [4, 0, 5, 3],
        };
        // All three seats still holding cards tie under
        // stop-on-first-out.
        let stop_on_first_out_triple = HandResult {
            finish_order: vec![Seat(2), Seat(1), Seat(3), Seat(4)],
            cards_left: [5, 0, 5, 5],
        };
        let bogus = HandResult {
            finish_order: vec![Seat(1), Seat(1), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        let run_with = |results: Vec<HandResult>, hand_number: u32| BigTwoRun {
            results,
            hand_number,
            three_diamonds_every_hand: false,
            stop_on_first_out: false,
            folded_hands: Vec::new(),
            restored_prefix: None,
        };
        for hand in [0, 1, u32::MAX] {
            assert_eq!(
                BigTwoRun::new().seats_with_tied_cards_left_for_hand(hand),
                None
            );
            assert_eq!(
                BigTwoRun::new().validated_seats_with_tied_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        let mixed = run_with(
            vec![
                standard,
                stop_on_first_out_pair,
                stop_on_first_out_unique,
                stop_on_first_out_triple,
            ],
            5,
        );
        // `SEATS - 1` under the standard ending; a pair,
        // all-different, and a triple under
        // stop-on-first-out — never 1 or `SEATS`.
        for (hand, tied_seats) in [(1, 3), (2, 2), (3, 0), (4, 3)] {
            // The count is positive exactly when the
            // strictly validated tie answer is true, and
            // it counts the repeated entries of either
            // strictly validated array.
            assert_eq!(
                mixed
                    .validated_has_tied_cards_left_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded tie"),
                tied_seats > 0,
                "hand {hand}"
            );
            for counts in [
                mixed
                    .validated_cards_left_by_seat_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded counts"),
                mixed
                    .validated_cards_left_by_position_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded counts"),
            ] {
                let repeated = counts
                    .iter()
                    .filter(|count| counts.iter().filter(|other| *other == *count).count() > 1)
                    .count();
                assert_eq!(
                    u8::try_from(repeated).expect("count fits"),
                    tied_seats,
                    "hand {hand}"
                );
            }
            assert_eq!(
                mixed.validated_seats_with_tied_cards_left_for_hand(hand),
                Some(Some(tied_seats)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_seats_with_tied_cards_left_for_hand(hand),
                Some(mixed.seats_with_tied_cards_left_for_hand(hand)),
                "hand {hand}"
            );
        }
        for hand in [0, 5, u32::MAX] {
            assert_eq!(
                mixed.seats_with_tied_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_seats_with_tied_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        for results in [
            vec![mixed.results[0].clone(), bogus.clone()],
            vec![bogus, mixed.results[1].clone()],
        ] {
            let with_bogus = run_with(results, 3);
            for hand in [0, 1, 2, 3] {
                assert_eq!(with_bogus.seats_with_tied_cards_left_for_hand(hand), None);
                assert_eq!(
                    with_bogus.validated_seats_with_tied_cards_left_for_hand(hand),
                    None,
                    "hand {hand}"
                );
            }
        }
        for hand_number in [0, 1, 2, 3, 4, 6, u32::MAX] {
            let inconsistent = run_with(mixed.results.clone(), hand_number);
            for hand in [1, 2, 3, 4] {
                assert_eq!(inconsistent.seats_with_tied_cards_left_for_hand(hand), None);
                assert_eq!(
                    inconsistent.validated_seats_with_tied_cards_left_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
            }
        }
    }

    #[test]
    fn validated_seats_with_tied_cards_left_for_hand_counts_folded_hands_until_the_record_is_replaced()
     {
        // A run that folded real hands names each folded
        // hand's count; if the recorded results are then
        // replaced, the folded history disowns the run and
        // it reports no answer at all.
        let mut entropy = DeterministicEntropy::new(21);
        let mut run = BigTwoRun::new();
        assert_eq!(
            run.validated_seats_with_tied_cards_left_for_hand(1),
            Some(None)
        );
        let mut recorded = Vec::new();
        for completed in 1..=2u32 {
            let dealt = run.start_hand(&mut entropy).expect("next hand");
            let (state, cards) = play_hand(&dealt.transition.state, &dealt.transition.cards);
            let result = run.finish_hand(&state, &cards).expect("fold the hand");
            let repeated = result
                .cards_left
                .iter()
                .filter(|count| {
                    result
                        .cards_left
                        .iter()
                        .filter(|other| *other == *count)
                        .count()
                        > 1
                })
                .count();
            recorded.push(u8::try_from(repeated).expect("count fits"));
            for (index, tied_seats) in recorded.iter().enumerate() {
                let hand = u32::try_from(index + 1).expect("hand fits");
                assert_eq!(
                    run.validated_seats_with_tied_cards_left_for_hand(hand),
                    Some(Some(*tied_seats)),
                    "hand {hand}"
                );
                assert_eq!(
                    run.validated_seats_with_tied_cards_left_for_hand(hand),
                    Some(run.seats_with_tied_cards_left_for_hand(hand)),
                    "hand {hand}"
                );
            }
            assert_eq!(
                run.validated_seats_with_tied_cards_left_for_hand(completed + 1),
                Some(None)
            );
        }
        run.results[0] = HandResult {
            finish_order: vec![Seat(1), Seat(2), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        assert_eq!(run.previous_winner(), None);
        for hand in [1, 2, 3] {
            assert_eq!(
                run.seats_with_tied_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
            assert_eq!(
                run.validated_seats_with_tied_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
        }
    }

    #[test]
    fn validated_seats_with_unique_cards_left_for_hand_names_genuine_counts_and_refuses_the_rest() {
        // `seats_with_unique_cards_left_for_hand` reports
        // `None` both for a hand outside the recorded
        // range of a genuine run and for a disowned one,
        // indistinguishable.
        // `validated_seats_with_unique_cards_left_for_hand`
        // must instead name every recorded hand's count of
        // a genuine run exactly — genuine results of
        // either ending included, matching
        // `seats_with_unique_cards_left_for_hand`, with
        // `Some(None)` for a hand outside the recorded
        // range — and refuse a run with a bogus recorded
        // result or numbering that disagrees with the
        // results, matching `completed_hands`.
        let standard = HandResult {
            finish_order: vec![Seat(3), Seat(1), Seat(4), Seat(2)],
            cards_left: [0, 4, 0, 0],
        };
        // Two seats tie under stop-on-first-out.
        let stop_on_first_out_pair = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [5, 0, 5, 3],
        };
        let stop_on_first_out_unique = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [4, 0, 5, 3],
        };
        // All three seats still holding cards tie under
        // stop-on-first-out.
        let stop_on_first_out_triple = HandResult {
            finish_order: vec![Seat(2), Seat(1), Seat(3), Seat(4)],
            cards_left: [5, 0, 5, 5],
        };
        let bogus = HandResult {
            finish_order: vec![Seat(1), Seat(1), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        let run_with = |results: Vec<HandResult>, hand_number: u32| BigTwoRun {
            results,
            hand_number,
            three_diamonds_every_hand: false,
            stop_on_first_out: false,
            folded_hands: Vec::new(),
            restored_prefix: None,
        };
        for hand in [0, 1, u32::MAX] {
            assert_eq!(
                BigTwoRun::new().seats_with_unique_cards_left_for_hand(hand),
                None
            );
            assert_eq!(
                BigTwoRun::new().validated_seats_with_unique_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        let mixed = run_with(
            vec![
                standard,
                stop_on_first_out_pair,
                stop_on_first_out_unique,
                stop_on_first_out_triple,
            ],
            5,
        );
        // 1 under the standard ending; a pair,
        // all-different, and a triple under
        // stop-on-first-out — never 0 or `SEATS - 1`.
        for (hand, unique_seats) in [(1, 1), (2, 2), (3, 4), (4, 1)] {
            // The count is exactly `SEATS` minus the
            // strictly validated tied-seats count, and it
            // counts the singleton entries of either
            // strictly validated array.
            assert_eq!(
                unique_seats
                    + mixed
                        .validated_seats_with_tied_cards_left_for_hand(hand)
                        .expect("genuine run")
                        .expect("recorded count"),
                SEATS,
                "hand {hand}"
            );
            for counts in [
                mixed
                    .validated_cards_left_by_seat_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded counts"),
                mixed
                    .validated_cards_left_by_position_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded counts"),
            ] {
                let singletons = counts
                    .iter()
                    .filter(|count| counts.iter().filter(|other| *other == *count).count() == 1)
                    .count();
                assert_eq!(
                    u8::try_from(singletons).expect("count fits"),
                    unique_seats,
                    "hand {hand}"
                );
            }
            assert_eq!(
                mixed.validated_seats_with_unique_cards_left_for_hand(hand),
                Some(Some(unique_seats)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_seats_with_unique_cards_left_for_hand(hand),
                Some(mixed.seats_with_unique_cards_left_for_hand(hand)),
                "hand {hand}"
            );
        }
        for hand in [0, 5, u32::MAX] {
            assert_eq!(
                mixed.seats_with_unique_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_seats_with_unique_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        for results in [
            vec![mixed.results[0].clone(), bogus.clone()],
            vec![bogus, mixed.results[1].clone()],
        ] {
            let with_bogus = run_with(results, 3);
            for hand in [0, 1, 2, 3] {
                assert_eq!(with_bogus.seats_with_unique_cards_left_for_hand(hand), None);
                assert_eq!(
                    with_bogus.validated_seats_with_unique_cards_left_for_hand(hand),
                    None,
                    "hand {hand}"
                );
            }
        }
        for hand_number in [0, 1, 2, 3, 4, 6, u32::MAX] {
            let inconsistent = run_with(mixed.results.clone(), hand_number);
            for hand in [1, 2, 3, 4] {
                assert_eq!(
                    inconsistent.seats_with_unique_cards_left_for_hand(hand),
                    None
                );
                assert_eq!(
                    inconsistent.validated_seats_with_unique_cards_left_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
            }
        }
    }

    #[test]
    fn validated_seats_with_unique_cards_left_for_hand_counts_folded_hands_until_the_record_is_replaced()
     {
        // A run that folded real hands names each folded
        // hand's count; if the recorded results are then
        // replaced, the folded history disowns the run and
        // it reports no answer at all.
        let mut entropy = DeterministicEntropy::new(21);
        let mut run = BigTwoRun::new();
        assert_eq!(
            run.validated_seats_with_unique_cards_left_for_hand(1),
            Some(None)
        );
        let mut recorded = Vec::new();
        for completed in 1..=2u32 {
            let dealt = run.start_hand(&mut entropy).expect("next hand");
            let (state, cards) = play_hand(&dealt.transition.state, &dealt.transition.cards);
            let result = run.finish_hand(&state, &cards).expect("fold the hand");
            let singletons = result
                .cards_left
                .iter()
                .filter(|count| {
                    result
                        .cards_left
                        .iter()
                        .filter(|other| *other == *count)
                        .count()
                        == 1
                })
                .count();
            recorded.push(u8::try_from(singletons).expect("count fits"));
            for (index, unique_seats) in recorded.iter().enumerate() {
                let hand = u32::try_from(index + 1).expect("hand fits");
                assert_eq!(
                    run.validated_seats_with_unique_cards_left_for_hand(hand),
                    Some(Some(*unique_seats)),
                    "hand {hand}"
                );
                assert_eq!(
                    run.validated_seats_with_unique_cards_left_for_hand(hand),
                    Some(run.seats_with_unique_cards_left_for_hand(hand)),
                    "hand {hand}"
                );
            }
            assert_eq!(
                run.validated_seats_with_unique_cards_left_for_hand(completed + 1),
                Some(None)
            );
        }
        run.results[0] = HandResult {
            finish_order: vec![Seat(1), Seat(2), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        assert_eq!(run.previous_winner(), None);
        for hand in [1, 2, 3] {
            assert_eq!(
                run.seats_with_unique_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
            assert_eq!(
                run.validated_seats_with_unique_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
        }
    }

    #[test]
    fn validated_has_unique_cards_left_for_hand_names_genuine_answers_and_refuses_the_rest() {
        // `has_unique_cards_left_for_hand` reports `None`
        // both for a hand outside the recorded range of a
        // genuine run and for a disowned one,
        // indistinguishable.
        // `validated_has_unique_cards_left_for_hand` must
        // instead name every recorded hand's answer of a
        // genuine run exactly — genuine results of either
        // ending included, matching
        // `has_unique_cards_left_for_hand`, with
        // `Some(None)` for a hand outside the recorded
        // range — and refuse a run with a bogus recorded
        // result or numbering that disagrees with the
        // results, matching `completed_hands`.
        let standard = HandResult {
            finish_order: vec![Seat(3), Seat(1), Seat(4), Seat(2)],
            cards_left: [0, 4, 0, 0],
        };
        // Two seats tie under stop-on-first-out.
        let stop_on_first_out_pair = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [5, 0, 5, 3],
        };
        let stop_on_first_out_unique = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [4, 0, 5, 3],
        };
        // All three seats still holding cards tie under
        // stop-on-first-out.
        let stop_on_first_out_triple = HandResult {
            finish_order: vec![Seat(2), Seat(1), Seat(3), Seat(4)],
            cards_left: [5, 0, 5, 5],
        };
        let bogus = HandResult {
            finish_order: vec![Seat(1), Seat(1), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        let run_with = |results: Vec<HandResult>, hand_number: u32| BigTwoRun {
            results,
            hand_number,
            three_diamonds_every_hand: false,
            stop_on_first_out: false,
            folded_hands: Vec::new(),
            restored_prefix: None,
        };
        for hand in [0, 1, u32::MAX] {
            assert_eq!(BigTwoRun::new().has_unique_cards_left_for_hand(hand), None);
            assert_eq!(
                BigTwoRun::new().validated_has_unique_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        let mixed = run_with(
            vec![
                standard,
                stop_on_first_out_pair,
                stop_on_first_out_unique,
                stop_on_first_out_triple,
            ],
            5,
        );
        // Always true for a genuine hand: the last seat
        // alone holds cards under the standard ending,
        // and the winner's 0 is unique under
        // stop-on-first-out, tied holders or not.
        for hand in 1..=4 {
            // The answer is exactly whether the strictly
            // validated unique-seats count is positive, and
            // whether either strictly validated array has a
            // singleton entry.
            assert!(
                mixed
                    .validated_seats_with_unique_cards_left_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded count")
                    > 0,
                "hand {hand}"
            );
            for counts in [
                mixed
                    .validated_cards_left_by_seat_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded counts"),
                mixed
                    .validated_cards_left_by_position_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded counts"),
            ] {
                assert!(
                    counts.iter().any(|count| counts
                        .iter()
                        .filter(|other| **other == *count)
                        .count()
                        == 1),
                    "hand {hand}"
                );
            }
            assert_eq!(
                mixed.validated_has_unique_cards_left_for_hand(hand),
                Some(Some(true)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_has_unique_cards_left_for_hand(hand),
                Some(mixed.has_unique_cards_left_for_hand(hand)),
                "hand {hand}"
            );
        }
        for hand in [0, 5, u32::MAX] {
            assert_eq!(
                mixed.has_unique_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_has_unique_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        for results in [
            vec![mixed.results[0].clone(), bogus.clone()],
            vec![bogus, mixed.results[1].clone()],
        ] {
            let with_bogus = run_with(results, 3);
            for hand in [0, 1, 2, 3] {
                assert_eq!(with_bogus.has_unique_cards_left_for_hand(hand), None);
                assert_eq!(
                    with_bogus.validated_has_unique_cards_left_for_hand(hand),
                    None,
                    "hand {hand}"
                );
            }
        }
        for hand_number in [0, 1, 2, 3, 4, 6, u32::MAX] {
            let inconsistent = run_with(mixed.results.clone(), hand_number);
            for hand in [1, 2, 3, 4] {
                assert_eq!(inconsistent.has_unique_cards_left_for_hand(hand), None);
                assert_eq!(
                    inconsistent.validated_has_unique_cards_left_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
            }
        }
    }

    #[test]
    fn validated_has_unique_cards_left_for_hand_counts_folded_hands_until_the_record_is_replaced() {
        // A run that folded real hands names each folded
        // hand's answer; if the recorded results are then
        // replaced, the folded history disowns the run and
        // it reports no answer at all.
        let mut entropy = DeterministicEntropy::new(21);
        let mut run = BigTwoRun::new();
        assert_eq!(run.validated_has_unique_cards_left_for_hand(1), Some(None));
        for completed in 1..=2u32 {
            let dealt = run.start_hand(&mut entropy).expect("next hand");
            let (state, cards) = play_hand(&dealt.transition.state, &dealt.transition.cards);
            let result = run.finish_hand(&state, &cards).expect("fold the hand");
            assert!(
                result.cards_left.iter().any(|count| {
                    result
                        .cards_left
                        .iter()
                        .filter(|other| *other == count)
                        .count()
                        == 1
                }),
                "folded hand {completed}"
            );
            for hand in 1..=completed {
                assert_eq!(
                    run.validated_has_unique_cards_left_for_hand(hand),
                    Some(Some(true)),
                    "hand {hand}"
                );
                assert_eq!(
                    run.validated_has_unique_cards_left_for_hand(hand),
                    Some(run.has_unique_cards_left_for_hand(hand)),
                    "hand {hand}"
                );
            }
            assert_eq!(
                run.validated_has_unique_cards_left_for_hand(completed + 1),
                Some(None)
            );
        }
        run.results[0] = HandResult {
            finish_order: vec![Seat(1), Seat(2), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        assert_eq!(run.previous_winner(), None);
        for hand in [1, 2, 3] {
            assert_eq!(
                run.has_unique_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
            assert_eq!(
                run.validated_has_unique_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
        }
    }

    #[test]
    fn validated_all_unique_cards_left_for_hand_names_genuine_answers_and_refuses_the_rest() {
        // `all_unique_cards_left_for_hand` reports `None`
        // both for a hand outside the recorded range of a
        // genuine run and for a disowned one,
        // indistinguishable.
        // `validated_all_unique_cards_left_for_hand` must
        // instead name every recorded hand's answer of a
        // genuine run exactly — genuine results of either
        // ending included, matching
        // `all_unique_cards_left_for_hand`, with
        // `Some(None)` for a hand outside the recorded
        // range — and refuse a run with a bogus recorded
        // result or numbering that disagrees with the
        // results, matching `completed_hands`.
        let standard = HandResult {
            finish_order: vec![Seat(3), Seat(1), Seat(4), Seat(2)],
            cards_left: [0, 4, 0, 0],
        };
        // Two seats tie under stop-on-first-out.
        let stop_on_first_out_pair = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [5, 0, 5, 3],
        };
        let stop_on_first_out_unique = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [4, 0, 5, 3],
        };
        // All three seats still holding cards tie under
        // stop-on-first-out.
        let stop_on_first_out_triple = HandResult {
            finish_order: vec![Seat(2), Seat(1), Seat(3), Seat(4)],
            cards_left: [5, 0, 5, 5],
        };
        let bogus = HandResult {
            finish_order: vec![Seat(1), Seat(1), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        let run_with = |results: Vec<HandResult>, hand_number: u32| BigTwoRun {
            results,
            hand_number,
            three_diamonds_every_hand: false,
            stop_on_first_out: false,
            folded_hands: Vec::new(),
            restored_prefix: None,
        };
        for hand in [0, 1, u32::MAX] {
            assert_eq!(BigTwoRun::new().all_unique_cards_left_for_hand(hand), None);
            assert_eq!(
                BigTwoRun::new().validated_all_unique_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        let mixed = run_with(
            vec![
                standard,
                stop_on_first_out_pair,
                stop_on_first_out_unique,
                stop_on_first_out_triple,
            ],
            5,
        );
        // True only when every seat's count is unique:
        // never under the standard ending, and under
        // stop-on-first-out only when the seats still
        // holding cards all hold different counts.
        for (hand, expected) in [(1, false), (2, false), (3, true), (4, false)] {
            // The answer is exactly whether the strictly
            // validated unique-seats count is `SEATS`,
            // whether the strictly validated distinct
            // count is `SEATS`, whether no seat is tied,
            // and whether either strictly validated array
            // has only singleton entries.
            assert_eq!(
                mixed
                    .validated_seats_with_unique_cards_left_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded count")
                    == SEATS,
                expected,
                "hand {hand}"
            );
            assert_eq!(
                mixed
                    .validated_distinct_cards_left_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded count")
                    == SEATS,
                expected,
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_has_tied_cards_left_for_hand(hand),
                Some(Some(!expected)),
                "hand {hand}"
            );
            assert_eq!(
                mixed
                    .validated_seats_with_tied_cards_left_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded count")
                    == 0,
                expected,
                "hand {hand}"
            );
            for counts in [
                mixed
                    .validated_cards_left_by_seat_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded counts"),
                mixed
                    .validated_cards_left_by_position_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded counts"),
            ] {
                assert_eq!(
                    counts.iter().all(|count| counts
                        .iter()
                        .filter(|other| **other == *count)
                        .count()
                        == 1),
                    expected,
                    "hand {hand}"
                );
            }
            assert_eq!(
                mixed.validated_all_unique_cards_left_for_hand(hand),
                Some(Some(expected)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_all_unique_cards_left_for_hand(hand),
                Some(mixed.all_unique_cards_left_for_hand(hand)),
                "hand {hand}"
            );
        }
        for hand in [0, 5, u32::MAX] {
            assert_eq!(
                mixed.all_unique_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_all_unique_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        for results in [
            vec![mixed.results[0].clone(), bogus.clone()],
            vec![bogus, mixed.results[1].clone()],
        ] {
            let with_bogus = run_with(results, 3);
            for hand in [0, 1, 2, 3] {
                assert_eq!(with_bogus.all_unique_cards_left_for_hand(hand), None);
                assert_eq!(
                    with_bogus.validated_all_unique_cards_left_for_hand(hand),
                    None,
                    "hand {hand}"
                );
            }
        }
        for hand_number in [0, 1, 2, 3, 4, 6, u32::MAX] {
            let inconsistent = run_with(mixed.results.clone(), hand_number);
            for hand in [1, 2, 3, 4] {
                assert_eq!(inconsistent.all_unique_cards_left_for_hand(hand), None);
                assert_eq!(
                    inconsistent.validated_all_unique_cards_left_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
            }
        }
    }

    #[test]
    fn validated_all_unique_cards_left_for_hand_counts_folded_hands_until_the_record_is_replaced() {
        // A run that folded real hands names each folded
        // hand's answer; if the recorded results are then
        // replaced, the folded history disowns the run and
        // it reports no answer at all.
        let mut entropy = DeterministicEntropy::new(21);
        let mut run = BigTwoRun::new();
        assert_eq!(run.validated_all_unique_cards_left_for_hand(1), Some(None));
        for completed in 1..=2u32 {
            let dealt = run.start_hand(&mut entropy).expect("next hand");
            let (state, cards) = play_hand(&dealt.transition.state, &dealt.transition.cards);
            let result = run.finish_hand(&state, &cards).expect("fold the hand");
            // Folded hands here use the standard ending,
            // where the seats that went out share 0, so
            // not every seat's count is unique.
            assert!(
                !result.cards_left.iter().all(|count| {
                    result
                        .cards_left
                        .iter()
                        .filter(|other| *other == count)
                        .count()
                        == 1
                }),
                "folded hand {completed}"
            );
            for hand in 1..=completed {
                assert_eq!(
                    run.validated_all_unique_cards_left_for_hand(hand),
                    Some(Some(false)),
                    "hand {hand}"
                );
                assert_eq!(
                    run.validated_all_unique_cards_left_for_hand(hand),
                    Some(run.all_unique_cards_left_for_hand(hand)),
                    "hand {hand}"
                );
            }
            assert_eq!(
                run.validated_all_unique_cards_left_for_hand(completed + 1),
                Some(None)
            );
        }
        run.results[0] = HandResult {
            finish_order: vec![Seat(1), Seat(2), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        assert_eq!(run.previous_winner(), None);
        for hand in [1, 2, 3] {
            assert_eq!(
                run.all_unique_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
            assert_eq!(
                run.validated_all_unique_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
        }
    }

    #[test]
    fn validated_all_tied_cards_left_for_hand_names_genuine_answers_and_refuses_the_rest() {
        // `all_tied_cards_left_for_hand` reports `None`
        // both for a hand outside the recorded range of a
        // genuine run and for a disowned one,
        // indistinguishable.
        // `validated_all_tied_cards_left_for_hand` must
        // instead name every recorded hand's answer of a
        // genuine run exactly — genuine results of either
        // ending included, matching
        // `all_tied_cards_left_for_hand`, with
        // `Some(None)` for a hand outside the recorded
        // range — and refuse a run with a bogus recorded
        // result or numbering that disagrees with the
        // results, matching `completed_hands`.
        let standard = HandResult {
            finish_order: vec![Seat(3), Seat(1), Seat(4), Seat(2)],
            cards_left: [0, 4, 0, 0],
        };
        // Two seats tie under stop-on-first-out.
        let stop_on_first_out_pair = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [5, 0, 5, 3],
        };
        let stop_on_first_out_unique = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [4, 0, 5, 3],
        };
        // All three seats still holding cards tie under
        // stop-on-first-out.
        let stop_on_first_out_triple = HandResult {
            finish_order: vec![Seat(2), Seat(1), Seat(3), Seat(4)],
            cards_left: [5, 0, 5, 5],
        };
        let bogus = HandResult {
            finish_order: vec![Seat(1), Seat(1), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        let run_with = |results: Vec<HandResult>, hand_number: u32| BigTwoRun {
            results,
            hand_number,
            three_diamonds_every_hand: false,
            stop_on_first_out: false,
            folded_hands: Vec::new(),
            restored_prefix: None,
        };
        for hand in [0, 1, u32::MAX] {
            assert_eq!(BigTwoRun::new().all_tied_cards_left_for_hand(hand), None);
            assert_eq!(
                BigTwoRun::new().validated_all_tied_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        let mixed = run_with(
            vec![
                standard,
                stop_on_first_out_pair,
                stop_on_first_out_unique,
                stop_on_first_out_triple,
            ],
            5,
        );
        // Never true for a genuine hand under either
        // ending: the last seat's count is unique under
        // the standard ending and the winner's 0 is unique
        // under stop-on-first-out, even when some seats
        // tie.
        for (hand, expected) in [(1, false), (2, false), (3, false), (4, false)] {
            // The answer is exactly whether the strictly
            // validated tied-seats count is `SEATS`,
            // whether the strictly validated unique-seats
            // count is 0, the negation of whether any seat
            // is unique, and whether either strictly
            // validated array has only repeated entries.
            assert_eq!(
                mixed
                    .validated_seats_with_tied_cards_left_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded count")
                    == SEATS,
                expected,
                "hand {hand}"
            );
            assert_eq!(
                mixed
                    .validated_seats_with_unique_cards_left_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded count")
                    == 0,
                expected,
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_has_unique_cards_left_for_hand(hand),
                Some(Some(!expected)),
                "hand {hand}"
            );
            for counts in [
                mixed
                    .validated_cards_left_by_seat_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded counts"),
                mixed
                    .validated_cards_left_by_position_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded counts"),
            ] {
                assert_eq!(
                    counts.iter().all(|count| counts
                        .iter()
                        .filter(|other| **other == *count)
                        .count()
                        > 1),
                    expected,
                    "hand {hand}"
                );
            }
            assert_eq!(
                mixed.validated_all_tied_cards_left_for_hand(hand),
                Some(Some(expected)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_all_tied_cards_left_for_hand(hand),
                Some(mixed.all_tied_cards_left_for_hand(hand)),
                "hand {hand}"
            );
        }
        for hand in [0, 5, u32::MAX] {
            assert_eq!(
                mixed.all_tied_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_all_tied_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        for results in [
            vec![mixed.results[0].clone(), bogus.clone()],
            vec![bogus, mixed.results[1].clone()],
        ] {
            let with_bogus = run_with(results, 3);
            for hand in [0, 1, 2, 3] {
                assert_eq!(with_bogus.all_tied_cards_left_for_hand(hand), None);
                assert_eq!(
                    with_bogus.validated_all_tied_cards_left_for_hand(hand),
                    None,
                    "hand {hand}"
                );
            }
        }
        for hand_number in [0, 1, 2, 3, 4, 6, u32::MAX] {
            let inconsistent = run_with(mixed.results.clone(), hand_number);
            for hand in [1, 2, 3, 4] {
                assert_eq!(inconsistent.all_tied_cards_left_for_hand(hand), None);
                assert_eq!(
                    inconsistent.validated_all_tied_cards_left_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
            }
        }
    }

    #[test]
    fn validated_all_tied_cards_left_for_hand_counts_folded_hands_until_the_record_is_replaced() {
        // A run that folded real hands names each folded
        // hand's answer; if the recorded results are then
        // replaced, the folded history disowns the run and
        // it reports no answer at all.
        let mut entropy = DeterministicEntropy::new(21);
        let mut run = BigTwoRun::new();
        assert_eq!(run.validated_all_tied_cards_left_for_hand(1), Some(None));
        for completed in 1..=2u32 {
            let dealt = run.start_hand(&mut entropy).expect("next hand");
            let (state, cards) = play_hand(&dealt.transition.state, &dealt.transition.cards);
            let result = run.finish_hand(&state, &cards).expect("fold the hand");
            // Folded hands here use the standard ending,
            // where the last seat alone still holds cards,
            // so not every seat's count is tied.
            assert!(
                !result.cards_left.iter().all(|count| {
                    result
                        .cards_left
                        .iter()
                        .filter(|other| *other == count)
                        .count()
                        > 1
                }),
                "folded hand {completed}"
            );
            for hand in 1..=completed {
                assert_eq!(
                    run.validated_all_tied_cards_left_for_hand(hand),
                    Some(Some(false)),
                    "hand {hand}"
                );
                assert_eq!(
                    run.validated_all_tied_cards_left_for_hand(hand),
                    Some(run.all_tied_cards_left_for_hand(hand)),
                    "hand {hand}"
                );
            }
            assert_eq!(
                run.validated_all_tied_cards_left_for_hand(completed + 1),
                Some(None)
            );
        }
        run.results[0] = HandResult {
            finish_order: vec![Seat(1), Seat(2), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        assert_eq!(run.previous_winner(), None);
        for hand in [1, 2, 3] {
            assert_eq!(run.all_tied_cards_left_for_hand(hand), None, "hand {hand}");
            assert_eq!(
                run.validated_all_tied_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
        }
    }

    #[test]
    fn validated_has_mixed_cards_left_for_hand_names_genuine_answers_and_refuses_the_rest() {
        // `has_mixed_cards_left_for_hand` reports `None`
        // both for a hand outside the recorded range of a
        // genuine run and for a disowned one,
        // indistinguishable.
        // `validated_has_mixed_cards_left_for_hand` must
        // instead name every recorded hand's answer of a
        // genuine run exactly — genuine results of either
        // ending included, matching
        // `has_mixed_cards_left_for_hand`, with
        // `Some(None)` for a hand outside the recorded
        // range — and refuse a run with a bogus recorded
        // result or numbering that disagrees with the
        // results, matching `completed_hands`.
        let standard = HandResult {
            finish_order: vec![Seat(3), Seat(1), Seat(4), Seat(2)],
            cards_left: [0, 4, 0, 0],
        };
        // Two seats tie under stop-on-first-out.
        let stop_on_first_out_pair = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [5, 0, 5, 3],
        };
        let stop_on_first_out_unique = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [4, 0, 5, 3],
        };
        // All three seats still holding cards tie under
        // stop-on-first-out.
        let stop_on_first_out_triple = HandResult {
            finish_order: vec![Seat(2), Seat(1), Seat(3), Seat(4)],
            cards_left: [5, 0, 5, 5],
        };
        let bogus = HandResult {
            finish_order: vec![Seat(1), Seat(1), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        let run_with = |results: Vec<HandResult>, hand_number: u32| BigTwoRun {
            results,
            hand_number,
            three_diamonds_every_hand: false,
            stop_on_first_out: false,
            folded_hands: Vec::new(),
            restored_prefix: None,
        };
        for hand in [0, 1, u32::MAX] {
            assert_eq!(BigTwoRun::new().has_mixed_cards_left_for_hand(hand), None);
            assert_eq!(
                BigTwoRun::new().validated_has_mixed_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        let mixed = run_with(
            vec![
                standard,
                stop_on_first_out_pair,
                stop_on_first_out_unique,
                stop_on_first_out_triple,
            ],
            5,
        );
        // Always true under the standard ending and when
        // some seats still holding cards tie under
        // stop-on-first-out (the winner's 0 stays unique);
        // false only when every seat's count is unique.
        for (hand, expected) in [(1, true), (2, true), (3, false), (4, true)] {
            // The answer is exactly whether the strictly
            // validated has-tied and has-unique answers are
            // both true, whether either strictly validated
            // tied/unique seat count is strictly between 0
            // and `SEATS`, whether neither strictly
            // validated all-unique nor all-tied answer is
            // true, and whether either strictly validated
            // array has both a repeated and an unrepeated
            // entry.
            assert_eq!(
                mixed.validated_has_tied_cards_left_for_hand(hand) == Some(Some(true))
                    && mixed.validated_has_unique_cards_left_for_hand(hand) == Some(Some(true)),
                expected,
                "hand {hand}"
            );
            for count in [
                mixed
                    .validated_seats_with_tied_cards_left_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded count"),
                mixed
                    .validated_seats_with_unique_cards_left_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded count"),
            ] {
                assert_eq!(count > 0 && count < SEATS, expected, "hand {hand}");
            }
            assert_eq!(
                mixed.validated_all_unique_cards_left_for_hand(hand) != Some(Some(true))
                    && mixed.validated_all_tied_cards_left_for_hand(hand) != Some(Some(true)),
                expected,
                "hand {hand}"
            );
            for counts in [
                mixed
                    .validated_cards_left_by_seat_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded counts"),
                mixed
                    .validated_cards_left_by_position_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded counts"),
            ] {
                let repeats =
                    |count: &u8| counts.iter().filter(|other| *other == count).count() > 1;
                assert_eq!(
                    counts.iter().any(&repeats) && counts.iter().any(|count| !repeats(count)),
                    expected,
                    "hand {hand}"
                );
            }
            assert_eq!(
                mixed.validated_has_mixed_cards_left_for_hand(hand),
                Some(Some(expected)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_has_mixed_cards_left_for_hand(hand),
                Some(mixed.has_mixed_cards_left_for_hand(hand)),
                "hand {hand}"
            );
        }
        for hand in [0, 5, u32::MAX] {
            assert_eq!(
                mixed.has_mixed_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_has_mixed_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        for results in [
            vec![mixed.results[0].clone(), bogus.clone()],
            vec![bogus, mixed.results[1].clone()],
        ] {
            let with_bogus = run_with(results, 3);
            for hand in [0, 1, 2, 3] {
                assert_eq!(with_bogus.has_mixed_cards_left_for_hand(hand), None);
                assert_eq!(
                    with_bogus.validated_has_mixed_cards_left_for_hand(hand),
                    None,
                    "hand {hand}"
                );
            }
        }
        for hand_number in [0, 1, 2, 3, 4, 6, u32::MAX] {
            let inconsistent = run_with(mixed.results.clone(), hand_number);
            for hand in [1, 2, 3, 4] {
                assert_eq!(inconsistent.has_mixed_cards_left_for_hand(hand), None);
                assert_eq!(
                    inconsistent.validated_has_mixed_cards_left_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
            }
        }
    }

    #[test]
    fn validated_has_mixed_cards_left_for_hand_counts_folded_hands_until_the_record_is_replaced() {
        // A run that folded real hands names each folded
        // hand's answer; if the recorded results are then
        // replaced, the folded history disowns the run and
        // it reports no answer at all.
        let mut entropy = DeterministicEntropy::new(21);
        let mut run = BigTwoRun::new();
        assert_eq!(run.validated_has_mixed_cards_left_for_hand(1), Some(None));
        for completed in 1..=2u32 {
            let dealt = run.start_hand(&mut entropy).expect("next hand");
            let (state, cards) = play_hand(&dealt.transition.state, &dealt.transition.cards);
            let result = run.finish_hand(&state, &cards).expect("fold the hand");
            // Folded hands here use the standard ending,
            // where the seats that went out share the
            // winner's 0 and the last seat alone still
            // holds cards, so the counts are mixed.
            let repeats = |count: &u8| {
                result
                    .cards_left
                    .iter()
                    .filter(|other| *other == count)
                    .count()
                    > 1
            };
            assert!(
                result.cards_left.iter().any(&repeats)
                    && result.cards_left.iter().any(|count| !repeats(count)),
                "folded hand {completed}"
            );
            for hand in 1..=completed {
                assert_eq!(
                    run.validated_has_mixed_cards_left_for_hand(hand),
                    Some(Some(true)),
                    "hand {hand}"
                );
                assert_eq!(
                    run.validated_has_mixed_cards_left_for_hand(hand),
                    Some(run.has_mixed_cards_left_for_hand(hand)),
                    "hand {hand}"
                );
            }
            assert_eq!(
                run.validated_has_mixed_cards_left_for_hand(completed + 1),
                Some(None)
            );
        }
        run.results[0] = HandResult {
            finish_order: vec![Seat(1), Seat(2), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        assert_eq!(run.previous_winner(), None);
        for hand in [1, 2, 3] {
            assert_eq!(run.has_mixed_cards_left_for_hand(hand), None, "hand {hand}");
            assert_eq!(
                run.validated_has_mixed_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
        }
    }

    #[test]
    fn validated_max_tie_size_cards_left_for_hand_names_genuine_counts_and_refuses_the_rest() {
        // `max_tie_size_cards_left_for_hand` reports
        // `None` both for a hand outside the recorded
        // range of a genuine run and for a disowned one,
        // indistinguishable.
        // `validated_max_tie_size_cards_left_for_hand`
        // must instead name every recorded hand's count
        // of a genuine run exactly — genuine results of
        // either ending included, matching
        // `max_tie_size_cards_left_for_hand`, with
        // `Some(None)` for a hand outside the recorded
        // range — and refuse a run with a bogus recorded
        // result or numbering that disagrees with the
        // results, matching `completed_hands`.
        let standard = HandResult {
            finish_order: vec![Seat(3), Seat(1), Seat(4), Seat(2)],
            cards_left: [0, 4, 0, 0],
        };
        // Two seats tie under stop-on-first-out.
        let stop_on_first_out_pair = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [5, 0, 5, 3],
        };
        let stop_on_first_out_unique = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [4, 0, 5, 3],
        };
        // All three seats still holding cards tie under
        // stop-on-first-out.
        let stop_on_first_out_triple = HandResult {
            finish_order: vec![Seat(2), Seat(1), Seat(3), Seat(4)],
            cards_left: [5, 0, 5, 5],
        };
        let bogus = HandResult {
            finish_order: vec![Seat(1), Seat(1), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        let run_with = |results: Vec<HandResult>, hand_number: u32| BigTwoRun {
            results,
            hand_number,
            three_diamonds_every_hand: false,
            stop_on_first_out: false,
            folded_hands: Vec::new(),
            restored_prefix: None,
        };
        for hand in [0, 1, u32::MAX] {
            assert_eq!(
                BigTwoRun::new().max_tie_size_cards_left_for_hand(hand),
                None
            );
            assert_eq!(
                BigTwoRun::new().validated_max_tie_size_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        let mixed = run_with(
            vec![
                standard,
                stop_on_first_out_pair,
                stop_on_first_out_unique,
                stop_on_first_out_triple,
            ],
            5,
        );
        // Always 3 under the standard ending (the seats
        // that went out share the winner's 0); under
        // stop-on-first-out the winner's 0 is unique, so
        // the size is set by the seats still holding
        // cards and ranges from 1 to 3, never `SEATS`.
        for (hand, expected) in [(1, 3), (2, 2), (3, 1), (4, 3)] {
            // The count is 1 exactly when the strictly
            // validated all-unique answer is true, above
            // 1 exactly when the strictly validated
            // has-tied answer is true, below `SEATS`
            // exactly when the strictly validated
            // has-unique answer is true, and the greatest
            // multiplicity of either strictly validated
            // array.
            assert_eq!(
                mixed.validated_all_unique_cards_left_for_hand(hand) == Some(Some(true)),
                expected == 1,
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_has_tied_cards_left_for_hand(hand) == Some(Some(true)),
                expected > 1,
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_has_unique_cards_left_for_hand(hand) == Some(Some(true)),
                expected < SEATS,
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_all_tied_cards_left_for_hand(hand),
                Some(Some(false)),
                "hand {hand}"
            );
            for counts in [
                mixed
                    .validated_cards_left_by_seat_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded counts"),
                mixed
                    .validated_cards_left_by_position_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded counts"),
            ] {
                assert_eq!(
                    counts
                        .iter()
                        .map(|count| u8::try_from(
                            counts.iter().filter(|other| *other == count).count()
                        )
                        .expect("multiplicity fits"))
                        .max(),
                    Some(expected),
                    "hand {hand}"
                );
            }
            assert_eq!(
                mixed.validated_max_tie_size_cards_left_for_hand(hand),
                Some(Some(expected)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_max_tie_size_cards_left_for_hand(hand),
                Some(mixed.max_tie_size_cards_left_for_hand(hand)),
                "hand {hand}"
            );
        }
        for hand in [0, 5, u32::MAX] {
            assert_eq!(
                mixed.max_tie_size_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_max_tie_size_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        for results in [
            vec![mixed.results[0].clone(), bogus.clone()],
            vec![bogus, mixed.results[1].clone()],
        ] {
            let with_bogus = run_with(results, 3);
            for hand in [0, 1, 2, 3] {
                assert_eq!(with_bogus.max_tie_size_cards_left_for_hand(hand), None);
                assert_eq!(
                    with_bogus.validated_max_tie_size_cards_left_for_hand(hand),
                    None,
                    "hand {hand}"
                );
            }
        }
        for hand_number in [0, 1, 2, 3, 4, 6, u32::MAX] {
            let inconsistent = run_with(mixed.results.clone(), hand_number);
            for hand in [1, 2, 3, 4] {
                assert_eq!(
                    inconsistent.max_tie_size_cards_left_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
                assert_eq!(
                    inconsistent.validated_max_tie_size_cards_left_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
            }
        }
    }

    #[test]
    fn validated_max_tie_size_cards_left_for_hand_counts_folded_hands_until_the_record_is_replaced()
    {
        // A run that folded real hands names each folded
        // hand's count; if the recorded results are then
        // replaced, the folded history disowns the run
        // and it reports no count at all.
        let mut entropy = DeterministicEntropy::new(21);
        let mut run = BigTwoRun::new();
        assert_eq!(
            run.validated_max_tie_size_cards_left_for_hand(1),
            Some(None)
        );
        for completed in 1..=2u32 {
            let dealt = run.start_hand(&mut entropy).expect("next hand");
            let (state, cards) = play_hand(&dealt.transition.state, &dealt.transition.cards);
            let result = run.finish_hand(&state, &cards).expect("fold the hand");
            // Folded hands here use the standard ending,
            // where the seats that went out share the
            // winner's 0 and the last seat alone still
            // holds cards, so the largest tie is those
            // three seats.
            assert_eq!(
                result
                    .cards_left
                    .iter()
                    .map(|count| result
                        .cards_left
                        .iter()
                        .filter(|other| *other == count)
                        .count())
                    .max(),
                Some(3),
                "folded hand {completed}"
            );
            for hand in 1..=completed {
                assert_eq!(
                    run.validated_max_tie_size_cards_left_for_hand(hand),
                    Some(Some(3)),
                    "hand {hand}"
                );
                assert_eq!(
                    run.validated_max_tie_size_cards_left_for_hand(hand),
                    Some(run.max_tie_size_cards_left_for_hand(hand)),
                    "hand {hand}"
                );
            }
            assert_eq!(
                run.validated_max_tie_size_cards_left_for_hand(completed + 1),
                Some(None)
            );
        }
        run.results[0] = HandResult {
            finish_order: vec![Seat(1), Seat(2), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        assert_eq!(run.previous_winner(), None);
        for hand in [1, 2, 3] {
            assert_eq!(
                run.max_tie_size_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
            assert_eq!(
                run.validated_max_tie_size_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
        }
    }

    #[test]
    fn validated_min_tie_size_cards_left_for_hand_names_genuine_counts_and_refuses_the_rest() {
        // `min_tie_size_cards_left_for_hand` reports
        // `None` both for a hand outside the recorded
        // range of a genuine run and for a disowned one,
        // indistinguishable.
        // `validated_min_tie_size_cards_left_for_hand`
        // must instead name every recorded hand's count
        // of a genuine run exactly — genuine results of
        // either ending included, matching
        // `min_tie_size_cards_left_for_hand`, with
        // `Some(None)` for a hand outside the recorded
        // range — and refuse a run with a bogus recorded
        // result or numbering that disagrees with the
        // results, matching `completed_hands`.
        let standard = HandResult {
            finish_order: vec![Seat(3), Seat(1), Seat(4), Seat(2)],
            cards_left: [0, 4, 0, 0],
        };
        // Two seats tie under stop-on-first-out.
        let stop_on_first_out_pair = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [5, 0, 5, 3],
        };
        let stop_on_first_out_unique = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [4, 0, 5, 3],
        };
        // All three seats still holding cards tie under
        // stop-on-first-out.
        let stop_on_first_out_triple = HandResult {
            finish_order: vec![Seat(2), Seat(1), Seat(3), Seat(4)],
            cards_left: [5, 0, 5, 5],
        };
        let bogus = HandResult {
            finish_order: vec![Seat(1), Seat(1), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        let run_with = |results: Vec<HandResult>, hand_number: u32| BigTwoRun {
            results,
            hand_number,
            three_diamonds_every_hand: false,
            stop_on_first_out: false,
            folded_hands: Vec::new(),
            restored_prefix: None,
        };
        for hand in [0, 1, u32::MAX] {
            assert_eq!(
                BigTwoRun::new().min_tie_size_cards_left_for_hand(hand),
                None
            );
            assert_eq!(
                BigTwoRun::new().validated_min_tie_size_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        let mixed = run_with(
            vec![
                standard,
                stop_on_first_out_pair,
                stop_on_first_out_unique,
                stop_on_first_out_triple,
            ],
            5,
        );
        // Always 1 under either ending: under the
        // standard ending the last seat alone still
        // holds cards, and under stop-on-first-out the
        // winner's 0 is unique, so some seat's count is
        // always held by that seat alone and the size
        // is never above 1, let alone `SEATS`.
        for hand in 1..=4u32 {
            let expected = 1;
            // The count is 1 exactly when the strictly
            // validated has-unique answer is true, above
            // 1 exactly when the strictly validated
            // all-tied answer is true, and equal to the
            // strictly validated largest tie exactly
            // when the strictly validated all-unique or
            // all-tied answer is true; it is also the
            // least multiplicity of either strictly
            // validated array.
            assert_eq!(
                mixed.validated_has_unique_cards_left_for_hand(hand) == Some(Some(true)),
                expected == 1,
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_all_tied_cards_left_for_hand(hand) == Some(Some(true)),
                expected > 1,
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_min_tie_size_cards_left_for_hand(hand)
                    == mixed.validated_max_tie_size_cards_left_for_hand(hand),
                mixed.validated_all_unique_cards_left_for_hand(hand) == Some(Some(true))
                    || mixed.validated_all_tied_cards_left_for_hand(hand) == Some(Some(true)),
                "hand {hand}"
            );
            for counts in [
                mixed
                    .validated_cards_left_by_seat_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded counts"),
                mixed
                    .validated_cards_left_by_position_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded counts"),
            ] {
                assert_eq!(
                    counts
                        .iter()
                        .map(|count| u8::try_from(
                            counts.iter().filter(|other| *other == count).count()
                        )
                        .expect("multiplicity fits"))
                        .min(),
                    Some(expected),
                    "hand {hand}"
                );
            }
            assert_eq!(
                mixed.validated_min_tie_size_cards_left_for_hand(hand),
                Some(Some(expected)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_min_tie_size_cards_left_for_hand(hand),
                Some(mixed.min_tie_size_cards_left_for_hand(hand)),
                "hand {hand}"
            );
        }
        for hand in [0, 5, u32::MAX] {
            assert_eq!(
                mixed.min_tie_size_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_min_tie_size_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        for results in [
            vec![mixed.results[0].clone(), bogus.clone()],
            vec![bogus, mixed.results[1].clone()],
        ] {
            let with_bogus = run_with(results, 3);
            for hand in [0, 1, 2, 3] {
                assert_eq!(with_bogus.min_tie_size_cards_left_for_hand(hand), None);
                assert_eq!(
                    with_bogus.validated_min_tie_size_cards_left_for_hand(hand),
                    None,
                    "hand {hand}"
                );
            }
        }
        for hand_number in [0, 1, 2, 3, 4, 6, u32::MAX] {
            let inconsistent = run_with(mixed.results.clone(), hand_number);
            for hand in [1, 2, 3, 4] {
                assert_eq!(
                    inconsistent.min_tie_size_cards_left_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
                assert_eq!(
                    inconsistent.validated_min_tie_size_cards_left_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
            }
        }
    }

    #[test]
    fn validated_min_tie_size_cards_left_for_hand_counts_folded_hands_until_the_record_is_replaced()
    {
        // A run that folded real hands names each folded
        // hand's count; if the recorded results are then
        // replaced, the folded history disowns the run
        // and it reports no count at all.
        let mut entropy = DeterministicEntropy::new(21);
        let mut run = BigTwoRun::new();
        assert_eq!(
            run.validated_min_tie_size_cards_left_for_hand(1),
            Some(None)
        );
        for completed in 1..=2u32 {
            let dealt = run.start_hand(&mut entropy).expect("next hand");
            let (state, cards) = play_hand(&dealt.transition.state, &dealt.transition.cards);
            let result = run.finish_hand(&state, &cards).expect("fold the hand");
            // Folded hands here use the standard ending,
            // where the last seat alone still holds
            // cards while the seats that went out share
            // the winner's 0, so the smallest tie is
            // that one seat.
            assert_eq!(
                result
                    .cards_left
                    .iter()
                    .map(|count| result
                        .cards_left
                        .iter()
                        .filter(|other| *other == count)
                        .count())
                    .min(),
                Some(1),
                "folded hand {completed}"
            );
            for hand in 1..=completed {
                assert_eq!(
                    run.validated_min_tie_size_cards_left_for_hand(hand),
                    Some(Some(1)),
                    "hand {hand}"
                );
                assert_eq!(
                    run.validated_min_tie_size_cards_left_for_hand(hand),
                    Some(run.min_tie_size_cards_left_for_hand(hand)),
                    "hand {hand}"
                );
            }
            assert_eq!(
                run.validated_min_tie_size_cards_left_for_hand(completed + 1),
                Some(None)
            );
        }
        run.results[0] = HandResult {
            finish_order: vec![Seat(1), Seat(2), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        assert_eq!(run.previous_winner(), None);
        for hand in [1, 2, 3] {
            assert_eq!(
                run.min_tie_size_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
            assert_eq!(
                run.validated_min_tie_size_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
        }
    }

    #[test]
    fn validated_range_tie_size_cards_left_for_hand_names_genuine_spreads_and_refuses_the_rest() {
        // `range_tie_size_cards_left_for_hand` reports
        // `None` both for a hand outside the recorded
        // range of a genuine run and for a disowned one,
        // indistinguishable.
        // `validated_range_tie_size_cards_left_for_hand`
        // must instead name every recorded hand's spread
        // of a genuine run exactly — genuine results of
        // either ending included, matching
        // `range_tie_size_cards_left_for_hand`, with
        // `Some(None)` for a hand outside the recorded
        // range — and refuse a run with a bogus recorded
        // result or numbering that disagrees with the
        // results, matching `completed_hands`.
        let standard = HandResult {
            finish_order: vec![Seat(3), Seat(1), Seat(4), Seat(2)],
            cards_left: [0, 4, 0, 0],
        };
        // Two seats tie under stop-on-first-out.
        let stop_on_first_out_pair = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [5, 0, 5, 3],
        };
        let stop_on_first_out_unique = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [4, 0, 5, 3],
        };
        // All three seats still holding cards tie under
        // stop-on-first-out.
        let stop_on_first_out_triple = HandResult {
            finish_order: vec![Seat(2), Seat(1), Seat(3), Seat(4)],
            cards_left: [5, 0, 5, 5],
        };
        let bogus = HandResult {
            finish_order: vec![Seat(1), Seat(1), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        let run_with = |results: Vec<HandResult>, hand_number: u32| BigTwoRun {
            results,
            hand_number,
            three_diamonds_every_hand: false,
            stop_on_first_out: false,
            folded_hands: Vec::new(),
            restored_prefix: None,
        };
        for hand in [0, 1, u32::MAX] {
            assert_eq!(
                BigTwoRun::new().range_tie_size_cards_left_for_hand(hand),
                None
            );
            assert_eq!(
                BigTwoRun::new().validated_range_tie_size_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        let mixed = run_with(
            vec![
                standard,
                stop_on_first_out_pair,
                stop_on_first_out_unique,
                stop_on_first_out_triple,
            ],
            5,
        );
        // Standard ending: multiplicities 3 and 1, spread
        // 2. Stop-on-first-out pair: 2 and 1, spread 1;
        // unique: all 1, spread 0; triple: 3 and 1,
        // spread 2.
        for (hand, expected) in [(1u32, 2u8), (2, 1), (3, 0), (4, 2)] {
            // The spread is 0 exactly when the strictly
            // validated all-unique or all-tied answer is
            // true, and exactly the strictly validated
            // largest tie minus the strictly validated
            // smallest tie; it is also the spread of
            // multiplicities of either strictly validated
            // array.
            assert_eq!(
                expected == 0,
                mixed.validated_all_unique_cards_left_for_hand(hand) == Some(Some(true))
                    || mixed.validated_all_tied_cards_left_for_hand(hand) == Some(Some(true)),
                "hand {hand}"
            );
            assert_eq!(
                mixed
                    .validated_max_tie_size_cards_left_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded count")
                    - mixed
                        .validated_min_tie_size_cards_left_for_hand(hand)
                        .expect("genuine run")
                        .expect("recorded count"),
                expected,
                "hand {hand}"
            );
            for counts in [
                mixed
                    .validated_cards_left_by_seat_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded counts"),
                mixed
                    .validated_cards_left_by_position_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded counts"),
            ] {
                let multiplicities: Vec<u8> = counts
                    .iter()
                    .map(|count| {
                        u8::try_from(counts.iter().filter(|other| *other == count).count())
                            .expect("multiplicity fits")
                    })
                    .collect();
                assert_eq!(
                    multiplicities.iter().max().expect("nonempty")
                        - multiplicities.iter().min().expect("nonempty"),
                    expected,
                    "hand {hand}"
                );
            }
            assert_eq!(
                mixed.validated_range_tie_size_cards_left_for_hand(hand),
                Some(Some(expected)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_range_tie_size_cards_left_for_hand(hand),
                Some(mixed.range_tie_size_cards_left_for_hand(hand)),
                "hand {hand}"
            );
        }
        for hand in [0, 5, u32::MAX] {
            assert_eq!(
                mixed.range_tie_size_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_range_tie_size_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        for results in [
            vec![mixed.results[0].clone(), bogus.clone()],
            vec![bogus, mixed.results[1].clone()],
        ] {
            let with_bogus = run_with(results, 3);
            for hand in [0, 1, 2, 3] {
                assert_eq!(with_bogus.range_tie_size_cards_left_for_hand(hand), None);
                assert_eq!(
                    with_bogus.validated_range_tie_size_cards_left_for_hand(hand),
                    None,
                    "hand {hand}"
                );
            }
        }
        for hand_number in [0, 1, 2, 3, 4, 6, u32::MAX] {
            let inconsistent = run_with(mixed.results.clone(), hand_number);
            for hand in [1, 2, 3, 4] {
                assert_eq!(
                    inconsistent.range_tie_size_cards_left_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
                assert_eq!(
                    inconsistent.validated_range_tie_size_cards_left_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
            }
        }
    }

    #[test]
    fn validated_range_tie_size_cards_left_for_hand_counts_folded_hands_until_the_record_is_replaced()
     {
        // A run that folded real hands names each folded
        // hand's spread; if the recorded results are then
        // replaced, the folded history disowns the run
        // and it reports no spread at all.
        let mut entropy = DeterministicEntropy::new(21);
        let mut run = BigTwoRun::new();
        assert_eq!(
            run.validated_range_tie_size_cards_left_for_hand(1),
            Some(None)
        );
        for completed in 1..=2u32 {
            let dealt = run.start_hand(&mut entropy).expect("next hand");
            let (state, cards) = play_hand(&dealt.transition.state, &dealt.transition.cards);
            let result = run.finish_hand(&state, &cards).expect("fold the hand");
            // Folded hands here use the standard ending,
            // where the last seat alone still holds
            // cards while the seats that went out share
            // the winner's 0, so the tie sizes are 3
            // and 1 and their spread is 2.
            let multiplicities: Vec<usize> = result
                .cards_left
                .iter()
                .map(|count| {
                    result
                        .cards_left
                        .iter()
                        .filter(|other| *other == count)
                        .count()
                })
                .collect();
            assert_eq!(
                multiplicities.iter().max().expect("nonempty")
                    - multiplicities.iter().min().expect("nonempty"),
                2,
                "folded hand {completed}"
            );
            for hand in 1..=completed {
                assert_eq!(
                    run.validated_range_tie_size_cards_left_for_hand(hand),
                    Some(Some(2)),
                    "hand {hand}"
                );
                assert_eq!(
                    run.validated_range_tie_size_cards_left_for_hand(hand),
                    Some(run.range_tie_size_cards_left_for_hand(hand)),
                    "hand {hand}"
                );
            }
            assert_eq!(
                run.validated_range_tie_size_cards_left_for_hand(completed + 1),
                Some(None)
            );
        }
        run.results[0] = HandResult {
            finish_order: vec![Seat(1), Seat(2), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        assert_eq!(run.previous_winner(), None);
        for hand in [1, 2, 3] {
            assert_eq!(
                run.range_tie_size_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
            assert_eq!(
                run.validated_range_tie_size_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
        }
    }

    #[test]
    fn validated_distinct_tie_sizes_cards_left_for_hand_names_genuine_counts_and_refuses_the_rest()
    {
        // `distinct_tie_sizes_cards_left_for_hand` reports
        // `None` both for a hand outside the recorded
        // range of a genuine run and for a disowned one,
        // indistinguishable.
        // `validated_distinct_tie_sizes_cards_left_for_hand`
        // must instead name every recorded hand's count
        // of a genuine run exactly — genuine results of
        // either ending included, matching
        // `distinct_tie_sizes_cards_left_for_hand`, with
        // `Some(None)` for a hand outside the recorded
        // range — and refuse a run with a bogus recorded
        // result or numbering that disagrees with the
        // results, matching `completed_hands`.
        let standard = HandResult {
            finish_order: vec![Seat(3), Seat(1), Seat(4), Seat(2)],
            cards_left: [0, 4, 0, 0],
        };
        // Two seats tie under stop-on-first-out.
        let stop_on_first_out_pair = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [5, 0, 5, 3],
        };
        let stop_on_first_out_unique = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [4, 0, 5, 3],
        };
        // All three seats still holding cards tie under
        // stop-on-first-out.
        let stop_on_first_out_triple = HandResult {
            finish_order: vec![Seat(2), Seat(1), Seat(3), Seat(4)],
            cards_left: [5, 0, 5, 5],
        };
        let bogus = HandResult {
            finish_order: vec![Seat(1), Seat(1), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        let run_with = |results: Vec<HandResult>, hand_number: u32| BigTwoRun {
            results,
            hand_number,
            three_diamonds_every_hand: false,
            stop_on_first_out: false,
            folded_hands: Vec::new(),
            restored_prefix: None,
        };
        for hand in [0, 1, u32::MAX] {
            assert_eq!(
                BigTwoRun::new().distinct_tie_sizes_cards_left_for_hand(hand),
                None
            );
            assert_eq!(
                BigTwoRun::new().validated_distinct_tie_sizes_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        let mixed = run_with(
            vec![
                standard,
                stop_on_first_out_pair,
                stop_on_first_out_unique,
                stop_on_first_out_triple,
            ],
            5,
        );
        // Standard ending: tie sizes 3 and 1, two
        // distinct. Stop-on-first-out pair: 2 and 1,
        // two; unique: only 1, one; triple: 3 and 1,
        // two.
        for (hand, expected) in [(1u32, 2u8), (2, 2), (3, 1), (4, 2)] {
            // The count is 1 exactly when the strictly
            // validated tie-size range is 0, and 2
            // exactly when the strictly validated mixed
            // answer is true; it is also the number of
            // distinct multiplicities of either strictly
            // validated array.
            assert_eq!(
                expected == 1,
                mixed.validated_range_tie_size_cards_left_for_hand(hand) == Some(Some(0)),
                "hand {hand}"
            );
            assert_eq!(
                expected == 2,
                mixed.validated_has_mixed_cards_left_for_hand(hand) == Some(Some(true)),
                "hand {hand}"
            );
            for counts in [
                mixed
                    .validated_cards_left_by_seat_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded counts"),
                mixed
                    .validated_cards_left_by_position_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded counts"),
            ] {
                let mut sizes: Vec<u8> = counts
                    .iter()
                    .map(|count| {
                        u8::try_from(counts.iter().filter(|other| *other == count).count())
                            .expect("multiplicity fits")
                    })
                    .collect();
                sizes.sort_unstable();
                sizes.dedup();
                assert_eq!(
                    u8::try_from(sizes.len()).expect("count fits"),
                    expected,
                    "hand {hand}"
                );
            }
            assert_eq!(
                mixed.validated_distinct_tie_sizes_cards_left_for_hand(hand),
                Some(Some(expected)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_distinct_tie_sizes_cards_left_for_hand(hand),
                Some(mixed.distinct_tie_sizes_cards_left_for_hand(hand)),
                "hand {hand}"
            );
        }
        for hand in [0, 5, u32::MAX] {
            assert_eq!(
                mixed.distinct_tie_sizes_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_distinct_tie_sizes_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        for results in [
            vec![mixed.results[0].clone(), bogus.clone()],
            vec![bogus, mixed.results[1].clone()],
        ] {
            let with_bogus = run_with(results, 3);
            for hand in [0, 1, 2, 3] {
                assert_eq!(
                    with_bogus.distinct_tie_sizes_cards_left_for_hand(hand),
                    None
                );
                assert_eq!(
                    with_bogus.validated_distinct_tie_sizes_cards_left_for_hand(hand),
                    None,
                    "hand {hand}"
                );
            }
        }
        for hand_number in [0, 1, 2, 3, 4, 6, u32::MAX] {
            let inconsistent = run_with(mixed.results.clone(), hand_number);
            for hand in [1, 2, 3, 4] {
                assert_eq!(
                    inconsistent.distinct_tie_sizes_cards_left_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
                assert_eq!(
                    inconsistent.validated_distinct_tie_sizes_cards_left_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
            }
        }
    }

    #[test]
    fn validated_distinct_tie_sizes_cards_left_for_hand_counts_folded_hands_until_the_record_is_replaced()
     {
        // A run that folded real hands names each folded
        // hand's count; if the recorded results are then
        // replaced, the folded history disowns the run
        // and it reports no count at all.
        let mut entropy = DeterministicEntropy::new(21);
        let mut run = BigTwoRun::new();
        assert_eq!(
            run.validated_distinct_tie_sizes_cards_left_for_hand(1),
            Some(None)
        );
        for completed in 1..=2u32 {
            let dealt = run.start_hand(&mut entropy).expect("next hand");
            let (state, cards) = play_hand(&dealt.transition.state, &dealt.transition.cards);
            let result = run.finish_hand(&state, &cards).expect("fold the hand");
            // Folded hands here use the standard ending,
            // where the last seat alone still holds
            // cards while the seats that went out share
            // the winner's 0, so the tie sizes are 3
            // and 1: two distinct sizes.
            let mut sizes: Vec<usize> = result
                .cards_left
                .iter()
                .map(|count| {
                    result
                        .cards_left
                        .iter()
                        .filter(|other| *other == count)
                        .count()
                })
                .collect();
            sizes.sort_unstable();
            sizes.dedup();
            assert_eq!(sizes, vec![1, 3], "folded hand {completed}");
            for hand in 1..=completed {
                assert_eq!(
                    run.validated_distinct_tie_sizes_cards_left_for_hand(hand),
                    Some(Some(2)),
                    "hand {hand}"
                );
                assert_eq!(
                    run.validated_distinct_tie_sizes_cards_left_for_hand(hand),
                    Some(run.distinct_tie_sizes_cards_left_for_hand(hand)),
                    "hand {hand}"
                );
            }
            assert_eq!(
                run.validated_distinct_tie_sizes_cards_left_for_hand(completed + 1),
                Some(None)
            );
        }
        run.results[0] = HandResult {
            finish_order: vec![Seat(1), Seat(2), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        assert_eq!(run.previous_winner(), None);
        for hand in [1, 2, 3] {
            assert_eq!(
                run.distinct_tie_sizes_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
            assert_eq!(
                run.validated_distinct_tie_sizes_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
        }
    }

    #[test]
    fn validated_seats_with_max_tie_size_cards_left_for_hand_names_genuine_counts_and_refuses_the_rest()
     {
        // `seats_with_max_tie_size_cards_left_for_hand`
        // reports `None` both for a hand outside the
        // recorded range of a genuine run and for a
        // disowned one, indistinguishable.
        // `validated_seats_with_max_tie_size_cards_left_for_hand`
        // must instead name every recorded hand's count
        // of a genuine run exactly — genuine results of
        // either ending included, matching
        // `seats_with_max_tie_size_cards_left_for_hand`,
        // with `Some(None)` for a hand outside the
        // recorded range — and refuse a run with a bogus
        // recorded result or numbering that disagrees
        // with the results, matching `completed_hands`.
        let standard = HandResult {
            finish_order: vec![Seat(3), Seat(1), Seat(4), Seat(2)],
            cards_left: [0, 4, 0, 0],
        };
        // Two seats tie under stop-on-first-out.
        let stop_on_first_out_pair = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [5, 0, 5, 3],
        };
        let stop_on_first_out_unique = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [4, 0, 5, 3],
        };
        // All three seats still holding cards tie under
        // stop-on-first-out.
        let stop_on_first_out_triple = HandResult {
            finish_order: vec![Seat(2), Seat(1), Seat(3), Seat(4)],
            cards_left: [5, 0, 5, 5],
        };
        let bogus = HandResult {
            finish_order: vec![Seat(1), Seat(1), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        let run_with = |results: Vec<HandResult>, hand_number: u32| BigTwoRun {
            results,
            hand_number,
            three_diamonds_every_hand: false,
            stop_on_first_out: false,
            folded_hands: Vec::new(),
            restored_prefix: None,
        };
        for hand in [0, 1, u32::MAX] {
            assert_eq!(
                BigTwoRun::new().seats_with_max_tie_size_cards_left_for_hand(hand),
                None
            );
            assert_eq!(
                BigTwoRun::new().validated_seats_with_max_tie_size_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        let mixed = run_with(
            vec![
                standard,
                stop_on_first_out_pair,
                stop_on_first_out_unique,
                stop_on_first_out_triple,
            ],
            5,
        );
        // Standard ending: the three seats that went out
        // share the largest tie. Stop-on-first-out pair:
        // the tied pair; unique: every seat's tie size
        // is the maximum, 1; triple: the three tied
        // seats still holding cards.
        for (hand, expected) in [(1u32, 3u8), (2, 2), (3, SEATS), (4, 3)] {
            // The count is `SEATS` exactly when the
            // strictly validated all-unique answer is
            // true, and otherwise exactly the strictly
            // validated largest tie size; it is also the
            // number of entries of either strictly
            // validated array whose multiplicity is that
            // largest tie size.
            assert_eq!(
                expected == SEATS,
                mixed.validated_all_unique_cards_left_for_hand(hand) == Some(Some(true)),
                "hand {hand}"
            );
            if expected != SEATS {
                assert_eq!(
                    mixed.validated_max_tie_size_cards_left_for_hand(hand),
                    Some(Some(expected)),
                    "hand {hand}"
                );
            }
            for counts in [
                mixed
                    .validated_cards_left_by_seat_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded counts"),
                mixed
                    .validated_cards_left_by_position_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded counts"),
            ] {
                let sizes: Vec<usize> = counts
                    .iter()
                    .map(|count| counts.iter().filter(|other| *other == count).count())
                    .collect();
                let maximum = sizes.iter().max().expect("recorded counts");
                assert_eq!(
                    u8::try_from(sizes.iter().filter(|size| *size == maximum).count())
                        .expect("count fits"),
                    expected,
                    "hand {hand}"
                );
            }
            assert_eq!(
                mixed.validated_seats_with_max_tie_size_cards_left_for_hand(hand),
                Some(Some(expected)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_seats_with_max_tie_size_cards_left_for_hand(hand),
                Some(mixed.seats_with_max_tie_size_cards_left_for_hand(hand)),
                "hand {hand}"
            );
        }
        for hand in [0, 5, u32::MAX] {
            assert_eq!(
                mixed.seats_with_max_tie_size_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_seats_with_max_tie_size_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        for results in [
            vec![mixed.results[0].clone(), bogus.clone()],
            vec![bogus, mixed.results[1].clone()],
        ] {
            let with_bogus = run_with(results, 3);
            for hand in [0, 1, 2, 3] {
                assert_eq!(
                    with_bogus.seats_with_max_tie_size_cards_left_for_hand(hand),
                    None
                );
                assert_eq!(
                    with_bogus.validated_seats_with_max_tie_size_cards_left_for_hand(hand),
                    None,
                    "hand {hand}"
                );
            }
        }
        for hand_number in [0, 1, 2, 3, 4, 6, u32::MAX] {
            let inconsistent = run_with(mixed.results.clone(), hand_number);
            for hand in [1, 2, 3, 4] {
                assert_eq!(
                    inconsistent.seats_with_max_tie_size_cards_left_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
                assert_eq!(
                    inconsistent.validated_seats_with_max_tie_size_cards_left_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
            }
        }
    }

    #[test]
    fn validated_seats_with_max_tie_size_cards_left_for_hand_counts_folded_hands_until_the_record_is_replaced()
     {
        // A run that folded real hands names each folded
        // hand's count; if the recorded results are then
        // replaced, the folded history disowns the run
        // and it reports no count at all.
        let mut entropy = DeterministicEntropy::new(21);
        let mut run = BigTwoRun::new();
        assert_eq!(
            run.validated_seats_with_max_tie_size_cards_left_for_hand(1),
            Some(None)
        );
        for completed in 1..=2u32 {
            let dealt = run.start_hand(&mut entropy).expect("next hand");
            let (state, cards) = play_hand(&dealt.transition.state, &dealt.transition.cards);
            let result = run.finish_hand(&state, &cards).expect("fold the hand");
            // Folded hands here use the standard ending,
            // where the last seat alone still holds
            // cards while the seats that went out share
            // the winner's 0, so three seats belong to
            // the largest tie.
            let sizes: Vec<usize> = result
                .cards_left
                .iter()
                .map(|count| {
                    result
                        .cards_left
                        .iter()
                        .filter(|other| *other == count)
                        .count()
                })
                .collect();
            let maximum = sizes.iter().max().expect("recorded counts");
            assert_eq!(
                sizes.iter().filter(|size| *size == maximum).count(),
                3,
                "folded hand {completed}"
            );
            for hand in 1..=completed {
                assert_eq!(
                    run.validated_seats_with_max_tie_size_cards_left_for_hand(hand),
                    Some(Some(3)),
                    "hand {hand}"
                );
                assert_eq!(
                    run.validated_seats_with_max_tie_size_cards_left_for_hand(hand),
                    Some(run.seats_with_max_tie_size_cards_left_for_hand(hand)),
                    "hand {hand}"
                );
            }
            assert_eq!(
                run.validated_seats_with_max_tie_size_cards_left_for_hand(completed + 1),
                Some(None)
            );
        }
        run.results[0] = HandResult {
            finish_order: vec![Seat(1), Seat(2), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        assert_eq!(run.previous_winner(), None);
        for hand in [1, 2, 3] {
            assert_eq!(
                run.seats_with_max_tie_size_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
            assert_eq!(
                run.validated_seats_with_max_tie_size_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
        }
    }

    #[test]
    fn validated_seats_with_min_tie_size_cards_left_for_hand_names_genuine_counts_and_refuses_the_rest()
     {
        // `seats_with_min_tie_size_cards_left_for_hand`
        // reports `None` both for a hand outside the
        // recorded range of a genuine run and for a
        // disowned one, indistinguishable.
        // `validated_seats_with_min_tie_size_cards_left_for_hand`
        // must instead name every recorded hand's count
        // of a genuine run exactly — genuine results of
        // either ending included, matching
        // `seats_with_min_tie_size_cards_left_for_hand`,
        // with `Some(None)` for a hand outside the
        // recorded range — and refuse a run with a bogus
        // recorded result or numbering that disagrees
        // with the results, matching `completed_hands`.
        let standard = HandResult {
            finish_order: vec![Seat(3), Seat(1), Seat(4), Seat(2)],
            cards_left: [0, 4, 0, 0],
        };
        // Two seats tie under stop-on-first-out.
        let stop_on_first_out_pair = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [5, 0, 5, 3],
        };
        let stop_on_first_out_unique = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [4, 0, 5, 3],
        };
        // All three seats still holding cards tie under
        // stop-on-first-out.
        let stop_on_first_out_triple = HandResult {
            finish_order: vec![Seat(2), Seat(1), Seat(3), Seat(4)],
            cards_left: [5, 0, 5, 5],
        };
        let bogus = HandResult {
            finish_order: vec![Seat(1), Seat(1), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        let run_with = |results: Vec<HandResult>, hand_number: u32| BigTwoRun {
            results,
            hand_number,
            three_diamonds_every_hand: false,
            stop_on_first_out: false,
            folded_hands: Vec::new(),
            restored_prefix: None,
        };
        for hand in [0, 1, u32::MAX] {
            assert_eq!(
                BigTwoRun::new().seats_with_min_tie_size_cards_left_for_hand(hand),
                None
            );
            assert_eq!(
                BigTwoRun::new().validated_seats_with_min_tie_size_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        let mixed = run_with(
            vec![
                standard,
                stop_on_first_out_pair,
                stop_on_first_out_unique,
                stop_on_first_out_triple,
            ],
            5,
        );
        // Standard ending: the last seat alone belongs
        // to the smallest tie. Stop-on-first-out pair:
        // the winner and the seat whose count is unique;
        // unique: every seat's tie size is the minimum,
        // 1; triple: the winner alone.
        for (hand, expected) in [(1u32, 1u8), (2, 2), (3, SEATS), (4, 1)] {
            // The count is `SEATS` exactly when the
            // strictly validated all-unique answer is
            // true, and otherwise exactly the strictly
            // validated smallest tie size; it is also the
            // number of entries of either strictly
            // validated array whose multiplicity is that
            // smallest tie size.
            assert_eq!(
                expected == SEATS,
                mixed.validated_all_unique_cards_left_for_hand(hand) == Some(Some(true)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_min_tie_size_cards_left_for_hand(hand),
                Some(Some(1)),
                "hand {hand}"
            );
            if expected != SEATS {
                assert_eq!(
                    mixed.validated_seats_with_unique_cards_left_for_hand(hand),
                    Some(Some(expected)),
                    "hand {hand}"
                );
            }
            for counts in [
                mixed
                    .validated_cards_left_by_seat_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded counts"),
                mixed
                    .validated_cards_left_by_position_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded counts"),
            ] {
                let sizes: Vec<usize> = counts
                    .iter()
                    .map(|count| counts.iter().filter(|other| *other == count).count())
                    .collect();
                let minimum = sizes.iter().min().expect("recorded counts");
                assert_eq!(
                    u8::try_from(sizes.iter().filter(|size| *size == minimum).count())
                        .expect("count fits"),
                    expected,
                    "hand {hand}"
                );
            }
            assert_eq!(
                mixed.validated_seats_with_min_tie_size_cards_left_for_hand(hand),
                Some(Some(expected)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_seats_with_min_tie_size_cards_left_for_hand(hand),
                Some(mixed.seats_with_min_tie_size_cards_left_for_hand(hand)),
                "hand {hand}"
            );
        }
        for hand in [0, 5, u32::MAX] {
            assert_eq!(
                mixed.seats_with_min_tie_size_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_seats_with_min_tie_size_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        for results in [
            vec![mixed.results[0].clone(), bogus.clone()],
            vec![bogus, mixed.results[1].clone()],
        ] {
            let with_bogus = run_with(results, 3);
            for hand in [0, 1, 2, 3] {
                assert_eq!(
                    with_bogus.seats_with_min_tie_size_cards_left_for_hand(hand),
                    None
                );
                assert_eq!(
                    with_bogus.validated_seats_with_min_tie_size_cards_left_for_hand(hand),
                    None,
                    "hand {hand}"
                );
            }
        }
        for hand_number in [0, 1, 2, 3, 4, 6, u32::MAX] {
            let inconsistent = run_with(mixed.results.clone(), hand_number);
            for hand in [1, 2, 3, 4] {
                assert_eq!(
                    inconsistent.seats_with_min_tie_size_cards_left_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
                assert_eq!(
                    inconsistent.validated_seats_with_min_tie_size_cards_left_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
            }
        }
    }

    #[test]
    fn validated_seats_with_min_tie_size_cards_left_for_hand_counts_folded_hands_until_the_record_is_replaced()
     {
        // A run that folded real hands names each folded
        // hand's count; if the recorded results are then
        // replaced, the folded history disowns the run
        // and it reports no count at all.
        let mut entropy = DeterministicEntropy::new(21);
        let mut run = BigTwoRun::new();
        assert_eq!(
            run.validated_seats_with_min_tie_size_cards_left_for_hand(1),
            Some(None)
        );
        for completed in 1..=2u32 {
            let dealt = run.start_hand(&mut entropy).expect("next hand");
            let (state, cards) = play_hand(&dealt.transition.state, &dealt.transition.cards);
            let result = run.finish_hand(&state, &cards).expect("fold the hand");
            // Folded hands here use the standard ending,
            // where the last seat alone still holds
            // cards while the seats that went out share
            // the winner's 0, so one seat belongs to
            // the smallest tie.
            let sizes: Vec<usize> = result
                .cards_left
                .iter()
                .map(|count| {
                    result
                        .cards_left
                        .iter()
                        .filter(|other| *other == count)
                        .count()
                })
                .collect();
            let minimum = sizes.iter().min().expect("recorded counts");
            assert_eq!(
                sizes.iter().filter(|size| *size == minimum).count(),
                1,
                "folded hand {completed}"
            );
            for hand in 1..=completed {
                assert_eq!(
                    run.validated_seats_with_min_tie_size_cards_left_for_hand(hand),
                    Some(Some(1)),
                    "hand {hand}"
                );
                assert_eq!(
                    run.validated_seats_with_min_tie_size_cards_left_for_hand(hand),
                    Some(run.seats_with_min_tie_size_cards_left_for_hand(hand)),
                    "hand {hand}"
                );
            }
            assert_eq!(
                run.validated_seats_with_min_tie_size_cards_left_for_hand(completed + 1),
                Some(None)
            );
        }
        run.results[0] = HandResult {
            finish_order: vec![Seat(1), Seat(2), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        assert_eq!(run.previous_winner(), None);
        for hand in [1, 2, 3] {
            assert_eq!(
                run.seats_with_min_tie_size_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
            assert_eq!(
                run.validated_seats_with_min_tie_size_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
        }
    }

    #[test]
    fn validated_has_repeated_tie_size_cards_left_for_hand_names_genuine_answers_and_refuses_the_rest()
     {
        // The plain helper reports `None` both outside
        // the recorded range and for a disowned run; the
        // validated companion must name genuine answers
        // (either ending), `Some(None)` outside the
        // range, and refuse bogus/inconsistent runs.
        let standard = HandResult {
            finish_order: vec![Seat(3), Seat(1), Seat(4), Seat(2)],
            cards_left: [0, 4, 0, 0],
        };
        let stop_on_first_out_pair = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [5, 0, 5, 3],
        };
        let stop_on_first_out_unique = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [4, 0, 5, 3],
        };
        let stop_on_first_out_triple = HandResult {
            finish_order: vec![Seat(2), Seat(1), Seat(3), Seat(4)],
            cards_left: [5, 0, 5, 5],
        };
        let bogus = HandResult {
            finish_order: vec![Seat(1), Seat(1), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        let run_with = |results: Vec<HandResult>, hand_number: u32| BigTwoRun {
            results,
            hand_number,
            three_diamonds_every_hand: false,
            stop_on_first_out: false,
            folded_hands: Vec::new(),
            restored_prefix: None,
        };
        for hand in [0, 1, u32::MAX] {
            assert_eq!(
                BigTwoRun::new().has_repeated_tie_size_cards_left_for_hand(hand),
                None
            );
            assert_eq!(
                BigTwoRun::new().validated_has_repeated_tie_size_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        let mixed = run_with(
            vec![
                standard,
                stop_on_first_out_pair,
                stop_on_first_out_unique,
                stop_on_first_out_triple,
            ],
            5,
        );
        // Standard (tie sizes 3,1) and triple (3,1):
        // no repeat. Pair (2,1,1) and unique (1,1,1,1):
        // tie size 1 repeats.
        for (hand, expected) in [(1u32, false), (2, true), (3, true), (4, false)] {
            assert_eq!(
                expected,
                mixed
                    .validated_distinct_tie_sizes_cards_left_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded hand")
                    < mixed
                        .validated_distinct_cards_left_for_hand(hand)
                        .expect("genuine run")
                        .expect("recorded hand"),
                "hand {hand}"
            );
            assert_eq!(
                expected,
                mixed
                    .validated_seats_with_unique_cards_left_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded hand")
                    >= 2,
                "hand {hand}"
            );
            for counts in [
                mixed
                    .validated_cards_left_by_seat_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded counts"),
                mixed
                    .validated_cards_left_by_position_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded counts"),
            ] {
                let mut sizes: Vec<usize> = Vec::new();
                for (index, count) in counts.iter().enumerate() {
                    if !counts[..index].contains(count) {
                        sizes.push(counts.iter().filter(|other| *other == count).count());
                    }
                }
                let mut distinct = sizes.clone();
                distinct.sort_unstable();
                distinct.dedup();
                assert_eq!(distinct.len() < sizes.len(), expected, "hand {hand}");
            }
            assert_eq!(
                mixed.validated_has_repeated_tie_size_cards_left_for_hand(hand),
                Some(Some(expected)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_has_repeated_tie_size_cards_left_for_hand(hand),
                Some(mixed.has_repeated_tie_size_cards_left_for_hand(hand)),
                "hand {hand}"
            );
        }
        for hand in [0, 5, u32::MAX] {
            assert_eq!(
                mixed.has_repeated_tie_size_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_has_repeated_tie_size_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        for results in [
            vec![mixed.results[0].clone(), bogus.clone()],
            vec![bogus, mixed.results[1].clone()],
        ] {
            let with_bogus = run_with(results, 3);
            for hand in [0, 1, 2, 3] {
                assert_eq!(
                    with_bogus.has_repeated_tie_size_cards_left_for_hand(hand),
                    None
                );
                assert_eq!(
                    with_bogus.validated_has_repeated_tie_size_cards_left_for_hand(hand),
                    None,
                    "hand {hand}"
                );
            }
        }
        for hand_number in [0, 1, 2, 3, 4, 6, u32::MAX] {
            let inconsistent = run_with(mixed.results.clone(), hand_number);
            for hand in [1, 2, 3, 4] {
                assert_eq!(
                    inconsistent.has_repeated_tie_size_cards_left_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
                assert_eq!(
                    inconsistent.validated_has_repeated_tie_size_cards_left_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
            }
        }
    }

    #[test]
    fn validated_has_repeated_tie_size_cards_left_for_hand_counts_folded_hands_until_the_record_is_replaced()
     {
        let mut entropy = DeterministicEntropy::new(21);
        let mut run = BigTwoRun::new();
        assert_eq!(
            run.validated_has_repeated_tie_size_cards_left_for_hand(1),
            Some(None)
        );
        for completed in 1..=2u32 {
            let dealt = run.start_hand(&mut entropy).expect("next hand");
            let (state, cards) = play_hand(&dealt.transition.state, &dealt.transition.cards);
            run.finish_hand(&state, &cards).expect("fold the hand");
            // Standard ending: tie sizes 3 and 1, no repeat.
            for hand in 1..=completed {
                assert_eq!(
                    run.validated_has_repeated_tie_size_cards_left_for_hand(hand),
                    Some(Some(false)),
                    "hand {hand}"
                );
                assert_eq!(
                    run.validated_has_repeated_tie_size_cards_left_for_hand(hand),
                    Some(run.has_repeated_tie_size_cards_left_for_hand(hand)),
                    "hand {hand}"
                );
            }
            assert_eq!(
                run.validated_has_repeated_tie_size_cards_left_for_hand(completed + 1),
                Some(None)
            );
        }
        run.results[0] = HandResult {
            finish_order: vec![Seat(1), Seat(2), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        assert_eq!(run.previous_winner(), None);
        for hand in [1, 2, 3] {
            assert_eq!(
                run.has_repeated_tie_size_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
            assert_eq!(
                run.validated_has_repeated_tie_size_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
        }
    }

    #[test]
    fn validated_all_tie_sizes_unique_cards_left_for_hand_names_genuine_answers_and_refuses_the_rest()
     {
        // The plain helper reports `None` both outside
        // the recorded range and for a disowned run; the
        // validated companion must name genuine answers
        // (either ending), `Some(None)` outside the
        // range, and refuse bogus/inconsistent runs.
        let standard = HandResult {
            finish_order: vec![Seat(3), Seat(1), Seat(4), Seat(2)],
            cards_left: [0, 4, 0, 0],
        };
        let stop_on_first_out_pair = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [5, 0, 5, 3],
        };
        let stop_on_first_out_unique = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [4, 0, 5, 3],
        };
        let stop_on_first_out_triple = HandResult {
            finish_order: vec![Seat(2), Seat(1), Seat(3), Seat(4)],
            cards_left: [5, 0, 5, 5],
        };
        let bogus = HandResult {
            finish_order: vec![Seat(1), Seat(1), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        let run_with = |results: Vec<HandResult>, hand_number: u32| BigTwoRun {
            results,
            hand_number,
            three_diamonds_every_hand: false,
            stop_on_first_out: false,
            folded_hands: Vec::new(),
            restored_prefix: None,
        };
        for hand in [0, 1, u32::MAX] {
            assert_eq!(
                BigTwoRun::new().all_tie_sizes_unique_cards_left_for_hand(hand),
                None
            );
            assert_eq!(
                BigTwoRun::new().validated_all_tie_sizes_unique_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        let mixed = run_with(
            vec![
                standard,
                stop_on_first_out_pair,
                stop_on_first_out_unique,
                stop_on_first_out_triple,
            ],
            5,
        );
        // Standard (tie sizes 3,1) and triple (3,1):
        // all unique. Pair (2,1,1) and unique
        // (1,1,1,1): tie size 1 repeats.
        for (hand, expected) in [(1u32, true), (2, false), (3, false), (4, true)] {
            assert_eq!(
                expected,
                mixed
                    .validated_distinct_tie_sizes_cards_left_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded hand")
                    == mixed
                        .validated_distinct_cards_left_for_hand(hand)
                        .expect("genuine run")
                        .expect("recorded hand"),
                "hand {hand}"
            );
            assert_eq!(
                expected,
                mixed
                    .validated_seats_with_unique_cards_left_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded hand")
                    <= 1,
                "hand {hand}"
            );
            assert_eq!(
                expected,
                !mixed
                    .validated_has_repeated_tie_size_cards_left_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded hand"),
                "hand {hand}"
            );
            for counts in [
                mixed
                    .validated_cards_left_by_seat_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded counts"),
                mixed
                    .validated_cards_left_by_position_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded counts"),
            ] {
                let mut sizes: Vec<usize> = Vec::new();
                for (index, count) in counts.iter().enumerate() {
                    if !counts[..index].contains(count) {
                        sizes.push(counts.iter().filter(|other| *other == count).count());
                    }
                }
                let mut distinct = sizes.clone();
                distinct.sort_unstable();
                distinct.dedup();
                assert_eq!(distinct.len() == sizes.len(), expected, "hand {hand}");
            }
            assert_eq!(
                mixed.validated_all_tie_sizes_unique_cards_left_for_hand(hand),
                Some(Some(expected)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_all_tie_sizes_unique_cards_left_for_hand(hand),
                Some(mixed.all_tie_sizes_unique_cards_left_for_hand(hand)),
                "hand {hand}"
            );
        }
        for hand in [0, 5, u32::MAX] {
            assert_eq!(
                mixed.all_tie_sizes_unique_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_all_tie_sizes_unique_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        for results in [
            vec![mixed.results[0].clone(), bogus.clone()],
            vec![bogus, mixed.results[1].clone()],
        ] {
            let with_bogus = run_with(results, 3);
            for hand in [0, 1, 2, 3] {
                assert_eq!(
                    with_bogus.all_tie_sizes_unique_cards_left_for_hand(hand),
                    None
                );
                assert_eq!(
                    with_bogus.validated_all_tie_sizes_unique_cards_left_for_hand(hand),
                    None,
                    "hand {hand}"
                );
            }
        }
        for hand_number in [0, 1, 2, 3, 4, 6, u32::MAX] {
            let inconsistent = run_with(mixed.results.clone(), hand_number);
            for hand in [1, 2, 3, 4] {
                assert_eq!(
                    inconsistent.all_tie_sizes_unique_cards_left_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
                assert_eq!(
                    inconsistent.validated_all_tie_sizes_unique_cards_left_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
            }
        }
    }

    #[test]
    fn validated_all_tie_sizes_unique_cards_left_for_hand_counts_folded_hands_until_the_record_is_replaced()
     {
        let mut entropy = DeterministicEntropy::new(21);
        let mut run = BigTwoRun::new();
        assert_eq!(
            run.validated_all_tie_sizes_unique_cards_left_for_hand(1),
            Some(None)
        );
        for completed in 1..=2u32 {
            let dealt = run.start_hand(&mut entropy).expect("next hand");
            let (state, cards) = play_hand(&dealt.transition.state, &dealt.transition.cards);
            run.finish_hand(&state, &cards).expect("fold the hand");
            // Standard ending: tie sizes 3 and 1, all unique.
            for hand in 1..=completed {
                assert_eq!(
                    run.validated_all_tie_sizes_unique_cards_left_for_hand(hand),
                    Some(Some(true)),
                    "hand {hand}"
                );
                assert_eq!(
                    run.validated_all_tie_sizes_unique_cards_left_for_hand(hand),
                    Some(run.all_tie_sizes_unique_cards_left_for_hand(hand)),
                    "hand {hand}"
                );
            }
            assert_eq!(
                run.validated_all_tie_sizes_unique_cards_left_for_hand(completed + 1),
                Some(None)
            );
        }
        run.results[0] = HandResult {
            finish_order: vec![Seat(1), Seat(2), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        assert_eq!(run.previous_winner(), None);
        for hand in [1, 2, 3] {
            assert_eq!(
                run.all_tie_sizes_unique_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
            assert_eq!(
                run.validated_all_tie_sizes_unique_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
        }
    }

    #[test]
    fn validated_all_tie_sizes_repeated_cards_left_for_hand_names_genuine_answers_and_refuses_the_rest()
     {
        // The plain helper reports `None` both outside
        // the recorded range and for a disowned run; the
        // validated companion must name genuine answers
        // (either ending), `Some(None)` outside the
        // range, and refuse bogus/inconsistent runs.
        let standard = HandResult {
            finish_order: vec![Seat(3), Seat(1), Seat(4), Seat(2)],
            cards_left: [0, 4, 0, 0],
        };
        let stop_on_first_out_pair = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [5, 0, 5, 3],
        };
        let stop_on_first_out_unique = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [4, 0, 5, 3],
        };
        let stop_on_first_out_triple = HandResult {
            finish_order: vec![Seat(2), Seat(1), Seat(3), Seat(4)],
            cards_left: [5, 0, 5, 5],
        };
        let bogus = HandResult {
            finish_order: vec![Seat(1), Seat(1), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        let run_with = |results: Vec<HandResult>, hand_number: u32| BigTwoRun {
            results,
            hand_number,
            three_diamonds_every_hand: false,
            stop_on_first_out: false,
            folded_hands: Vec::new(),
            restored_prefix: None,
        };
        for hand in [0, 1, u32::MAX] {
            assert_eq!(
                BigTwoRun::new().all_tie_sizes_repeated_cards_left_for_hand(hand),
                None
            );
            assert_eq!(
                BigTwoRun::new().validated_all_tie_sizes_repeated_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        let mixed = run_with(
            vec![
                standard,
                stop_on_first_out_pair,
                stop_on_first_out_unique,
                stop_on_first_out_triple,
            ],
            5,
        );
        // Standard (tie sizes 3,1), pair (2,1,1), and
        // triple (3,1): some tie size is held by one
        // distinct count. Unique (1,1,1,1): tie size 1
        // repeats for every distinct count.
        for (hand, expected) in [(1u32, false), (2, false), (3, true), (4, false)] {
            assert_eq!(
                expected,
                mixed
                    .validated_distinct_tie_sizes_cards_left_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded hand")
                    == 1,
                "hand {hand}"
            );
            assert_eq!(
                expected,
                mixed
                    .validated_all_unique_cards_left_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded hand"),
                "hand {hand}"
            );
            assert_eq!(
                expected,
                mixed
                    .validated_seats_with_unique_cards_left_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded hand")
                    == SEATS,
                "hand {hand}"
            );
            for counts in [
                mixed
                    .validated_cards_left_by_seat_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded counts"),
                mixed
                    .validated_cards_left_by_position_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded counts"),
            ] {
                let mut sizes: Vec<usize> = Vec::new();
                for (index, count) in counts.iter().enumerate() {
                    if !counts[..index].contains(count) {
                        sizes.push(counts.iter().filter(|other| *other == count).count());
                    }
                }
                assert_eq!(
                    sizes
                        .iter()
                        .all(|size| sizes.iter().filter(|other| *other == size).count() >= 2),
                    expected,
                    "hand {hand}"
                );
            }
            assert_eq!(
                mixed.validated_all_tie_sizes_repeated_cards_left_for_hand(hand),
                Some(Some(expected)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_all_tie_sizes_repeated_cards_left_for_hand(hand),
                Some(mixed.all_tie_sizes_repeated_cards_left_for_hand(hand)),
                "hand {hand}"
            );
        }
        for hand in [0, 5, u32::MAX] {
            assert_eq!(
                mixed.all_tie_sizes_repeated_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_all_tie_sizes_repeated_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        for results in [
            vec![mixed.results[0].clone(), bogus.clone()],
            vec![bogus, mixed.results[1].clone()],
        ] {
            let with_bogus = run_with(results, 3);
            for hand in [0, 1, 2, 3] {
                assert_eq!(
                    with_bogus.all_tie_sizes_repeated_cards_left_for_hand(hand),
                    None
                );
                assert_eq!(
                    with_bogus.validated_all_tie_sizes_repeated_cards_left_for_hand(hand),
                    None,
                    "hand {hand}"
                );
            }
        }
        for hand_number in [0, 1, 2, 3, 4, 6, u32::MAX] {
            let inconsistent = run_with(mixed.results.clone(), hand_number);
            for hand in [1, 2, 3, 4] {
                assert_eq!(
                    inconsistent.all_tie_sizes_repeated_cards_left_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
                assert_eq!(
                    inconsistent.validated_all_tie_sizes_repeated_cards_left_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
            }
        }
    }

    #[test]
    fn validated_all_tie_sizes_repeated_cards_left_for_hand_counts_folded_hands_until_the_record_is_replaced()
     {
        let mut entropy = DeterministicEntropy::new(21);
        let mut run = BigTwoRun::new();
        assert_eq!(
            run.validated_all_tie_sizes_repeated_cards_left_for_hand(1),
            Some(None)
        );
        for completed in 1..=2u32 {
            let dealt = run.start_hand(&mut entropy).expect("next hand");
            let (state, cards) = play_hand(&dealt.transition.state, &dealt.transition.cards);
            run.finish_hand(&state, &cards).expect("fold the hand");
            // Standard ending: tie sizes 3 and 1, not all
            // repeated.
            for hand in 1..=completed {
                assert_eq!(
                    run.validated_all_tie_sizes_repeated_cards_left_for_hand(hand),
                    Some(Some(false)),
                    "hand {hand}"
                );
                assert_eq!(
                    run.validated_all_tie_sizes_repeated_cards_left_for_hand(hand),
                    Some(run.all_tie_sizes_repeated_cards_left_for_hand(hand)),
                    "hand {hand}"
                );
            }
            assert_eq!(
                run.validated_all_tie_sizes_repeated_cards_left_for_hand(completed + 1),
                Some(None)
            );
        }
        run.results[0] = HandResult {
            finish_order: vec![Seat(1), Seat(2), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        assert_eq!(run.previous_winner(), None);
        for hand in [1, 2, 3] {
            assert_eq!(
                run.all_tie_sizes_repeated_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
            assert_eq!(
                run.validated_all_tie_sizes_repeated_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
        }
    }

    #[test]
    fn validated_has_mixed_tie_sizes_cards_left_for_hand_names_genuine_answers_and_refuses_the_rest()
     {
        // The plain helper reports `None` both outside
        // the recorded range and for a disowned run; the
        // validated companion must name genuine answers
        // (either ending), `Some(None)` outside the
        // range, and refuse bogus/inconsistent runs.
        let standard = HandResult {
            finish_order: vec![Seat(3), Seat(1), Seat(4), Seat(2)],
            cards_left: [0, 4, 0, 0],
        };
        let stop_on_first_out_pair = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [5, 0, 5, 3],
        };
        let stop_on_first_out_unique = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [4, 0, 5, 3],
        };
        let stop_on_first_out_triple = HandResult {
            finish_order: vec![Seat(2), Seat(1), Seat(3), Seat(4)],
            cards_left: [5, 0, 5, 5],
        };
        let bogus = HandResult {
            finish_order: vec![Seat(1), Seat(1), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        let run_with = |results: Vec<HandResult>, hand_number: u32| BigTwoRun {
            results,
            hand_number,
            three_diamonds_every_hand: false,
            stop_on_first_out: false,
            folded_hands: Vec::new(),
            restored_prefix: None,
        };
        for hand in [0, 1, u32::MAX] {
            assert_eq!(
                BigTwoRun::new().has_mixed_tie_sizes_cards_left_for_hand(hand),
                None
            );
            assert_eq!(
                BigTwoRun::new().validated_has_mixed_tie_sizes_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        let mixed = run_with(
            vec![
                standard,
                stop_on_first_out_pair,
                stop_on_first_out_unique,
                stop_on_first_out_triple,
            ],
            5,
        );
        // Standard (tie sizes 3,1) and triple (3,1): no
        // tie size repeats. Unique (1,1,1,1): no tie
        // size is unique. Pair (2,1,1): tie size 1
        // repeats and tie size 2 is unique.
        for (hand, expected) in [(1u32, false), (2, true), (3, false), (4, false)] {
            assert_eq!(
                expected,
                !mixed
                    .validated_all_tie_sizes_unique_cards_left_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded hand")
                    && !mixed
                        .validated_all_tie_sizes_repeated_cards_left_for_hand(hand)
                        .expect("genuine run")
                        .expect("recorded hand"),
                "hand {hand}"
            );
            for counts in [
                mixed
                    .validated_cards_left_by_seat_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded counts"),
                mixed
                    .validated_cards_left_by_position_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded counts"),
            ] {
                let mut sizes: Vec<usize> = Vec::new();
                for (index, count) in counts.iter().enumerate() {
                    if !counts[..index].contains(count) {
                        sizes.push(counts.iter().filter(|other| *other == count).count());
                    }
                }
                assert_eq!(
                    sizes
                        .iter()
                        .any(|size| sizes.iter().filter(|other| *other == size).count() >= 2)
                        && sizes.iter().any(|size| sizes
                            .iter()
                            .filter(|other| *other == size)
                            .count()
                            == 1),
                    expected,
                    "hand {hand}"
                );
            }
            assert_eq!(
                mixed.validated_has_mixed_tie_sizes_cards_left_for_hand(hand),
                Some(Some(expected)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_has_mixed_tie_sizes_cards_left_for_hand(hand),
                Some(mixed.has_mixed_tie_sizes_cards_left_for_hand(hand)),
                "hand {hand}"
            );
        }
        for hand in [0, 5, u32::MAX] {
            assert_eq!(
                mixed.has_mixed_tie_sizes_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_has_mixed_tie_sizes_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        for results in [
            vec![mixed.results[0].clone(), bogus.clone()],
            vec![bogus, mixed.results[1].clone()],
        ] {
            let with_bogus = run_with(results, 3);
            for hand in [0, 1, 2, 3] {
                assert_eq!(
                    with_bogus.has_mixed_tie_sizes_cards_left_for_hand(hand),
                    None
                );
                assert_eq!(
                    with_bogus.validated_has_mixed_tie_sizes_cards_left_for_hand(hand),
                    None,
                    "hand {hand}"
                );
            }
        }
        for hand_number in [0, 1, 2, 3, 4, 6, u32::MAX] {
            let inconsistent = run_with(mixed.results.clone(), hand_number);
            for hand in [1, 2, 3, 4] {
                assert_eq!(
                    inconsistent.has_mixed_tie_sizes_cards_left_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
                assert_eq!(
                    inconsistent.validated_has_mixed_tie_sizes_cards_left_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
            }
        }
    }

    #[test]
    fn validated_has_mixed_tie_sizes_cards_left_for_hand_counts_folded_hands_until_the_record_is_replaced()
     {
        let mut entropy = DeterministicEntropy::new(21);
        let mut run = BigTwoRun::new();
        assert_eq!(
            run.validated_has_mixed_tie_sizes_cards_left_for_hand(1),
            Some(None)
        );
        for completed in 1..=2u32 {
            let dealt = run.start_hand(&mut entropy).expect("next hand");
            let (state, cards) = play_hand(&dealt.transition.state, &dealt.transition.cards);
            run.finish_hand(&state, &cards).expect("fold the hand");
            // Standard ending: tie sizes 3 and 1, not
            // mixed.
            for hand in 1..=completed {
                assert_eq!(
                    run.validated_has_mixed_tie_sizes_cards_left_for_hand(hand),
                    Some(Some(false)),
                    "hand {hand}"
                );
                assert_eq!(
                    run.validated_has_mixed_tie_sizes_cards_left_for_hand(hand),
                    Some(run.has_mixed_tie_sizes_cards_left_for_hand(hand)),
                    "hand {hand}"
                );
            }
            assert_eq!(
                run.validated_has_mixed_tie_sizes_cards_left_for_hand(completed + 1),
                Some(None)
            );
        }
        run.results[0] = HandResult {
            finish_order: vec![Seat(1), Seat(2), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        assert_eq!(run.previous_winner(), None);
        for hand in [1, 2, 3] {
            assert_eq!(
                run.has_mixed_tie_sizes_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
            assert_eq!(
                run.validated_has_mixed_tie_sizes_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
        }
    }

    #[test]
    fn validated_seats_with_repeated_tie_size_cards_left_for_hand_names_genuine_counts_and_refuses_the_rest()
     {
        // The plain helper reports `None` both outside
        // the recorded range and for a disowned run; the
        // validated companion must name genuine counts
        // (either ending), `Some(None)` outside the
        // range, and refuse bogus/inconsistent runs.
        let standard = HandResult {
            finish_order: vec![Seat(3), Seat(1), Seat(4), Seat(2)],
            cards_left: [0, 4, 0, 0],
        };
        let stop_on_first_out_pair = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [5, 0, 5, 3],
        };
        let stop_on_first_out_unique = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [4, 0, 5, 3],
        };
        let stop_on_first_out_triple = HandResult {
            finish_order: vec![Seat(2), Seat(1), Seat(3), Seat(4)],
            cards_left: [5, 0, 5, 5],
        };
        let bogus = HandResult {
            finish_order: vec![Seat(1), Seat(1), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        let run_with = |results: Vec<HandResult>, hand_number: u32| BigTwoRun {
            results,
            hand_number,
            three_diamonds_every_hand: false,
            stop_on_first_out: false,
            folded_hands: Vec::new(),
            restored_prefix: None,
        };
        for hand in [0, 1, u32::MAX] {
            assert_eq!(
                BigTwoRun::new().seats_with_repeated_tie_size_cards_left_for_hand(hand),
                None
            );
            assert_eq!(
                BigTwoRun::new().validated_seats_with_repeated_tie_size_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        let mixed = run_with(
            vec![
                standard,
                stop_on_first_out_pair,
                stop_on_first_out_unique,
                stop_on_first_out_triple,
            ],
            5,
        );
        // Standard (tie sizes 3,1) and triple (3,1): no
        // tie size repeats, so no seat is counted.
        // Unique (1,1,1,1): every seat is counted.
        // Pair (2,1,1): the two seats in a tie of 1 are
        // counted.
        for (hand, expected) in [(1u32, 0u8), (2, 2), (3, 4), (4, 0)] {
            assert_eq!(
                expected > 0,
                mixed
                    .validated_has_repeated_tie_size_cards_left_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded hand"),
                "hand {hand}"
            );
            for counts in [
                mixed
                    .validated_cards_left_by_seat_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded counts"),
                mixed
                    .validated_cards_left_by_position_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded counts"),
            ] {
                let mut sizes: Vec<usize> = Vec::new();
                for (index, count) in counts.iter().enumerate() {
                    if !counts[..index].contains(count) {
                        sizes.push(counts.iter().filter(|other| *other == count).count());
                    }
                }
                assert_eq!(
                    u8::try_from(
                        counts
                            .iter()
                            .filter(|count| {
                                let size = counts.iter().filter(|other| *other == *count).count();
                                sizes.iter().filter(|other| **other == size).count() >= 2
                            })
                            .count(),
                    )
                    .expect("seat count fits"),
                    expected,
                    "hand {hand}"
                );
            }
            assert_eq!(
                mixed.validated_seats_with_repeated_tie_size_cards_left_for_hand(hand),
                Some(Some(expected)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_seats_with_repeated_tie_size_cards_left_for_hand(hand),
                Some(mixed.seats_with_repeated_tie_size_cards_left_for_hand(hand)),
                "hand {hand}"
            );
        }
        for hand in [0, 5, u32::MAX] {
            assert_eq!(
                mixed.seats_with_repeated_tie_size_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_seats_with_repeated_tie_size_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        for results in [
            vec![mixed.results[0].clone(), bogus.clone()],
            vec![bogus, mixed.results[1].clone()],
        ] {
            let with_bogus = run_with(results, 3);
            for hand in [0, 1, 2, 3] {
                assert_eq!(
                    with_bogus.seats_with_repeated_tie_size_cards_left_for_hand(hand),
                    None
                );
                assert_eq!(
                    with_bogus.validated_seats_with_repeated_tie_size_cards_left_for_hand(hand),
                    None,
                    "hand {hand}"
                );
            }
        }
        for hand_number in [0, 1, 2, 3, 4, 6, u32::MAX] {
            let inconsistent = run_with(mixed.results.clone(), hand_number);
            for hand in [1, 2, 3, 4] {
                assert_eq!(
                    inconsistent.seats_with_repeated_tie_size_cards_left_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
                assert_eq!(
                    inconsistent.validated_seats_with_repeated_tie_size_cards_left_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
            }
        }
    }

    #[test]
    fn validated_seats_with_repeated_tie_size_cards_left_for_hand_counts_folded_hands_until_the_record_is_replaced()
     {
        let mut entropy = DeterministicEntropy::new(21);
        let mut run = BigTwoRun::new();
        assert_eq!(
            run.validated_seats_with_repeated_tie_size_cards_left_for_hand(1),
            Some(None)
        );
        for completed in 1..=2u32 {
            let dealt = run.start_hand(&mut entropy).expect("next hand");
            let (state, cards) = play_hand(&dealt.transition.state, &dealt.transition.cards);
            run.finish_hand(&state, &cards).expect("fold the hand");
            // Standard ending: tie sizes 3 and 1, no seat
            // counted.
            for hand in 1..=completed {
                assert_eq!(
                    run.validated_seats_with_repeated_tie_size_cards_left_for_hand(hand),
                    Some(Some(0)),
                    "hand {hand}"
                );
                assert_eq!(
                    run.validated_seats_with_repeated_tie_size_cards_left_for_hand(hand),
                    Some(run.seats_with_repeated_tie_size_cards_left_for_hand(hand)),
                    "hand {hand}"
                );
            }
            assert_eq!(
                run.validated_seats_with_repeated_tie_size_cards_left_for_hand(completed + 1),
                Some(None)
            );
        }
        run.results[0] = HandResult {
            finish_order: vec![Seat(1), Seat(2), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        assert_eq!(run.previous_winner(), None);
        for hand in [1, 2, 3] {
            assert_eq!(
                run.seats_with_repeated_tie_size_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
            assert_eq!(
                run.validated_seats_with_repeated_tie_size_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
        }
    }

    #[test]
    fn validated_seats_with_unique_tie_size_cards_left_for_hand_names_genuine_counts_and_refuses_the_rest()
     {
        // The plain helper reports `None` both outside
        // the recorded range and for a disowned run; the
        // validated companion must name genuine counts
        // (either ending), `Some(None)` outside the
        // range, and refuse bogus/inconsistent runs.
        let standard = HandResult {
            finish_order: vec![Seat(3), Seat(1), Seat(4), Seat(2)],
            cards_left: [0, 4, 0, 0],
        };
        let stop_on_first_out_pair = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [5, 0, 5, 3],
        };
        let stop_on_first_out_unique = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [4, 0, 5, 3],
        };
        let stop_on_first_out_triple = HandResult {
            finish_order: vec![Seat(2), Seat(1), Seat(3), Seat(4)],
            cards_left: [5, 0, 5, 5],
        };
        let bogus = HandResult {
            finish_order: vec![Seat(1), Seat(1), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        let run_with = |results: Vec<HandResult>, hand_number: u32| BigTwoRun {
            results,
            hand_number,
            three_diamonds_every_hand: false,
            stop_on_first_out: false,
            folded_hands: Vec::new(),
            restored_prefix: None,
        };
        for hand in [0, 1, u32::MAX] {
            assert_eq!(
                BigTwoRun::new().seats_with_unique_tie_size_cards_left_for_hand(hand),
                None
            );
            assert_eq!(
                BigTwoRun::new().validated_seats_with_unique_tie_size_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        let mixed = run_with(
            vec![
                standard,
                stop_on_first_out_pair,
                stop_on_first_out_unique,
                stop_on_first_out_triple,
            ],
            5,
        );
        // Standard (tie sizes 3,1) and triple (3,1): each
        // tie size is unique, so every seat is counted.
        // Unique (1,1,1,1): no tie size is unique.
        // Pair (2,1,1): the two seats in the tie of 2
        // are counted.
        for (hand, expected) in [(1u32, 4u8), (2, 2), (3, 0), (4, 4)] {
            assert_eq!(
                expected > 0,
                !mixed
                    .validated_all_tie_sizes_repeated_cards_left_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded hand"),
                "hand {hand}"
            );
            assert_eq!(
                expected,
                SEATS
                    - mixed
                        .validated_seats_with_repeated_tie_size_cards_left_for_hand(hand)
                        .expect("genuine run")
                        .expect("recorded hand"),
                "hand {hand}"
            );
            for counts in [
                mixed
                    .validated_cards_left_by_seat_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded counts"),
                mixed
                    .validated_cards_left_by_position_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded counts"),
            ] {
                let mut sizes: Vec<usize> = Vec::new();
                for (index, count) in counts.iter().enumerate() {
                    if !counts[..index].contains(count) {
                        sizes.push(counts.iter().filter(|other| *other == count).count());
                    }
                }
                assert_eq!(
                    u8::try_from(
                        counts
                            .iter()
                            .filter(|count| {
                                let size = counts.iter().filter(|other| *other == *count).count();
                                sizes.iter().filter(|other| **other == size).count() == 1
                            })
                            .count(),
                    )
                    .expect("seat count fits"),
                    expected,
                    "hand {hand}"
                );
            }
            assert_eq!(
                mixed.validated_seats_with_unique_tie_size_cards_left_for_hand(hand),
                Some(Some(expected)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_seats_with_unique_tie_size_cards_left_for_hand(hand),
                Some(mixed.seats_with_unique_tie_size_cards_left_for_hand(hand)),
                "hand {hand}"
            );
        }
        for hand in [0, 5, u32::MAX] {
            assert_eq!(
                mixed.seats_with_unique_tie_size_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_seats_with_unique_tie_size_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        for results in [
            vec![mixed.results[0].clone(), bogus.clone()],
            vec![bogus, mixed.results[1].clone()],
        ] {
            let with_bogus = run_with(results, 3);
            for hand in [0, 1, 2, 3] {
                assert_eq!(
                    with_bogus.seats_with_unique_tie_size_cards_left_for_hand(hand),
                    None
                );
                assert_eq!(
                    with_bogus.validated_seats_with_unique_tie_size_cards_left_for_hand(hand),
                    None,
                    "hand {hand}"
                );
            }
        }
        for hand_number in [0, 1, 2, 3, 4, 6, u32::MAX] {
            let inconsistent = run_with(mixed.results.clone(), hand_number);
            for hand in [1, 2, 3, 4] {
                assert_eq!(
                    inconsistent.seats_with_unique_tie_size_cards_left_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
                assert_eq!(
                    inconsistent.validated_seats_with_unique_tie_size_cards_left_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
            }
        }
    }

    #[test]
    fn validated_seats_with_unique_tie_size_cards_left_for_hand_counts_folded_hands_until_the_record_is_replaced()
     {
        let mut entropy = DeterministicEntropy::new(21);
        let mut run = BigTwoRun::new();
        assert_eq!(
            run.validated_seats_with_unique_tie_size_cards_left_for_hand(1),
            Some(None)
        );
        for completed in 1..=2u32 {
            let dealt = run.start_hand(&mut entropy).expect("next hand");
            let (state, cards) = play_hand(&dealt.transition.state, &dealt.transition.cards);
            run.finish_hand(&state, &cards).expect("fold the hand");
            // Standard ending: tie sizes 3 and 1, every
            // seat counted.
            for hand in 1..=completed {
                assert_eq!(
                    run.validated_seats_with_unique_tie_size_cards_left_for_hand(hand),
                    Some(Some(SEATS)),
                    "hand {hand}"
                );
                assert_eq!(
                    run.validated_seats_with_unique_tie_size_cards_left_for_hand(hand),
                    Some(run.seats_with_unique_tie_size_cards_left_for_hand(hand)),
                    "hand {hand}"
                );
            }
            assert_eq!(
                run.validated_seats_with_unique_tie_size_cards_left_for_hand(completed + 1),
                Some(None)
            );
        }
        run.results[0] = HandResult {
            finish_order: vec![Seat(1), Seat(2), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        assert_eq!(run.previous_winner(), None);
        for hand in [1, 2, 3] {
            assert_eq!(
                run.seats_with_unique_tie_size_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
            assert_eq!(
                run.validated_seats_with_unique_tie_size_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
        }
    }

    #[test]
    fn validated_has_unique_tie_size_cards_left_for_hand_names_genuine_answers_and_refuses_the_rest()
     {
        // The plain helper reports `None` both outside
        // the recorded range and for a disowned run; the
        // validated companion must name genuine answers
        // (either ending), `Some(None)` outside the
        // range, and refuse bogus/inconsistent runs.
        let standard = HandResult {
            finish_order: vec![Seat(3), Seat(1), Seat(4), Seat(2)],
            cards_left: [0, 4, 0, 0],
        };
        let stop_on_first_out_pair = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [5, 0, 5, 3],
        };
        let stop_on_first_out_unique = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [4, 0, 5, 3],
        };
        let stop_on_first_out_triple = HandResult {
            finish_order: vec![Seat(2), Seat(1), Seat(3), Seat(4)],
            cards_left: [5, 0, 5, 5],
        };
        let bogus = HandResult {
            finish_order: vec![Seat(1), Seat(1), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        let run_with = |results: Vec<HandResult>, hand_number: u32| BigTwoRun {
            results,
            hand_number,
            three_diamonds_every_hand: false,
            stop_on_first_out: false,
            folded_hands: Vec::new(),
            restored_prefix: None,
        };
        for hand in [0, 1, u32::MAX] {
            assert_eq!(
                BigTwoRun::new().has_unique_tie_size_cards_left_for_hand(hand),
                None
            );
            assert_eq!(
                BigTwoRun::new().validated_has_unique_tie_size_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        let mixed = run_with(
            vec![
                standard,
                stop_on_first_out_pair,
                stop_on_first_out_unique,
                stop_on_first_out_triple,
            ],
            5,
        );
        // Standard (tie sizes 3,1), pair (2,1,1), and
        // triple (3,1) each have a tie size held by one
        // distinct count; unique (1,1,1,1) has none.
        for (hand, expected) in [(1u32, true), (2, true), (3, false), (4, true)] {
            assert_eq!(
                expected,
                mixed
                    .validated_seats_with_unique_tie_size_cards_left_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded hand")
                    > 0,
                "hand {hand}"
            );
            assert_eq!(
                expected,
                !mixed
                    .validated_all_tie_sizes_repeated_cards_left_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded hand"),
                "hand {hand}"
            );
            for counts in [
                mixed
                    .validated_cards_left_by_seat_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded counts"),
                mixed
                    .validated_cards_left_by_position_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded counts"),
            ] {
                let mut sizes: Vec<usize> = Vec::new();
                for (index, count) in counts.iter().enumerate() {
                    if !counts[..index].contains(count) {
                        sizes.push(counts.iter().filter(|other| *other == count).count());
                    }
                }
                assert_eq!(
                    sizes
                        .iter()
                        .any(|size| sizes.iter().filter(|other| *other == size).count() == 1),
                    expected,
                    "hand {hand}"
                );
            }
            assert_eq!(
                mixed.validated_has_unique_tie_size_cards_left_for_hand(hand),
                Some(Some(expected)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_has_unique_tie_size_cards_left_for_hand(hand),
                Some(mixed.has_unique_tie_size_cards_left_for_hand(hand)),
                "hand {hand}"
            );
        }
        for hand in [0, 5, u32::MAX] {
            assert_eq!(
                mixed.has_unique_tie_size_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_has_unique_tie_size_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        for results in [
            vec![mixed.results[0].clone(), bogus.clone()],
            vec![bogus, mixed.results[1].clone()],
        ] {
            let with_bogus = run_with(results, 3);
            for hand in [0, 1, 2, 3] {
                assert_eq!(
                    with_bogus.has_unique_tie_size_cards_left_for_hand(hand),
                    None
                );
                assert_eq!(
                    with_bogus.validated_has_unique_tie_size_cards_left_for_hand(hand),
                    None,
                    "hand {hand}"
                );
            }
        }
        for hand_number in [0, 1, 2, 3, 4, 6, u32::MAX] {
            let inconsistent = run_with(mixed.results.clone(), hand_number);
            for hand in [1, 2, 3, 4] {
                assert_eq!(
                    inconsistent.has_unique_tie_size_cards_left_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
                assert_eq!(
                    inconsistent.validated_has_unique_tie_size_cards_left_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
            }
        }
    }

    #[test]
    fn validated_has_unique_tie_size_cards_left_for_hand_counts_folded_hands_until_the_record_is_replaced()
     {
        let mut entropy = DeterministicEntropy::new(21);
        let mut run = BigTwoRun::new();
        assert_eq!(
            run.validated_has_unique_tie_size_cards_left_for_hand(1),
            Some(None)
        );
        for completed in 1..=2u32 {
            let dealt = run.start_hand(&mut entropy).expect("next hand");
            let (state, cards) = play_hand(&dealt.transition.state, &dealt.transition.cards);
            run.finish_hand(&state, &cards).expect("fold the hand");
            // Standard ending: tie sizes 3 and 1, each
            // held by one distinct count.
            for hand in 1..=completed {
                assert_eq!(
                    run.validated_has_unique_tie_size_cards_left_for_hand(hand),
                    Some(Some(true)),
                    "hand {hand}"
                );
                assert_eq!(
                    run.validated_has_unique_tie_size_cards_left_for_hand(hand),
                    Some(run.has_unique_tie_size_cards_left_for_hand(hand)),
                    "hand {hand}"
                );
            }
            assert_eq!(
                run.validated_has_unique_tie_size_cards_left_for_hand(completed + 1),
                Some(None)
            );
        }
        run.results[0] = HandResult {
            finish_order: vec![Seat(1), Seat(2), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        assert_eq!(run.previous_winner(), None);
        for hand in [1, 2, 3] {
            assert_eq!(
                run.has_unique_tie_size_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
            assert_eq!(
                run.validated_has_unique_tie_size_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
        }
    }

    #[test]
    fn validated_distinct_unique_tie_sizes_cards_left_for_hand_names_genuine_counts_and_refuses_the_rest()
     {
        // The plain helper reports `None` both outside
        // the recorded range and for a disowned run; the
        // validated companion must name genuine counts
        // (either ending), `Some(None)` outside the
        // range, and refuse bogus/inconsistent runs.
        let standard = HandResult {
            finish_order: vec![Seat(3), Seat(1), Seat(4), Seat(2)],
            cards_left: [0, 4, 0, 0],
        };
        let stop_on_first_out_pair = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [5, 0, 5, 3],
        };
        let stop_on_first_out_unique = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [4, 0, 5, 3],
        };
        let stop_on_first_out_triple = HandResult {
            finish_order: vec![Seat(2), Seat(1), Seat(3), Seat(4)],
            cards_left: [5, 0, 5, 5],
        };
        let bogus = HandResult {
            finish_order: vec![Seat(1), Seat(1), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        let run_with = |results: Vec<HandResult>, hand_number: u32| BigTwoRun {
            results,
            hand_number,
            three_diamonds_every_hand: false,
            stop_on_first_out: false,
            folded_hands: Vec::new(),
            restored_prefix: None,
        };
        for hand in [0, 1, u32::MAX] {
            assert_eq!(
                BigTwoRun::new().distinct_unique_tie_sizes_cards_left_for_hand(hand),
                None
            );
            assert_eq!(
                BigTwoRun::new().validated_distinct_unique_tie_sizes_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        let mixed = run_with(
            vec![
                standard,
                stop_on_first_out_pair,
                stop_on_first_out_unique,
                stop_on_first_out_triple,
            ],
            5,
        );
        // Standard (tie sizes 3,1) and triple (3,1) have
        // two tie sizes each held by one distinct count;
        // pair (2,1,1) has one (tie size 2); unique
        // (1,1,1,1) has none.
        for (hand, expected) in [(1u32, 2u8), (2, 1), (3, 0), (4, 2)] {
            assert_eq!(
                expected > 0,
                mixed
                    .validated_has_unique_tie_size_cards_left_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded hand"),
                "hand {hand}"
            );
            assert!(
                expected
                    <= mixed
                        .validated_distinct_tie_sizes_cards_left_for_hand(hand)
                        .expect("genuine run")
                        .expect("recorded hand"),
                "hand {hand}"
            );
            for counts in [
                mixed
                    .validated_cards_left_by_seat_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded counts"),
                mixed
                    .validated_cards_left_by_position_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded counts"),
            ] {
                let mut sizes: Vec<usize> = Vec::new();
                for (index, count) in counts.iter().enumerate() {
                    if !counts[..index].contains(count) {
                        sizes.push(counts.iter().filter(|other| *other == count).count());
                    }
                }
                assert_eq!(
                    sizes
                        .iter()
                        .filter(|size| {
                            sizes.iter().filter(|other| *other == *size).count() == 1
                        })
                        .count(),
                    usize::from(expected),
                    "hand {hand}"
                );
            }
            assert_eq!(
                mixed.validated_distinct_unique_tie_sizes_cards_left_for_hand(hand),
                Some(Some(expected)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_distinct_unique_tie_sizes_cards_left_for_hand(hand),
                Some(mixed.distinct_unique_tie_sizes_cards_left_for_hand(hand)),
                "hand {hand}"
            );
        }
        for hand in [0, 5, u32::MAX] {
            assert_eq!(
                mixed.distinct_unique_tie_sizes_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_distinct_unique_tie_sizes_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        for results in [
            vec![mixed.results[0].clone(), bogus.clone()],
            vec![bogus, mixed.results[1].clone()],
        ] {
            let with_bogus = run_with(results, 3);
            for hand in [0, 1, 2, 3] {
                assert_eq!(
                    with_bogus.distinct_unique_tie_sizes_cards_left_for_hand(hand),
                    None
                );
                assert_eq!(
                    with_bogus.validated_distinct_unique_tie_sizes_cards_left_for_hand(hand),
                    None,
                    "hand {hand}"
                );
            }
        }
        for hand_number in [0, 1, 2, 3, 4, 6, u32::MAX] {
            let inconsistent = run_with(mixed.results.clone(), hand_number);
            for hand in [1, 2, 3, 4] {
                assert_eq!(
                    inconsistent.distinct_unique_tie_sizes_cards_left_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
                assert_eq!(
                    inconsistent.validated_distinct_unique_tie_sizes_cards_left_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
            }
        }
    }

    #[test]
    fn validated_distinct_unique_tie_sizes_cards_left_for_hand_counts_folded_hands_until_the_record_is_replaced()
     {
        let mut entropy = DeterministicEntropy::new(21);
        let mut run = BigTwoRun::new();
        assert_eq!(
            run.validated_distinct_unique_tie_sizes_cards_left_for_hand(1),
            Some(None)
        );
        for completed in 1..=2u32 {
            let dealt = run.start_hand(&mut entropy).expect("next hand");
            let (state, cards) = play_hand(&dealt.transition.state, &dealt.transition.cards);
            run.finish_hand(&state, &cards).expect("fold the hand");
            // Standard ending: tie sizes 3 and 1, each
            // held by one distinct count.
            for hand in 1..=completed {
                assert_eq!(
                    run.validated_distinct_unique_tie_sizes_cards_left_for_hand(hand),
                    Some(Some(2)),
                    "hand {hand}"
                );
                assert_eq!(
                    run.validated_distinct_unique_tie_sizes_cards_left_for_hand(hand),
                    Some(run.distinct_unique_tie_sizes_cards_left_for_hand(hand)),
                    "hand {hand}"
                );
            }
            assert_eq!(
                run.validated_distinct_unique_tie_sizes_cards_left_for_hand(completed + 1),
                Some(None)
            );
        }
        run.results[0] = HandResult {
            finish_order: vec![Seat(1), Seat(2), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        assert_eq!(run.previous_winner(), None);
        for hand in [1, 2, 3] {
            assert_eq!(
                run.distinct_unique_tie_sizes_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
            assert_eq!(
                run.validated_distinct_unique_tie_sizes_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
        }
    }

    #[test]
    fn validated_distinct_repeated_tie_sizes_cards_left_for_hand_names_genuine_counts_and_refuses_the_rest()
     {
        // The plain helper reports `None` both outside
        // the recorded range and for a disowned run; the
        // validated companion must name genuine counts
        // (either ending), `Some(None)` outside the
        // range, and refuse bogus/inconsistent runs.
        let standard = HandResult {
            finish_order: vec![Seat(3), Seat(1), Seat(4), Seat(2)],
            cards_left: [0, 4, 0, 0],
        };
        let stop_on_first_out_pair = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [5, 0, 5, 3],
        };
        let stop_on_first_out_unique = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [4, 0, 5, 3],
        };
        let stop_on_first_out_triple = HandResult {
            finish_order: vec![Seat(2), Seat(1), Seat(3), Seat(4)],
            cards_left: [5, 0, 5, 5],
        };
        let bogus = HandResult {
            finish_order: vec![Seat(1), Seat(1), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        let run_with = |results: Vec<HandResult>, hand_number: u32| BigTwoRun {
            results,
            hand_number,
            three_diamonds_every_hand: false,
            stop_on_first_out: false,
            folded_hands: Vec::new(),
            restored_prefix: None,
        };
        for hand in [0, 1, u32::MAX] {
            assert_eq!(
                BigTwoRun::new().distinct_repeated_tie_sizes_cards_left_for_hand(hand),
                None
            );
            assert_eq!(
                BigTwoRun::new().validated_distinct_repeated_tie_sizes_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        let mixed = run_with(
            vec![
                standard,
                stop_on_first_out_pair,
                stop_on_first_out_unique,
                stop_on_first_out_triple,
            ],
            5,
        );
        // Standard (tie sizes 3,1) and triple (3,1) have
        // no tie size held by more than one distinct
        // count; pair (2,1,1) and unique (1,1,1,1) each
        // have one (tie size 1, counted once).
        for (hand, expected) in [(1u32, 0u8), (2, 1), (3, 1), (4, 0)] {
            assert_eq!(
                expected > 0,
                mixed
                    .validated_has_repeated_tie_size_cards_left_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded hand"),
                "hand {hand}"
            );
            assert!(
                expected
                    <= mixed
                        .validated_distinct_tie_sizes_cards_left_for_hand(hand)
                        .expect("genuine run")
                        .expect("recorded hand"),
                "hand {hand}"
            );
            assert_eq!(
                expected
                    + mixed
                        .validated_distinct_unique_tie_sizes_cards_left_for_hand(hand)
                        .expect("genuine run")
                        .expect("recorded hand"),
                mixed
                    .validated_distinct_tie_sizes_cards_left_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded hand"),
                "hand {hand}"
            );
            for counts in [
                mixed
                    .validated_cards_left_by_seat_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded counts"),
                mixed
                    .validated_cards_left_by_position_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded counts"),
            ] {
                let mut sizes: Vec<usize> = Vec::new();
                for (index, count) in counts.iter().enumerate() {
                    if !counts[..index].contains(count) {
                        sizes.push(counts.iter().filter(|other| *other == count).count());
                    }
                }
                assert_eq!(
                    sizes
                        .iter()
                        .enumerate()
                        .filter(|(index, size)| {
                            !sizes[..*index].contains(size)
                                && sizes.iter().filter(|other| *other == *size).count() > 1
                        })
                        .count(),
                    usize::from(expected),
                    "hand {hand}"
                );
            }
            assert_eq!(
                mixed.validated_distinct_repeated_tie_sizes_cards_left_for_hand(hand),
                Some(Some(expected)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_distinct_repeated_tie_sizes_cards_left_for_hand(hand),
                Some(mixed.distinct_repeated_tie_sizes_cards_left_for_hand(hand)),
                "hand {hand}"
            );
        }
        for hand in [0, 5, u32::MAX] {
            assert_eq!(
                mixed.distinct_repeated_tie_sizes_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_distinct_repeated_tie_sizes_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        for results in [
            vec![mixed.results[0].clone(), bogus.clone()],
            vec![bogus, mixed.results[1].clone()],
        ] {
            let with_bogus = run_with(results, 3);
            for hand in [0, 1, 2, 3] {
                assert_eq!(
                    with_bogus.distinct_repeated_tie_sizes_cards_left_for_hand(hand),
                    None
                );
                assert_eq!(
                    with_bogus.validated_distinct_repeated_tie_sizes_cards_left_for_hand(hand),
                    None,
                    "hand {hand}"
                );
            }
        }
        for hand_number in [0, 1, 2, 3, 4, 6, u32::MAX] {
            let inconsistent = run_with(mixed.results.clone(), hand_number);
            for hand in [1, 2, 3, 4] {
                assert_eq!(
                    inconsistent.distinct_repeated_tie_sizes_cards_left_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
                assert_eq!(
                    inconsistent.validated_distinct_repeated_tie_sizes_cards_left_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
            }
        }
    }

    #[test]
    fn validated_distinct_repeated_tie_sizes_cards_left_for_hand_counts_folded_hands_until_the_record_is_replaced()
     {
        let mut entropy = DeterministicEntropy::new(21);
        let mut run = BigTwoRun::new();
        assert_eq!(
            run.validated_distinct_repeated_tie_sizes_cards_left_for_hand(1),
            Some(None)
        );
        for completed in 1..=2u32 {
            let dealt = run.start_hand(&mut entropy).expect("next hand");
            let (state, cards) = play_hand(&dealt.transition.state, &dealt.transition.cards);
            run.finish_hand(&state, &cards).expect("fold the hand");
            // Standard ending: tie sizes 3 and 1, each
            // held by one distinct count, so no tie size
            // repeats.
            for hand in 1..=completed {
                assert_eq!(
                    run.validated_distinct_repeated_tie_sizes_cards_left_for_hand(hand),
                    Some(Some(0)),
                    "hand {hand}"
                );
                assert_eq!(
                    run.validated_distinct_repeated_tie_sizes_cards_left_for_hand(hand),
                    Some(run.distinct_repeated_tie_sizes_cards_left_for_hand(hand)),
                    "hand {hand}"
                );
            }
            assert_eq!(
                run.validated_distinct_repeated_tie_sizes_cards_left_for_hand(completed + 1),
                Some(None)
            );
        }
        run.results[0] = HandResult {
            finish_order: vec![Seat(1), Seat(2), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        assert_eq!(run.previous_winner(), None);
        for hand in [1, 2, 3] {
            assert_eq!(
                run.distinct_repeated_tie_sizes_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
            assert_eq!(
                run.validated_distinct_repeated_tie_sizes_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
        }
    }

    #[test]
    fn validated_total_distinct_tie_sizes_cards_left_for_hand_names_genuine_sums_and_refuses_the_rest()
     {
        // The plain helper reports `None` both outside
        // the recorded range and for a disowned run; the
        // validated companion must name genuine sums
        // (either ending), `Some(None)` outside the
        // range, and refuse bogus/inconsistent runs.
        let standard = HandResult {
            finish_order: vec![Seat(3), Seat(1), Seat(4), Seat(2)],
            cards_left: [0, 4, 0, 0],
        };
        let stop_on_first_out_pair = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [5, 0, 5, 3],
        };
        let stop_on_first_out_unique = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [4, 0, 5, 3],
        };
        let stop_on_first_out_triple = HandResult {
            finish_order: vec![Seat(2), Seat(1), Seat(3), Seat(4)],
            cards_left: [5, 0, 5, 5],
        };
        let bogus = HandResult {
            finish_order: vec![Seat(1), Seat(1), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        let run_with = |results: Vec<HandResult>, hand_number: u32| BigTwoRun {
            results,
            hand_number,
            three_diamonds_every_hand: false,
            stop_on_first_out: false,
            folded_hands: Vec::new(),
            restored_prefix: None,
        };
        for hand in [0, 1, u32::MAX] {
            assert_eq!(
                BigTwoRun::new().total_distinct_tie_sizes_cards_left_for_hand(hand),
                None
            );
            assert_eq!(
                BigTwoRun::new().validated_total_distinct_tie_sizes_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        let mixed = run_with(
            vec![
                standard,
                stop_on_first_out_pair,
                stop_on_first_out_unique,
                stop_on_first_out_triple,
            ],
            5,
        );
        // Standard and triple have distinct tie sizes 3
        // and 1 (sum 4); pair has tie sizes 2, 1, and 1,
        // whose distinct values sum to 3; unique has
        // tie size 1 for every distinct count (sum 1).
        for (hand, expected) in [(1u32, 4u8), (2, 3), (3, 1), (4, 4)] {
            assert!(
                expected
                    >= mixed
                        .validated_distinct_tie_sizes_cards_left_for_hand(hand)
                        .expect("genuine run")
                        .expect("recorded hand"),
                "hand {hand}"
            );
            assert!(expected <= SEATS, "hand {hand}");
            for counts in [
                mixed
                    .validated_cards_left_by_seat_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded counts"),
                mixed
                    .validated_cards_left_by_position_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded counts"),
            ] {
                let mut sizes: Vec<usize> = Vec::new();
                for (index, count) in counts.iter().enumerate() {
                    if !counts[..index].contains(count) {
                        let size = counts.iter().filter(|other| *other == count).count();
                        if !sizes.contains(&size) {
                            sizes.push(size);
                        }
                    }
                }
                assert_eq!(
                    sizes.iter().sum::<usize>(),
                    usize::from(expected),
                    "hand {hand}"
                );
            }
            assert_eq!(
                mixed.validated_total_distinct_tie_sizes_cards_left_for_hand(hand),
                Some(Some(expected)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_total_distinct_tie_sizes_cards_left_for_hand(hand),
                Some(mixed.total_distinct_tie_sizes_cards_left_for_hand(hand)),
                "hand {hand}"
            );
        }
        for hand in [0, 5, u32::MAX] {
            assert_eq!(
                mixed.total_distinct_tie_sizes_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_total_distinct_tie_sizes_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        for results in [
            vec![mixed.results[0].clone(), bogus.clone()],
            vec![bogus, mixed.results[1].clone()],
        ] {
            let with_bogus = run_with(results, 3);
            for hand in [0, 1, 2, 3] {
                assert_eq!(
                    with_bogus.total_distinct_tie_sizes_cards_left_for_hand(hand),
                    None
                );
                assert_eq!(
                    with_bogus.validated_total_distinct_tie_sizes_cards_left_for_hand(hand),
                    None,
                    "hand {hand}"
                );
            }
        }
        for hand_number in [0, 1, 2, 3, 4, 6, u32::MAX] {
            let inconsistent = run_with(mixed.results.clone(), hand_number);
            for hand in [1, 2, 3, 4] {
                assert_eq!(
                    inconsistent.total_distinct_tie_sizes_cards_left_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
                assert_eq!(
                    inconsistent.validated_total_distinct_tie_sizes_cards_left_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
            }
        }
    }

    #[test]
    fn validated_total_distinct_tie_sizes_cards_left_for_hand_counts_folded_hands_until_the_record_is_replaced()
     {
        let mut entropy = DeterministicEntropy::new(21);
        let mut run = BigTwoRun::new();
        assert_eq!(
            run.validated_total_distinct_tie_sizes_cards_left_for_hand(1),
            Some(None)
        );
        for completed in 1..=2u32 {
            let dealt = run.start_hand(&mut entropy).expect("next hand");
            let (state, cards) = play_hand(&dealt.transition.state, &dealt.transition.cards);
            run.finish_hand(&state, &cards).expect("fold the hand");
            // Standard ending: distinct tie sizes 3 and
            // 1, summing to SEATS.
            for hand in 1..=completed {
                assert_eq!(
                    run.validated_total_distinct_tie_sizes_cards_left_for_hand(hand),
                    Some(Some(SEATS)),
                    "hand {hand}"
                );
                assert_eq!(
                    run.validated_total_distinct_tie_sizes_cards_left_for_hand(hand),
                    Some(run.total_distinct_tie_sizes_cards_left_for_hand(hand)),
                    "hand {hand}"
                );
            }
            assert_eq!(
                run.validated_total_distinct_tie_sizes_cards_left_for_hand(completed + 1),
                Some(None)
            );
        }
        run.results[0] = HandResult {
            finish_order: vec![Seat(1), Seat(2), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        assert_eq!(run.previous_winner(), None);
        for hand in [1, 2, 3] {
            assert_eq!(
                run.total_distinct_tie_sizes_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
            assert_eq!(
                run.validated_total_distinct_tie_sizes_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
        }
    }

    #[test]
    fn validated_total_distinct_unique_tie_sizes_cards_left_for_hand_names_genuine_sums_and_refuses_the_rest()
     {
        // The plain helper reports `None` both outside
        // the recorded range and for a disowned run; the
        // validated companion must name genuine sums
        // (either ending), `Some(None)` outside the
        // range, and refuse bogus/inconsistent runs.
        let standard = HandResult {
            finish_order: vec![Seat(3), Seat(1), Seat(4), Seat(2)],
            cards_left: [0, 4, 0, 0],
        };
        let stop_on_first_out_pair = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [5, 0, 5, 3],
        };
        let stop_on_first_out_unique = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [4, 0, 5, 3],
        };
        let stop_on_first_out_triple = HandResult {
            finish_order: vec![Seat(2), Seat(1), Seat(3), Seat(4)],
            cards_left: [5, 0, 5, 5],
        };
        let bogus = HandResult {
            finish_order: vec![Seat(1), Seat(1), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        let run_with = |results: Vec<HandResult>, hand_number: u32| BigTwoRun {
            results,
            hand_number,
            three_diamonds_every_hand: false,
            stop_on_first_out: false,
            folded_hands: Vec::new(),
            restored_prefix: None,
        };
        for hand in [0, 1, u32::MAX] {
            assert_eq!(
                BigTwoRun::new().total_distinct_unique_tie_sizes_cards_left_for_hand(hand),
                None
            );
            assert_eq!(
                BigTwoRun::new()
                    .validated_total_distinct_unique_tie_sizes_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        let mixed = run_with(
            vec![
                standard,
                stop_on_first_out_pair,
                stop_on_first_out_unique,
                stop_on_first_out_triple,
            ],
            5,
        );
        // Standard and triple have tie sizes 3 and 1,
        // each held by one distinct count (sum 4); pair
        // has tie sizes 2, 1, and 1, where only tie
        // size 2 is held by one distinct count (sum 2);
        // unique has tie size 1 for every distinct
        // count (sum 0).
        for (hand, expected) in [(1u32, 4u8), (2, 2), (3, 0), (4, 4)] {
            assert!(
                expected
                    >= mixed
                        .validated_distinct_unique_tie_sizes_cards_left_for_hand(hand)
                        .expect("genuine run")
                        .expect("recorded hand"),
                "hand {hand}"
            );
            assert!(
                expected
                    <= mixed
                        .validated_total_distinct_tie_sizes_cards_left_for_hand(hand)
                        .expect("genuine run")
                        .expect("recorded hand"),
                "hand {hand}"
            );
            assert_eq!(
                expected > 0,
                mixed
                    .validated_has_unique_tie_size_cards_left_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded hand"),
                "hand {hand}"
            );
            for counts in [
                mixed
                    .validated_cards_left_by_seat_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded counts"),
                mixed
                    .validated_cards_left_by_position_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded counts"),
            ] {
                let mut sizes: Vec<usize> = Vec::new();
                for (index, count) in counts.iter().enumerate() {
                    if !counts[..index].contains(count) {
                        sizes.push(counts.iter().filter(|other| *other == count).count());
                    }
                }
                assert_eq!(
                    sizes
                        .iter()
                        .filter(|size| {
                            sizes.iter().filter(|other| *other == *size).count() == 1
                        })
                        .sum::<usize>(),
                    usize::from(expected),
                    "hand {hand}"
                );
            }
            assert_eq!(
                mixed.validated_total_distinct_unique_tie_sizes_cards_left_for_hand(hand),
                Some(Some(expected)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_total_distinct_unique_tie_sizes_cards_left_for_hand(hand),
                Some(mixed.total_distinct_unique_tie_sizes_cards_left_for_hand(hand)),
                "hand {hand}"
            );
        }
        for hand in [0, 5, u32::MAX] {
            assert_eq!(
                mixed.total_distinct_unique_tie_sizes_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_total_distinct_unique_tie_sizes_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        for results in [
            vec![mixed.results[0].clone(), bogus.clone()],
            vec![bogus, mixed.results[1].clone()],
        ] {
            let with_bogus = run_with(results, 3);
            for hand in [0, 1, 2, 3] {
                assert_eq!(
                    with_bogus.total_distinct_unique_tie_sizes_cards_left_for_hand(hand),
                    None
                );
                assert_eq!(
                    with_bogus.validated_total_distinct_unique_tie_sizes_cards_left_for_hand(hand),
                    None,
                    "hand {hand}"
                );
            }
        }
        for hand_number in [0, 1, 2, 3, 4, 6, u32::MAX] {
            let inconsistent = run_with(mixed.results.clone(), hand_number);
            for hand in [1, 2, 3, 4] {
                assert_eq!(
                    inconsistent.total_distinct_unique_tie_sizes_cards_left_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
                assert_eq!(
                    inconsistent
                        .validated_total_distinct_unique_tie_sizes_cards_left_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
            }
        }
    }

    #[test]
    fn validated_total_distinct_unique_tie_sizes_cards_left_for_hand_counts_folded_hands_until_the_record_is_replaced()
     {
        let mut entropy = DeterministicEntropy::new(21);
        let mut run = BigTwoRun::new();
        assert_eq!(
            run.validated_total_distinct_unique_tie_sizes_cards_left_for_hand(1),
            Some(None)
        );
        for completed in 1..=2u32 {
            let dealt = run.start_hand(&mut entropy).expect("next hand");
            let (state, cards) = play_hand(&dealt.transition.state, &dealt.transition.cards);
            run.finish_hand(&state, &cards).expect("fold the hand");
            // Standard ending: tie sizes 3 and 1, each
            // held by one distinct count, summing to
            // SEATS.
            for hand in 1..=completed {
                assert_eq!(
                    run.validated_total_distinct_unique_tie_sizes_cards_left_for_hand(hand),
                    Some(Some(SEATS)),
                    "hand {hand}"
                );
                assert_eq!(
                    run.validated_total_distinct_unique_tie_sizes_cards_left_for_hand(hand),
                    Some(run.total_distinct_unique_tie_sizes_cards_left_for_hand(hand)),
                    "hand {hand}"
                );
            }
            assert_eq!(
                run.validated_total_distinct_unique_tie_sizes_cards_left_for_hand(completed + 1),
                Some(None)
            );
        }
        run.results[0] = HandResult {
            finish_order: vec![Seat(1), Seat(2), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        assert_eq!(run.previous_winner(), None);
        for hand in [1, 2, 3] {
            assert_eq!(
                run.total_distinct_unique_tie_sizes_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
            assert_eq!(
                run.validated_total_distinct_unique_tie_sizes_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
        }
    }

    #[test]
    fn validated_total_distinct_repeated_tie_sizes_cards_left_for_hand_names_genuine_sums_and_refuses_the_rest()
     {
        // The plain helper reports `None` both outside
        // the recorded range and for a disowned run; the
        // validated companion must name genuine sums
        // (either ending), `Some(None)` outside the
        // range, and refuse bogus/inconsistent runs.
        let standard = HandResult {
            finish_order: vec![Seat(3), Seat(1), Seat(4), Seat(2)],
            cards_left: [0, 4, 0, 0],
        };
        let stop_on_first_out_pair = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [5, 0, 5, 3],
        };
        let stop_on_first_out_unique = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [4, 0, 5, 3],
        };
        let stop_on_first_out_triple = HandResult {
            finish_order: vec![Seat(2), Seat(1), Seat(3), Seat(4)],
            cards_left: [5, 0, 5, 5],
        };
        let bogus = HandResult {
            finish_order: vec![Seat(1), Seat(1), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        let run_with = |results: Vec<HandResult>, hand_number: u32| BigTwoRun {
            results,
            hand_number,
            three_diamonds_every_hand: false,
            stop_on_first_out: false,
            folded_hands: Vec::new(),
            restored_prefix: None,
        };
        for hand in [0, 1, u32::MAX] {
            assert_eq!(
                BigTwoRun::new().total_distinct_repeated_tie_sizes_cards_left_for_hand(hand),
                None
            );
            assert_eq!(
                BigTwoRun::new()
                    .validated_total_distinct_repeated_tie_sizes_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        let mixed = run_with(
            vec![
                standard,
                stop_on_first_out_pair,
                stop_on_first_out_unique,
                stop_on_first_out_triple,
            ],
            5,
        );
        // Standard and triple have tie sizes 3 and 1,
        // each held by one distinct count (sum 0); pair
        // has tie sizes 2, 1, and 1, where only tie
        // size 1 is held by more than one distinct
        // count (sum 1); unique has tie size 1 for
        // every distinct count (sum 1).
        for (hand, expected) in [(1u32, 0u8), (2, 1), (3, 1), (4, 0)] {
            assert!(
                expected
                    >= mixed
                        .validated_distinct_repeated_tie_sizes_cards_left_for_hand(hand)
                        .expect("genuine run")
                        .expect("recorded hand"),
                "hand {hand}"
            );
            assert!(
                expected
                    <= mixed
                        .validated_total_distinct_tie_sizes_cards_left_for_hand(hand)
                        .expect("genuine run")
                        .expect("recorded hand"),
                "hand {hand}"
            );
            assert_eq!(
                expected > 0,
                mixed
                    .validated_has_repeated_tie_size_cards_left_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded hand"),
                "hand {hand}"
            );
            assert_eq!(
                u16::from(expected)
                    + u16::from(
                        mixed
                            .validated_total_distinct_unique_tie_sizes_cards_left_for_hand(hand)
                            .expect("genuine run")
                            .expect("recorded hand")
                    ),
                u16::from(
                    mixed
                        .validated_total_distinct_tie_sizes_cards_left_for_hand(hand)
                        .expect("genuine run")
                        .expect("recorded hand")
                ),
                "hand {hand}"
            );
            for counts in [
                mixed
                    .validated_cards_left_by_seat_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded counts"),
                mixed
                    .validated_cards_left_by_position_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded counts"),
            ] {
                let mut sizes: Vec<usize> = Vec::new();
                for (index, count) in counts.iter().enumerate() {
                    if !counts[..index].contains(count) {
                        sizes.push(counts.iter().filter(|other| *other == count).count());
                    }
                }
                assert_eq!(
                    sizes
                        .iter()
                        .enumerate()
                        .filter(|(index, size)| {
                            !sizes[..*index].contains(size)
                                && sizes.iter().filter(|other| *other == *size).count() > 1
                        })
                        .map(|(_, size)| *size)
                        .sum::<usize>(),
                    usize::from(expected),
                    "hand {hand}"
                );
            }
            assert_eq!(
                mixed.validated_total_distinct_repeated_tie_sizes_cards_left_for_hand(hand),
                Some(Some(expected)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_total_distinct_repeated_tie_sizes_cards_left_for_hand(hand),
                Some(mixed.total_distinct_repeated_tie_sizes_cards_left_for_hand(hand)),
                "hand {hand}"
            );
        }
        for hand in [0, 5, u32::MAX] {
            assert_eq!(
                mixed.total_distinct_repeated_tie_sizes_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_total_distinct_repeated_tie_sizes_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        for results in [
            vec![mixed.results[0].clone(), bogus.clone()],
            vec![bogus, mixed.results[1].clone()],
        ] {
            let with_bogus = run_with(results, 3);
            for hand in [0, 1, 2, 3] {
                assert_eq!(
                    with_bogus.total_distinct_repeated_tie_sizes_cards_left_for_hand(hand),
                    None
                );
                assert_eq!(
                    with_bogus
                        .validated_total_distinct_repeated_tie_sizes_cards_left_for_hand(hand),
                    None,
                    "hand {hand}"
                );
            }
        }
        for hand_number in [0, 1, 2, 3, 4, 6, u32::MAX] {
            let inconsistent = run_with(mixed.results.clone(), hand_number);
            for hand in [1, 2, 3, 4] {
                assert_eq!(
                    inconsistent.total_distinct_repeated_tie_sizes_cards_left_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
                assert_eq!(
                    inconsistent
                        .validated_total_distinct_repeated_tie_sizes_cards_left_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
            }
        }
    }

    #[test]
    fn validated_total_distinct_repeated_tie_sizes_cards_left_for_hand_counts_folded_hands_until_the_record_is_replaced()
     {
        let mut entropy = DeterministicEntropy::new(21);
        let mut run = BigTwoRun::new();
        assert_eq!(
            run.validated_total_distinct_repeated_tie_sizes_cards_left_for_hand(1),
            Some(None)
        );
        for completed in 1..=2u32 {
            let dealt = run.start_hand(&mut entropy).expect("next hand");
            let (state, cards) = play_hand(&dealt.transition.state, &dealt.transition.cards);
            run.finish_hand(&state, &cards).expect("fold the hand");
            // Standard ending: tie sizes 3 and 1, each
            // held by one distinct count, so no distinct
            // tie size is repeated.
            for hand in 1..=completed {
                assert_eq!(
                    run.validated_total_distinct_repeated_tie_sizes_cards_left_for_hand(hand),
                    Some(Some(0)),
                    "hand {hand}"
                );
                assert_eq!(
                    run.validated_total_distinct_repeated_tie_sizes_cards_left_for_hand(hand),
                    Some(run.total_distinct_repeated_tie_sizes_cards_left_for_hand(hand)),
                    "hand {hand}"
                );
            }
            assert_eq!(
                run.validated_total_distinct_repeated_tie_sizes_cards_left_for_hand(completed + 1),
                Some(None)
            );
        }
        run.results[0] = HandResult {
            finish_order: vec![Seat(1), Seat(2), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        assert_eq!(run.previous_winner(), None);
        for hand in [1, 2, 3] {
            assert_eq!(
                run.total_distinct_repeated_tie_sizes_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
            assert_eq!(
                run.validated_total_distinct_repeated_tie_sizes_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
        }
    }

    #[test]
    fn validated_total_distinct_cards_left_for_hand_names_genuine_sums_and_refuses_the_rest() {
        // The plain helper reports `None` both outside
        // the recorded range and for a disowned run; the
        // validated companion must name genuine sums
        // (either ending), `Some(None)` outside the
        // range, and refuse bogus/inconsistent runs.
        let standard = HandResult {
            finish_order: vec![Seat(3), Seat(1), Seat(4), Seat(2)],
            cards_left: [0, 4, 0, 0],
        };
        let stop_on_first_out_pair = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [5, 0, 5, 3],
        };
        let stop_on_first_out_unique = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [4, 0, 5, 3],
        };
        let stop_on_first_out_triple = HandResult {
            finish_order: vec![Seat(2), Seat(1), Seat(3), Seat(4)],
            cards_left: [5, 0, 5, 5],
        };
        let bogus = HandResult {
            finish_order: vec![Seat(1), Seat(1), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        let run_with = |results: Vec<HandResult>, hand_number: u32| BigTwoRun {
            results,
            hand_number,
            three_diamonds_every_hand: false,
            stop_on_first_out: false,
            folded_hands: Vec::new(),
            restored_prefix: None,
        };
        for hand in [0, 1, u32::MAX] {
            assert_eq!(
                BigTwoRun::new().total_distinct_cards_left_for_hand(hand),
                None
            );
            assert_eq!(
                BigTwoRun::new().validated_total_distinct_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        let mixed = run_with(
            vec![
                standard,
                stop_on_first_out_pair,
                stop_on_first_out_unique,
                stop_on_first_out_triple,
            ],
            5,
        );
        // Standard distinct counts are 0 and 4 (sum 4);
        // pair distinct counts are 5, 0, and 3 (sum 8);
        // unique distinct counts are 4, 0, 5, and 3
        // (sum 12, the whole total); triple distinct
        // counts are 5 and 0 (sum 5).
        for (hand, expected) in [(1u32, 4u16), (2, 8), (3, 12), (4, 5)] {
            let total = mixed
                .validated_total_cards_left_for_hand(hand)
                .expect("genuine run")
                .expect("recorded hand");
            assert!(
                expected
                    >= u16::from(
                        mixed
                            .validated_max_cards_left_for_hand(hand)
                            .expect("genuine run")
                            .expect("recorded hand")
                    ),
                "hand {hand}"
            );
            assert!(expected <= total, "hand {hand}");
            assert_eq!(
                expected > 0,
                mixed
                    .validated_seats_with_cards_left_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded hand")
                    > 0,
                "hand {hand}"
            );
            for counts in [
                mixed
                    .validated_cards_left_by_seat_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded counts"),
                mixed
                    .validated_cards_left_by_position_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded counts"),
            ] {
                assert_eq!(
                    counts
                        .iter()
                        .enumerate()
                        .filter(|(index, count)| !counts[..*index].contains(count))
                        .map(|(_, count)| u16::from(*count))
                        .sum::<u16>(),
                    expected,
                    "hand {hand}"
                );
                // The distinct sum is the whole total
                // exactly when no positive count repeats.
                assert_eq!(
                    expected == total,
                    counts.iter().all(|count| *count == 0
                        || counts.iter().filter(|other| *other == count).count() == 1),
                    "hand {hand}"
                );
            }
            assert_eq!(
                mixed.validated_total_distinct_cards_left_for_hand(hand),
                Some(Some(expected)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_total_distinct_cards_left_for_hand(hand),
                Some(mixed.total_distinct_cards_left_for_hand(hand)),
                "hand {hand}"
            );
        }
        for hand in [0, 5, u32::MAX] {
            assert_eq!(
                mixed.total_distinct_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_total_distinct_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        for results in [
            vec![mixed.results[0].clone(), bogus.clone()],
            vec![bogus, mixed.results[1].clone()],
        ] {
            let with_bogus = run_with(results, 3);
            for hand in [0, 1, 2, 3] {
                assert_eq!(with_bogus.total_distinct_cards_left_for_hand(hand), None);
                assert_eq!(
                    with_bogus.validated_total_distinct_cards_left_for_hand(hand),
                    None,
                    "hand {hand}"
                );
            }
        }
        for hand_number in [0, 1, 2, 3, 4, 6, u32::MAX] {
            let inconsistent = run_with(mixed.results.clone(), hand_number);
            for hand in [1, 2, 3, 4] {
                assert_eq!(
                    inconsistent.total_distinct_cards_left_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
                assert_eq!(
                    inconsistent.validated_total_distinct_cards_left_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
            }
        }
    }

    #[test]
    fn validated_total_distinct_cards_left_for_hand_counts_folded_hands_until_the_record_is_replaced()
     {
        let mut entropy = DeterministicEntropy::new(21);
        let mut run = BigTwoRun::new();
        assert_eq!(
            run.validated_total_distinct_cards_left_for_hand(1),
            Some(None)
        );
        for completed in 1..=2u32 {
            let dealt = run.start_hand(&mut entropy).expect("next hand");
            let (state, cards) = play_hand(&dealt.transition.state, &dealt.transition.cards);
            run.finish_hand(&state, &cards).expect("fold the hand");
            // Standard ending: only the last seat still
            // holds cards, so the distinct sum is that
            // seat's count — the whole total and the max.
            for hand in 1..=completed {
                let total = run
                    .validated_total_cards_left_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded hand");
                assert!(total > 0, "hand {hand}");
                assert_eq!(
                    run.validated_total_distinct_cards_left_for_hand(hand),
                    Some(Some(total)),
                    "hand {hand}"
                );
                assert_eq!(
                    run.validated_total_distinct_cards_left_for_hand(hand),
                    Some(run.total_distinct_cards_left_for_hand(hand)),
                    "hand {hand}"
                );
            }
            assert_eq!(
                run.validated_total_distinct_cards_left_for_hand(completed + 1),
                Some(None)
            );
        }
        run.results[0] = HandResult {
            finish_order: vec![Seat(1), Seat(2), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        assert_eq!(run.previous_winner(), None);
        for hand in [1, 2, 3] {
            assert_eq!(run.total_distinct_cards_left_for_hand(hand), None);
            assert_eq!(
                run.validated_total_distinct_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
        }
    }

    #[test]
    fn validated_total_distinct_unique_cards_left_for_hand_names_genuine_sums_and_refuses_the_rest()
    {
        // The plain helper reports `None` both outside
        // the recorded range and for a disowned run; the
        // validated companion must name genuine sums
        // (either ending), `Some(None)` outside the
        // range, and refuse bogus/inconsistent runs.
        let standard = HandResult {
            finish_order: vec![Seat(3), Seat(1), Seat(4), Seat(2)],
            cards_left: [0, 4, 0, 0],
        };
        let stop_on_first_out_pair = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [5, 0, 5, 3],
        };
        let stop_on_first_out_unique = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [4, 0, 5, 3],
        };
        let stop_on_first_out_triple = HandResult {
            finish_order: vec![Seat(2), Seat(1), Seat(3), Seat(4)],
            cards_left: [5, 0, 5, 5],
        };
        let bogus = HandResult {
            finish_order: vec![Seat(1), Seat(1), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        let run_with = |results: Vec<HandResult>, hand_number: u32| BigTwoRun {
            results,
            hand_number,
            three_diamonds_every_hand: false,
            stop_on_first_out: false,
            folded_hands: Vec::new(),
            restored_prefix: None,
        };
        for hand in [0, 1, u32::MAX] {
            assert_eq!(
                BigTwoRun::new().total_distinct_unique_cards_left_for_hand(hand),
                None
            );
            assert_eq!(
                BigTwoRun::new().validated_total_distinct_unique_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        let mixed = run_with(
            vec![
                standard,
                stop_on_first_out_pair,
                stop_on_first_out_unique,
                stop_on_first_out_triple,
            ],
            5,
        );
        // Standard unique counts are just 4 (0 ties
        // three ways; sum 4); pair unique counts are 0
        // and 3 (sum 3); all-unique counts sum to the
        // whole total 12; triple unique count is just
        // the winner's 0 (sum 0).
        for (hand, expected) in [(1u32, 4u16), (2, 3), (3, 12), (4, 0)] {
            let total = mixed
                .validated_total_cards_left_for_hand(hand)
                .expect("genuine run")
                .expect("recorded hand");
            let total_distinct = mixed
                .validated_total_distinct_cards_left_for_hand(hand)
                .expect("genuine run")
                .expect("recorded hand");
            assert!(expected <= total_distinct, "hand {hand}");
            assert!(expected <= total, "hand {hand}");
            for counts in [
                mixed
                    .validated_cards_left_by_seat_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded counts"),
                mixed
                    .validated_cards_left_by_position_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded counts"),
            ] {
                assert_eq!(
                    counts
                        .iter()
                        .filter(|count| {
                            counts.iter().filter(|other| *other == *count).count() == 1
                        })
                        .map(|count| u16::from(*count))
                        .sum::<u16>(),
                    expected,
                    "hand {hand}"
                );
                // The unique sum is the distinct sum,
                // and the whole total, exactly when no
                // positive count repeats.
                let no_positive_repeat = counts.iter().all(|count| {
                    *count == 0 || counts.iter().filter(|other| *other == count).count() == 1
                });
                assert_eq!(
                    expected == total_distinct,
                    no_positive_repeat,
                    "hand {hand}"
                );
                assert_eq!(expected == total, no_positive_repeat, "hand {hand}");
                // Positive exactly when some positive
                // count is held by exactly one seat.
                assert_eq!(
                    expected > 0,
                    counts.iter().any(|count| {
                        *count > 0 && counts.iter().filter(|other| *other == count).count() == 1
                    }),
                    "hand {hand}"
                );
            }
            assert_eq!(
                mixed.validated_total_distinct_unique_cards_left_for_hand(hand),
                Some(Some(expected)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_total_distinct_unique_cards_left_for_hand(hand),
                Some(mixed.total_distinct_unique_cards_left_for_hand(hand)),
                "hand {hand}"
            );
        }
        for hand in [0, 5, u32::MAX] {
            assert_eq!(
                mixed.total_distinct_unique_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_total_distinct_unique_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        for results in [
            vec![mixed.results[0].clone(), bogus.clone()],
            vec![bogus, mixed.results[1].clone()],
        ] {
            let with_bogus = run_with(results, 3);
            for hand in [0, 1, 2, 3] {
                assert_eq!(
                    with_bogus.total_distinct_unique_cards_left_for_hand(hand),
                    None
                );
                assert_eq!(
                    with_bogus.validated_total_distinct_unique_cards_left_for_hand(hand),
                    None,
                    "hand {hand}"
                );
            }
        }
        for hand_number in [0, 1, 2, 3, 4, 6, u32::MAX] {
            let inconsistent = run_with(mixed.results.clone(), hand_number);
            for hand in [1, 2, 3, 4] {
                assert_eq!(
                    inconsistent.total_distinct_unique_cards_left_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
                assert_eq!(
                    inconsistent.validated_total_distinct_unique_cards_left_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
            }
        }
    }

    #[test]
    fn validated_total_distinct_unique_cards_left_for_hand_counts_folded_hands_until_the_record_is_replaced()
     {
        let mut entropy = DeterministicEntropy::new(21);
        let mut run = BigTwoRun::new();
        assert_eq!(
            run.validated_total_distinct_unique_cards_left_for_hand(1),
            Some(None)
        );
        for completed in 1..=2u32 {
            let dealt = run.start_hand(&mut entropy).expect("next hand");
            let (state, cards) = play_hand(&dealt.transition.state, &dealt.transition.cards);
            run.finish_hand(&state, &cards).expect("fold the hand");
            // Standard ending: only the last seat still
            // holds cards and the rest tie on 0, so the
            // unique sum is that seat's count — the
            // whole total and the distinct sum.
            for hand in 1..=completed {
                let total = run
                    .validated_total_cards_left_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded hand");
                assert!(total > 0, "hand {hand}");
                assert_eq!(
                    run.validated_total_distinct_unique_cards_left_for_hand(hand),
                    Some(Some(total)),
                    "hand {hand}"
                );
                assert_eq!(
                    run.validated_total_distinct_unique_cards_left_for_hand(hand),
                    Some(run.total_distinct_unique_cards_left_for_hand(hand)),
                    "hand {hand}"
                );
            }
            assert_eq!(
                run.validated_total_distinct_unique_cards_left_for_hand(completed + 1),
                Some(None)
            );
        }
        run.results[0] = HandResult {
            finish_order: vec![Seat(1), Seat(2), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        assert_eq!(run.previous_winner(), None);
        for hand in [1, 2, 3] {
            assert_eq!(run.total_distinct_unique_cards_left_for_hand(hand), None);
            assert_eq!(
                run.validated_total_distinct_unique_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
        }
    }

    #[test]
    fn validated_total_distinct_repeated_cards_left_for_hand_names_genuine_sums_and_refuses_the_rest()
     {
        // The total-distinct-repeated-cards-left sum
        // companion to the by-seat and by-position
        // arrays: name the sum of the distinct counts
        // held by more than one seat for a recorded
        // hand (either ending), `Some(None)` outside
        // the range, and refuse bogus/inconsistent
        // runs.
        let standard = HandResult {
            finish_order: vec![Seat(3), Seat(1), Seat(4), Seat(2)],
            cards_left: [0, 4, 0, 0],
        };
        let stop_on_first_out_pair = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [5, 0, 5, 3],
        };
        let stop_on_first_out_unique = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [4, 0, 5, 3],
        };
        let stop_on_first_out_triple = HandResult {
            finish_order: vec![Seat(2), Seat(1), Seat(3), Seat(4)],
            cards_left: [5, 0, 5, 5],
        };
        let bogus = HandResult {
            finish_order: vec![Seat(1), Seat(1), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        let run_with = |results: Vec<HandResult>, hand_number: u32| BigTwoRun {
            results,
            hand_number,
            three_diamonds_every_hand: false,
            stop_on_first_out: false,
            folded_hands: Vec::new(),
            restored_prefix: None,
        };
        for hand in [0, 1, u32::MAX] {
            assert_eq!(
                BigTwoRun::new().total_distinct_repeated_cards_left_for_hand(hand),
                None
            );
            assert_eq!(
                BigTwoRun::new().validated_total_distinct_repeated_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        let mixed = run_with(
            vec![
                standard,
                stop_on_first_out_pair,
                stop_on_first_out_unique,
                stop_on_first_out_triple,
            ],
            5,
        );
        // Standard repeated counts are just 0 (sum 0);
        // pair repeated count is 5 (sum 5); all-unique
        // counts repeat none (sum 0); triple repeated
        // count is 5, counted once (sum 5).
        for (hand, expected) in [(1u32, 0u16), (2, 5), (3, 0), (4, 5)] {
            let total = mixed
                .validated_total_cards_left_for_hand(hand)
                .expect("genuine run")
                .expect("recorded hand");
            let total_distinct = mixed
                .validated_total_distinct_cards_left_for_hand(hand)
                .expect("genuine run")
                .expect("recorded hand");
            let total_distinct_unique = mixed
                .validated_total_distinct_unique_cards_left_for_hand(hand)
                .expect("genuine run")
                .expect("recorded hand");
            assert!(expected <= total_distinct, "hand {hand}");
            assert!(expected < total, "hand {hand}");
            // Repeated and unique partition the
            // distinct sum.
            assert_eq!(
                expected + total_distinct_unique,
                total_distinct,
                "hand {hand}"
            );
            for counts in [
                mixed
                    .validated_cards_left_by_seat_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded counts"),
                mixed
                    .validated_cards_left_by_position_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded counts"),
            ] {
                assert_eq!(
                    counts
                        .iter()
                        .enumerate()
                        .filter(|(index, count)| {
                            !counts[..*index].contains(count)
                                && counts.iter().filter(|other| *other == *count).count() > 1
                        })
                        .map(|(_, count)| u16::from(*count))
                        .sum::<u16>(),
                    expected,
                    "hand {hand}"
                );
                // The repeated sum is the distinct sum
                // exactly when no positive count is
                // held by exactly one seat.
                let no_positive_unique = counts.iter().all(|count| {
                    *count == 0 || counts.iter().filter(|other| *other == count).count() > 1
                });
                assert_eq!(
                    expected == total_distinct,
                    no_positive_unique,
                    "hand {hand}"
                );
                // Positive exactly when some positive
                // count is held by more than one seat.
                assert_eq!(
                    expected > 0,
                    counts.iter().any(|count| {
                        *count > 0 && counts.iter().filter(|other| *other == count).count() > 1
                    }),
                    "hand {hand}"
                );
            }
            assert_eq!(
                mixed.validated_total_distinct_repeated_cards_left_for_hand(hand),
                Some(Some(expected)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_total_distinct_repeated_cards_left_for_hand(hand),
                Some(mixed.total_distinct_repeated_cards_left_for_hand(hand)),
                "hand {hand}"
            );
        }
        for hand in [0, 5, u32::MAX] {
            assert_eq!(
                mixed.total_distinct_repeated_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_total_distinct_repeated_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        for results in [
            vec![mixed.results[0].clone(), bogus.clone()],
            vec![bogus, mixed.results[1].clone()],
        ] {
            let with_bogus = run_with(results, 3);
            for hand in [0, 1, 2, 3] {
                assert_eq!(
                    with_bogus.total_distinct_repeated_cards_left_for_hand(hand),
                    None
                );
                assert_eq!(
                    with_bogus.validated_total_distinct_repeated_cards_left_for_hand(hand),
                    None,
                    "hand {hand}"
                );
            }
        }
        for hand_number in [0, 1, 2, 3, 4, 6, u32::MAX] {
            let inconsistent = run_with(mixed.results.clone(), hand_number);
            for hand in [1, 2, 3, 4] {
                assert_eq!(
                    inconsistent.total_distinct_repeated_cards_left_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
                assert_eq!(
                    inconsistent.validated_total_distinct_repeated_cards_left_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
            }
        }
    }

    #[test]
    fn validated_total_distinct_repeated_cards_left_for_hand_counts_folded_hands_until_the_record_is_replaced()
     {
        let mut entropy = DeterministicEntropy::new(21);
        let mut run = BigTwoRun::new();
        assert_eq!(
            run.validated_total_distinct_repeated_cards_left_for_hand(1),
            Some(None)
        );
        for completed in 1..=2u32 {
            let dealt = run.start_hand(&mut entropy).expect("next hand");
            let (state, cards) = play_hand(&dealt.transition.state, &dealt.transition.cards);
            run.finish_hand(&state, &cards).expect("fold the hand");
            // Standard ending: only the last seat still
            // holds cards and the rest tie on 0, so the
            // only repeated count is 0 and the sum
            // is 0.
            for hand in 1..=completed {
                assert_eq!(
                    run.validated_total_distinct_repeated_cards_left_for_hand(hand),
                    Some(Some(0)),
                    "hand {hand}"
                );
                assert_eq!(
                    run.validated_total_distinct_repeated_cards_left_for_hand(hand),
                    Some(run.total_distinct_repeated_cards_left_for_hand(hand)),
                    "hand {hand}"
                );
            }
            assert_eq!(
                run.validated_total_distinct_repeated_cards_left_for_hand(completed + 1),
                Some(None)
            );
        }
        run.results[0] = HandResult {
            finish_order: vec![Seat(1), Seat(2), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        assert_eq!(run.previous_winner(), None);
        for hand in [1, 2, 3] {
            assert_eq!(run.total_distinct_repeated_cards_left_for_hand(hand), None);
            assert_eq!(
                run.validated_total_distinct_repeated_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
        }
    }

    #[test]
    fn validated_distinct_unique_cards_left_for_hand_names_genuine_counts_and_refuses_the_rest() {
        // The plain helper reports `None` both outside
        // the recorded range and for a disowned run; the
        // validated companion must name genuine counts
        // (either ending), `Some(None)` outside the
        // range, and refuse bogus/inconsistent runs.
        let standard = HandResult {
            finish_order: vec![Seat(3), Seat(1), Seat(4), Seat(2)],
            cards_left: [0, 4, 0, 0],
        };
        let stop_on_first_out_pair = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [5, 0, 5, 3],
        };
        let stop_on_first_out_unique = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [4, 0, 5, 3],
        };
        let stop_on_first_out_triple = HandResult {
            finish_order: vec![Seat(2), Seat(1), Seat(3), Seat(4)],
            cards_left: [5, 0, 5, 5],
        };
        let bogus = HandResult {
            finish_order: vec![Seat(1), Seat(1), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        let run_with = |results: Vec<HandResult>, hand_number: u32| BigTwoRun {
            results,
            hand_number,
            three_diamonds_every_hand: false,
            stop_on_first_out: false,
            folded_hands: Vec::new(),
            restored_prefix: None,
        };
        for hand in [0, 1, u32::MAX] {
            assert_eq!(
                BigTwoRun::new().distinct_unique_cards_left_for_hand(hand),
                None
            );
            assert_eq!(
                BigTwoRun::new().validated_distinct_unique_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        let mixed = run_with(
            vec![
                standard,
                stop_on_first_out_pair,
                stop_on_first_out_unique,
                stop_on_first_out_triple,
            ],
            5,
        );
        // Standard unique count is just 4 (0 ties three
        // ways); pair unique counts are 0 and 3;
        // all-unique counts are all four; triple unique
        // count is just the winner's 0. Never 0 and
        // never SEATS - 1.
        for (hand, expected) in [(1u32, 1u8), (2, 2), (3, 4), (4, 1)] {
            let distinct = mixed
                .validated_distinct_cards_left_for_hand(hand)
                .expect("genuine run")
                .expect("recorded hand");
            let seats_unique = mixed
                .validated_seats_with_unique_cards_left_for_hand(hand)
                .expect("genuine run")
                .expect("recorded hand");
            assert!(expected <= distinct, "hand {hand}");
            assert_eq!(expected, seats_unique, "hand {hand}");
            assert_ne!(expected, 0, "hand {hand}");
            assert_ne!(expected, SEATS - 1, "hand {hand}");
            for counts in [
                mixed
                    .validated_cards_left_by_seat_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded counts"),
                mixed
                    .validated_cards_left_by_position_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded counts"),
            ] {
                assert_eq!(
                    u8::try_from(
                        counts
                            .iter()
                            .filter(|count| {
                                counts.iter().filter(|other| *other == *count).count() == 1
                            })
                            .count()
                    )
                    .expect("count fits"),
                    expected,
                    "hand {hand}"
                );
                // The distinct-unique count is the
                // distinct count exactly when every
                // count is held by exactly one seat.
                let all_unique = counts
                    .iter()
                    .all(|count| counts.iter().filter(|other| *other == count).count() == 1);
                assert_eq!(expected == distinct, all_unique, "hand {hand}");
            }
            assert_eq!(
                mixed.validated_distinct_unique_cards_left_for_hand(hand),
                Some(Some(expected)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_distinct_unique_cards_left_for_hand(hand),
                Some(mixed.distinct_unique_cards_left_for_hand(hand)),
                "hand {hand}"
            );
        }
        for hand in [0, 5, u32::MAX] {
            assert_eq!(
                mixed.distinct_unique_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_distinct_unique_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        for results in [
            vec![mixed.results[0].clone(), bogus.clone()],
            vec![bogus, mixed.results[1].clone()],
        ] {
            let with_bogus = run_with(results, 3);
            for hand in [0, 1, 2, 3] {
                assert_eq!(with_bogus.distinct_unique_cards_left_for_hand(hand), None);
                assert_eq!(
                    with_bogus.validated_distinct_unique_cards_left_for_hand(hand),
                    None,
                    "hand {hand}"
                );
            }
        }
        for hand_number in [0, 1, 2, 3, 4, 6, u32::MAX] {
            let inconsistent = run_with(mixed.results.clone(), hand_number);
            for hand in [1, 2, 3, 4] {
                assert_eq!(
                    inconsistent.distinct_unique_cards_left_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
                assert_eq!(
                    inconsistent.validated_distinct_unique_cards_left_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
            }
        }
    }

    #[test]
    fn validated_distinct_unique_cards_left_for_hand_counts_folded_hands_until_the_record_is_replaced()
     {
        let mut entropy = DeterministicEntropy::new(21);
        let mut run = BigTwoRun::new();
        assert_eq!(
            run.validated_distinct_unique_cards_left_for_hand(1),
            Some(None)
        );
        for completed in 1..=2u32 {
            let dealt = run.start_hand(&mut entropy).expect("next hand");
            let (state, cards) = play_hand(&dealt.transition.state, &dealt.transition.cards);
            run.finish_hand(&state, &cards).expect("fold the hand");
            // Standard ending: only the last seat still
            // holds cards and the rest tie on 0, so the
            // only distinct unique count is that seat's.
            for hand in 1..=completed {
                assert_eq!(
                    run.validated_distinct_unique_cards_left_for_hand(hand),
                    Some(Some(1)),
                    "hand {hand}"
                );
                assert_eq!(
                    run.validated_distinct_unique_cards_left_for_hand(hand),
                    Some(run.distinct_unique_cards_left_for_hand(hand)),
                    "hand {hand}"
                );
            }
            assert_eq!(
                run.validated_distinct_unique_cards_left_for_hand(completed + 1),
                Some(None)
            );
        }
        run.results[0] = HandResult {
            finish_order: vec![Seat(1), Seat(2), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        assert_eq!(run.previous_winner(), None);
        for hand in [1, 2, 3] {
            assert_eq!(run.distinct_unique_cards_left_for_hand(hand), None);
            assert_eq!(
                run.validated_distinct_unique_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
        }
    }

    #[test]
    fn validated_distinct_repeated_cards_left_for_hand_names_genuine_counts_and_refuses_the_rest() {
        // The plain helper reports `None` both outside
        // the recorded range and for a disowned run; the
        // validated companion must name genuine counts
        // (either ending), `Some(None)` outside the
        // range, and refuse bogus/inconsistent runs.
        let standard = HandResult {
            finish_order: vec![Seat(3), Seat(1), Seat(4), Seat(2)],
            cards_left: [0, 4, 0, 0],
        };
        let stop_on_first_out_pair = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [5, 0, 5, 3],
        };
        let stop_on_first_out_unique = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [4, 0, 5, 3],
        };
        let stop_on_first_out_triple = HandResult {
            finish_order: vec![Seat(2), Seat(1), Seat(3), Seat(4)],
            cards_left: [5, 0, 5, 5],
        };
        let bogus = HandResult {
            finish_order: vec![Seat(1), Seat(1), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        let run_with = |results: Vec<HandResult>, hand_number: u32| BigTwoRun {
            results,
            hand_number,
            three_diamonds_every_hand: false,
            stop_on_first_out: false,
            folded_hands: Vec::new(),
            restored_prefix: None,
        };
        for hand in [0, 1, u32::MAX] {
            assert_eq!(
                BigTwoRun::new().distinct_repeated_cards_left_for_hand(hand),
                None
            );
            assert_eq!(
                BigTwoRun::new().validated_distinct_repeated_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        let mixed = run_with(
            vec![
                standard,
                stop_on_first_out_pair,
                stop_on_first_out_unique,
                stop_on_first_out_triple,
            ],
            5,
        );
        // Standard repeated count is just 0 (three seats
        // tie on it); pair repeated count is just 5;
        // all-unique has no repeated count; triple
        // repeated count is just 5. A genuine hand never
        // reports 2 or more.
        for (hand, expected) in [(1u32, 1u8), (2, 1), (3, 0), (4, 1)] {
            let distinct = mixed
                .validated_distinct_cards_left_for_hand(hand)
                .expect("genuine run")
                .expect("recorded hand");
            let distinct_unique = mixed
                .validated_distinct_unique_cards_left_for_hand(hand)
                .expect("genuine run")
                .expect("recorded hand");
            let has_tied = mixed
                .validated_has_tied_cards_left_for_hand(hand)
                .expect("genuine run")
                .expect("recorded hand");
            let seats_tied = mixed
                .validated_seats_with_tied_cards_left_for_hand(hand)
                .expect("genuine run")
                .expect("recorded hand");
            assert!(expected <= distinct, "hand {hand}");
            assert_eq!(expected + distinct_unique, distinct, "hand {hand}");
            assert_eq!(expected > 0, has_tied, "hand {hand}");
            assert!(2 * expected <= seats_tied, "hand {hand}");
            assert!(expected <= 1, "hand {hand}");
            for counts in [
                mixed
                    .validated_cards_left_by_seat_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded counts"),
                mixed
                    .validated_cards_left_by_position_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded counts"),
            ] {
                assert_eq!(
                    u8::try_from(
                        counts
                            .iter()
                            .enumerate()
                            .filter(|(index, count)| {
                                !counts[..*index].contains(count)
                                    && counts.iter().filter(|other| *other == *count).count() > 1
                            })
                            .count()
                    )
                    .expect("count fits"),
                    expected,
                    "hand {hand}"
                );
            }
            assert_eq!(
                mixed.validated_distinct_repeated_cards_left_for_hand(hand),
                Some(Some(expected)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_distinct_repeated_cards_left_for_hand(hand),
                Some(mixed.distinct_repeated_cards_left_for_hand(hand)),
                "hand {hand}"
            );
        }
        for hand in [0, 5, u32::MAX] {
            assert_eq!(
                mixed.distinct_repeated_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_distinct_repeated_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        for results in [
            vec![mixed.results[0].clone(), bogus.clone()],
            vec![bogus, mixed.results[1].clone()],
        ] {
            let with_bogus = run_with(results, 3);
            for hand in [0, 1, 2, 3] {
                assert_eq!(with_bogus.distinct_repeated_cards_left_for_hand(hand), None);
                assert_eq!(
                    with_bogus.validated_distinct_repeated_cards_left_for_hand(hand),
                    None,
                    "hand {hand}"
                );
            }
        }
        for hand_number in [0, 1, 2, 3, 4, 6, u32::MAX] {
            let inconsistent = run_with(mixed.results.clone(), hand_number);
            for hand in [1, 2, 3, 4] {
                assert_eq!(
                    inconsistent.distinct_repeated_cards_left_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
                assert_eq!(
                    inconsistent.validated_distinct_repeated_cards_left_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
            }
        }
    }

    #[test]
    fn validated_distinct_repeated_cards_left_for_hand_counts_folded_hands_until_the_record_is_replaced()
     {
        let mut entropy = DeterministicEntropy::new(21);
        let mut run = BigTwoRun::new();
        assert_eq!(
            run.validated_distinct_repeated_cards_left_for_hand(1),
            Some(None)
        );
        for completed in 1..=2u32 {
            let dealt = run.start_hand(&mut entropy).expect("next hand");
            let (state, cards) = play_hand(&dealt.transition.state, &dealt.transition.cards);
            run.finish_hand(&state, &cards).expect("fold the hand");
            // Standard ending: only the last seat still
            // holds cards and the rest tie on 0, so the
            // only distinct repeated count is 0.
            for hand in 1..=completed {
                assert_eq!(
                    run.validated_distinct_repeated_cards_left_for_hand(hand),
                    Some(Some(1)),
                    "hand {hand}"
                );
                assert_eq!(
                    run.validated_distinct_repeated_cards_left_for_hand(hand),
                    Some(run.distinct_repeated_cards_left_for_hand(hand)),
                    "hand {hand}"
                );
            }
            assert_eq!(
                run.validated_distinct_repeated_cards_left_for_hand(completed + 1),
                Some(None)
            );
        }
        run.results[0] = HandResult {
            finish_order: vec![Seat(1), Seat(2), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        assert_eq!(run.previous_winner(), None);
        for hand in [1, 2, 3] {
            assert_eq!(run.distinct_repeated_cards_left_for_hand(hand), None);
            assert_eq!(
                run.validated_distinct_repeated_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
        }
    }

    #[test]
    fn validated_has_distinct_unique_cards_left_for_hand_names_genuine_answers_and_refuses_the_rest()
     {
        let standard = HandResult {
            finish_order: vec![Seat(3), Seat(1), Seat(4), Seat(2)],
            cards_left: [0, 4, 0, 0],
        };
        let pair = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [5, 0, 5, 3],
        };
        let all_unique = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [4, 0, 5, 3],
        };
        let triple = HandResult {
            finish_order: vec![Seat(2), Seat(1), Seat(3), Seat(4)],
            cards_left: [5, 0, 5, 5],
        };
        let bogus = HandResult {
            finish_order: vec![Seat(1), Seat(1), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        let run_with = |results: Vec<HandResult>, hand_number: u32| BigTwoRun {
            results,
            hand_number,
            three_diamonds_every_hand: false,
            stop_on_first_out: false,
            folded_hands: Vec::new(),
            restored_prefix: None,
        };
        for hand in [0, 1, u32::MAX] {
            assert_eq!(
                BigTwoRun::new().has_distinct_unique_cards_left_for_hand(hand),
                None
            );
            assert_eq!(
                BigTwoRun::new().validated_has_distinct_unique_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        let mixed = run_with(vec![standard, pair, all_unique, triple], 5);
        // Every genuine hand has a distinct unique count:
        // standard 1, pair 2, all-unique 4, triple 1.
        for (hand, distinct_unique) in [(1u32, 1u8), (2, 2), (3, 4), (4, 1)] {
            assert_eq!(
                mixed.validated_distinct_unique_cards_left_for_hand(hand),
                Some(Some(distinct_unique)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_has_unique_cards_left_for_hand(hand),
                Some(Some(true)),
                "hand {hand}"
            );
            for counts in [
                mixed
                    .validated_cards_left_by_seat_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded counts"),
                mixed
                    .validated_cards_left_by_position_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded counts"),
            ] {
                assert!(
                    counts.iter().any(|count| counts
                        .iter()
                        .filter(|other| *other == count)
                        .count()
                        == 1)
                );
            }
            assert_eq!(
                mixed.validated_has_distinct_unique_cards_left_for_hand(hand),
                Some(Some(true)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_has_distinct_unique_cards_left_for_hand(hand),
                Some(mixed.has_distinct_unique_cards_left_for_hand(hand)),
                "hand {hand}"
            );
        }
        for hand in [0, 5, u32::MAX] {
            assert_eq!(
                mixed.has_distinct_unique_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_has_distinct_unique_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        for results in [
            vec![mixed.results[0].clone(), bogus.clone()],
            vec![bogus, mixed.results[1].clone()],
        ] {
            let with_bogus = run_with(results, 3);
            for hand in [0, 1, 2, 3] {
                assert_eq!(
                    with_bogus.has_distinct_unique_cards_left_for_hand(hand),
                    None
                );
                assert_eq!(
                    with_bogus.validated_has_distinct_unique_cards_left_for_hand(hand),
                    None,
                    "hand {hand}"
                );
            }
        }
        for hand_number in [0, 1, 2, 3, 4, 6, u32::MAX] {
            let inconsistent = run_with(mixed.results.clone(), hand_number);
            for hand in [1, 2, 3, 4] {
                assert_eq!(
                    inconsistent.has_distinct_unique_cards_left_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
                assert_eq!(
                    inconsistent.validated_has_distinct_unique_cards_left_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
            }
        }
    }

    #[test]
    fn validated_has_distinct_unique_cards_left_for_hand_counts_folded_hands_until_the_record_is_replaced()
     {
        let mut entropy = DeterministicEntropy::new(21);
        let mut run = BigTwoRun::new();
        assert_eq!(
            run.validated_has_distinct_unique_cards_left_for_hand(1),
            Some(None)
        );
        for completed in 1..=2u32 {
            let dealt = run.start_hand(&mut entropy).expect("next hand");
            let (state, cards) = play_hand(&dealt.transition.state, &dealt.transition.cards);
            run.finish_hand(&state, &cards).expect("fold the hand");
            for hand in 1..=completed {
                assert_eq!(
                    run.validated_has_distinct_unique_cards_left_for_hand(hand),
                    Some(Some(true)),
                    "hand {hand}"
                );
                assert_eq!(
                    run.validated_has_distinct_unique_cards_left_for_hand(hand),
                    Some(run.has_distinct_unique_cards_left_for_hand(hand)),
                    "hand {hand}"
                );
            }
            assert_eq!(
                run.validated_has_distinct_unique_cards_left_for_hand(completed + 1),
                Some(None)
            );
        }
        run.results[0] = HandResult {
            finish_order: vec![Seat(1), Seat(2), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        assert_eq!(run.previous_winner(), None);
        for hand in [1, 2, 3] {
            assert_eq!(run.has_distinct_unique_cards_left_for_hand(hand), None);
            assert_eq!(
                run.validated_has_distinct_unique_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
        }
    }

    #[test]
    fn validated_has_distinct_repeated_cards_left_for_hand_names_genuine_answers_and_refuses_the_rest()
     {
        let standard = HandResult {
            finish_order: vec![Seat(3), Seat(1), Seat(4), Seat(2)],
            cards_left: [0, 4, 0, 0],
        };
        let pair = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [5, 0, 5, 3],
        };
        let all_unique = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [4, 0, 5, 3],
        };
        let triple = HandResult {
            finish_order: vec![Seat(2), Seat(1), Seat(3), Seat(4)],
            cards_left: [5, 0, 5, 5],
        };
        let bogus = HandResult {
            finish_order: vec![Seat(1), Seat(1), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        let run_with = |results: Vec<HandResult>, hand_number: u32| BigTwoRun {
            results,
            hand_number,
            three_diamonds_every_hand: false,
            stop_on_first_out: false,
            folded_hands: Vec::new(),
            restored_prefix: None,
        };
        for hand in [0, 1, u32::MAX] {
            assert_eq!(
                BigTwoRun::new().has_distinct_repeated_cards_left_for_hand(hand),
                None
            );
            assert_eq!(
                BigTwoRun::new().validated_has_distinct_repeated_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        let mixed = run_with(vec![standard, pair, all_unique, triple], 5);
        // Distinct repeated counts: standard 1, pair 1,
        // all-unique 0, triple 1 — so only the all-unique
        // stop-on-first-out hand answers false.
        for (hand, distinct_repeated, answer) in
            [(1u32, 1u8, true), (2, 1, true), (3, 0, false), (4, 1, true)]
        {
            assert_eq!(
                mixed.validated_distinct_repeated_cards_left_for_hand(hand),
                Some(Some(distinct_repeated)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_has_tied_cards_left_for_hand(hand),
                Some(Some(answer)),
                "hand {hand}"
            );
            for counts in [
                mixed
                    .validated_cards_left_by_seat_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded counts"),
                mixed
                    .validated_cards_left_by_position_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded counts"),
            ] {
                assert_eq!(
                    counts.iter().any(|count| counts
                        .iter()
                        .filter(|other| *other == count)
                        .count()
                        > 1),
                    answer,
                    "hand {hand}"
                );
            }
            assert_eq!(
                mixed.validated_has_distinct_repeated_cards_left_for_hand(hand),
                Some(Some(answer)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_has_distinct_repeated_cards_left_for_hand(hand),
                Some(mixed.has_distinct_repeated_cards_left_for_hand(hand)),
                "hand {hand}"
            );
        }
        for hand in [0, 5, u32::MAX] {
            assert_eq!(
                mixed.has_distinct_repeated_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_has_distinct_repeated_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        for results in [
            vec![mixed.results[0].clone(), bogus.clone()],
            vec![bogus, mixed.results[1].clone()],
        ] {
            let with_bogus = run_with(results, 3);
            for hand in [0, 1, 2, 3] {
                assert_eq!(
                    with_bogus.has_distinct_repeated_cards_left_for_hand(hand),
                    None
                );
                assert_eq!(
                    with_bogus.validated_has_distinct_repeated_cards_left_for_hand(hand),
                    None,
                    "hand {hand}"
                );
            }
        }
        for hand_number in [0, 1, 2, 3, 4, 6, u32::MAX] {
            let inconsistent = run_with(mixed.results.clone(), hand_number);
            for hand in [1, 2, 3, 4] {
                assert_eq!(
                    inconsistent.has_distinct_repeated_cards_left_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
                assert_eq!(
                    inconsistent.validated_has_distinct_repeated_cards_left_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
            }
        }
    }

    #[test]
    fn validated_has_distinct_repeated_cards_left_for_hand_counts_folded_hands_until_the_record_is_replaced()
     {
        let mut entropy = DeterministicEntropy::new(21);
        let mut run = BigTwoRun::new();
        assert_eq!(
            run.validated_has_distinct_repeated_cards_left_for_hand(1),
            Some(None)
        );
        for completed in 1..=2u32 {
            let dealt = run.start_hand(&mut entropy).expect("next hand");
            let (state, cards) = play_hand(&dealt.transition.state, &dealt.transition.cards);
            run.finish_hand(&state, &cards).expect("fold the hand");
            for hand in 1..=completed {
                // A fresh run uses the standard ending, where
                // the seats that went out tie on 0.
                assert_eq!(
                    run.validated_has_distinct_repeated_cards_left_for_hand(hand),
                    Some(Some(true)),
                    "hand {hand}"
                );
                assert_eq!(
                    run.validated_has_distinct_repeated_cards_left_for_hand(hand),
                    Some(run.has_distinct_repeated_cards_left_for_hand(hand)),
                    "hand {hand}"
                );
            }
            assert_eq!(
                run.validated_has_distinct_repeated_cards_left_for_hand(completed + 1),
                Some(None)
            );
        }
        run.results[0] = HandResult {
            finish_order: vec![Seat(1), Seat(2), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        assert_eq!(run.previous_winner(), None);
        for hand in [1, 2, 3] {
            assert_eq!(run.has_distinct_repeated_cards_left_for_hand(hand), None);
            assert_eq!(
                run.validated_has_distinct_repeated_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
        }
    }

    #[test]
    fn validated_all_distinct_unique_cards_left_for_hand_names_genuine_answers_and_refuses_the_rest()
     {
        let standard = HandResult {
            finish_order: vec![Seat(3), Seat(1), Seat(4), Seat(2)],
            cards_left: [0, 4, 0, 0],
        };
        let pair = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [5, 0, 5, 3],
        };
        let all_unique = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [4, 0, 5, 3],
        };
        let triple = HandResult {
            finish_order: vec![Seat(2), Seat(1), Seat(3), Seat(4)],
            cards_left: [5, 0, 5, 5],
        };
        let bogus = HandResult {
            finish_order: vec![Seat(1), Seat(1), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        let run_with = |results: Vec<HandResult>, hand_number: u32| BigTwoRun {
            results,
            hand_number,
            three_diamonds_every_hand: false,
            stop_on_first_out: false,
            folded_hands: Vec::new(),
            restored_prefix: None,
        };
        for hand in [0, 1, u32::MAX] {
            assert_eq!(
                BigTwoRun::new().all_distinct_unique_cards_left_for_hand(hand),
                None
            );
            assert_eq!(
                BigTwoRun::new().validated_all_distinct_unique_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        let mixed = run_with(vec![standard, pair, all_unique, triple], 5);
        // Distinct-unique / distinct counts: standard 1/2,
        // pair 2/3, all-unique 4/4, triple 1/2 — so only
        // the all-unique stop-on-first-out hand answers
        // true.
        for (hand, distinct_unique, distinct, answer) in [
            (1u32, 1u8, 2u8, false),
            (2, 2, 3, false),
            (3, 4, 4, true),
            (4, 1, 2, false),
        ] {
            assert_eq!(
                mixed.validated_distinct_unique_cards_left_for_hand(hand),
                Some(Some(distinct_unique)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_distinct_cards_left_for_hand(hand),
                Some(Some(distinct)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_all_unique_cards_left_for_hand(hand),
                Some(Some(answer)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_has_distinct_repeated_cards_left_for_hand(hand),
                Some(Some(!answer)),
                "hand {hand}"
            );
            for counts in [
                mixed
                    .validated_cards_left_by_seat_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded counts"),
                mixed
                    .validated_cards_left_by_position_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded counts"),
            ] {
                assert_eq!(
                    counts.iter().all(|count| counts
                        .iter()
                        .filter(|other| *other == count)
                        .count()
                        == 1),
                    answer,
                    "hand {hand}"
                );
            }
            assert_eq!(
                mixed.validated_all_distinct_unique_cards_left_for_hand(hand),
                Some(Some(answer)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_all_distinct_unique_cards_left_for_hand(hand),
                Some(mixed.all_distinct_unique_cards_left_for_hand(hand)),
                "hand {hand}"
            );
        }
        for hand in [0, 5, u32::MAX] {
            assert_eq!(
                mixed.all_distinct_unique_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_all_distinct_unique_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        for results in [
            vec![mixed.results[0].clone(), bogus.clone()],
            vec![bogus, mixed.results[1].clone()],
        ] {
            let with_bogus = run_with(results, 3);
            for hand in [0, 1, 2, 3] {
                assert_eq!(
                    with_bogus.all_distinct_unique_cards_left_for_hand(hand),
                    None
                );
                assert_eq!(
                    with_bogus.validated_all_distinct_unique_cards_left_for_hand(hand),
                    None,
                    "hand {hand}"
                );
            }
        }
        for hand_number in [0, 1, 2, 3, 4, 6, u32::MAX] {
            let inconsistent = run_with(mixed.results.clone(), hand_number);
            for hand in [1, 2, 3, 4] {
                assert_eq!(
                    inconsistent.all_distinct_unique_cards_left_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
                assert_eq!(
                    inconsistent.validated_all_distinct_unique_cards_left_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
            }
        }
    }

    #[test]
    fn validated_all_distinct_unique_cards_left_for_hand_counts_folded_hands_until_the_record_is_replaced()
     {
        let mut entropy = DeterministicEntropy::new(21);
        let mut run = BigTwoRun::new();
        assert_eq!(
            run.validated_all_distinct_unique_cards_left_for_hand(1),
            Some(None)
        );
        for completed in 1..=2u32 {
            let dealt = run.start_hand(&mut entropy).expect("next hand");
            let (state, cards) = play_hand(&dealt.transition.state, &dealt.transition.cards);
            run.finish_hand(&state, &cards).expect("fold the hand");
            for hand in 1..=completed {
                // A fresh run uses the standard ending, where
                // the seats that went out tie on 0.
                assert_eq!(
                    run.validated_all_distinct_unique_cards_left_for_hand(hand),
                    Some(Some(false)),
                    "hand {hand}"
                );
                assert_eq!(
                    run.validated_all_distinct_unique_cards_left_for_hand(hand),
                    Some(run.all_distinct_unique_cards_left_for_hand(hand)),
                    "hand {hand}"
                );
            }
            assert_eq!(
                run.validated_all_distinct_unique_cards_left_for_hand(completed + 1),
                Some(None)
            );
        }
        run.results[0] = HandResult {
            finish_order: vec![Seat(1), Seat(2), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        assert_eq!(run.previous_winner(), None);
        for hand in [1, 2, 3] {
            assert_eq!(run.all_distinct_unique_cards_left_for_hand(hand), None);
            assert_eq!(
                run.validated_all_distinct_unique_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
        }
    }

    #[test]
    fn validated_all_distinct_repeated_cards_left_for_hand_names_genuine_answers_and_refuses_the_rest()
     {
        let standard = HandResult {
            finish_order: vec![Seat(3), Seat(1), Seat(4), Seat(2)],
            cards_left: [0, 4, 0, 0],
        };
        let pair = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [5, 0, 5, 3],
        };
        let all_unique = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [4, 0, 5, 3],
        };
        let triple = HandResult {
            finish_order: vec![Seat(2), Seat(1), Seat(3), Seat(4)],
            cards_left: [5, 0, 5, 5],
        };
        let bogus = HandResult {
            finish_order: vec![Seat(1), Seat(1), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        let run_with = |results: Vec<HandResult>, hand_number: u32| BigTwoRun {
            results,
            hand_number,
            three_diamonds_every_hand: false,
            stop_on_first_out: false,
            folded_hands: Vec::new(),
            restored_prefix: None,
        };
        for hand in [0, 1, u32::MAX] {
            assert_eq!(
                BigTwoRun::new().all_distinct_repeated_cards_left_for_hand(hand),
                None
            );
            assert_eq!(
                BigTwoRun::new().validated_all_distinct_repeated_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        let mixed = run_with(vec![standard, pair, all_unique, triple], 5);
        // Distinct-repeated / distinct counts: standard
        // 1/2, pair 1/3, all-unique 0/4, triple 1/2 — a
        // genuine hand always carries a distinct unique
        // count under either ending, so every answer is
        // false.
        for (hand, distinct_repeated, distinct, answer) in [
            (1u32, 1u8, 2u8, false),
            (2, 1, 3, false),
            (3, 0, 4, false),
            (4, 1, 2, false),
        ] {
            assert_eq!(
                mixed.validated_distinct_repeated_cards_left_for_hand(hand),
                Some(Some(distinct_repeated)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_distinct_cards_left_for_hand(hand),
                Some(Some(distinct)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_all_tied_cards_left_for_hand(hand),
                Some(Some(answer)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_has_distinct_unique_cards_left_for_hand(hand),
                Some(Some(!answer)),
                "hand {hand}"
            );
            for counts in [
                mixed
                    .validated_cards_left_by_seat_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded counts"),
                mixed
                    .validated_cards_left_by_position_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded counts"),
            ] {
                assert_eq!(
                    counts.iter().all(|count| counts
                        .iter()
                        .filter(|other| *other == count)
                        .count()
                        > 1),
                    answer,
                    "hand {hand}"
                );
            }
            assert_eq!(
                mixed.validated_all_distinct_repeated_cards_left_for_hand(hand),
                Some(Some(answer)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_all_distinct_repeated_cards_left_for_hand(hand),
                Some(mixed.all_distinct_repeated_cards_left_for_hand(hand)),
                "hand {hand}"
            );
        }
        for hand in [0, 5, u32::MAX] {
            assert_eq!(
                mixed.all_distinct_repeated_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_all_distinct_repeated_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        for results in [
            vec![mixed.results[0].clone(), bogus.clone()],
            vec![bogus, mixed.results[1].clone()],
        ] {
            let with_bogus = run_with(results, 3);
            for hand in [0, 1, 2, 3] {
                assert_eq!(
                    with_bogus.all_distinct_repeated_cards_left_for_hand(hand),
                    None
                );
                assert_eq!(
                    with_bogus.validated_all_distinct_repeated_cards_left_for_hand(hand),
                    None,
                    "hand {hand}"
                );
            }
        }
        for hand_number in [0, 1, 2, 3, 4, 6, u32::MAX] {
            let inconsistent = run_with(mixed.results.clone(), hand_number);
            for hand in [1, 2, 3, 4] {
                assert_eq!(
                    inconsistent.all_distinct_repeated_cards_left_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
                assert_eq!(
                    inconsistent.validated_all_distinct_repeated_cards_left_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
            }
        }
    }

    #[test]
    fn validated_all_distinct_repeated_cards_left_for_hand_counts_folded_hands_until_the_record_is_replaced()
     {
        let mut entropy = DeterministicEntropy::new(21);
        let mut run = BigTwoRun::new();
        assert_eq!(
            run.validated_all_distinct_repeated_cards_left_for_hand(1),
            Some(None)
        );
        for completed in 1..=2u32 {
            let dealt = run.start_hand(&mut entropy).expect("next hand");
            let (state, cards) = play_hand(&dealt.transition.state, &dealt.transition.cards);
            run.finish_hand(&state, &cards).expect("fold the hand");
            for hand in 1..=completed {
                // A fresh run uses the standard ending, where
                // only the last seat still holds cards while
                // the rest tie on 0.
                assert_eq!(
                    run.validated_all_distinct_repeated_cards_left_for_hand(hand),
                    Some(Some(false)),
                    "hand {hand}"
                );
                assert_eq!(
                    run.validated_all_distinct_repeated_cards_left_for_hand(hand),
                    Some(run.all_distinct_repeated_cards_left_for_hand(hand)),
                    "hand {hand}"
                );
            }
            assert_eq!(
                run.validated_all_distinct_repeated_cards_left_for_hand(completed + 1),
                Some(None)
            );
        }
        run.results[0] = HandResult {
            finish_order: vec![Seat(1), Seat(2), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        assert_eq!(run.previous_winner(), None);
        for hand in [1, 2, 3] {
            assert_eq!(run.all_distinct_repeated_cards_left_for_hand(hand), None);
            assert_eq!(
                run.validated_all_distinct_repeated_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
        }
    }

    #[test]
    fn validated_has_mixed_distinct_cards_left_for_hand_names_genuine_answers_and_refuses_the_rest()
    {
        let standard = HandResult {
            finish_order: vec![Seat(3), Seat(1), Seat(4), Seat(2)],
            cards_left: [0, 4, 0, 0],
        };
        let pair = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [5, 0, 5, 3],
        };
        let all_unique = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [4, 0, 5, 3],
        };
        let triple = HandResult {
            finish_order: vec![Seat(2), Seat(1), Seat(3), Seat(4)],
            cards_left: [5, 0, 5, 5],
        };
        let bogus = HandResult {
            finish_order: vec![Seat(1), Seat(1), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        let run_with = |results: Vec<HandResult>, hand_number: u32| BigTwoRun {
            results,
            hand_number,
            three_diamonds_every_hand: false,
            stop_on_first_out: false,
            folded_hands: Vec::new(),
            restored_prefix: None,
        };
        for hand in [0, 1, u32::MAX] {
            assert_eq!(
                BigTwoRun::new().has_mixed_distinct_cards_left_for_hand(hand),
                None
            );
            assert_eq!(
                BigTwoRun::new().validated_has_mixed_distinct_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        let mixed = run_with(vec![standard, pair, all_unique, triple], 5);
        // Distinct-unique / distinct-repeated counts:
        // standard 1/1, pair 2/1, all-unique 4/0, triple
        // 1/1 — mixed exactly when both counts are
        // nonzero.
        for (hand, distinct_unique, distinct_repeated, answer) in [
            (1u32, 1u8, 1u8, true),
            (2, 2, 1, true),
            (3, 4, 0, false),
            (4, 1, 1, true),
        ] {
            assert_eq!(
                mixed.validated_distinct_unique_cards_left_for_hand(hand),
                Some(Some(distinct_unique)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_distinct_repeated_cards_left_for_hand(hand),
                Some(Some(distinct_repeated)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_has_mixed_cards_left_for_hand(hand),
                Some(Some(answer)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_all_distinct_unique_cards_left_for_hand(hand),
                Some(Some(!answer && distinct_repeated == 0)),
                "hand {hand}"
            );
            for counts in [
                mixed
                    .validated_cards_left_by_seat_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded counts"),
                mixed
                    .validated_cards_left_by_position_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded counts"),
            ] {
                let has_unique = counts
                    .iter()
                    .any(|count| counts.iter().filter(|other| *other == count).count() == 1);
                let has_repeated = counts
                    .iter()
                    .any(|count| counts.iter().filter(|other| *other == count).count() > 1);
                assert_eq!(has_unique && has_repeated, answer, "hand {hand}");
            }
            assert_eq!(
                mixed.validated_has_mixed_distinct_cards_left_for_hand(hand),
                Some(Some(answer)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_has_mixed_distinct_cards_left_for_hand(hand),
                Some(mixed.has_mixed_distinct_cards_left_for_hand(hand)),
                "hand {hand}"
            );
        }
        for hand in [0, 5, u32::MAX] {
            assert_eq!(
                mixed.has_mixed_distinct_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_has_mixed_distinct_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        for results in [
            vec![mixed.results[0].clone(), bogus.clone()],
            vec![bogus, mixed.results[1].clone()],
        ] {
            let with_bogus = run_with(results, 3);
            for hand in [0, 1, 2, 3] {
                assert_eq!(
                    with_bogus.has_mixed_distinct_cards_left_for_hand(hand),
                    None
                );
                assert_eq!(
                    with_bogus.validated_has_mixed_distinct_cards_left_for_hand(hand),
                    None,
                    "hand {hand}"
                );
            }
        }
        for hand_number in [0, 1, 2, 3, 4, 6, u32::MAX] {
            let inconsistent = run_with(mixed.results.clone(), hand_number);
            for hand in [1, 2, 3, 4] {
                assert_eq!(
                    inconsistent.has_mixed_distinct_cards_left_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
                assert_eq!(
                    inconsistent.validated_has_mixed_distinct_cards_left_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
            }
        }
    }

    #[test]
    fn validated_has_mixed_distinct_cards_left_for_hand_counts_folded_hands_until_the_record_is_replaced()
     {
        let mut entropy = DeterministicEntropy::new(21);
        let mut run = BigTwoRun::new();
        assert_eq!(
            run.validated_has_mixed_distinct_cards_left_for_hand(1),
            Some(None)
        );
        for completed in 1..=2u32 {
            let dealt = run.start_hand(&mut entropy).expect("next hand");
            let (state, cards) = play_hand(&dealt.transition.state, &dealt.transition.cards);
            run.finish_hand(&state, &cards).expect("fold the hand");
            for hand in 1..=completed {
                // A fresh run uses the standard ending, where
                // only the last seat still holds cards while
                // the rest tie on 0, so distinct counts are
                // mixed unique and repeated.
                assert_eq!(
                    run.validated_has_mixed_distinct_cards_left_for_hand(hand),
                    Some(Some(true)),
                    "hand {hand}"
                );
                assert_eq!(
                    run.validated_has_mixed_distinct_cards_left_for_hand(hand),
                    Some(run.has_mixed_distinct_cards_left_for_hand(hand)),
                    "hand {hand}"
                );
            }
            assert_eq!(
                run.validated_has_mixed_distinct_cards_left_for_hand(completed + 1),
                Some(None)
            );
        }
        run.results[0] = HandResult {
            finish_order: vec![Seat(1), Seat(2), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        assert_eq!(run.previous_winner(), None);
        for hand in [1, 2, 3] {
            assert_eq!(run.has_mixed_distinct_cards_left_for_hand(hand), None);
            assert_eq!(
                run.validated_has_mixed_distinct_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
        }
    }

    #[test]
    fn validated_seats_with_distinct_repeated_cards_left_for_hand_names_genuine_counts_and_refuses_the_rest()
     {
        let standard = HandResult {
            finish_order: vec![Seat(3), Seat(1), Seat(4), Seat(2)],
            cards_left: [0, 4, 0, 0],
        };
        let pair = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [5, 0, 5, 3],
        };
        let all_unique = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [4, 0, 5, 3],
        };
        let triple = HandResult {
            finish_order: vec![Seat(2), Seat(1), Seat(3), Seat(4)],
            cards_left: [5, 0, 5, 5],
        };
        let bogus = HandResult {
            finish_order: vec![Seat(1), Seat(1), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        let run_with = |results: Vec<HandResult>, hand_number: u32| BigTwoRun {
            results,
            hand_number,
            three_diamonds_every_hand: false,
            stop_on_first_out: false,
            folded_hands: Vec::new(),
            restored_prefix: None,
        };
        for hand in [0, 1, u32::MAX] {
            assert_eq!(
                BigTwoRun::new().seats_with_distinct_repeated_cards_left_for_hand(hand),
                None
            );
            assert_eq!(
                BigTwoRun::new().validated_seats_with_distinct_repeated_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        let mixed = run_with(vec![standard, pair, all_unique, triple], 5);
        // Distinct-repeated values / seats holding one:
        // standard 1/3, pair 1/2, all-unique 0/0,
        // triple 1/3.
        for (hand, distinct_repeated, answer) in [(1u32, 1u8, 3u8), (2, 1, 2), (3, 0, 0), (4, 1, 3)]
        {
            assert_eq!(
                mixed.validated_distinct_repeated_cards_left_for_hand(hand),
                Some(Some(distinct_repeated)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_has_distinct_repeated_cards_left_for_hand(hand),
                Some(Some(answer > 0)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_seats_with_tied_cards_left_for_hand(hand),
                Some(Some(answer)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_seats_with_unique_cards_left_for_hand(hand),
                Some(Some(SEATS - answer)),
                "hand {hand}"
            );
            for counts in [
                mixed
                    .validated_cards_left_by_seat_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded counts"),
                mixed
                    .validated_cards_left_by_position_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded counts"),
            ] {
                let seats = counts
                    .iter()
                    .filter(|count| counts.iter().filter(|other| *other == *count).count() > 1)
                    .count();
                assert_eq!(seats, usize::from(answer), "hand {hand}");
            }
            assert_eq!(
                mixed.validated_seats_with_distinct_repeated_cards_left_for_hand(hand),
                Some(Some(answer)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_seats_with_distinct_repeated_cards_left_for_hand(hand),
                Some(mixed.seats_with_distinct_repeated_cards_left_for_hand(hand)),
                "hand {hand}"
            );
        }
        for hand in [0, 5, u32::MAX] {
            assert_eq!(
                mixed.seats_with_distinct_repeated_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_seats_with_distinct_repeated_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        for results in [
            vec![mixed.results[0].clone(), bogus.clone()],
            vec![bogus, mixed.results[1].clone()],
        ] {
            let with_bogus = run_with(results, 3);
            for hand in [0, 1, 2, 3] {
                assert_eq!(
                    with_bogus.seats_with_distinct_repeated_cards_left_for_hand(hand),
                    None
                );
                assert_eq!(
                    with_bogus.validated_seats_with_distinct_repeated_cards_left_for_hand(hand),
                    None,
                    "hand {hand}"
                );
            }
        }
        for hand_number in [0, 1, 2, 3, 4, 6, u32::MAX] {
            let inconsistent = run_with(mixed.results.clone(), hand_number);
            for hand in [1, 2, 3, 4] {
                assert_eq!(
                    inconsistent.seats_with_distinct_repeated_cards_left_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
                assert_eq!(
                    inconsistent.validated_seats_with_distinct_repeated_cards_left_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
            }
        }
    }

    #[test]
    fn validated_seats_with_distinct_repeated_cards_left_for_hand_counts_folded_hands_until_the_record_is_replaced()
     {
        let mut entropy = DeterministicEntropy::new(21);
        let mut run = BigTwoRun::new();
        assert_eq!(
            run.validated_seats_with_distinct_repeated_cards_left_for_hand(1),
            Some(None)
        );
        for completed in 1..=2u32 {
            let dealt = run.start_hand(&mut entropy).expect("next hand");
            let (state, cards) = play_hand(&dealt.transition.state, &dealt.transition.cards);
            run.finish_hand(&state, &cards).expect("fold the hand");
            for hand in 1..=completed {
                // A fresh run uses the standard ending, where
                // the seats that went out tie on the winner's
                // 0 while only the last seat still holds
                // cards, so SEATS - 1 seats hold the one
                // distinct repeated count.
                assert_eq!(
                    run.validated_seats_with_distinct_repeated_cards_left_for_hand(hand),
                    Some(Some(SEATS - 1)),
                    "hand {hand}"
                );
                assert_eq!(
                    run.validated_seats_with_distinct_repeated_cards_left_for_hand(hand),
                    Some(run.seats_with_distinct_repeated_cards_left_for_hand(hand)),
                    "hand {hand}"
                );
            }
            assert_eq!(
                run.validated_seats_with_distinct_repeated_cards_left_for_hand(completed + 1),
                Some(None)
            );
        }
        run.results[0] = HandResult {
            finish_order: vec![Seat(1), Seat(2), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        assert_eq!(run.previous_winner(), None);
        for hand in [1, 2, 3] {
            assert_eq!(
                run.seats_with_distinct_repeated_cards_left_for_hand(hand),
                None
            );
            assert_eq!(
                run.validated_seats_with_distinct_repeated_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
        }
    }

    #[test]
    fn validated_seats_with_distinct_unique_cards_left_for_hand_names_genuine_counts_and_refuses_the_rest()
     {
        let standard = HandResult {
            finish_order: vec![Seat(3), Seat(1), Seat(4), Seat(2)],
            cards_left: [0, 4, 0, 0],
        };
        let pair = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [5, 0, 5, 3],
        };
        let all_unique = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [4, 0, 5, 3],
        };
        let triple = HandResult {
            finish_order: vec![Seat(2), Seat(1), Seat(3), Seat(4)],
            cards_left: [5, 0, 5, 5],
        };
        let bogus = HandResult {
            finish_order: vec![Seat(1), Seat(1), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        let run_with = |results: Vec<HandResult>, hand_number: u32| BigTwoRun {
            results,
            hand_number,
            three_diamonds_every_hand: false,
            stop_on_first_out: false,
            folded_hands: Vec::new(),
            restored_prefix: None,
        };
        for hand in [0, 1, u32::MAX] {
            assert_eq!(
                BigTwoRun::new().seats_with_distinct_unique_cards_left_for_hand(hand),
                None
            );
            assert_eq!(
                BigTwoRun::new().validated_seats_with_distinct_unique_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        let mixed = run_with(vec![standard, pair, all_unique, triple], 5);
        // Distinct-unique values / seats holding one:
        // standard 1/1, pair 2/2, all-unique 4/4,
        // triple 1/1.
        for (hand, distinct_unique, answer) in [(1u32, 1u8, 1u8), (2, 2, 2), (3, 4, 4), (4, 1, 1)] {
            assert_eq!(
                mixed.validated_distinct_unique_cards_left_for_hand(hand),
                Some(Some(distinct_unique)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_has_distinct_unique_cards_left_for_hand(hand),
                Some(Some(answer > 0)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_seats_with_unique_cards_left_for_hand(hand),
                Some(Some(answer)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_seats_with_distinct_repeated_cards_left_for_hand(hand),
                Some(Some(SEATS - answer)),
                "hand {hand}"
            );
            for counts in [
                mixed
                    .validated_cards_left_by_seat_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded counts"),
                mixed
                    .validated_cards_left_by_position_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded counts"),
            ] {
                let seats = counts
                    .iter()
                    .filter(|count| counts.iter().filter(|other| *other == *count).count() == 1)
                    .count();
                assert_eq!(seats, usize::from(answer), "hand {hand}");
            }
            assert_eq!(
                mixed.validated_seats_with_distinct_unique_cards_left_for_hand(hand),
                Some(Some(answer)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_seats_with_distinct_unique_cards_left_for_hand(hand),
                Some(mixed.seats_with_distinct_unique_cards_left_for_hand(hand)),
                "hand {hand}"
            );
        }
        for hand in [0, 5, u32::MAX] {
            assert_eq!(
                mixed.seats_with_distinct_unique_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_seats_with_distinct_unique_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        for results in [
            vec![mixed.results[0].clone(), bogus.clone()],
            vec![bogus, mixed.results[1].clone()],
        ] {
            let with_bogus = run_with(results, 3);
            for hand in [0, 1, 2, 3] {
                assert_eq!(
                    with_bogus.seats_with_distinct_unique_cards_left_for_hand(hand),
                    None
                );
                assert_eq!(
                    with_bogus.validated_seats_with_distinct_unique_cards_left_for_hand(hand),
                    None,
                    "hand {hand}"
                );
            }
        }
        for hand_number in [0, 1, 2, 3, 4, 6, u32::MAX] {
            let inconsistent = run_with(mixed.results.clone(), hand_number);
            for hand in [1, 2, 3, 4] {
                assert_eq!(
                    inconsistent.seats_with_distinct_unique_cards_left_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
                assert_eq!(
                    inconsistent.validated_seats_with_distinct_unique_cards_left_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
            }
        }
    }

    #[test]
    fn validated_seats_with_distinct_unique_cards_left_for_hand_counts_folded_hands_until_the_record_is_replaced()
     {
        let mut entropy = DeterministicEntropy::new(21);
        let mut run = BigTwoRun::new();
        assert_eq!(
            run.validated_seats_with_distinct_unique_cards_left_for_hand(1),
            Some(None)
        );
        for completed in 1..=2u32 {
            let dealt = run.start_hand(&mut entropy).expect("next hand");
            let (state, cards) = play_hand(&dealt.transition.state, &dealt.transition.cards);
            run.finish_hand(&state, &cards).expect("fold the hand");
            for hand in 1..=completed {
                // A fresh run uses the standard ending, where
                // the seats that went out tie on the winner's
                // 0 while only the last seat still holds
                // cards, so 1 seat holds the one distinct
                // unique count.
                assert_eq!(
                    run.validated_seats_with_distinct_unique_cards_left_for_hand(hand),
                    Some(Some(1)),
                    "hand {hand}"
                );
                assert_eq!(
                    run.validated_seats_with_distinct_unique_cards_left_for_hand(hand),
                    Some(run.seats_with_distinct_unique_cards_left_for_hand(hand)),
                    "hand {hand}"
                );
            }
            assert_eq!(
                run.validated_seats_with_distinct_unique_cards_left_for_hand(completed + 1),
                Some(None)
            );
        }
        run.results[0] = HandResult {
            finish_order: vec![Seat(1), Seat(2), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        assert_eq!(run.previous_winner(), None);
        for hand in [1, 2, 3] {
            assert_eq!(
                run.seats_with_distinct_unique_cards_left_for_hand(hand),
                None
            );
            assert_eq!(
                run.validated_seats_with_distinct_unique_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
        }
    }

    #[test]
    fn validated_all_seats_with_distinct_unique_cards_left_for_hand_names_genuine_answers_and_refuses_the_rest()
     {
        let standard = HandResult {
            finish_order: vec![Seat(3), Seat(1), Seat(4), Seat(2)],
            cards_left: [0, 4, 0, 0],
        };
        let pair = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [5, 0, 5, 3],
        };
        let all_unique = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [4, 0, 5, 3],
        };
        let triple = HandResult {
            finish_order: vec![Seat(2), Seat(1), Seat(3), Seat(4)],
            cards_left: [5, 0, 5, 5],
        };
        let bogus = HandResult {
            finish_order: vec![Seat(1), Seat(1), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        let run_with = |results: Vec<HandResult>, hand_number: u32| BigTwoRun {
            results,
            hand_number,
            three_diamonds_every_hand: false,
            stop_on_first_out: false,
            folded_hands: Vec::new(),
            restored_prefix: None,
        };
        for hand in [0, 1, u32::MAX] {
            assert_eq!(
                BigTwoRun::new().all_seats_with_distinct_unique_cards_left_for_hand(hand),
                None
            );
            assert_eq!(
                BigTwoRun::new().validated_all_seats_with_distinct_unique_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        let mixed = run_with(vec![standard, pair, all_unique, triple], 5);
        // Seats holding a distinct unique count / every
        // seat does: standard 1/false, pair 2/false,
        // all-unique 4/true, triple 1/false.
        for (hand, seats, answer) in [
            (1u32, 1u8, false),
            (2, 2, false),
            (3, 4, true),
            (4, 1, false),
        ] {
            assert_eq!(
                mixed.validated_seats_with_distinct_unique_cards_left_for_hand(hand),
                Some(Some(seats)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_all_distinct_unique_cards_left_for_hand(hand),
                Some(Some(answer)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_all_unique_cards_left_for_hand(hand),
                Some(Some(answer)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_seats_with_distinct_repeated_cards_left_for_hand(hand),
                Some(Some(SEATS - seats)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_has_distinct_repeated_cards_left_for_hand(hand),
                Some(Some(!answer)),
                "hand {hand}"
            );
            for counts in [
                mixed
                    .validated_cards_left_by_seat_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded counts"),
                mixed
                    .validated_cards_left_by_position_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded counts"),
            ] {
                let every_seat_unique = counts
                    .iter()
                    .all(|count| counts.iter().filter(|other| **other == *count).count() == 1);
                assert_eq!(every_seat_unique, answer, "hand {hand}");
            }
            assert_eq!(
                mixed.validated_all_seats_with_distinct_unique_cards_left_for_hand(hand),
                Some(Some(answer)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_all_seats_with_distinct_unique_cards_left_for_hand(hand),
                Some(mixed.all_seats_with_distinct_unique_cards_left_for_hand(hand)),
                "hand {hand}"
            );
        }
        for hand in [0, 5, u32::MAX] {
            assert_eq!(
                mixed.all_seats_with_distinct_unique_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_all_seats_with_distinct_unique_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        for results in [
            vec![mixed.results[0].clone(), bogus.clone()],
            vec![bogus, mixed.results[1].clone()],
        ] {
            let with_bogus = run_with(results, 3);
            for hand in [0, 1, 2, 3] {
                assert_eq!(
                    with_bogus.all_seats_with_distinct_unique_cards_left_for_hand(hand),
                    None
                );
                assert_eq!(
                    with_bogus.validated_all_seats_with_distinct_unique_cards_left_for_hand(hand),
                    None,
                    "hand {hand}"
                );
            }
        }
        for hand_number in [0, 1, 2, 3, 4, 6, u32::MAX] {
            let inconsistent = run_with(mixed.results.clone(), hand_number);
            for hand in [1, 2, 3, 4] {
                assert_eq!(
                    inconsistent.all_seats_with_distinct_unique_cards_left_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
                assert_eq!(
                    inconsistent.validated_all_seats_with_distinct_unique_cards_left_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
            }
        }
    }

    #[test]
    fn validated_all_seats_with_distinct_unique_cards_left_for_hand_counts_folded_hands_until_the_record_is_replaced()
     {
        let mut entropy = DeterministicEntropy::new(21);
        let mut run = BigTwoRun::new();
        assert_eq!(
            run.validated_all_seats_with_distinct_unique_cards_left_for_hand(1),
            Some(None)
        );
        for completed in 1..=2u32 {
            let dealt = run.start_hand(&mut entropy).expect("next hand");
            let (state, cards) = play_hand(&dealt.transition.state, &dealt.transition.cards);
            run.finish_hand(&state, &cards).expect("fold the hand");
            for hand in 1..=completed {
                // A fresh run uses the standard ending, where
                // the seats that went out tie on the winner's
                // 0 while only the last seat still holds
                // cards, so not every seat holds a distinct
                // unique count.
                assert_eq!(
                    run.validated_all_seats_with_distinct_unique_cards_left_for_hand(hand),
                    Some(Some(false)),
                    "hand {hand}"
                );
                assert_eq!(
                    run.validated_all_seats_with_distinct_unique_cards_left_for_hand(hand),
                    Some(run.all_seats_with_distinct_unique_cards_left_for_hand(hand)),
                    "hand {hand}"
                );
            }
            assert_eq!(
                run.validated_all_seats_with_distinct_unique_cards_left_for_hand(completed + 1),
                Some(None)
            );
        }
        run.results[0] = HandResult {
            finish_order: vec![Seat(1), Seat(2), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        assert_eq!(run.previous_winner(), None);
        for hand in [1, 2, 3] {
            assert_eq!(
                run.all_seats_with_distinct_unique_cards_left_for_hand(hand),
                None
            );
            assert_eq!(
                run.validated_all_seats_with_distinct_unique_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
        }
    }

    #[test]
    fn validated_all_seats_with_distinct_repeated_cards_left_for_hand_names_genuine_answers_and_refuses_the_rest()
     {
        let standard = HandResult {
            finish_order: vec![Seat(3), Seat(1), Seat(4), Seat(2)],
            cards_left: [0, 4, 0, 0],
        };
        let pair = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [5, 0, 5, 3],
        };
        let all_unique = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [4, 0, 5, 3],
        };
        let triple = HandResult {
            finish_order: vec![Seat(2), Seat(1), Seat(3), Seat(4)],
            cards_left: [5, 0, 5, 5],
        };
        let bogus = HandResult {
            finish_order: vec![Seat(1), Seat(1), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        let run_with = |results: Vec<HandResult>, hand_number: u32| BigTwoRun {
            results,
            hand_number,
            three_diamonds_every_hand: false,
            stop_on_first_out: false,
            folded_hands: Vec::new(),
            restored_prefix: None,
        };
        for hand in [0, 1, u32::MAX] {
            assert_eq!(
                BigTwoRun::new().all_seats_with_distinct_repeated_cards_left_for_hand(hand),
                None
            );
            assert_eq!(
                BigTwoRun::new()
                    .validated_all_seats_with_distinct_repeated_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        let mixed = run_with(vec![standard, pair, all_unique, triple], 5);
        // Seats holding a distinct repeated count / every
        // seat does: standard 3/false, pair 2/false,
        // all-unique 0/false, triple 3/false. A genuine
        // hand never reports true: one seat's count is
        // always a distinct unique count.
        for (hand, seats, answer) in [
            (1u32, 3u8, false),
            (2, 2, false),
            (3, 0, false),
            (4, 3, false),
        ] {
            assert_eq!(
                mixed.validated_seats_with_distinct_repeated_cards_left_for_hand(hand),
                Some(Some(seats)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_all_distinct_repeated_cards_left_for_hand(hand),
                Some(Some(answer)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_all_tied_cards_left_for_hand(hand),
                Some(Some(answer)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_seats_with_distinct_unique_cards_left_for_hand(hand),
                Some(Some(SEATS - seats)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_has_distinct_unique_cards_left_for_hand(hand),
                Some(Some(!answer)),
                "hand {hand}"
            );
            for counts in [
                mixed
                    .validated_cards_left_by_seat_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded counts"),
                mixed
                    .validated_cards_left_by_position_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded counts"),
            ] {
                let every_seat_repeated = counts
                    .iter()
                    .all(|count| counts.iter().filter(|other| **other == *count).count() >= 2);
                assert_eq!(every_seat_repeated, answer, "hand {hand}");
            }
            assert_eq!(
                mixed.validated_all_seats_with_distinct_repeated_cards_left_for_hand(hand),
                Some(Some(answer)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_all_seats_with_distinct_repeated_cards_left_for_hand(hand),
                Some(mixed.all_seats_with_distinct_repeated_cards_left_for_hand(hand)),
                "hand {hand}"
            );
        }
        for hand in [0, 5, u32::MAX] {
            assert_eq!(
                mixed.all_seats_with_distinct_repeated_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_all_seats_with_distinct_repeated_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        for results in [
            vec![mixed.results[0].clone(), bogus.clone()],
            vec![bogus, mixed.results[1].clone()],
        ] {
            let with_bogus = run_with(results, 3);
            for hand in [0, 1, 2, 3] {
                assert_eq!(
                    with_bogus.all_seats_with_distinct_repeated_cards_left_for_hand(hand),
                    None
                );
                assert_eq!(
                    with_bogus.validated_all_seats_with_distinct_repeated_cards_left_for_hand(hand),
                    None,
                    "hand {hand}"
                );
            }
        }
        for hand_number in [0, 1, 2, 3, 4, 6, u32::MAX] {
            let inconsistent = run_with(mixed.results.clone(), hand_number);
            for hand in [1, 2, 3, 4] {
                assert_eq!(
                    inconsistent.all_seats_with_distinct_repeated_cards_left_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
                assert_eq!(
                    inconsistent
                        .validated_all_seats_with_distinct_repeated_cards_left_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
            }
        }
    }

    #[test]
    fn validated_all_seats_with_distinct_repeated_cards_left_for_hand_counts_folded_hands_until_the_record_is_replaced()
     {
        let mut entropy = DeterministicEntropy::new(21);
        let mut run = BigTwoRun::new();
        assert_eq!(
            run.validated_all_seats_with_distinct_repeated_cards_left_for_hand(1),
            Some(None)
        );
        for completed in 1..=2u32 {
            let dealt = run.start_hand(&mut entropy).expect("next hand");
            let (state, cards) = play_hand(&dealt.transition.state, &dealt.transition.cards);
            run.finish_hand(&state, &cards).expect("fold the hand");
            for hand in 1..=completed {
                // A fresh run uses the standard ending, where
                // the seats that went out tie on the winner's
                // 0 while only the last seat still holds
                // cards, so that seat's count is a distinct
                // unique count and not every seat holds a
                // distinct repeated count.
                assert_eq!(
                    run.validated_all_seats_with_distinct_repeated_cards_left_for_hand(hand),
                    Some(Some(false)),
                    "hand {hand}"
                );
                assert_eq!(
                    run.validated_all_seats_with_distinct_repeated_cards_left_for_hand(hand),
                    Some(run.all_seats_with_distinct_repeated_cards_left_for_hand(hand)),
                    "hand {hand}"
                );
            }
            assert_eq!(
                run.validated_all_seats_with_distinct_repeated_cards_left_for_hand(completed + 1),
                Some(None)
            );
        }
        run.results[0] = HandResult {
            finish_order: vec![Seat(1), Seat(2), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        assert_eq!(run.previous_winner(), None);
        for hand in [1, 2, 3] {
            assert_eq!(
                run.all_seats_with_distinct_repeated_cards_left_for_hand(hand),
                None
            );
            assert_eq!(
                run.validated_all_seats_with_distinct_repeated_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
        }
    }

    #[test]
    fn validated_has_mixed_seats_with_distinct_cards_left_for_hand_names_genuine_answers_and_refuses_the_rest()
     {
        let standard = HandResult {
            finish_order: vec![Seat(3), Seat(1), Seat(4), Seat(2)],
            cards_left: [0, 4, 0, 0],
        };
        let pair = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [5, 0, 5, 3],
        };
        let all_unique = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [4, 0, 5, 3],
        };
        let triple = HandResult {
            finish_order: vec![Seat(2), Seat(1), Seat(3), Seat(4)],
            cards_left: [5, 0, 5, 5],
        };
        let bogus = HandResult {
            finish_order: vec![Seat(1), Seat(1), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        let run_with = |results: Vec<HandResult>, hand_number: u32| BigTwoRun {
            results,
            hand_number,
            three_diamonds_every_hand: false,
            stop_on_first_out: false,
            folded_hands: Vec::new(),
            restored_prefix: None,
        };
        for hand in [0, 1, u32::MAX] {
            assert_eq!(
                BigTwoRun::new().has_mixed_seats_with_distinct_cards_left_for_hand(hand),
                None
            );
            assert_eq!(
                BigTwoRun::new().validated_has_mixed_seats_with_distinct_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        let mixed = run_with(vec![standard, pair, all_unique, triple], 5);
        // Seats holding a distinct unique count / a
        // distinct repeated count / mixed seats: standard
        // 1/3/true, pair 2/2/true, all-unique 4/0/false,
        // triple 1/3/true.
        for (hand, unique_seats, repeated_seats, answer) in [
            (1u32, 1u8, 3u8, true),
            (2, 2, 2, true),
            (3, 4, 0, false),
            (4, 1, 3, true),
        ] {
            assert_eq!(
                mixed.validated_seats_with_distinct_unique_cards_left_for_hand(hand),
                Some(Some(unique_seats)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_seats_with_distinct_repeated_cards_left_for_hand(hand),
                Some(Some(repeated_seats)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_has_mixed_distinct_cards_left_for_hand(hand),
                Some(Some(answer)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_has_mixed_cards_left_for_hand(hand),
                Some(Some(answer)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_all_seats_with_distinct_unique_cards_left_for_hand(hand),
                Some(Some(unique_seats == SEATS)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_all_seats_with_distinct_repeated_cards_left_for_hand(hand),
                Some(Some(repeated_seats == SEATS)),
                "hand {hand}"
            );
            for counts in [
                mixed
                    .validated_cards_left_by_seat_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded counts"),
                mixed
                    .validated_cards_left_by_position_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded counts"),
            ] {
                let mixed_seats = counts
                    .iter()
                    .any(|count| counts.iter().filter(|other| **other == *count).count() == 1)
                    && counts
                        .iter()
                        .any(|count| counts.iter().filter(|other| **other == *count).count() >= 2);
                assert_eq!(mixed_seats, answer, "hand {hand}");
            }
            assert_eq!(
                mixed.validated_has_mixed_seats_with_distinct_cards_left_for_hand(hand),
                Some(Some(answer)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_has_mixed_seats_with_distinct_cards_left_for_hand(hand),
                Some(mixed.has_mixed_seats_with_distinct_cards_left_for_hand(hand)),
                "hand {hand}"
            );
        }
        for hand in [0, 5, u32::MAX] {
            assert_eq!(
                mixed.has_mixed_seats_with_distinct_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_has_mixed_seats_with_distinct_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        for results in [
            vec![mixed.results[0].clone(), bogus.clone()],
            vec![bogus, mixed.results[1].clone()],
        ] {
            let with_bogus = run_with(results, 3);
            for hand in [0, 1, 2, 3] {
                assert_eq!(
                    with_bogus.has_mixed_seats_with_distinct_cards_left_for_hand(hand),
                    None
                );
                assert_eq!(
                    with_bogus.validated_has_mixed_seats_with_distinct_cards_left_for_hand(hand),
                    None,
                    "hand {hand}"
                );
            }
        }
        for hand_number in [0, 1, 2, 3, 4, 6, u32::MAX] {
            let inconsistent = run_with(mixed.results.clone(), hand_number);
            for hand in [1, 2, 3, 4] {
                assert_eq!(
                    inconsistent.has_mixed_seats_with_distinct_cards_left_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
                assert_eq!(
                    inconsistent.validated_has_mixed_seats_with_distinct_cards_left_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
            }
        }
    }

    #[test]
    fn validated_has_mixed_seats_with_distinct_cards_left_for_hand_counts_folded_hands_until_the_record_is_replaced()
     {
        let mut entropy = DeterministicEntropy::new(21);
        let mut run = BigTwoRun::new();
        assert_eq!(
            run.validated_has_mixed_seats_with_distinct_cards_left_for_hand(1),
            Some(None)
        );
        for completed in 1..=2u32 {
            let dealt = run.start_hand(&mut entropy).expect("next hand");
            let (state, cards) = play_hand(&dealt.transition.state, &dealt.transition.cards);
            run.finish_hand(&state, &cards).expect("fold the hand");
            for hand in 1..=completed {
                // A fresh run uses the standard ending, where
                // the seats that went out tie on the winner's
                // 0 while only the last seat still holds
                // cards, so some seat holds a distinct
                // unique count and some seat holds a
                // distinct repeated count.
                assert_eq!(
                    run.validated_has_mixed_seats_with_distinct_cards_left_for_hand(hand),
                    Some(Some(true)),
                    "hand {hand}"
                );
                assert_eq!(
                    run.validated_has_mixed_seats_with_distinct_cards_left_for_hand(hand),
                    Some(run.has_mixed_seats_with_distinct_cards_left_for_hand(hand)),
                    "hand {hand}"
                );
            }
            assert_eq!(
                run.validated_has_mixed_seats_with_distinct_cards_left_for_hand(completed + 1),
                Some(None)
            );
        }
        run.results[0] = HandResult {
            finish_order: vec![Seat(1), Seat(2), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        assert_eq!(run.previous_winner(), None);
        for hand in [1, 2, 3] {
            assert_eq!(
                run.has_mixed_seats_with_distinct_cards_left_for_hand(hand),
                None
            );
            assert_eq!(
                run.validated_has_mixed_seats_with_distinct_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
        }
    }

    #[test]
    fn validated_has_seats_with_distinct_unique_cards_left_for_hand_names_genuine_answers_and_refuses_the_rest()
     {
        let standard = HandResult {
            finish_order: vec![Seat(3), Seat(1), Seat(4), Seat(2)],
            cards_left: [0, 4, 0, 0],
        };
        let pair = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [5, 0, 5, 3],
        };
        let all_unique = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [4, 0, 5, 3],
        };
        let triple = HandResult {
            finish_order: vec![Seat(2), Seat(1), Seat(3), Seat(4)],
            cards_left: [5, 0, 5, 5],
        };
        let bogus = HandResult {
            finish_order: vec![Seat(1), Seat(1), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        let run_with = |results: Vec<HandResult>, hand_number: u32| BigTwoRun {
            results,
            hand_number,
            three_diamonds_every_hand: false,
            stop_on_first_out: false,
            folded_hands: Vec::new(),
            restored_prefix: None,
        };
        for hand in [0, 1, u32::MAX] {
            assert_eq!(
                BigTwoRun::new().has_seats_with_distinct_unique_cards_left_for_hand(hand),
                None
            );
            assert_eq!(
                BigTwoRun::new().validated_has_seats_with_distinct_unique_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        let mixed = run_with(vec![standard, pair, all_unique, triple], 5);
        // Seats holding a distinct unique count / some
        // such seat: standard 1/true, pair 2/true,
        // all-unique 4/true, triple 1/true.
        for (hand, unique_seats, answer) in
            [(1u32, 1u8, true), (2, 2, true), (3, 4, true), (4, 1, true)]
        {
            assert_eq!(
                mixed.validated_seats_with_distinct_unique_cards_left_for_hand(hand),
                Some(Some(unique_seats)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_has_distinct_unique_cards_left_for_hand(hand),
                Some(Some(answer)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_has_unique_cards_left_for_hand(hand),
                Some(Some(answer)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_all_seats_with_distinct_repeated_cards_left_for_hand(hand),
                Some(Some(!answer)),
                "hand {hand}"
            );
            for counts in [
                mixed
                    .validated_cards_left_by_seat_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded counts"),
                mixed
                    .validated_cards_left_by_position_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded counts"),
            ] {
                let has_unique_seat = counts
                    .iter()
                    .any(|count| counts.iter().filter(|other| **other == *count).count() == 1);
                assert_eq!(has_unique_seat, answer, "hand {hand}");
            }
            assert_eq!(
                mixed.validated_has_seats_with_distinct_unique_cards_left_for_hand(hand),
                Some(Some(answer)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_has_seats_with_distinct_unique_cards_left_for_hand(hand),
                Some(mixed.has_seats_with_distinct_unique_cards_left_for_hand(hand)),
                "hand {hand}"
            );
        }
        for hand in [0, 5, u32::MAX] {
            assert_eq!(
                mixed.has_seats_with_distinct_unique_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_has_seats_with_distinct_unique_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        for results in [
            vec![mixed.results[0].clone(), bogus.clone()],
            vec![bogus, mixed.results[1].clone()],
        ] {
            let with_bogus = run_with(results, 3);
            for hand in [0, 1, 2, 3] {
                assert_eq!(
                    with_bogus.has_seats_with_distinct_unique_cards_left_for_hand(hand),
                    None
                );
                assert_eq!(
                    with_bogus.validated_has_seats_with_distinct_unique_cards_left_for_hand(hand),
                    None,
                    "hand {hand}"
                );
            }
        }
        for hand_number in [0, 1, 2, 3, 4, 6, u32::MAX] {
            let inconsistent = run_with(mixed.results.clone(), hand_number);
            for hand in [1, 2, 3, 4] {
                assert_eq!(
                    inconsistent.has_seats_with_distinct_unique_cards_left_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
                assert_eq!(
                    inconsistent.validated_has_seats_with_distinct_unique_cards_left_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
            }
        }
    }

    #[test]
    fn validated_has_seats_with_distinct_unique_cards_left_for_hand_counts_folded_hands_until_the_record_is_replaced()
     {
        let mut entropy = DeterministicEntropy::new(21);
        let mut run = BigTwoRun::new();
        assert_eq!(
            run.validated_has_seats_with_distinct_unique_cards_left_for_hand(1),
            Some(None)
        );
        for completed in 1..=2u32 {
            let dealt = run.start_hand(&mut entropy).expect("next hand");
            let (state, cards) = play_hand(&dealt.transition.state, &dealt.transition.cards);
            run.finish_hand(&state, &cards).expect("fold the hand");
            for hand in 1..=completed {
                // A fresh run uses the standard ending, where
                // only the last seat still holds cards while
                // the seats that went out tie on the winner's
                // 0, so some seat holds a distinct unique
                // count.
                assert_eq!(
                    run.validated_has_seats_with_distinct_unique_cards_left_for_hand(hand),
                    Some(Some(true)),
                    "hand {hand}"
                );
                assert_eq!(
                    run.validated_has_seats_with_distinct_unique_cards_left_for_hand(hand),
                    Some(run.has_seats_with_distinct_unique_cards_left_for_hand(hand)),
                    "hand {hand}"
                );
            }
            assert_eq!(
                run.validated_has_seats_with_distinct_unique_cards_left_for_hand(completed + 1),
                Some(None)
            );
        }
        run.results[0] = HandResult {
            finish_order: vec![Seat(1), Seat(2), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        assert_eq!(run.previous_winner(), None);
        for hand in [1, 2, 3] {
            assert_eq!(
                run.has_seats_with_distinct_unique_cards_left_for_hand(hand),
                None
            );
            assert_eq!(
                run.validated_has_seats_with_distinct_unique_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
        }
    }

    #[test]
    fn validated_has_seats_with_distinct_repeated_cards_left_for_hand_names_genuine_answers_and_refuses_the_rest()
     {
        let standard = HandResult {
            finish_order: vec![Seat(3), Seat(1), Seat(4), Seat(2)],
            cards_left: [0, 4, 0, 0],
        };
        let pair = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [5, 0, 5, 3],
        };
        let all_unique = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [4, 0, 5, 3],
        };
        let triple = HandResult {
            finish_order: vec![Seat(2), Seat(1), Seat(3), Seat(4)],
            cards_left: [5, 0, 5, 5],
        };
        let bogus = HandResult {
            finish_order: vec![Seat(1), Seat(1), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        let run_with = |results: Vec<HandResult>, hand_number: u32| BigTwoRun {
            results,
            hand_number,
            three_diamonds_every_hand: false,
            stop_on_first_out: false,
            folded_hands: Vec::new(),
            restored_prefix: None,
        };
        for hand in [0, 1, u32::MAX] {
            assert_eq!(
                BigTwoRun::new().has_seats_with_distinct_repeated_cards_left_for_hand(hand),
                None
            );
            assert_eq!(
                BigTwoRun::new()
                    .validated_has_seats_with_distinct_repeated_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        let mixed = run_with(vec![standard, pair, all_unique, triple], 5);
        // Seats holding a distinct repeated count / some
        // such seat: standard 3/true, pair 2/true,
        // all-unique 0/false, triple 3/true.
        for (hand, repeated_seats, answer) in
            [(1u32, 3u8, true), (2, 2, true), (3, 0, false), (4, 3, true)]
        {
            assert_eq!(
                mixed.validated_seats_with_distinct_repeated_cards_left_for_hand(hand),
                Some(Some(repeated_seats)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_has_distinct_repeated_cards_left_for_hand(hand),
                Some(Some(answer)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_has_tied_cards_left_for_hand(hand),
                Some(Some(answer)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_all_seats_with_distinct_unique_cards_left_for_hand(hand),
                Some(Some(!answer)),
                "hand {hand}"
            );
            for counts in [
                mixed
                    .validated_cards_left_by_seat_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded counts"),
                mixed
                    .validated_cards_left_by_position_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded counts"),
            ] {
                let has_repeated_seat = counts
                    .iter()
                    .any(|count| counts.iter().filter(|other| **other == *count).count() >= 2);
                assert_eq!(has_repeated_seat, answer, "hand {hand}");
            }
            assert_eq!(
                mixed.validated_has_seats_with_distinct_repeated_cards_left_for_hand(hand),
                Some(Some(answer)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_has_seats_with_distinct_repeated_cards_left_for_hand(hand),
                Some(mixed.has_seats_with_distinct_repeated_cards_left_for_hand(hand)),
                "hand {hand}"
            );
        }
        for hand in [0, 5, u32::MAX] {
            assert_eq!(
                mixed.has_seats_with_distinct_repeated_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_has_seats_with_distinct_repeated_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        for results in [
            vec![mixed.results[0].clone(), bogus.clone()],
            vec![bogus, mixed.results[1].clone()],
        ] {
            let with_bogus = run_with(results, 3);
            for hand in [0, 1, 2, 3] {
                assert_eq!(
                    with_bogus.has_seats_with_distinct_repeated_cards_left_for_hand(hand),
                    None
                );
                assert_eq!(
                    with_bogus.validated_has_seats_with_distinct_repeated_cards_left_for_hand(hand),
                    None,
                    "hand {hand}"
                );
            }
        }
        for hand_number in [0, 1, 2, 3, 4, 6, u32::MAX] {
            let inconsistent = run_with(mixed.results.clone(), hand_number);
            for hand in [1, 2, 3, 4] {
                assert_eq!(
                    inconsistent.has_seats_with_distinct_repeated_cards_left_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
                assert_eq!(
                    inconsistent
                        .validated_has_seats_with_distinct_repeated_cards_left_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
            }
        }
    }

    #[test]
    fn validated_has_seats_with_distinct_repeated_cards_left_for_hand_counts_folded_hands_until_the_record_is_replaced()
     {
        let mut entropy = DeterministicEntropy::new(21);
        let mut run = BigTwoRun::new();
        assert_eq!(
            run.validated_has_seats_with_distinct_repeated_cards_left_for_hand(1),
            Some(None)
        );
        for completed in 1..=2u32 {
            let dealt = run.start_hand(&mut entropy).expect("next hand");
            let (state, cards) = play_hand(&dealt.transition.state, &dealt.transition.cards);
            run.finish_hand(&state, &cards).expect("fold the hand");
            for hand in 1..=completed {
                // A fresh run uses the standard ending, where
                // the seats that went out tie on the winner's
                // 0 while only the last seat still holds
                // cards, so some seat holds a distinct
                // repeated count.
                assert_eq!(
                    run.validated_has_seats_with_distinct_repeated_cards_left_for_hand(hand),
                    Some(Some(true)),
                    "hand {hand}"
                );
                assert_eq!(
                    run.validated_has_seats_with_distinct_repeated_cards_left_for_hand(hand),
                    Some(run.has_seats_with_distinct_repeated_cards_left_for_hand(hand)),
                    "hand {hand}"
                );
            }
            assert_eq!(
                run.validated_has_seats_with_distinct_repeated_cards_left_for_hand(completed + 1),
                Some(None)
            );
        }
        run.results[0] = HandResult {
            finish_order: vec![Seat(1), Seat(2), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        assert_eq!(run.previous_winner(), None);
        for hand in [1, 2, 3] {
            assert_eq!(
                run.has_seats_with_distinct_repeated_cards_left_for_hand(hand),
                None
            );
            assert_eq!(
                run.validated_has_seats_with_distinct_repeated_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
        }
    }

    #[test]
    fn validated_all_seats_with_unique_tie_size_cards_left_for_hand_names_genuine_answers_and_refuses_the_rest()
     {
        let standard = HandResult {
            finish_order: vec![Seat(3), Seat(1), Seat(4), Seat(2)],
            cards_left: [0, 4, 0, 0],
        };
        let pair = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [5, 0, 5, 3],
        };
        let all_unique = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [4, 0, 5, 3],
        };
        let triple = HandResult {
            finish_order: vec![Seat(2), Seat(1), Seat(3), Seat(4)],
            cards_left: [5, 0, 5, 5],
        };
        let bogus = HandResult {
            finish_order: vec![Seat(1), Seat(1), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        let run_with = |results: Vec<HandResult>, hand_number: u32| BigTwoRun {
            results,
            hand_number,
            three_diamonds_every_hand: false,
            stop_on_first_out: false,
            folded_hands: Vec::new(),
            restored_prefix: None,
        };
        for hand in [0, 1, u32::MAX] {
            assert_eq!(
                BigTwoRun::new().all_seats_with_unique_tie_size_cards_left_for_hand(hand),
                None
            );
            assert_eq!(
                BigTwoRun::new().validated_all_seats_with_unique_tie_size_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        let mixed = run_with(vec![standard, pair, all_unique, triple], 5);
        // Seats with a unique tie size / every such seat:
        // standard 4/true, pair 2/false, all-unique
        // 0/false, triple 4/true.
        for (hand, unique_seats, answer) in [
            (1u32, 4u8, true),
            (2, 2, false),
            (3, 0, false),
            (4, 4, true),
        ] {
            assert_eq!(
                mixed.validated_seats_with_unique_tie_size_cards_left_for_hand(hand),
                Some(Some(unique_seats)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_all_tie_sizes_unique_cards_left_for_hand(hand),
                Some(Some(answer)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_has_repeated_tie_size_cards_left_for_hand(hand),
                Some(Some(!answer)),
                "hand {hand}"
            );
            for counts in [
                mixed
                    .validated_cards_left_by_seat_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded counts"),
                mixed
                    .validated_cards_left_by_position_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded counts"),
            ] {
                let mut sizes: Vec<usize> = Vec::new();
                for (index, count) in counts.iter().enumerate() {
                    if !counts[..index].contains(count) {
                        sizes.push(counts.iter().filter(|other| *other == count).count());
                    }
                }
                let all_unique_seats = counts.iter().all(|count| {
                    let size = counts.iter().filter(|other| **other == *count).count();
                    sizes.iter().filter(|other| **other == size).count() == 1
                });
                assert_eq!(all_unique_seats, answer, "hand {hand}");
            }
            assert_eq!(
                mixed.validated_all_seats_with_unique_tie_size_cards_left_for_hand(hand),
                Some(Some(answer)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_all_seats_with_unique_tie_size_cards_left_for_hand(hand),
                Some(mixed.all_seats_with_unique_tie_size_cards_left_for_hand(hand)),
                "hand {hand}"
            );
        }
        for hand in [0, 5, u32::MAX] {
            assert_eq!(
                mixed.all_seats_with_unique_tie_size_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_all_seats_with_unique_tie_size_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        for results in [
            vec![mixed.results[0].clone(), bogus.clone()],
            vec![bogus, mixed.results[1].clone()],
        ] {
            let with_bogus = run_with(results, 3);
            for hand in [0, 1, 2, 3] {
                assert_eq!(
                    with_bogus.all_seats_with_unique_tie_size_cards_left_for_hand(hand),
                    None
                );
                assert_eq!(
                    with_bogus.validated_all_seats_with_unique_tie_size_cards_left_for_hand(hand),
                    None,
                    "hand {hand}"
                );
            }
        }
        for hand_number in [0, 1, 2, 3, 4, 6, u32::MAX] {
            let inconsistent = run_with(mixed.results.clone(), hand_number);
            for hand in [1, 2, 3, 4] {
                assert_eq!(
                    inconsistent.all_seats_with_unique_tie_size_cards_left_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
                assert_eq!(
                    inconsistent.validated_all_seats_with_unique_tie_size_cards_left_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
            }
        }
    }

    #[test]
    fn validated_all_seats_with_unique_tie_size_cards_left_for_hand_counts_folded_hands_until_the_record_is_replaced()
     {
        let mut entropy = DeterministicEntropy::new(21);
        let mut run = BigTwoRun::new();
        assert_eq!(
            run.validated_all_seats_with_unique_tie_size_cards_left_for_hand(1),
            Some(None)
        );
        for completed in 1..=2u32 {
            let dealt = run.start_hand(&mut entropy).expect("next hand");
            let (state, cards) = play_hand(&dealt.transition.state, &dealt.transition.cards);
            run.finish_hand(&state, &cards).expect("fold the hand");
            for hand in 1..=completed {
                // A fresh run uses the standard ending, where
                // tie sizes are 3 and 1, so every seat has a
                // unique tie size.
                assert_eq!(
                    run.validated_all_seats_with_unique_tie_size_cards_left_for_hand(hand),
                    Some(Some(true)),
                    "hand {hand}"
                );
                assert_eq!(
                    run.validated_all_seats_with_unique_tie_size_cards_left_for_hand(hand),
                    Some(run.all_seats_with_unique_tie_size_cards_left_for_hand(hand)),
                    "hand {hand}"
                );
            }
            assert_eq!(
                run.validated_all_seats_with_unique_tie_size_cards_left_for_hand(completed + 1),
                Some(None)
            );
        }
        run.results[0] = HandResult {
            finish_order: vec![Seat(1), Seat(2), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        assert_eq!(run.previous_winner(), None);
        for hand in [1, 2, 3] {
            assert_eq!(
                run.all_seats_with_unique_tie_size_cards_left_for_hand(hand),
                None
            );
            assert_eq!(
                run.validated_all_seats_with_unique_tie_size_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
        }
    }

    #[test]
    fn validated_all_seats_with_repeated_tie_size_cards_left_for_hand_names_genuine_answers_and_refuses_the_rest()
     {
        let standard = HandResult {
            finish_order: vec![Seat(3), Seat(1), Seat(4), Seat(2)],
            cards_left: [0, 4, 0, 0],
        };
        let pair = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [5, 0, 5, 3],
        };
        let all_unique = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [4, 0, 5, 3],
        };
        let triple = HandResult {
            finish_order: vec![Seat(2), Seat(1), Seat(3), Seat(4)],
            cards_left: [5, 0, 5, 5],
        };
        let bogus = HandResult {
            finish_order: vec![Seat(1), Seat(1), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        let run_with = |results: Vec<HandResult>, hand_number: u32| BigTwoRun {
            results,
            hand_number,
            three_diamonds_every_hand: false,
            stop_on_first_out: false,
            folded_hands: Vec::new(),
            restored_prefix: None,
        };
        for hand in [0, 1, u32::MAX] {
            assert_eq!(
                BigTwoRun::new().all_seats_with_repeated_tie_size_cards_left_for_hand(hand),
                None
            );
            assert_eq!(
                BigTwoRun::new()
                    .validated_all_seats_with_repeated_tie_size_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        let mixed = run_with(vec![standard, pair, all_unique, triple], 5);
        // Seats with a repeated tie size / every such
        // seat: standard 0/false, pair 2/false,
        // all-unique 4/true, triple 0/false.
        for (hand, repeated_seats, answer) in [
            (1u32, 0u8, false),
            (2, 2, false),
            (3, 4, true),
            (4, 0, false),
        ] {
            assert_eq!(
                mixed.validated_seats_with_repeated_tie_size_cards_left_for_hand(hand),
                Some(Some(repeated_seats)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_all_tie_sizes_repeated_cards_left_for_hand(hand),
                Some(Some(answer)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_has_unique_tie_size_cards_left_for_hand(hand),
                Some(Some(!answer)),
                "hand {hand}"
            );
            for counts in [
                mixed
                    .validated_cards_left_by_seat_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded counts"),
                mixed
                    .validated_cards_left_by_position_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded counts"),
            ] {
                let mut sizes: Vec<usize> = Vec::new();
                for (index, count) in counts.iter().enumerate() {
                    if !counts[..index].contains(count) {
                        sizes.push(counts.iter().filter(|other| *other == count).count());
                    }
                }
                let all_repeated_seats = counts.iter().all(|count| {
                    let size = counts.iter().filter(|other| **other == *count).count();
                    sizes.iter().filter(|other| **other == size).count() >= 2
                });
                assert_eq!(all_repeated_seats, answer, "hand {hand}");
            }
            assert_eq!(
                mixed.validated_all_seats_with_repeated_tie_size_cards_left_for_hand(hand),
                Some(Some(answer)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_all_seats_with_repeated_tie_size_cards_left_for_hand(hand),
                Some(mixed.all_seats_with_repeated_tie_size_cards_left_for_hand(hand)),
                "hand {hand}"
            );
        }
        for hand in [0, 5, u32::MAX] {
            assert_eq!(
                mixed.all_seats_with_repeated_tie_size_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_all_seats_with_repeated_tie_size_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        for results in [
            vec![mixed.results[0].clone(), bogus.clone()],
            vec![bogus, mixed.results[1].clone()],
        ] {
            let with_bogus = run_with(results, 3);
            for hand in [0, 1, 2, 3] {
                assert_eq!(
                    with_bogus.all_seats_with_repeated_tie_size_cards_left_for_hand(hand),
                    None
                );
                assert_eq!(
                    with_bogus.validated_all_seats_with_repeated_tie_size_cards_left_for_hand(hand),
                    None,
                    "hand {hand}"
                );
            }
        }
        for hand_number in [0, 1, 2, 3, 4, 6, u32::MAX] {
            let inconsistent = run_with(mixed.results.clone(), hand_number);
            for hand in [1, 2, 3, 4] {
                assert_eq!(
                    inconsistent.all_seats_with_repeated_tie_size_cards_left_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
                assert_eq!(
                    inconsistent
                        .validated_all_seats_with_repeated_tie_size_cards_left_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
            }
        }
    }

    #[test]
    fn validated_all_seats_with_repeated_tie_size_cards_left_for_hand_counts_folded_hands_until_the_record_is_replaced()
     {
        let mut entropy = DeterministicEntropy::new(21);
        let mut run = BigTwoRun::new();
        assert_eq!(
            run.validated_all_seats_with_repeated_tie_size_cards_left_for_hand(1),
            Some(None)
        );
        for completed in 1..=2u32 {
            let dealt = run.start_hand(&mut entropy).expect("next hand");
            let (state, cards) = play_hand(&dealt.transition.state, &dealt.transition.cards);
            run.finish_hand(&state, &cards).expect("fold the hand");
            for hand in 1..=completed {
                // A fresh run uses the standard ending, where
                // tie sizes are 3 and 1, so no seat has a
                // repeated tie size.
                assert_eq!(
                    run.validated_all_seats_with_repeated_tie_size_cards_left_for_hand(hand),
                    Some(Some(false)),
                    "hand {hand}"
                );
                assert_eq!(
                    run.validated_all_seats_with_repeated_tie_size_cards_left_for_hand(hand),
                    Some(run.all_seats_with_repeated_tie_size_cards_left_for_hand(hand)),
                    "hand {hand}"
                );
            }
            assert_eq!(
                run.validated_all_seats_with_repeated_tie_size_cards_left_for_hand(completed + 1),
                Some(None)
            );
        }
        run.results[0] = HandResult {
            finish_order: vec![Seat(1), Seat(2), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        assert_eq!(run.previous_winner(), None);
        for hand in [1, 2, 3] {
            assert_eq!(
                run.all_seats_with_repeated_tie_size_cards_left_for_hand(hand),
                None
            );
            assert_eq!(
                run.validated_all_seats_with_repeated_tie_size_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
        }
    }

    #[test]
    fn validated_has_mixed_seats_with_tie_size_cards_left_for_hand_names_genuine_answers_and_refuses_the_rest()
     {
        let standard = HandResult {
            finish_order: vec![Seat(3), Seat(1), Seat(4), Seat(2)],
            cards_left: [0, 4, 0, 0],
        };
        let pair = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [5, 0, 5, 3],
        };
        let all_unique = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [4, 0, 5, 3],
        };
        let triple = HandResult {
            finish_order: vec![Seat(2), Seat(1), Seat(3), Seat(4)],
            cards_left: [5, 0, 5, 5],
        };
        let bogus = HandResult {
            finish_order: vec![Seat(1), Seat(1), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        let run_with = |results: Vec<HandResult>, hand_number: u32| BigTwoRun {
            results,
            hand_number,
            three_diamonds_every_hand: false,
            stop_on_first_out: false,
            folded_hands: Vec::new(),
            restored_prefix: None,
        };
        for hand in [0, 1, u32::MAX] {
            assert_eq!(
                BigTwoRun::new().has_mixed_seats_with_tie_size_cards_left_for_hand(hand),
                None
            );
            assert_eq!(
                BigTwoRun::new().validated_has_mixed_seats_with_tie_size_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        let mixed = run_with(vec![standard, pair, all_unique, triple], 5);
        // Seats with a unique / repeated tie size, and
        // whether both kinds occur: standard 4/0/false,
        // pair 2/2/true, all-unique 0/4/false, triple
        // 4/0/false.
        for (hand, unique_seats, repeated_seats, answer) in [
            (1u32, 4u8, 0u8, false),
            (2, 2, 2, true),
            (3, 0, 4, false),
            (4, 4, 0, false),
        ] {
            assert_eq!(
                mixed.validated_seats_with_unique_tie_size_cards_left_for_hand(hand),
                Some(Some(unique_seats)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_seats_with_repeated_tie_size_cards_left_for_hand(hand),
                Some(Some(repeated_seats)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_has_mixed_tie_sizes_cards_left_for_hand(hand),
                Some(Some(answer)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_all_seats_with_unique_tie_size_cards_left_for_hand(hand),
                Some(Some(repeated_seats == 0)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_all_seats_with_repeated_tie_size_cards_left_for_hand(hand),
                Some(Some(unique_seats == 0)),
                "hand {hand}"
            );
            for counts in [
                mixed
                    .validated_cards_left_by_seat_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded counts"),
                mixed
                    .validated_cards_left_by_position_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded counts"),
            ] {
                let mut sizes: Vec<usize> = Vec::new();
                for (index, count) in counts.iter().enumerate() {
                    if !counts[..index].contains(count) {
                        sizes.push(counts.iter().filter(|other| *other == count).count());
                    }
                }
                let seat_has_unique = counts.iter().any(|count| {
                    let size = counts.iter().filter(|other| **other == *count).count();
                    sizes.iter().filter(|other| **other == size).count() == 1
                });
                let seat_has_repeated = counts.iter().any(|count| {
                    let size = counts.iter().filter(|other| **other == *count).count();
                    sizes.iter().filter(|other| **other == size).count() >= 2
                });
                assert_eq!(seat_has_unique && seat_has_repeated, answer, "hand {hand}");
            }
            assert_eq!(
                mixed.validated_has_mixed_seats_with_tie_size_cards_left_for_hand(hand),
                Some(Some(answer)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_has_mixed_seats_with_tie_size_cards_left_for_hand(hand),
                Some(mixed.has_mixed_seats_with_tie_size_cards_left_for_hand(hand)),
                "hand {hand}"
            );
        }
        for hand in [0, 5, u32::MAX] {
            assert_eq!(
                mixed.has_mixed_seats_with_tie_size_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_has_mixed_seats_with_tie_size_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        for results in [
            vec![mixed.results[0].clone(), bogus.clone()],
            vec![bogus, mixed.results[1].clone()],
        ] {
            let with_bogus = run_with(results, 3);
            for hand in [0, 1, 2, 3] {
                assert_eq!(
                    with_bogus.has_mixed_seats_with_tie_size_cards_left_for_hand(hand),
                    None
                );
                assert_eq!(
                    with_bogus.validated_has_mixed_seats_with_tie_size_cards_left_for_hand(hand),
                    None,
                    "hand {hand}"
                );
            }
        }
        for hand_number in [0, 1, 2, 3, 4, 6, u32::MAX] {
            let inconsistent = run_with(mixed.results.clone(), hand_number);
            for hand in [1, 2, 3, 4] {
                assert_eq!(
                    inconsistent.has_mixed_seats_with_tie_size_cards_left_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
                assert_eq!(
                    inconsistent.validated_has_mixed_seats_with_tie_size_cards_left_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
            }
        }
    }

    #[test]
    fn validated_has_mixed_seats_with_tie_size_cards_left_for_hand_counts_folded_hands_until_the_record_is_replaced()
     {
        let mut entropy = DeterministicEntropy::new(21);
        let mut run = BigTwoRun::new();
        assert_eq!(
            run.validated_has_mixed_seats_with_tie_size_cards_left_for_hand(1),
            Some(None)
        );
        for completed in 1..=2u32 {
            let dealt = run.start_hand(&mut entropy).expect("next hand");
            let (state, cards) = play_hand(&dealt.transition.state, &dealt.transition.cards);
            run.finish_hand(&state, &cards).expect("fold the hand");
            for hand in 1..=completed {
                // A fresh run uses the standard ending, where
                // tie sizes are 3 and 1, so every seat has a
                // unique tie size and none a repeated one.
                assert_eq!(
                    run.validated_has_mixed_seats_with_tie_size_cards_left_for_hand(hand),
                    Some(Some(false)),
                    "hand {hand}"
                );
                assert_eq!(
                    run.validated_has_mixed_seats_with_tie_size_cards_left_for_hand(hand),
                    Some(run.has_mixed_seats_with_tie_size_cards_left_for_hand(hand)),
                    "hand {hand}"
                );
            }
            assert_eq!(
                run.validated_has_mixed_seats_with_tie_size_cards_left_for_hand(completed + 1),
                Some(None)
            );
        }
        run.results[0] = HandResult {
            finish_order: vec![Seat(1), Seat(2), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        assert_eq!(run.previous_winner(), None);
        for hand in [1, 2, 3] {
            assert_eq!(
                run.has_mixed_seats_with_tie_size_cards_left_for_hand(hand),
                None
            );
            assert_eq!(
                run.validated_has_mixed_seats_with_tie_size_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
        }
    }

    #[test]
    fn validated_has_seats_with_unique_tie_size_cards_left_for_hand_names_genuine_answers_and_refuses_the_rest()
     {
        let standard = HandResult {
            finish_order: vec![Seat(3), Seat(1), Seat(4), Seat(2)],
            cards_left: [0, 4, 0, 0],
        };
        let pair = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [5, 0, 5, 3],
        };
        let all_unique = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [4, 0, 5, 3],
        };
        let triple = HandResult {
            finish_order: vec![Seat(2), Seat(1), Seat(3), Seat(4)],
            cards_left: [5, 0, 5, 5],
        };
        let bogus = HandResult {
            finish_order: vec![Seat(1), Seat(1), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        let run_with = |results: Vec<HandResult>, hand_number: u32| BigTwoRun {
            results,
            hand_number,
            three_diamonds_every_hand: false,
            stop_on_first_out: false,
            folded_hands: Vec::new(),
            restored_prefix: None,
        };
        for hand in [0, 1, u32::MAX] {
            assert_eq!(
                BigTwoRun::new().has_seats_with_unique_tie_size_cards_left_for_hand(hand),
                None
            );
            assert_eq!(
                BigTwoRun::new().validated_has_seats_with_unique_tie_size_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        let mixed = run_with(vec![standard, pair, all_unique, triple], 5);
        // Seats with a unique tie size / some such seat:
        // standard (tie sizes 3, 1) 4/true, pair (tie
        // sizes 2, 1, 1) 2/true, all-unique (tie size 1
        // for every count) 0/false, triple (tie sizes
        // 3, 1) 4/true.
        for (hand, unique_seats, answer) in
            [(1u32, 4u8, true), (2, 2, true), (3, 0, false), (4, 4, true)]
        {
            assert_eq!(
                mixed.validated_seats_with_unique_tie_size_cards_left_for_hand(hand),
                Some(Some(unique_seats)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_has_unique_tie_size_cards_left_for_hand(hand),
                Some(Some(answer)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_all_tie_sizes_repeated_cards_left_for_hand(hand),
                Some(Some(!answer)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_all_seats_with_repeated_tie_size_cards_left_for_hand(hand),
                Some(Some(!answer)),
                "hand {hand}"
            );
            for counts in [
                mixed
                    .validated_cards_left_by_seat_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded counts"),
                mixed
                    .validated_cards_left_by_position_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded counts"),
            ] {
                let mut sizes: Vec<usize> = Vec::new();
                for (index, count) in counts.iter().enumerate() {
                    if !counts[..index].contains(count) {
                        sizes.push(counts.iter().filter(|other| *other == count).count());
                    }
                }
                let has_unique_seat = counts.iter().any(|count| {
                    let size = counts.iter().filter(|other| **other == *count).count();
                    sizes.iter().filter(|other| **other == size).count() == 1
                });
                assert_eq!(has_unique_seat, answer, "hand {hand}");
            }
            assert_eq!(
                mixed.validated_has_seats_with_unique_tie_size_cards_left_for_hand(hand),
                Some(Some(answer)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_has_seats_with_unique_tie_size_cards_left_for_hand(hand),
                Some(mixed.has_seats_with_unique_tie_size_cards_left_for_hand(hand)),
                "hand {hand}"
            );
        }
        for hand in [0, 5, u32::MAX] {
            assert_eq!(
                mixed.has_seats_with_unique_tie_size_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_has_seats_with_unique_tie_size_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        for results in [
            vec![mixed.results[0].clone(), bogus.clone()],
            vec![bogus, mixed.results[1].clone()],
        ] {
            let with_bogus = run_with(results, 3);
            for hand in [0, 1, 2, 3] {
                assert_eq!(
                    with_bogus.has_seats_with_unique_tie_size_cards_left_for_hand(hand),
                    None
                );
                assert_eq!(
                    with_bogus.validated_has_seats_with_unique_tie_size_cards_left_for_hand(hand),
                    None,
                    "hand {hand}"
                );
            }
        }
        for hand_number in [0, 1, 2, 3, 4, 6, u32::MAX] {
            let inconsistent = run_with(mixed.results.clone(), hand_number);
            for hand in [1, 2, 3, 4] {
                assert_eq!(
                    inconsistent.has_seats_with_unique_tie_size_cards_left_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
                assert_eq!(
                    inconsistent.validated_has_seats_with_unique_tie_size_cards_left_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
            }
        }
    }

    #[test]
    fn validated_has_seats_with_unique_tie_size_cards_left_for_hand_counts_folded_hands_until_the_record_is_replaced()
     {
        let mut entropy = DeterministicEntropy::new(21);
        let mut run = BigTwoRun::new();
        assert_eq!(
            run.validated_has_seats_with_unique_tie_size_cards_left_for_hand(1),
            Some(None)
        );
        for completed in 1..=2u32 {
            let dealt = run.start_hand(&mut entropy).expect("next hand");
            let (state, cards) = play_hand(&dealt.transition.state, &dealt.transition.cards);
            run.finish_hand(&state, &cards).expect("fold the hand");
            for hand in 1..=completed {
                // A fresh run uses the standard ending, where
                // tie sizes are 3 and 1, so every seat has a
                // unique tie size.
                assert_eq!(
                    run.validated_has_seats_with_unique_tie_size_cards_left_for_hand(hand),
                    Some(Some(true)),
                    "hand {hand}"
                );
                assert_eq!(
                    run.validated_has_seats_with_unique_tie_size_cards_left_for_hand(hand),
                    Some(run.has_seats_with_unique_tie_size_cards_left_for_hand(hand)),
                    "hand {hand}"
                );
            }
            assert_eq!(
                run.validated_has_seats_with_unique_tie_size_cards_left_for_hand(completed + 1),
                Some(None)
            );
        }
        run.results[0] = HandResult {
            finish_order: vec![Seat(1), Seat(2), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        assert_eq!(run.previous_winner(), None);
        for hand in [1, 2, 3] {
            assert_eq!(
                run.has_seats_with_unique_tie_size_cards_left_for_hand(hand),
                None
            );
            assert_eq!(
                run.validated_has_seats_with_unique_tie_size_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
        }
    }

    #[test]
    fn validated_has_seats_with_repeated_tie_size_cards_left_for_hand_names_genuine_answers_and_refuses_the_rest()
     {
        let standard = HandResult {
            finish_order: vec![Seat(3), Seat(1), Seat(4), Seat(2)],
            cards_left: [0, 4, 0, 0],
        };
        let pair = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [5, 0, 5, 3],
        };
        let all_unique = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [4, 0, 5, 3],
        };
        let triple = HandResult {
            finish_order: vec![Seat(2), Seat(1), Seat(3), Seat(4)],
            cards_left: [5, 0, 5, 5],
        };
        let bogus = HandResult {
            finish_order: vec![Seat(1), Seat(1), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        let run_with = |results: Vec<HandResult>, hand_number: u32| BigTwoRun {
            results,
            hand_number,
            three_diamonds_every_hand: false,
            stop_on_first_out: false,
            folded_hands: Vec::new(),
            restored_prefix: None,
        };
        for hand in [0, 1, u32::MAX] {
            assert_eq!(
                BigTwoRun::new().has_seats_with_repeated_tie_size_cards_left_for_hand(hand),
                None
            );
            assert_eq!(
                BigTwoRun::new()
                    .validated_has_seats_with_repeated_tie_size_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        let mixed = run_with(vec![standard, pair, all_unique, triple], 5);
        // Seats with a repeated tie size / some such seat:
        // standard (tie sizes 3, 1) 0/false, pair (tie
        // sizes 2, 1, 1) 2/true, all-unique (tie size 1
        // for every count) 4/true, triple (tie sizes
        // 3, 1) 0/false.
        for (hand, repeated_seats, answer) in [
            (1u32, 0u8, false),
            (2, 2, true),
            (3, 4, true),
            (4, 0, false),
        ] {
            assert_eq!(
                mixed.validated_seats_with_repeated_tie_size_cards_left_for_hand(hand),
                Some(Some(repeated_seats)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_has_repeated_tie_size_cards_left_for_hand(hand),
                Some(Some(answer)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_all_tie_sizes_unique_cards_left_for_hand(hand),
                Some(Some(!answer)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_all_seats_with_unique_tie_size_cards_left_for_hand(hand),
                Some(Some(!answer)),
                "hand {hand}"
            );
            for counts in [
                mixed
                    .validated_cards_left_by_seat_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded counts"),
                mixed
                    .validated_cards_left_by_position_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded counts"),
            ] {
                let mut sizes: Vec<usize> = Vec::new();
                for (index, count) in counts.iter().enumerate() {
                    if !counts[..index].contains(count) {
                        sizes.push(counts.iter().filter(|other| *other == count).count());
                    }
                }
                let has_repeated_seat = counts.iter().any(|count| {
                    let size = counts.iter().filter(|other| **other == *count).count();
                    sizes.iter().filter(|other| **other == size).count() >= 2
                });
                assert_eq!(has_repeated_seat, answer, "hand {hand}");
            }
            assert_eq!(
                mixed.validated_has_seats_with_repeated_tie_size_cards_left_for_hand(hand),
                Some(Some(answer)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_has_seats_with_repeated_tie_size_cards_left_for_hand(hand),
                Some(mixed.has_seats_with_repeated_tie_size_cards_left_for_hand(hand)),
                "hand {hand}"
            );
        }
        for hand in [0, 5, u32::MAX] {
            assert_eq!(
                mixed.has_seats_with_repeated_tie_size_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_has_seats_with_repeated_tie_size_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        for results in [
            vec![mixed.results[0].clone(), bogus.clone()],
            vec![bogus, mixed.results[1].clone()],
        ] {
            let with_bogus = run_with(results, 3);
            for hand in [0, 1, 2, 3] {
                assert_eq!(
                    with_bogus.has_seats_with_repeated_tie_size_cards_left_for_hand(hand),
                    None
                );
                assert_eq!(
                    with_bogus.validated_has_seats_with_repeated_tie_size_cards_left_for_hand(hand),
                    None,
                    "hand {hand}"
                );
            }
        }
        for hand_number in [0, 1, 2, 3, 4, 6, u32::MAX] {
            let inconsistent = run_with(mixed.results.clone(), hand_number);
            for hand in [1, 2, 3, 4] {
                assert_eq!(
                    inconsistent.has_seats_with_repeated_tie_size_cards_left_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
                assert_eq!(
                    inconsistent
                        .validated_has_seats_with_repeated_tie_size_cards_left_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
            }
        }
    }

    #[test]
    fn validated_has_seats_with_repeated_tie_size_cards_left_for_hand_counts_folded_hands_until_the_record_is_replaced()
     {
        let mut entropy = DeterministicEntropy::new(21);
        let mut run = BigTwoRun::new();
        assert_eq!(
            run.validated_has_seats_with_repeated_tie_size_cards_left_for_hand(1),
            Some(None)
        );
        for completed in 1..=2u32 {
            let dealt = run.start_hand(&mut entropy).expect("next hand");
            let (state, cards) = play_hand(&dealt.transition.state, &dealt.transition.cards);
            run.finish_hand(&state, &cards).expect("fold the hand");
            for hand in 1..=completed {
                // A fresh run uses the standard ending, where
                // tie sizes are 3 and 1, so no seat has a
                // repeated tie size.
                assert_eq!(
                    run.validated_has_seats_with_repeated_tie_size_cards_left_for_hand(hand),
                    Some(Some(false)),
                    "hand {hand}"
                );
                assert_eq!(
                    run.validated_has_seats_with_repeated_tie_size_cards_left_for_hand(hand),
                    Some(run.has_seats_with_repeated_tie_size_cards_left_for_hand(hand)),
                    "hand {hand}"
                );
            }
            assert_eq!(
                run.validated_has_seats_with_repeated_tie_size_cards_left_for_hand(completed + 1),
                Some(None)
            );
        }
        run.results[0] = HandResult {
            finish_order: vec![Seat(1), Seat(2), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        assert_eq!(run.previous_winner(), None);
        for hand in [1, 2, 3] {
            assert_eq!(
                run.has_seats_with_repeated_tie_size_cards_left_for_hand(hand),
                None
            );
            assert_eq!(
                run.validated_has_seats_with_repeated_tie_size_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
        }
    }

    #[test]
    fn validated_all_seats_with_unique_cards_left_for_hand_names_genuine_answers_and_refuses_the_rest()
     {
        let standard = HandResult {
            finish_order: vec![Seat(3), Seat(1), Seat(4), Seat(2)],
            cards_left: [0, 4, 0, 0],
        };
        let pair = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [5, 0, 5, 3],
        };
        let all_unique = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [4, 0, 5, 3],
        };
        let triple = HandResult {
            finish_order: vec![Seat(2), Seat(1), Seat(3), Seat(4)],
            cards_left: [5, 0, 5, 5],
        };
        let bogus = HandResult {
            finish_order: vec![Seat(1), Seat(1), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        let run_with = |results: Vec<HandResult>, hand_number: u32| BigTwoRun {
            results,
            hand_number,
            three_diamonds_every_hand: false,
            stop_on_first_out: false,
            folded_hands: Vec::new(),
            restored_prefix: None,
        };
        for hand in [0, 1, u32::MAX] {
            assert_eq!(
                BigTwoRun::new().all_seats_with_unique_cards_left_for_hand(hand),
                None
            );
            assert_eq!(
                BigTwoRun::new().validated_all_seats_with_unique_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        let mixed = run_with(vec![standard, pair, all_unique, triple], 5);
        // Seats with a unique count / distinct counts /
        // every seat unique: standard 1/2/false, pair
        // 2/3/false, all-unique 4/4/true, triple
        // 1/2/false.
        for (hand, unique_seats, distinct, answer) in [
            (1u32, 1u8, 2u8, false),
            (2, 2, 3, false),
            (3, 4, 4, true),
            (4, 1, 2, false),
        ] {
            assert_eq!(
                mixed.validated_seats_with_unique_cards_left_for_hand(hand),
                Some(Some(unique_seats)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_distinct_cards_left_for_hand(hand),
                Some(Some(distinct)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_all_unique_cards_left_for_hand(hand),
                Some(Some(answer)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_has_tied_cards_left_for_hand(hand),
                Some(Some(!answer)),
                "hand {hand}"
            );
            for counts in [
                mixed
                    .validated_cards_left_by_seat_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded counts"),
                mixed
                    .validated_cards_left_by_position_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded counts"),
            ] {
                let every_seat_unique = counts
                    .iter()
                    .all(|count| counts.iter().filter(|other| *other == count).count() == 1);
                assert_eq!(every_seat_unique, answer, "hand {hand}");
            }
            assert_eq!(
                mixed.validated_all_seats_with_unique_cards_left_for_hand(hand),
                Some(Some(answer)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_all_seats_with_unique_cards_left_for_hand(hand),
                Some(mixed.all_seats_with_unique_cards_left_for_hand(hand)),
                "hand {hand}"
            );
        }
        for hand in [0, 5, u32::MAX] {
            assert_eq!(
                mixed.all_seats_with_unique_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_all_seats_with_unique_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        for results in [
            vec![mixed.results[0].clone(), bogus.clone()],
            vec![bogus, mixed.results[1].clone()],
        ] {
            let with_bogus = run_with(results, 3);
            for hand in [0, 1, 2, 3] {
                assert_eq!(
                    with_bogus.all_seats_with_unique_cards_left_for_hand(hand),
                    None
                );
                assert_eq!(
                    with_bogus.validated_all_seats_with_unique_cards_left_for_hand(hand),
                    None,
                    "hand {hand}"
                );
            }
        }
        for hand_number in [0, 1, 2, 3, 4, 6, u32::MAX] {
            let inconsistent = run_with(mixed.results.clone(), hand_number);
            for hand in [1, 2, 3, 4] {
                assert_eq!(
                    inconsistent.all_seats_with_unique_cards_left_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
                assert_eq!(
                    inconsistent.validated_all_seats_with_unique_cards_left_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
            }
        }
    }

    #[test]
    fn validated_all_seats_with_unique_cards_left_for_hand_counts_folded_hands_until_the_record_is_replaced()
     {
        let mut entropy = DeterministicEntropy::new(21);
        let mut run = BigTwoRun::new();
        assert_eq!(
            run.validated_all_seats_with_unique_cards_left_for_hand(1),
            Some(None)
        );
        for completed in 1..=2u32 {
            let dealt = run.start_hand(&mut entropy).expect("next hand");
            let (state, cards) = play_hand(&dealt.transition.state, &dealt.transition.cards);
            run.finish_hand(&state, &cards).expect("fold the hand");
            for hand in 1..=completed {
                // A fresh run uses the standard ending, where
                // every seat but the last shares the winner's
                // 0, so not every seat has a unique count.
                assert_eq!(
                    run.validated_all_seats_with_unique_cards_left_for_hand(hand),
                    Some(Some(false)),
                    "hand {hand}"
                );
                assert_eq!(
                    run.validated_all_seats_with_unique_cards_left_for_hand(hand),
                    Some(run.all_seats_with_unique_cards_left_for_hand(hand)),
                    "hand {hand}"
                );
            }
            assert_eq!(
                run.validated_all_seats_with_unique_cards_left_for_hand(completed + 1),
                Some(None)
            );
        }
        run.results[0] = HandResult {
            finish_order: vec![Seat(1), Seat(2), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        assert_eq!(run.previous_winner(), None);
        for hand in [1, 2, 3] {
            assert_eq!(run.all_seats_with_unique_cards_left_for_hand(hand), None);
            assert_eq!(
                run.validated_all_seats_with_unique_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
        }
    }

    #[test]
    fn validated_has_seats_with_unique_cards_left_for_hand_names_genuine_answers_and_refuses_the_rest()
     {
        let standard = HandResult {
            finish_order: vec![Seat(3), Seat(1), Seat(4), Seat(2)],
            cards_left: [0, 4, 0, 0],
        };
        let pair = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [5, 0, 5, 3],
        };
        let all_unique = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [4, 0, 5, 3],
        };
        let triple = HandResult {
            finish_order: vec![Seat(2), Seat(1), Seat(3), Seat(4)],
            cards_left: [5, 0, 5, 5],
        };
        let bogus = HandResult {
            finish_order: vec![Seat(1), Seat(1), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        let run_with = |results: Vec<HandResult>, hand_number: u32| BigTwoRun {
            results,
            hand_number,
            three_diamonds_every_hand: false,
            stop_on_first_out: false,
            folded_hands: Vec::new(),
            restored_prefix: None,
        };
        for hand in [0, 1, u32::MAX] {
            assert_eq!(
                BigTwoRun::new().has_seats_with_unique_cards_left_for_hand(hand),
                None
            );
            assert_eq!(
                BigTwoRun::new().validated_has_seats_with_unique_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        let mixed = run_with(vec![standard, pair, all_unique, triple], 5);
        // Seats with a unique count / some seat unique:
        // standard 1/true, pair 2/true, all-unique
        // 4/true, triple 1/true. A genuine hand always
        // has a unique count (the last seat's under the
        // standard ending, the winner's 0 under
        // stop-on-first-out), so the answer is always
        // true and all-tied is always false.
        for (hand, unique_seats) in [(1u32, 1u8), (2, 2), (3, 4), (4, 1)] {
            assert_eq!(
                mixed.validated_seats_with_unique_cards_left_for_hand(hand),
                Some(Some(unique_seats)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_has_unique_cards_left_for_hand(hand),
                Some(Some(true)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_all_tied_cards_left_for_hand(hand),
                Some(Some(false)),
                "hand {hand}"
            );
            for counts in [
                mixed
                    .validated_cards_left_by_seat_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded counts"),
                mixed
                    .validated_cards_left_by_position_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded counts"),
            ] {
                let some_seat_unique = counts
                    .iter()
                    .any(|count| counts.iter().filter(|other| *other == count).count() == 1);
                assert!(some_seat_unique, "hand {hand}");
            }
            assert_eq!(
                mixed.validated_has_seats_with_unique_cards_left_for_hand(hand),
                Some(Some(true)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_has_seats_with_unique_cards_left_for_hand(hand),
                Some(mixed.has_seats_with_unique_cards_left_for_hand(hand)),
                "hand {hand}"
            );
        }
        for hand in [0, 5, u32::MAX] {
            assert_eq!(
                mixed.has_seats_with_unique_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_has_seats_with_unique_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        for results in [
            vec![mixed.results[0].clone(), bogus.clone()],
            vec![bogus, mixed.results[1].clone()],
        ] {
            let with_bogus = run_with(results, 3);
            for hand in [0, 1, 2, 3] {
                assert_eq!(
                    with_bogus.has_seats_with_unique_cards_left_for_hand(hand),
                    None
                );
                assert_eq!(
                    with_bogus.validated_has_seats_with_unique_cards_left_for_hand(hand),
                    None,
                    "hand {hand}"
                );
            }
        }
        for hand_number in [0, 1, 2, 3, 4, 6, u32::MAX] {
            let inconsistent = run_with(mixed.results.clone(), hand_number);
            for hand in [1, 2, 3, 4] {
                assert_eq!(
                    inconsistent.has_seats_with_unique_cards_left_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
                assert_eq!(
                    inconsistent.validated_has_seats_with_unique_cards_left_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
            }
        }
    }

    #[test]
    fn validated_has_seats_with_unique_cards_left_for_hand_counts_folded_hands_until_the_record_is_replaced()
     {
        let mut entropy = DeterministicEntropy::new(21);
        let mut run = BigTwoRun::new();
        assert_eq!(
            run.validated_has_seats_with_unique_cards_left_for_hand(1),
            Some(None)
        );
        for completed in 1..=2u32 {
            let dealt = run.start_hand(&mut entropy).expect("next hand");
            let (state, cards) = play_hand(&dealt.transition.state, &dealt.transition.cards);
            run.finish_hand(&state, &cards).expect("fold the hand");
            for hand in 1..=completed {
                // A fresh run uses the standard ending,
                // where only the last seat still holds
                // cards, so some seat has a unique count.
                assert_eq!(
                    run.validated_has_seats_with_unique_cards_left_for_hand(hand),
                    Some(Some(true)),
                    "hand {hand}"
                );
                assert_eq!(
                    run.validated_has_seats_with_unique_cards_left_for_hand(hand),
                    Some(run.has_seats_with_unique_cards_left_for_hand(hand)),
                    "hand {hand}"
                );
            }
            assert_eq!(
                run.validated_has_seats_with_unique_cards_left_for_hand(completed + 1),
                Some(None)
            );
        }
        run.results[0] = HandResult {
            finish_order: vec![Seat(1), Seat(2), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        assert_eq!(run.previous_winner(), None);
        for hand in [1, 2, 3] {
            assert_eq!(run.has_seats_with_unique_cards_left_for_hand(hand), None);
            assert_eq!(
                run.validated_has_seats_with_unique_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
        }
    }

    #[test]
    fn validated_all_seats_with_tied_cards_left_for_hand_names_genuine_answers_and_refuses_the_rest()
     {
        let standard = HandResult {
            finish_order: vec![Seat(3), Seat(1), Seat(4), Seat(2)],
            cards_left: [0, 4, 0, 0],
        };
        let pair = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [5, 0, 5, 3],
        };
        let all_unique = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [4, 0, 5, 3],
        };
        let triple = HandResult {
            finish_order: vec![Seat(2), Seat(1), Seat(3), Seat(4)],
            cards_left: [5, 0, 5, 5],
        };
        let bogus = HandResult {
            finish_order: vec![Seat(1), Seat(1), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        let run_with = |results: Vec<HandResult>, hand_number: u32| BigTwoRun {
            results,
            hand_number,
            three_diamonds_every_hand: false,
            stop_on_first_out: false,
            folded_hands: Vec::new(),
            restored_prefix: None,
        };
        for hand in [0, 1, u32::MAX] {
            assert_eq!(
                BigTwoRun::new().all_seats_with_tied_cards_left_for_hand(hand),
                None
            );
            assert_eq!(
                BigTwoRun::new().validated_all_seats_with_tied_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        let mixed = run_with(vec![standard, pair, all_unique, triple], 5);
        // Seats with a tied count / every seat tied:
        // standard 3/false, pair 2/false, all-unique
        // 0/false, triple 3/false. A genuine hand always
        // has a unique count (the last seat's under the
        // standard ending, the winner's 0 under
        // stop-on-first-out), so the answer is always
        // false and all-tied is always false.
        for (hand, tied_seats) in [(1u32, 3u8), (2, 2), (3, 0), (4, 3)] {
            assert_eq!(
                mixed.validated_seats_with_tied_cards_left_for_hand(hand),
                Some(Some(tied_seats)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_all_tied_cards_left_for_hand(hand),
                Some(Some(false)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_has_unique_cards_left_for_hand(hand),
                Some(Some(true)),
                "hand {hand}"
            );
            for counts in [
                mixed
                    .validated_cards_left_by_seat_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded counts"),
                mixed
                    .validated_cards_left_by_position_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded counts"),
            ] {
                let every_seat_tied = counts
                    .iter()
                    .all(|count| counts.iter().filter(|other| *other == count).count() > 1);
                assert!(!every_seat_tied, "hand {hand}");
            }
            assert_eq!(
                mixed.validated_all_seats_with_tied_cards_left_for_hand(hand),
                Some(Some(false)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_all_seats_with_tied_cards_left_for_hand(hand),
                Some(mixed.all_seats_with_tied_cards_left_for_hand(hand)),
                "hand {hand}"
            );
        }
        for hand in [0, 5, u32::MAX] {
            assert_eq!(
                mixed.all_seats_with_tied_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_all_seats_with_tied_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        for results in [
            vec![mixed.results[0].clone(), bogus.clone()],
            vec![bogus, mixed.results[1].clone()],
        ] {
            let with_bogus = run_with(results, 3);
            for hand in [0, 1, 2, 3] {
                assert_eq!(
                    with_bogus.all_seats_with_tied_cards_left_for_hand(hand),
                    None
                );
                assert_eq!(
                    with_bogus.validated_all_seats_with_tied_cards_left_for_hand(hand),
                    None,
                    "hand {hand}"
                );
            }
        }
        for hand_number in [0, 1, 2, 3, 4, 6, u32::MAX] {
            let inconsistent = run_with(mixed.results.clone(), hand_number);
            for hand in [1, 2, 3, 4] {
                assert_eq!(
                    inconsistent.all_seats_with_tied_cards_left_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
                assert_eq!(
                    inconsistent.validated_all_seats_with_tied_cards_left_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
            }
        }
    }

    #[test]
    fn validated_all_seats_with_tied_cards_left_for_hand_counts_folded_hands_until_the_record_is_replaced()
     {
        let mut entropy = DeterministicEntropy::new(21);
        let mut run = BigTwoRun::new();
        assert_eq!(
            run.validated_all_seats_with_tied_cards_left_for_hand(1),
            Some(None)
        );
        for completed in 1..=2u32 {
            let dealt = run.start_hand(&mut entropy).expect("next hand");
            let (state, cards) = play_hand(&dealt.transition.state, &dealt.transition.cards);
            run.finish_hand(&state, &cards).expect("fold the hand");
            for hand in 1..=completed {
                // A fresh run uses the standard ending,
                // where only the last seat still holds
                // cards, so not every seat is tied.
                assert_eq!(
                    run.validated_all_seats_with_tied_cards_left_for_hand(hand),
                    Some(Some(false)),
                    "hand {hand}"
                );
                assert_eq!(
                    run.validated_all_seats_with_tied_cards_left_for_hand(hand),
                    Some(run.all_seats_with_tied_cards_left_for_hand(hand)),
                    "hand {hand}"
                );
            }
            assert_eq!(
                run.validated_all_seats_with_tied_cards_left_for_hand(completed + 1),
                Some(None)
            );
        }
        run.results[0] = HandResult {
            finish_order: vec![Seat(1), Seat(2), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        assert_eq!(run.previous_winner(), None);
        for hand in [1, 2, 3] {
            assert_eq!(run.all_seats_with_tied_cards_left_for_hand(hand), None);
            assert_eq!(
                run.validated_all_seats_with_tied_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
        }
    }

    #[test]
    fn validated_has_seats_with_tied_cards_left_for_hand_names_genuine_answers_and_refuses_the_rest()
     {
        let standard = HandResult {
            finish_order: vec![Seat(3), Seat(1), Seat(4), Seat(2)],
            cards_left: [0, 4, 0, 0],
        };
        let pair = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [5, 0, 5, 3],
        };
        let all_unique = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [4, 0, 5, 3],
        };
        let triple = HandResult {
            finish_order: vec![Seat(2), Seat(1), Seat(3), Seat(4)],
            cards_left: [5, 0, 5, 5],
        };
        let bogus = HandResult {
            finish_order: vec![Seat(1), Seat(1), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        let run_with = |results: Vec<HandResult>, hand_number: u32| BigTwoRun {
            results,
            hand_number,
            three_diamonds_every_hand: false,
            stop_on_first_out: false,
            folded_hands: Vec::new(),
            restored_prefix: None,
        };
        for hand in [0, 1, u32::MAX] {
            assert_eq!(
                BigTwoRun::new().has_seats_with_tied_cards_left_for_hand(hand),
                None
            );
            assert_eq!(
                BigTwoRun::new().validated_has_seats_with_tied_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        let mixed = run_with(vec![standard, pair, all_unique, triple], 5);
        // Seats with a tied count / some seat tied:
        // standard 3/true, pair 2/true, all-unique
        // 0/false, triple 3/true.
        for (hand, tied_seats, expected) in
            [(1u32, 3u8, true), (2, 2, true), (3, 0, false), (4, 3, true)]
        {
            assert_eq!(
                mixed.validated_seats_with_tied_cards_left_for_hand(hand),
                Some(Some(tied_seats)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_has_tied_cards_left_for_hand(hand),
                Some(Some(expected)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_all_seats_with_unique_cards_left_for_hand(hand),
                Some(Some(!expected)),
                "hand {hand}"
            );
            for counts in [
                mixed
                    .validated_cards_left_by_seat_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded counts"),
                mixed
                    .validated_cards_left_by_position_for_hand(hand)
                    .expect("genuine run")
                    .expect("recorded counts"),
            ] {
                let some_seat_tied = counts
                    .iter()
                    .any(|count| counts.iter().filter(|other| *other == count).count() > 1);
                assert_eq!(some_seat_tied, expected, "hand {hand}");
            }
            assert_eq!(
                mixed.validated_has_seats_with_tied_cards_left_for_hand(hand),
                Some(Some(expected)),
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_has_seats_with_tied_cards_left_for_hand(hand),
                Some(mixed.has_seats_with_tied_cards_left_for_hand(hand)),
                "hand {hand}"
            );
        }
        for hand in [0, 5, u32::MAX] {
            assert_eq!(
                mixed.has_seats_with_tied_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
            assert_eq!(
                mixed.validated_has_seats_with_tied_cards_left_for_hand(hand),
                Some(None),
                "hand {hand}"
            );
        }
        for results in [
            vec![mixed.results[0].clone(), bogus.clone()],
            vec![bogus, mixed.results[1].clone()],
        ] {
            let with_bogus = run_with(results, 3);
            for hand in [0, 1, 2, 3] {
                assert_eq!(
                    with_bogus.has_seats_with_tied_cards_left_for_hand(hand),
                    None
                );
                assert_eq!(
                    with_bogus.validated_has_seats_with_tied_cards_left_for_hand(hand),
                    None,
                    "hand {hand}"
                );
            }
        }
        for hand_number in [0, 1, 2, 3, 4, 6, u32::MAX] {
            let inconsistent = run_with(mixed.results.clone(), hand_number);
            for hand in [1, 2, 3, 4] {
                assert_eq!(
                    inconsistent.has_seats_with_tied_cards_left_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
                assert_eq!(
                    inconsistent.validated_has_seats_with_tied_cards_left_for_hand(hand),
                    None,
                    "hand {hand} of run numbered {hand_number}"
                );
            }
        }
    }

    #[test]
    fn validated_has_seats_with_tied_cards_left_for_hand_counts_folded_hands_until_the_record_is_replaced()
     {
        let mut entropy = DeterministicEntropy::new(21);
        let mut run = BigTwoRun::new();
        assert_eq!(
            run.validated_has_seats_with_tied_cards_left_for_hand(1),
            Some(None)
        );
        for completed in 1..=2u32 {
            let dealt = run.start_hand(&mut entropy).expect("next hand");
            let (state, cards) = play_hand(&dealt.transition.state, &dealt.transition.cards);
            run.finish_hand(&state, &cards).expect("fold the hand");
            for hand in 1..=completed {
                // A fresh run uses the standard ending,
                // where every seat but the last went out
                // and shares the winner's 0, so some seat
                // is tied.
                assert_eq!(
                    run.validated_has_seats_with_tied_cards_left_for_hand(hand),
                    Some(Some(true)),
                    "hand {hand}"
                );
                assert_eq!(
                    run.validated_has_seats_with_tied_cards_left_for_hand(hand),
                    Some(run.has_seats_with_tied_cards_left_for_hand(hand)),
                    "hand {hand}"
                );
            }
            assert_eq!(
                run.validated_has_seats_with_tied_cards_left_for_hand(completed + 1),
                Some(None)
            );
        }
        run.results[0] = HandResult {
            finish_order: vec![Seat(1), Seat(2), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        assert_eq!(run.previous_winner(), None);
        for hand in [1, 2, 3] {
            assert_eq!(run.has_seats_with_tied_cards_left_for_hand(hand), None);
            assert_eq!(
                run.validated_has_seats_with_tied_cards_left_for_hand(hand),
                None,
                "hand {hand}"
            );
        }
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
            restored_prefix: None,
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
                restored_prefix: None,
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
            restored_prefix: None,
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
            restored_prefix: None,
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
    fn run_with_a_bogus_recorded_result_refuses_to_deal_or_fold() {
        // `results` is public, so a hand-built or restored run can carry
        // a recorded result no legal hand could produce under either
        // ending (it already names no winner and counts no win). The
        // numbering treats it as a hand already played, so dealing or
        // folding the next hand would build the standings and the next
        // leader on a hand this run never dealt. Refuse both without
        // mutating the run, as with inconsistent numbering. A genuine
        // result of either ending — including the other ending than
        // the one currently selected, since the ending may be toggled
        // between hands (#550) — still deals and folds.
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
        for run_stop_on_first_out in [false, true] {
            let mut run = BigTwoRun {
                results: vec![bogus.clone()],
                hand_number: 2,
                three_diamonds_every_hand: false,
                stop_on_first_out: run_stop_on_first_out,
                folded_hands: Vec::new(),
                restored_prefix: None,
            };
            let mut entropy = DeterministicEntropy::new(30);
            assert_eq!(
                run.start_hand(&mut entropy).map(|_| ()),
                Err(BigTwoError::HandIncomplete),
                "run {run:?}"
            );
            // A completed hand matching the run's next opening and ending
            // still must not fold on top of the bogus recorded result.
            // Deal it from a fresh run with the same ending, so only the
            // recorded result itself can refuse the fold (the bogus
            // result names no winner, so the next opening is 3♦).
            let dealt = {
                let mut entropy = DeterministicEntropy::new(30);
                BigTwoRun::with_options(false, run_stop_on_first_out)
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
        // Genuine recorded results of either ending deal and fold,
        // whichever ending is currently selected.
        for (result, run_stop_on_first_out, winner) in [
            (standard.clone(), false, Seat(3)),
            (standard, true, Seat(3)),
            (stop_on_first_out.clone(), false, Seat(2)),
            (stop_on_first_out, true, Seat(2)),
        ] {
            let mut run = BigTwoRun {
                results: vec![result],
                hand_number: 2,
                three_diamonds_every_hand: false,
                stop_on_first_out: run_stop_on_first_out,
                folded_hands: Vec::new(),
                restored_prefix: None,
            };
            let mut entropy = DeterministicEntropy::new(30);
            let dealt = run.start_hand(&mut entropy).expect("genuine result deals");
            assert_eq!(dealt.transition.state.turn(), winner, "run {run:?}");
            assert_eq!(
                dealt.transition.state.stop_on_first_out(),
                run_stop_on_first_out,
                "run {run:?}"
            );
            let (state, cards) = play_hand(&dealt.transition.state, &dealt.transition.cards);
            run.finish_hand(&state, &cards)
                .expect("genuine result folds");
            assert_eq!(run.hand_number, 3);
            assert_eq!(run.results.len(), 2);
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
            restored_prefix: None,
        };
        assert_eq!(restored.previous_winner(), Some(other));
        assert_eq!(restored.standings()[(other.0 - 1) as usize], 1);
    }

    #[test]
    fn restored_run_keeps_its_recorded_results_after_folding_the_next_hand() {
        // A restored run carries recorded results but no folded hands
        // and is taken at its word (see
        // `run_whose_results_disagree_with_its_folded_hands_is_disowned`).
        // Folding its next hand must not disown it: the folded count
        // then trails the recorded count by the restored prefix, which
        // is not disagreement. The restored wins keep counting, the
        // folded hand's winner leads the hand after, and dealing and
        // folding continue. Tampering with the recorded results after
        // that fold — replacing the folded hand's result, dropping
        // the restored prefix, or appending a hand never folded —
        // still disowns the run.
        let restored_result = HandResult {
            finish_order: vec![Seat(3), Seat(1), Seat(4), Seat(2)],
            cards_left: [0, 4, 0, 0],
        };
        let mut run = BigTwoRun {
            results: vec![restored_result.clone()],
            hand_number: 2,
            three_diamonds_every_hand: false,
            stop_on_first_out: false,
            folded_hands: Vec::new(),
            restored_prefix: None,
        };
        assert_eq!(run.previous_winner(), Some(Seat(3)));
        assert_eq!(run.standings(), [0, 0, 1, 0]);

        let mut entropy = DeterministicEntropy::new(35);
        let dealt = run.start_hand(&mut entropy).expect("restored run deals");
        assert_eq!(dealt.transition.state.turn(), Seat(3));
        let (state, cards) = play_hand(&dealt.transition.state, &dealt.transition.cards);
        let folded_result = run.finish_hand(&state, &cards).expect("fold hand 2");
        let winner = folded_result.winner().expect("a winner");

        assert_eq!(run.hand_number, 3);
        assert_eq!(run.results, vec![restored_result, folded_result.clone()]);
        assert_eq!(run.previous_winner(), Some(winner));
        assert_eq!(run.standings().iter().sum::<u32>(), 2);
        assert_eq!(run.standings()[2], 1 + u32::from(winner == Seat(3)));
        assert_eq!(
            run.next_config().opening,
            OpeningRule::PreviousWinnerLeads(winner)
        );
        let after_first_fold = run.clone();
        // Dealing and folding continue on top of the restored prefix.
        let dealt = run.start_hand(&mut entropy).expect("deal hand 3");
        assert_eq!(dealt.transition.state.turn(), winner);
        let (state, cards) = play_hand(&dealt.transition.state, &dealt.transition.cards);
        run.finish_hand(&state, &cards).expect("fold hand 3");
        assert_eq!(run.hand_number, 4);
        assert_eq!(run.standings().iter().sum::<u32>(), 3);

        // Tampering after the fold still disowns the run.
        let foreign = HandResult {
            finish_order: vec![Seat(1), Seat(2), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 4],
        };
        for (results, hand_number) in [
            // Folded hand's recorded result replaced.
            (
                vec![after_first_fold.results[0].clone(), foreign.clone()],
                3,
            ),
            // Restored prefix dropped.
            (vec![folded_result.clone()], 2),
            // Hand never folded appended.
            (
                vec![
                    after_first_fold.results[0].clone(),
                    folded_result.clone(),
                    foreign,
                ],
                4,
            ),
        ] {
            let mut tampered = after_first_fold.clone();
            tampered.results = results;
            tampered.hand_number = hand_number;
            assert_eq!(tampered.previous_winner(), None, "run {tampered:?}");
            assert_eq!(tampered.standings(), [0; 4], "run {tampered:?}");
            assert_eq!(
                tampered.next_config().opening,
                OpeningRule::ThreeOfDiamonds,
                "run {tampered:?}"
            );
            let mut entropy = DeterministicEntropy::new(35);
            assert_eq!(
                tampered.start_hand(&mut entropy).map(|_| ()),
                Err(BigTwoError::HandIncomplete),
                "run {tampered:?}"
            );
        }
    }

    #[test]
    fn restored_prefix_replaced_after_the_first_fold_disowns_the_run() {
        // A restored run is taken at its recorded results until it
        // folds a hand; from that fold on, the restored prefix is
        // part of the history the run itself counted in the
        // standings. Replacing a prefix result afterwards — even
        // with another genuine result, keeping the numbering
        // consistent — rewrites that counted history, exactly as
        // replacing a folded hand's result does, so it must disown
        // the run the same way: no win counted, no previous winner
        // or leader named, and neither deal nor fold.
        let restored_result = HandResult {
            finish_order: vec![Seat(3), Seat(1), Seat(4), Seat(2)],
            cards_left: [0, 4, 0, 0],
        };
        let mut run = BigTwoRun {
            results: vec![restored_result],
            hand_number: 2,
            three_diamonds_every_hand: false,
            stop_on_first_out: false,
            folded_hands: Vec::new(),
            restored_prefix: None,
        };
        let mut entropy = DeterministicEntropy::new(36);
        let dealt = run.start_hand(&mut entropy).expect("restored run deals");
        let (state, cards) = play_hand(&dealt.transition.state, &dealt.transition.cards);
        let folded_result = run.finish_hand(&state, &cards).expect("fold hand 2");
        let winner = folded_result.winner().expect("a winner");
        assert_eq!(run.standings().iter().sum::<u32>(), 2);

        // A genuine standard-ending result won by a seat other than
        // the restored winner, swapped into the prefix.
        let other = all_seats_for_test()
            .into_iter()
            .find(|seat| *seat != Seat(3))
            .expect("another seat");
        let mut order = vec![other];
        order.extend(all_seats_for_test().into_iter().filter(|s| *s != other));
        let mut cards_left = [0; SEATS as usize];
        cards_left[(order[3].0 - 1) as usize] = 4;
        let mut tampered = run.clone();
        tampered.results[0] = HandResult {
            finish_order: order,
            cards_left,
        };
        assert_eq!(tampered.previous_winner(), None, "run {tampered:?}");
        assert_eq!(tampered.standings(), [0; 4], "run {tampered:?}");
        assert_eq!(
            tampered.next_config().opening,
            OpeningRule::ThreeOfDiamonds,
            "run {tampered:?}"
        );
        let mut entropy = DeterministicEntropy::new(36);
        assert_eq!(
            tampered.start_hand(&mut entropy).map(|_| ()),
            Err(BigTwoError::HandIncomplete),
            "run {tampered:?}"
        );
        // A completed hand matching the next opening still must not
        // fold on top of the rewritten prefix. Deal it from a fresh
        // run: the disowned run opens with 3♦.
        let dealt = {
            let mut entropy = DeterministicEntropy::new(36);
            BigTwoRun::new()
                .start_hand(&mut entropy)
                .expect("deal a hand")
        };
        let (state, cards) = play_hand(&dealt.transition.state, &dealt.transition.cards);
        let before = tampered.clone();
        assert_eq!(
            tampered.finish_hand(&state, &cards),
            Err(BigTwoError::HandIncomplete),
            "run {before:?}"
        );
        assert_eq!(tampered, before);
        // The unmutated run still counts both hands and leads with
        // the folded hand's winner.
        assert_eq!(run.previous_winner(), Some(winner));
        assert_eq!(run.standings().iter().sum::<u32>(), 2);
        assert_eq!(run.standings()[2], 1 + u32::from(winner == Seat(3)));
        assert_eq!(
            run.next_config().opening,
            OpeningRule::PreviousWinnerLeads(winner)
        );
    }
}
