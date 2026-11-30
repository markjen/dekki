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
//!
//! The module does no I/O and reads no clock. The table (`dekki-table`, #64)
//! drives it and commits each transition atomically.
//!
//! # Open owner decision
//!
//! Who leads hands 2 and later is #158, still open. The run layer passes the
//! opening rule for each hand in [`BigTwoConfig`]; this module implements
//! both candidate mechanisms but never chooses between them for a later
//! hand. Do not add a default later-hand leader here without the owner's
//! decision on #158.

mod combo;
mod engine;
mod grouping;
mod order;

pub use combo::{Combination, CombinationKind, beats, classify, classify_kind, classify_selection};
pub use engine::{
    Action, BigTwo, BigTwoConfig, BigTwoError, BigTwoState, BigTwoViewData, Event, HandResult,
    OpeningRule, Phase, SEATS, hand_result, opening_card, tally_wins,
};
pub use grouping::{PatternGroup, PatternKind, group_patterns, straight_low_rank};
pub use order::{card_key, rank_value, sort_cards, suit_value};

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
