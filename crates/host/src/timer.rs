//! The in-process timer scheduler's driver (#95, `spec/Timers.tla`).
//!
//! The scheduler itself lives in [`dekki_table::timer::InProcessTimerScheduler`]:
//! it holds pending deadlines keyed by table and turn. This loop drains
//! the ones that are due and delivers each through
//! [`dekki_service::timer_gcp::execute_timeout`] — the same transaction
//! rules as the Cloud Tasks callback, so a late or duplicate delivery
//! has no effect and a delivery that finds no active deadline commits
//! nothing.
//!
//! Nothing schedules yet: the call sites that create a deadline when a
//! turn starts land with the #73 game-flow slice, and `TimeoutMachine`
//! for `TableMachine` reports no active deadline until then, so the
//! loop is live but inert. The delivery path is nevertheless tested
//! below with a machine that does have a deadline, so the wiring is
//! proven before any deadline exists to fire.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use dekki_service::timer_gcp::{TimeoutOutcome, execute_timeout};
use dekki_store::{Store, TableId};
use dekki_table::command::{Context, Machine};
use dekki_table::timer::{InProcessTimerScheduler, TimeoutMachine, TurnDeadline};
use ring::rand::{SecureRandom, SystemRandom};

/// How often the loop drains due deadlines.
pub const DEFAULT_TIMER_INTERVAL: Duration = Duration::from_secs(1);

/// What one drained delivery did, for the loop's log line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DeliveryOutcome {
    /// Early, stale, actionless, or no active deadline: nothing written.
    NoAction,
    /// The timeout command committed.
    Committed,
    /// The delivery repeated a committed timeout: its receipt replayed.
    Replayed,
    /// The processor refused the timeout; nothing written.
    Refused,
    /// The store failed; the delivery retries on the next tick.
    StoreError,
}

/// The timer loop: a shared scheduler, the store and machine to deliver
/// against, the system principal timeouts commit under, and the poll
/// interval.
pub struct TimerLoop<St, M: Machine> {
    store: Arc<St>,
    machine: M,
    system: M::Principal,
    scheduler: Arc<Mutex<InProcessTimerScheduler<TableId>>>,
    interval: Duration,
}

impl<St, M> TimerLoop<St, M>
where
    M: TimeoutMachine,
    M::Principal: Clone + PartialEq,
    St: Store<M::State, M::Event, M::Principal>,
{
    /// Build the loop over `store` and `machine`, with timeouts
    /// committing under `system` (the host passes
    /// [`dekki_service::timer_gcp::system_principal`]). Returns the loop
    /// and a handle to its scheduler: the future #73 call sites schedule
    /// deadlines through that handle.
    #[must_use]
    pub fn new(
        store: Arc<St>,
        machine: M,
        system: M::Principal,
        interval: Duration,
    ) -> (Self, Arc<Mutex<InProcessTimerScheduler<TableId>>>) {
        let scheduler = Arc::new(Mutex::new(InProcessTimerScheduler::default()));
        (
            Self {
                store,
                machine,
                system,
                scheduler: Arc::clone(&scheduler),
                interval,
            },
            scheduler,
        )
    }

    /// Drain the deadlines due at `now_ms` and deliver each once.
    /// Returns one outcome per drained deadline, in deadline order.
    pub fn deliver_due(&self, now_ms: u64) -> Vec<(TableId, TurnDeadline, DeliveryOutcome)> {
        let due = self
            .scheduler
            .lock()
            .map(|mut scheduler| scheduler.take_due(now_ms))
            .unwrap_or_default();
        let mut outcomes = Vec::with_capacity(due.len());
        for (table, deadline) in due {
            let ctx = delivery_context(now_ms);
            let outcome = match execute_timeout(
                &*self.store,
                &self.machine,
                &table,
                self.system.clone(),
                deadline,
                &ctx,
            ) {
                Ok(TimeoutOutcome::NoAction) => DeliveryOutcome::NoAction,
                Ok(TimeoutOutcome::Committed(_)) => DeliveryOutcome::Committed,
                Ok(TimeoutOutcome::Replayed(_)) => DeliveryOutcome::Replayed,
                Ok(TimeoutOutcome::Refused(_)) => DeliveryOutcome::Refused,
                Err(_) => DeliveryOutcome::StoreError,
            };
            outcomes.push((table, deadline, outcome));
        }
        outcomes
    }

    /// Run until `shutdown` is notified: poll every interval, deliver
    /// what is due, and log each delivery as one structured line.
    pub async fn run_until(&self, shutdown: Arc<tokio::sync::Notify>) {
        let mut ticker = tokio::time::interval(self.interval);
        loop {
            tokio::select! {
                _ = shutdown.notified() => break,
                _ = ticker.tick() => {
                    let now_ms = std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map(|d| d.as_millis() as u64)
                        .unwrap_or(0);
                    for (table, deadline, outcome) in self.deliver_due(now_ms) {
                        log_delivery(&table, deadline, &outcome);
                    }
                }
            }
        }
    }
}

/// A fresh per-delivery context: wall-clock time and delivery entropy.
fn delivery_context(now_ms: u64) -> Context {
    let mut seed = [0u8; 32];
    let _ = SystemRandom::new().fill(&mut seed);
    Context { now_ms, seed }
}

