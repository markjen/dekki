//! Turn deadlines are scheduled outside the command transaction. A due
//! delivery must match the current hand and turn inside the transaction
//! before any automatic game action is selected (`spec/Timers.tla`).

pub mod presence;

use std::collections::BTreeMap;
use std::num::NonZeroU64;

use crate::command::{
    Context, Decision, Head, Machine, PayloadDigest, Receipt, ReceiptKey, Request, RequestId,
    process,
};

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

/// Supplies the deadline and the game-specific fallback for an engine head.
pub trait TimeoutMachine: Machine {
    /// The stored deadline for the active hand and turn, if enabled.
    fn active_deadline(&self, state: &Self::State) -> Option<TurnDeadline>;

    /// Choose and digest the automatic action from this same head.
    fn automatic_action(&self, state: &Self::State) -> Option<(Self::Command, PayloadDigest)>;
}

/// A command decision, or no action for an ineligible timeout delivery.
pub type TimeoutDecision<M> = Option<
    Decision<
        <M as Machine>::State,
        <M as Machine>::Event,
        <M as Machine>::Principal,
        <M as Machine>::Error,
    >,
>;

/// Decide what a scheduler delivery does against the authoritative head.
///
/// Callers commit a successful decision against `head.version`. If another
/// writer wins, re-read the head and run this function again with the same
/// delivery and context. Only trusted scheduler code supplies the system
/// principal. An early, disabled, stale, or actionless delivery returns
/// `None` without asking the game to apply a command.
pub fn process_timeout<M: TimeoutMachine>(
    machine: &M,
    head: &Head<M::State>,
    receipt: Option<&Receipt<M::Principal>>,
    system: M::Principal,
    delivery: TurnDeadline,
    ctx: &Context,
) -> TimeoutDecision<M>
where
    M::Principal: Clone + PartialEq,
{
    if delivery.turn.authority_epoch != head.authority_epoch
        || machine.turn_token(&head.state) != Some(delivery.turn.token.get())
        || !delivery.can_apply(machine.active_deadline(&head.state), ctx.now_ms)
    {
        return None;
    }
    let (command, digest) = machine.automatic_action(&head.state)?;
    let request = Request {
        key: ReceiptKey {
            principal: system,
            request_id: delivery.request_id,
        },
        digest,
        expected_version: head.version,
        expected_turn_token: delivery.turn.token.get(),
        authority_epoch: delivery.turn.authority_epoch,
        command,
    };
    Some(process(machine, head, receipt, &request, ctx))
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

    struct Counter;

    impl Machine for Counter {
        type State = u64;
        type Principal = bool;
        type Command = ();
        type Event = bool;
        type Error = ();

        fn turn_token(&self, state: &u64) -> Option<u64> {
            (*state <= 3).then_some(*state)
        }

        fn apply(
            &self,
            state: &u64,
            system: &bool,
            (): &(),
            _ctx: &Context,
        ) -> Result<crate::command::Applied<u64, bool>, ()> {
            Ok(crate::command::Applied {
                state: state + 1,
                events: vec![*system],
            })
        }
    }

    impl TimeoutMachine for Counter {
        fn active_deadline(&self, state: &u64) -> Option<TurnDeadline> {
            self.turn_token(state).map(|token| deadline(1, token, 100))
        }

        fn automatic_action(&self, _state: &u64) -> Option<((), PayloadDigest)> {
            Some(((), PayloadDigest([1; 32])))
        }
    }

    fn player_move(head: &Head<u64>, ctx: &Context) -> Head<u64> {
        let request = Request {
            key: ReceiptKey {
                principal: false,
                request_id: RequestId(u128::from(head.state)),
            },
            digest: PayloadDigest([0; 32]),
            expected_version: head.version,
            expected_turn_token: head.state,
            authority_epoch: head.authority_epoch,
            command: (),
        };
        let Decision::Commit(commit) = process(&Counter, head, None, &request, ctx) else {
            panic!("current player must be able to move");
        };
        assert!(!commit.events[0].event);
        commit.head
    }

    #[test]
    fn scheduler_delivery_rechecks_the_head_after_a_player_wins() {
        let first = deadline(1, 1, 100);
        let head = Head::new(1, 1);
        let early = Context {
            now_ms: 99,
            seed: [0; 32],
        };
        let due = Context {
            now_ms: 100,
            ..early
        };
        assert!(process_timeout(&Counter, &head, None, true, first, &early).is_none());
        let Some(Decision::Commit(timeout)) =
            process_timeout(&Counter, &head, None, true, first, &due)
        else {
            panic!("the timeout may compete for the original head");
        };
        assert_eq!(timeout.receipt.key.request_id, first.request_id);
        assert_eq!(timeout.receipt.expected_turn_token, 1);
        assert!(timeout.events[0].event);
        let player_head = player_move(&head, &due);
        assert!(process_timeout(&Counter, &player_head, None, true, first, &due).is_none());
        assert!(
            process_timeout(
                &Counter,
                &timeout.head,
                Some(&timeout.receipt),
                true,
                first,
                &due
            )
            .is_none()
        );
    }

    #[test]
    fn timer_walk_matches_the_three_turn_model() {
        let ctx = Context {
            now_ms: 100,
            seed: [0; 32],
        };
        for seed in 0_u64..32 {
            let mut sample = seed;
            let mut head = Head::new(1, 1);
            let mut expected_turn = 1;
            for _ in 0..40 {
                sample = sample
                    .wrapping_mul(6_364_136_223_846_793_005)
                    .wrapping_add(1);
                let choice = (sample >> 32) % 4;
                if choice == 0 {
                    if expected_turn <= 3 {
                        head = player_move(&head, &ctx);
                        expected_turn += 1;
                    }
                } else {
                    let delivery = deadline(1, choice, 100);
                    let decision = process_timeout(&Counter, &head, None, true, delivery, &ctx);
                    if choice == expected_turn {
                        let Some(Decision::Commit(commit)) = decision else {
                            panic!("current delivery was refused, seed {seed}");
                        };
                        head = commit.head;
                        expected_turn += 1;
                    } else {
                        assert!(decision.is_none(), "stale delivery applied, seed {seed}");
                    }
                }
                assert_eq!(head.state, expected_turn, "seed {seed}");
                assert_eq!(head.version, expected_turn - 1, "seed {seed}");
            }
        }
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
