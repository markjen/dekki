//! Big Two game module.
//!
//! A pure [`GameModule`] port of `spec/BigTwo.tla`, implementing the variant
//! pinned in `docs/rules/big-two.md` (#41):
//!
//! * [`combo`] — the combination classifier and comparator: singles, pairs,
//!   triples and five-card hands (straight < flush < full house < four of a
//!   kind + 1 < straight flush), with the opening card, pass lockout and
//!   lead reset in [`engine`];
//! * [`engine`] — the hand state machine: deal, legal actions, the timeout
//!   fallback (lowest legal play, or pass), finishing order and scoring
//!   (run standings count hand wins);
//! * [`grouping`] — the rank-pattern groups for the hand screen
//!   (`docs/ui-design.md`) and the type of a selected combination.
//! * [`run`] — the run across hands: hand 1 opens with the 3♦ holder,
//!   later hands are led by the previous hand's 1st-place finisher
//!   (owner decision #158, confirmed 2026-11-29), and the standings
//!   count hand wins.
//! * [`ai`] — the computer player strategy (#1564): [`choose_action`]
//!   picks one of the legal actions from a [`SeatView`], which holds only
//!   what that seat could see.
//!
//! The module does no I/O and reads no clock. The table (`dekki-table`, #64)
//! drives it and commits each transition atomically.
//!
//! # Run across hands
//!
//! [`BigTwoRun`] chains hands: [`BigTwoRun::next_config`] picks
//! [`OpeningRule::ThreeOfDiamonds`] for hand 1 and
//! [`OpeningRule::PreviousWinnerLeads`] with the previous hand's winner
//! for every later hand. The table adopts the run by dealing each hand
//! from [`BigTwoRun::start_hand`] and folding the completed hand back
//! with [`BigTwoRun::finish_hand`].

mod ai;
mod combo;
mod engine;
mod grouping;
mod order;
mod run;

pub use ai::{SeatView, choose_action};
pub use combo::{Combination, CombinationKind, beats, classify, classify_kind, classify_selection};
pub use engine::{
    Action, BigTwo, BigTwoConfig, BigTwoError, BigTwoState, BigTwoViewData, Event, HAND_SIZE,
    HandResult, OpeningRule, Phase, SEATS, hand_result, opening_card, tally_wins,
};
pub use grouping::{
    PatternGroup, PatternKind, group_patterns, option_count, rank_span, same_rank,
    straight_high_rank, straight_low_rank,
};
pub use order::{card_key, rank_value, sort_cards, suit_value};
pub use run::BigTwoRun;

/// Returns the crate identifier for smoke verification.
///
/// ```
/// assert_eq!(dekki_game_bigtwo::crate_name(), "dekki-game-bigtwo");
/// ```
#[must_use]
pub const fn crate_name() -> &'static str {
    "dekki-game-bigtwo"
}

#[cfg(test)]
mod tests {
    use super::crate_name;

    #[test]
    fn placeholder_smoke() {
        assert_eq!(crate_name(), "dekki-game-bigtwo");
    }
}