/// A structured log line for one delivery. Table IDs are logged as a
/// truncated hash, like the service's RPC log; tokens never appear.
fn log_delivery(table: &TableId, deadline: TurnDeadline, outcome: &DeliveryOutcome) {
    use sha2::{Digest, Sha256};
    let digest = Sha256::digest(table.0.as_bytes());
    let mut hash = String::with_capacity(12);
    for byte in digest.iter().take(6) {
        hash.push_str(&format!("{byte:02x}"));
    }
    let outcome = match outcome {
        DeliveryOutcome::NoAction => "no_action",
        DeliveryOutcome::Committed => "ok",
        DeliveryOutcome::Replayed => "duplicate",
        DeliveryOutcome::Refused => "refused",
        DeliveryOutcome::StoreError => "unavailable",
    };
    let line = serde_json::json!({
        "event": "timer_deliver",
        "table": hash,
        "token": deadline.turn.token.get(),
        "outcome": outcome,
    });
    println!("{line}");
}

#[cfg(test)]
mod tests {
    use super::*;
    use dekki_store::MemoryStore;
    use dekki_table::command::{
        Applied, Decision, Head, Machine, PayloadDigest, ReceiptKey, Request, RequestId, process,
    };
    use dekki_table::timer::{TimerScheduler, TurnIdentity};
    use std::num::NonZeroU64;

    /// A counting machine with a real deadline, mirroring the timer
    /// module's own test machine: turns 1..=3, each with a deadline at
    /// 100ms, and the automatic action advances the counter.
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
        ) -> Result<Applied<u64, bool>, ()> {
            Ok(Applied {
                state: state + 1,
                events: vec![*system],
            })
        }
    }

    impl TimeoutMachine for Counter {
        fn active_deadline(&self, state: &u64) -> Option<TurnDeadline> {
            self.turn_token(state).map(|token| TurnDeadline {
                request_id: RequestId(u128::from(token)),
                turn: TurnIdentity {
                    authority_epoch: 1,
                    hand_id: 1,
                    token: NonZeroU64::new(token).unwrap(),
                },
                due_at_ms: 100,
            })
        }

        fn automatic_action(&self, _state: &u64) -> Option<((), PayloadDigest)> {
            Some(((), PayloadDigest([1; 32])))
        }
    }

    fn deadline(token: u64, due_at_ms: u64) -> TurnDeadline {
        TurnDeadline {
            request_id: RequestId(u128::from(token)),
            turn: TurnIdentity {
                authority_epoch: 1,
                hand_id: 1,
                token: NonZeroU64::new(token).unwrap(),
            },
            due_at_ms,
        }
    }

    fn head_with_state(store: &MemoryStore<u64, bool, bool>, table: &TableId, state: u64) {
        store.create(table, Head::new(state, 1)).expect("create");
    }

    #[test]
    fn due_deadline_commits_and_a_repeat_is_stale() {
        let store = Arc::new(MemoryStore::<u64, bool, bool>::default());
        let (timer, scheduler) =
            TimerLoop::new(Arc::clone(&store), Counter, true, Duration::from_secs(1));
        let table = TableId("table-1".to_owned());
        head_with_state(&store, &table, 1);
        scheduler
            .lock()
            .unwrap()
            .schedule(table.clone(), deadline(1, 100))
            .unwrap();

        assert!(timer.deliver_due(99).is_empty(), "not due yet");
        let outcomes = timer.deliver_due(100);
        assert_eq!(outcomes.len(), 1);
        assert_eq!(outcomes[0].2, DeliveryOutcome::Committed);
        assert_eq!(store.head(&table).expect("head").state, 2);

        // Delivering the same deadline again is stale — the commit
        // already advanced the turn — so it applies nothing instead of
        // advancing the counter a second time.
        scheduler
            .lock()
            .unwrap()
            .schedule(table.clone(), deadline(1, 100))
            .unwrap();
        let outcomes = timer.deliver_due(100);
        assert_eq!(outcomes.len(), 1);
        assert_eq!(outcomes[0].2, DeliveryOutcome::NoAction);
        assert_eq!(store.head(&table).expect("head").state, 2);
    }

    #[test]
    fn stale_deadline_after_a_player_move_is_a_no_action() {
        let store = Arc::new(MemoryStore::<u64, bool, bool>::default());
        let (timer, scheduler) =
            TimerLoop::new(Arc::clone(&store), Counter, true, Duration::from_secs(1));
        let table = TableId("table-1".to_owned());
        head_with_state(&store, &table, 1);
        // The player moves first: turn token 1 -> 2.
        let head = store.head(&table).expect("head");
        let request = Request {
            key: ReceiptKey {
                principal: false,
                request_id: RequestId(7),
            },
            digest: PayloadDigest([0; 32]),
            expected_version: head.version,
            expected_turn_token: 1,
            authority_epoch: 1,
            command: (),
        };
        let ctx = Context {
            now_ms: 100,
            seed: [0; 32],
        };
        let Decision::Commit(commit) = process(&Counter, &head, None, &request, &ctx) else {
            panic!("player move commits");
        };
        store.commit(&table, head.version, &commit).expect("commit");

        scheduler
            .lock()
            .unwrap()
            .schedule(table.clone(), deadline(1, 100))
            .unwrap();
        let outcomes = timer.deliver_due(100);
        assert_eq!(outcomes.len(), 1);
        assert_eq!(outcomes[0].2, DeliveryOutcome::NoAction);
        assert_eq!(store.head(&table).expect("head").state, 2);
    }
}
