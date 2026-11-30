//! Turn deadlines are scheduled outside the command transaction. A due
//! delivery must match the current hand and turn inside the transaction
//! before any automatic game action is selected (`spec/Timers.tla`).

use std::collections::BTreeMap;
use std::num::NonZeroU64;

use crate::command::RequestId;

/// A turn token is only unique within its hand. The authority epoch fences
/// deliveries after authority changes, and the hand ID fences later hands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct TurnIdentity {
    /// The authority epoch at the time of scheduling.
    pub authority_epoch: u64,
    /// Identifies the hand across game runs in this table.
    pub hand_id: u128,
    /// Matches the expected turn token on the automatic command.
    pub token: NonZeroU64,
}

/// The delivery payload. Allocate its request ID once when the turn starts,
/// and preserve this payload across scheduler retries.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TurnDeadline {
    /// The system command receipt key's request ID.
    pub request_id: RequestId,
    /// The specific turn this deadline can advance.
    pub turn: TurnIdentity,
    /// Earliest time the timeout can be applied, in Unix milliseconds.
    pub due_at_ms: u64,
}

impl TurnDeadline {
    /// Check expiry against the active deadline read in the command
    /// transaction. Supply no deadline after a move or when timers are off.
    #[must_use]
    pub fn can_apply(self, current: Option<Self>, now_ms: u64) -> bool {
        now_ms >= self.due_at_ms && current == Some(self)
    }
}

/// Schedules a timeout by table and turn. Delivery may be delayed or
/// repeated, so consumers must re-check the stored head.
pub trait TimerScheduler<TableId> {
    /// Error produced when the deadline cannot be scheduled.
    type Error;

    /// Schedule this deadline. Rescheduling the same turn replaces its entry.
    ///
    /// # Errors
    ///
    /// The backend could not schedule the deadline.
    fn schedule(&mut self, table: TableId, deadline: TurnDeadline) -> Result<(), Self::Error>;
}

/// Process-local scheduler for a local host. Its caller drives the polling
/// clock and delivers due deadlines through the command processor.
#[derive(Clone, Debug)]
pub struct InProcessTimerScheduler<TableId> {
    pending: BTreeMap<(TableId, TurnIdentity), TurnDeadline>,
}

impl<TableId> Default for InProcessTimerScheduler<TableId> {
    fn default() -> Self {
        Self {
            pending: BTreeMap::new(),
        }
    }
}

impl<TableId: Ord> TimerScheduler<TableId> for InProcessTimerScheduler<TableId> {
    type Error = std::convert::Infallible;

    fn schedule(&mut self, table: TableId, deadline: TurnDeadline) -> Result<(), Self::Error> {
        self.pending.insert((table, deadline.turn), deadline);
        Ok(())
    }
}

impl<TableId: Ord + Clone> InProcessTimerScheduler<TableId> {
    /// Drain due deliveries in deadline order. Later deadlines remain queued.
    pub fn take_due(&mut self, now_ms: u64) -> Vec<(TableId, TurnDeadline)> {
        let mut due = Vec::new();
        self.pending.retain(|(table, _), deadline| {
            if deadline.due_at_ms > now_ms {
                return true;
            }
            due.push((table.clone(), *deadline));
            false
        });
        due.sort_by_key(|(_, deadline)| deadline.due_at_ms);
        due
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn deadline(hand_id: u128, token: u64, due_at_ms: u64) -> TurnDeadline {
        TurnDeadline {
            request_id: RequestId(u128::from(token)),
            turn: TurnIdentity {
                authority_epoch: 1,
                hand_id,
                token: NonZeroU64::new(token).unwrap(),
            },
            due_at_ms,
        }
    }

    #[test]
    fn delivery_cannot_apply_after_the_player_moves() {
        // TimersNoTurnToken.cfg counterexample, states 2 through 5:
        // schedule turn 1, expire it, play turn 1, deliver its stale timeout.
        let first = deadline(1, 1, 100);
        let next = deadline(1, 2, 200);
        assert!(!first.can_apply(Some(first), 99));
        assert!(first.can_apply(Some(first), 100));
        assert!(!first.can_apply(Some(next), 100));
        assert!(!first.can_apply(None, 100));
        assert!(!first.can_apply(
            Some(TurnDeadline {
                due_at_ms: 200,
                ..first
            }),
            100
        ));
    }

    #[test]
    fn duplicate_delivery_cannot_cross_a_hand_or_authority_change() {
        let first = deadline(1, 1, 100);
        assert!(first.can_apply(Some(first), 100));
        let next_hand = deadline(2, 1, 200);
        assert!(!first.can_apply(Some(next_hand), 200));
        let new_authority = TurnIdentity {
            authority_epoch: 2,
            ..first.turn
        };
        assert!(!first.can_apply(
            Some(TurnDeadline {
                turn: new_authority,
                ..first
            }),
            200
        ));
    }

    #[test]
    fn scheduler_drains_due_entries_and_replaces_the_same_turn() {
        let mut scheduler = InProcessTimerScheduler::default();
        let late = deadline(1, 1, 200);
        let early = deadline(1, 1, 100);
        let next = deadline(1, 2, 300);
        scheduler.schedule("a", early).unwrap();
        scheduler.schedule("a", late).unwrap();
        scheduler.schedule("a", next).unwrap();
        scheduler.schedule("b", early).unwrap();

        assert!(scheduler.take_due(99).is_empty());
        assert_eq!(scheduler.take_due(200), [("b", early), ("a", late)]);
        assert!(scheduler.take_due(299).is_empty());
        assert_eq!(scheduler.take_due(300), [("a", next)]);
        assert!(scheduler.take_due(300).is_empty());
    }
}
