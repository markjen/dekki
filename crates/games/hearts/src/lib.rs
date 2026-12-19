//! Hearts game module: the pinned variant, with match play to a target
//! score.
//!
//! The module implements [`GameModule`](dekki_rules_core::GameModule)
//! for one hand — pass rotation, 2♣ lead, first-trick and
//! hearts-breaking restrictions, point accumulation, and shooting the
//! moon — and [`HeartsMatch`] for the match across hands. The variant
//! is pinned in `spec/Hearts.tla` (one hand) and
//! `spec/HeartsMatch.tla` (match play), and written up in
//! `docs/rules/hearts.md`.
//!
//! # Layout
//!
//! - [`rules`](crate::rules): the variant options, constants, and pass rotation.
//! - [`state`](crate::state): hand state, actions, events, refusal reasons.
//! - [`legality`](crate::legality): the play-legality predicate and its reasons.
//! - [`scoring`](crate::scoring): hand scoring, the moon, match folding.
//! - [`engine`](crate::engine): the [`GameModule`](dekki_rules_core::GameModule) implementation.
//! - [`view`](crate::view): the per-viewer projection (the Hearts half of #55).
//! - [`matchplay`](crate::matchplay): match orchestration across hands.
//! - [`ai`](crate::ai): the computer player — a pure strategy over one
//!   seat's view, plus the `computer_action` driver entry point the
//!   service will call for a computer seat (#1563).
//!
//! # Example
//!
//! ```
//! use dekki_game_hearts::{Hearts, HeartsMatch, HeartsRules};
//! use dekki_rules_core::{DeterministicEntropy, GameModule};
//!
//! let mut entropy = DeterministicEntropy::new(7);
//! let mut game = HeartsMatch::new(HeartsRules::default());
//! let dealt = game.start_hand(&mut entropy).expect("first hand");
//! assert!(!Hearts.is_complete(&dealt.transition.state));
//! ```

mod ai;
mod engine;
mod legality;
mod matchplay;
mod rules;
mod scoring;
mod state;
mod view;

pub use ai::{SeatView, choose_action, computer_action};
pub use engine::Hearts;
pub use legality::{card_legality, is_legal_play, legal_plays, play_reason};
pub use matchplay::HeartsMatch;
pub use rules::{
    DEFAULT_TARGET_SCORE, HEART_POINTS, HeartsRules, MOON_SCORE, PassDirection, QUEEN_OF_SPADES,
    QUEEN_OF_SPADES_POINTS, RULES_VERSION, TOTAL_POINTS, TWO_OF_CLUBS, is_point, points,
};
pub use scoring::{fold_hand, match_over, score_hand, taken_points, winners};
pub use state::{Action, Error, Event, IllegalReason, Phase, State, explain};
pub use view::{CardLegality, HeartsView, view};

/// Returns the crate identifier for smoke verification.
///
/// ```
/// assert_eq!(dekki_game_hearts::crate_name(), "dekki-game-hearts");
/// ```
#[must_use]
pub const fn crate_name() -> &'static str {
    "dekki-game-hearts"
}

#[cfg(test)]
mod tests {
    use super::crate_name;

    #[test]
    fn placeholder_smoke() {
        assert_eq!(crate_name(), "dekki-game-hearts");
    }
}
