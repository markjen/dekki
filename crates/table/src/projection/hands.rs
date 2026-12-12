//! Hand summaries: the facts a hand start and its settlement rows in
//! the committed log contribute to `HandSummary`.
//!
//! A hand's ID is derived from its start cursor, so it is stable across
//! reads and unique within its table. A hand with no settlement yet is
//! in progress: its outcome is `HAND_OUTCOME_UNSPECIFIED`, its awards and
//! scores are empty, and `completed_at_unix_ms` is 0 (unset) until
//! settlement rows in the log close it.

use dekki_proto::v1::{GameRules, GameScore, HandOutcome, HandSummary, MemberAmount};

use crate::lifecycle::MemberId;

/// The facts a hand start contributes to its summary.
#[derive(Clone, Debug, PartialEq)]
pub struct HandStart {
    /// Derived from the start cursor: `hand-<cursor>`.
    pub hand_id: String,
    /// 1-based number of the hand within its game run.
    pub hand_number: u64,
    /// The rules pinned for the hand.
    pub rules: GameRules,
    /// The game run the hand belongs to.
    pub game_run_id: String,
    /// Cursor of the `HandStarted` event, for paging.
    pub started_cursor: u64,
    /// The seated members dealt into the hand, as recorded on the
    /// `HandStarted` event (#86). Empty when the log row predates
    /// participant recording: such a hand is unscoped, because
    /// non-participation cannot be proved from the log.
    pub participants: Vec<MemberId>,
}

/// The facts a hand settlement contributes to its summary.
#[derive(Clone, Debug, PartialEq)]
pub struct HandSettlement {
    /// Whether the hand was played or void.
    pub outcome: HandOutcome,
    /// Chip awards per member (empty for score-only games).
    pub awards: Vec<MemberAmount>,
    /// Game scores per member.
    pub scores: Vec<GameScore>,
    /// Wall-clock time the hand completed, in milliseconds since the Unix epoch.
    pub completed_at_unix_ms: u64,
}

/// The hand ID for a hand starting at `start_cursor`.
#[must_use]
pub fn hand_id_for(start_cursor: u64) -> String {
    format!("hand-{start_cursor}")
}

/// Build the wire summary for one hand from its start and optional
/// settlement. Without a settlement the hand is in progress.
#[must_use]
pub fn summarize_hand(start: &HandStart, settlement: Option<&HandSettlement>) -> HandSummary {
    let (outcome, awards, scores, completed_at_unix_ms) = match settlement {
        Some(settlement) => (
            settlement.outcome,
            settlement.awards.clone(),
            settlement.scores.clone(),
            settlement.completed_at_unix_ms,
        ),
        None => (HandOutcome::Unspecified, Vec::new(), Vec::new(), 0),
    };
    HandSummary {
        hand_id: start.hand_id.clone(),
        hand_number: start.hand_number,
        rules: Some(start.rules.clone()),
        outcome: outcome as i32,
        awards,
        scores,
        game_run_id: start.game_run_id.clone(),
        completed_at_unix_ms,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dekki_proto::v1::{Game as ProtoGame, MemberAmount};

    fn rules() -> GameRules {
        GameRules {
            game: ProtoGame::TexasHoldEm as i32,
            rules_version: "1".to_owned(),
            settings: None,
        }
    }

    fn start() -> HandStart {
        HandStart {
            hand_id: hand_id_for(7),
            hand_number: 2,
            rules: rules(),
            game_run_id: "run-abc".to_owned(),
            started_cursor: 7,
            participants: vec![MemberId(1), MemberId(2)],
        }
    }

    #[test]
    fn hand_ids_derive_from_the_start_cursor() {
        assert_eq!(hand_id_for(1), "hand-1");
        assert_eq!(hand_id_for(42), "hand-42");
        assert_ne!(hand_id_for(1), hand_id_for(2));
    }

    #[test]
    fn in_progress_hand_has_no_outcome_or_completion_time() {
        let summary = summarize_hand(&start(), None);
        assert_eq!(summary.hand_id, "hand-7");
        assert_eq!(summary.hand_number, 2);
        assert_eq!(summary.outcome, HandOutcome::Unspecified as i32);
        assert!(summary.awards.is_empty());
        assert!(summary.scores.is_empty());
        assert_eq!(summary.game_run_id, "run-abc");
        assert_eq!(summary.completed_at_unix_ms, 0);
        assert_eq!(summary.rules, Some(rules()));
    }

    #[test]
    fn settled_hand_carries_outcome_awards_and_completion_time() {
        let settlement = HandSettlement {
            outcome: HandOutcome::Played,
            awards: vec![MemberAmount {
                member_id: "2".to_owned(),
                amount: 150,
            }],
            scores: vec![GameScore {
                member_ids: vec!["2".to_owned()],
                points: 1,
            }],
            completed_at_unix_ms: 1_793_000_000_000,
        };
        let summary = summarize_hand(&start(), Some(&settlement));
        assert_eq!(summary.outcome, HandOutcome::Played as i32);
        assert_eq!(summary.awards.len(), 1);
        assert_eq!(summary.awards[0].member_id, "2");
        assert_eq!(summary.awards[0].amount, 150);
        assert_eq!(summary.scores.len(), 1);
        assert_eq!(summary.completed_at_unix_ms, 1_793_000_000_000);
    }
}
