//! Host chip management, ported from `spec/ChipLedger.tla` (#63).
//!
//! The table's chips live in a [`dekki_ledger::Ledger`]: each member's stack,
//! the chips committed to the current hand, the total issued. The head keeps
//! no entry history (#294): each operation returns its entries and the
//! caller appends them to the event log (`TableEvent::ChipAdjusted`), which
//! is the archive. This module is the table-side half of that
//! model: it owns the ledger plus the `default_stack` setting, and it applies
//! the host chip commands [`ChipCommand`] against the [`TableLifecycle`]
//! state that authorizes them.
//!
//! | TLA+ | Rust |
//! | --- | --- |
//! | `CommitHost` `adjust` | [`Chips::apply`] with [`ChipCommand::Adjust`] |
//! | `CommitHost` `adjust`, several at once | [`ChipCommand::BulkAdjust`] |
//! | `default_stack` (table setting) | [`ChipCommand::SetDefaultStack`] |
//! | `CommitHost` `adjust` to the default, several at once | [`ChipCommand::Reset`] |
//! | `CommitHost` `start` | [`Chips::begin_hand`] |
//! | `Bet`, `Retry` | [`Chips::commit`] |
//! | (uncalled excess) | [`Chips::refund`] |
//! | `Settle(awards)` | [`Chips::settle`] |
//! | `log`, `ListChipEntries` | the event log (`TableEvent::ChipAdjusted`); the head keeps no history (#294) |
//!
//! **Authority is re-checked here, at commit.** A host command is drafted
//! from the client's view and this module re-checks, against the lifecycle
//! state being committed, that the actor is the current leader
//! ([`Capability::AdjustChips`] / [`Capability::SetDefaultStack`]), that the
//! table is between hands, and that the target is a member. The ledger then
//! checks phase, bounds and conservation itself, so either check refusing
//! leaves everything unchanged. This is the `CheckAtCommit = TRUE` design in
//! `spec/ChipLedger.tla`; `spec/alternatives/ChipLedgerNoRecheck.cfg` shows
//! what breaks without it.
//!
//! **Settlement is driven by the table service, not by a host command**
//! (#288). The service opens the ledger hand at `BeginHand`, commits each
//! blind, call and wager the module posts (and refunds each uncalled
//! excess) as the hand plays, and settles the module's awards — or refunds
//! the whole pot — at `EndHand`. Those calls are system-driven: the
//! authorizing command (`BeginHand`, `Act`, `EndHand`) is already checked
//! by the machine, so the methods below check only the ledger's own phase
//! and conservation guards. A hand's starting stacks are pinned at the
//! deal, so a chip reset mid-hand would rewrite the stacks under a hand
//! already in play: since #288 a reset is refused during a hand, like the
//! other chip commands (`spec/SettlementIntegration.tla` models the
//! refusal; its mid-hand-reset alternative breaks the settled-stack
//! invariants). The ledger's hand flag and the lifecycle phase stay in
//! step because the service opens and closes them in the same machine
//! transaction.
//!
//! **Bulk review.** A bulk adjustment is one request carrying every change
//! with its own reason. The client presents the whole batch for an explicit
//! review step before submitting it (see `docs/user-flows.md`, stack setup);
//! the engine applies the batch atomically or refuses it as a whole, so a
//! reviewed batch can never land half-applied.

use dekki_ledger::{AdjustKind, Entry, Ledger, LedgerError, Limits, RequestId};
use thiserror::Error;

use crate::StatusClass;
use crate::lifecycle::{Capability, LifecycleError, MemberId, Phase, TableLifecycle, authorize};

/// The most adjustments one bulk command may carry. Each adjustment appends
/// a ledger entry in the same commit, and the commit store caps a
/// transaction at 500 writes, so an oversized batch would pass validation
/// here and then fail nondeterministically at commit. Refusing above this
/// cap keeps the failure clean and deterministic.
pub const MAX_BULK_ADJUSTMENTS: usize = 100;

/// One adjustment inside a bulk command.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Adjustment {
    /// Whose stack changes.
    pub member: MemberId,
    /// Grant, correction or removal.
    pub kind: AdjustKind,
    /// Signed change; the sign must match the kind.
    pub amount: i64,
    /// The host's note; required, non-empty.
    pub note: String,
}

/// A host chip command. Each maps to one `CommitHost` in the model, except
/// [`ChipCommand::BulkAdjust`], which is several adjustments in one commit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ChipCommand {
    /// Grant chips, correct a mistake, or remove chips, between hands.
    Adjust {
        /// Whose stack changes.
        member: MemberId,
        /// Grant, correction or removal.
        kind: AdjustKind,
        /// Signed change; the sign must match the kind.
        amount: i64,
        /// The host's note; required, non-empty.
        note: String,
    },
    /// Set the default stack for newly funded players.
    SetDefaultStack {
        /// The new default, in chips. Must be non-zero and within the table
        /// maximum and the ceiling.
        amount: u64,
    },
    /// Apply several adjustments atomically, with an explicit client-side
    /// review step before submission. Any one failing refuses the whole
    /// batch. At most [`MAX_BULK_ADJUSTMENTS`] adjustments: larger batches
    /// are refused outright, before any of them is applied.
    BulkAdjust {
        /// The adjustments, in order. Must be non-empty.
        adjustments: Vec<Adjustment>,
    },
    /// Restore every funded member's stack to the table's default stack
    /// (#73, admin action). Leader only, between hands: a reset during a
    /// hand is refused since #288, because the hand's starting stacks
    /// are already pinned and a reset would rewrite the stacks under it
    /// (see the module docs). Members with ledger history restore to the
    /// default; members with no entries stay at 0 (they were never
    /// funded); members already at the default are skipped (no entry).
    /// Refused when no default stack is set.
    Reset,
}

/// An event a chip command appends to the table's history. Adjustments
/// surface as `ChipEntry` history rows; the service maps
/// [`ChipEvent::Adjusted`] to the proto `ChipEntry` message.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ChipEvent<S> {
    /// One ledger entry was appended.
    Adjusted(Entry<S, MemberId>),
    /// The default stack changed.
    DefaultStackSet {
        /// The previous default (0 when none was set).
        previous: u64,
        /// The new default.
        amount: u64,
    },
}

/// Why a chip command was refused. A refused command has no effect.
#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum ChipError {
    /// The lifecycle refused the command: not the leader, not a member, the
    /// table is archived, or a hand is in play.
    #[error(transparent)]
    Lifecycle(#[from] LifecycleError),
    /// The ledger refused the command: a bound, a missing reason, a wrong
    /// sign, or a conservation check.
    #[error(transparent)]
    Ledger(#[from] LedgerError),
    /// A bulk adjustment with no adjustments.
    #[error("a bulk adjustment needs at least one change")]
    EmptyBulk,
    /// A chip reset with no default stack set: there is nothing to
    /// restore to. Set a default stack first.
    #[error("no default stack is set to reset to")]
    NoDefaultStack,
    /// A bulk adjustment with more than [`MAX_BULK_ADJUSTMENTS`]
    /// adjustments. Refused before anything is applied: each adjustment is
    /// a ledger write in one commit, and the commit store caps a
    /// transaction at 500 writes.
    #[error("a bulk adjustment holds at most {MAX_BULK_ADJUSTMENTS} changes, got {count}")]
    BulkTooLarge {
        /// How many adjustments the batch carried.
        count: usize,
    },
}

impl ChipError {
    /// The status class this refusal maps to on the wire.
    #[must_use]
    pub const fn status(self) -> StatusClass {
        match self {
            Self::Lifecycle(e) => e.status(),
            Self::Ledger(e) => ledger_status(e),
            Self::EmptyBulk | Self::BulkTooLarge { .. } | Self::NoDefaultStack => {
                StatusClass::InvalidArgument
            }
        }
    }
}

/// The wire status for a [`LedgerError`].
#[must_use]
pub const fn ledger_status(error: LedgerError) -> StatusClass {
    match error {
        LedgerError::HandInProgress
        | LedgerError::NoHandInProgress
        | LedgerError::InsufficientChips
        | LedgerError::ExceedsTableMaximum
        | LedgerError::ExceedsCeiling
        | LedgerError::InvalidLimits
        | LedgerError::SettleMismatch { .. } => StatusClass::FailedPrecondition,
        LedgerError::ZeroAmount | LedgerError::MissingReason | LedgerError::WrongSign => {
            StatusClass::InvalidArgument
        }
        LedgerError::UnknownMember => StatusClass::NotFound,
        LedgerError::RequestReused => StatusClass::AlreadyExists,
        LedgerError::Overflow => StatusClass::OutOfRange,
    }
}

/// A table's chips: its [`Ledger`] plus the default stack for newly funded
/// players. Generic over the session and member keys, like the ledger.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Chips<S> {
    ledger: Ledger<S, MemberId>,
    default_stack: u64,
}

impl<S: Clone> Chips<S> {
    /// An empty chip state for `session` with these limits. The default
    /// stack starts unset (0): no member is funded until the host grants
    /// chips or sets a default.
    ///
    /// # Errors
    ///
    /// [`LedgerError::InvalidLimits`] when the limits are inconsistent.
    pub fn new(session: S, limits: Limits) -> Result<Self, LedgerError> {
        Ok(Self {
            ledger: Ledger::new(session, limits)?,
            default_stack: 0,
        })
    }

    /// The ledger: stacks, escrow and issued total. The head keeps no
    /// entry history (#294) — the entries are returned to the caller.
    #[must_use]
    pub const fn ledger(&self) -> &Ledger<S, MemberId> {
        &self.ledger
    }

    /// The default stack for newly funded players (0 when unset).
    #[must_use]
    pub const fn default_stack(&self) -> u64 {
        self.default_stack
    }

    /// The table's limits.
    #[must_use]
    pub const fn limits(&self) -> Limits {
        self.ledger.limits()
    }

    /// A member's stack (0 for members with no entries).
    #[must_use]
    pub fn stack(&self, member: MemberId) -> u64 {
        self.ledger.stack(member)
    }

    /// Open the next ledger hand (#288, service-driven): the service
    /// calls this from `BeginHand`, in the same machine transaction that
    /// starts the flow's hand, so the ledger's hand flag stays in step
    /// with the lifecycle phase. Clears the per-hand request receipts.
    /// Returns the ledger's hand number.
    ///
    /// # Errors
    ///
    /// [`LedgerError::HandInProgress`] when a hand is already in play.
    pub fn begin_hand(&mut self) -> Result<u32, LedgerError> {
        self.ledger.begin_hand()
    }

    /// Commit `amount` of `member`'s stack into the hand's escrow (#288,
    /// service-driven): one blind, call or wager the module posted. The
    /// `request` identifies the game action that moved the chips (the
    /// flow's turn token); a retry with the same request and amount
    /// returns the original entry and changes nothing.
    ///
    /// # Errors
    ///
    /// [`LedgerError::NoHandInProgress`] when no hand is in play,
    /// [`LedgerError::ZeroAmount`], [`LedgerError::InsufficientChips`],
    /// [`LedgerError::UnknownMember`], or
    /// [`LedgerError::RequestReused`] when the request was used with
    /// another amount.
    pub fn commit(
        &mut self,
        member: MemberId,
        amount: u64,
        request: RequestId,
    ) -> Result<Entry<S, MemberId>, LedgerError> {
        self.ledger.commit(member, amount, request)
    }

    /// Return `amount` of `member`'s escrow to their stack (#288,
    /// service-driven): the uncalled excess the module returned at a
    /// street close.
    ///
    /// # Errors
    ///
    /// [`LedgerError::NoHandInProgress`] when no hand is in play,
    /// [`LedgerError::ZeroAmount`], or
    /// [`LedgerError::InsufficientChips`] when the escrow holds less.
    pub fn refund(
        &mut self,
        member: MemberId,
        amount: u64,
    ) -> Result<Entry<S, MemberId>, LedgerError> {
        self.ledger.refund(member, amount)
    }

    /// Pay the hand's awards from escrow and close the hand (#288,
    /// service-driven): the service calls this from `EndHand` with the
    /// module's outcome awards (a fold win pays the whole pot to its
    /// winner; a showdown pays the pot credits with the odd-chip rule).
    /// An aborted hand is refunded first and settled with no awards,
    /// which closes the hand with nothing left to pay. Returns one entry
    /// per non-zero award, in member order.
    ///
    /// # Errors
    ///
    /// [`LedgerError::NoHandInProgress`] when no hand is in play, or
    /// [`LedgerError::SettleMismatch`] when the awards do not pay out
    /// exactly the chips in the pot.
    pub fn settle(
        &mut self,
        awards: &std::collections::BTreeMap<MemberId, u64>,
    ) -> Result<Vec<Entry<S, MemberId>>, LedgerError> {
        self.ledger.settle(awards)
    }

    /// A member's chips committed to the current hand (#288): the escrow
    /// the service refunds when a hand aborts.
    #[must_use]
    pub fn escrow(&self, member: MemberId) -> u64 {
        self.ledger.escrow(member)
    }

    /// Apply one host chip command, re-checking authority, phase and
    /// membership against `table` at commit time. On success the result is
    /// the next chip state and the events it appends; on refusal nothing
    /// changes. Every command needs the table between hands, including
    /// [`ChipCommand::Reset`] since #288 (a reset during a hand would
    /// rewrite the stacks under the hand's pinned starting stacks).
    ///
    /// # Errors
    ///
    /// [`ChipError::Lifecycle`] when the actor is not the current leader, is
    /// not a member, the table is archived, or a hand is in play;
    /// [`ChipError::Ledger`] when the ledger refuses (bounds, reason, sign,
    /// conservation); [`ChipError::EmptyBulk`] for an empty bulk command;
    /// [`ChipError::BulkTooLarge`] for a bulk command over
    /// [`MAX_BULK_ADJUSTMENTS`] adjustments.
    pub fn apply(
        &self,
        table: &TableLifecycle,
        actor: MemberId,
        command: &ChipCommand,
    ) -> Result<(Self, Vec<ChipEvent<S>>), ChipError> {
        if !table.authority_online() {
            return Err(ChipError::Lifecycle(LifecycleError::HostUnavailable));
        }
        match command {
            ChipCommand::Adjust {
                member,
                kind,
                amount,
                note,
            } => {
                authorize(table, actor, Capability::AdjustChips)?;
                Self::require_idle(table)?;
                Self::require_member(table, *member)?;
                let mut next = self.clone();
                let entry = next.ledger.adjust(actor, *member, *kind, *amount, note)?;
                Ok((next, vec![ChipEvent::Adjusted(entry)]))
            }
            ChipCommand::SetDefaultStack { amount } => {
                authorize(table, actor, Capability::SetDefaultStack)?;
                Self::require_idle(table)?;
                let amount = *amount;
                if amount == 0 {
                    return Err(ChipError::Ledger(LedgerError::ZeroAmount));
                }
                let limits = self.ledger.limits();
                if amount > limits.table_maximum {
                    return Err(ChipError::Ledger(LedgerError::ExceedsTableMaximum));
                }
                if amount > limits.ceiling {
                    return Err(ChipError::Ledger(LedgerError::ExceedsCeiling));
                }
                let previous = self.default_stack;
                let mut next = self.clone();
                next.default_stack = amount;
                Ok((next, vec![ChipEvent::DefaultStackSet { previous, amount }]))
            }
            ChipCommand::BulkAdjust { adjustments } => {
                if adjustments.is_empty() {
                    return Err(ChipError::EmptyBulk);
                }
                if adjustments.len() > MAX_BULK_ADJUSTMENTS {
                    return Err(ChipError::BulkTooLarge {
                        count: adjustments.len(),
                    });
                }
                authorize(table, actor, Capability::AdjustChips)?;
                Self::require_idle(table)?;
                for adjustment in adjustments {
                    Self::require_member(table, adjustment.member)?;
                }
                // Validate and apply against a clone: any one adjustment
                // failing refuses the whole batch, with nothing applied.
                let mut next = self.clone();
                let mut events = Vec::with_capacity(adjustments.len());
                for adjustment in adjustments {
                    let entry = next.ledger.adjust(
                        actor,
                        adjustment.member,
                        adjustment.kind,
                        adjustment.amount,
                        &adjustment.note,
                    )?;
                    events.push(ChipEvent::Adjusted(entry));
                }
                Ok((next, events))
            }
            ChipCommand::Reset => {
                authorize(table, actor, Capability::ResetChips)?;
                // A reset is refused during a hand since #288: the hand's
                // starting stacks are already pinned, and a reset would
                // rewrite the ledger stacks under it, so the settled
                // stacks would no longer match the module's awards
                // (spec/SettlementIntegration.tla). The host ends the
                // hand first, then resets.
                Self::require_idle(table)?;
                let default = self.default_stack;
                if default == 0 {
                    return Err(ChipError::NoDefaultStack);
                }
                // Members with a stack entry restore to the default,
                // including members whose stack has fallen to zero.
                // Zero deltas are skipped: they would append a
                // zero-amount entry, which the ledger refuses.
                let mut next = self.clone();
                let mut events = Vec::new();
                for member in table.members() {
                    let Some(current) = next.ledger.stack_entry(*member) else {
                        continue;
                    };
                    let delta = i64::try_from(default)
                        .map_err(|_| ChipError::Ledger(LedgerError::Overflow))?
                        .checked_sub(
                            i64::try_from(current)
                                .map_err(|_| ChipError::Ledger(LedgerError::Overflow))?,
                        )
                        .ok_or(ChipError::Ledger(LedgerError::Overflow))?;
                    if delta == 0 {
                        continue;
                    }
                    let entry = next.ledger.adjust(
                        actor,
                        *member,
                        AdjustKind::Correction,
                        delta,
                        "reset to default stack",
                    )?;
                    events.push(ChipEvent::Adjusted(entry));
                }
                Ok((next, events))
            }
        }
    }

    fn require_member(table: &TableLifecycle, member: MemberId) -> Result<(), ChipError> {
        if table.members().contains(&member) {
            Ok(())
        } else {
            Err(ChipError::Lifecycle(LifecycleError::NotMember))
        }
    }

    fn require_idle(table: &TableLifecycle) -> Result<(), ChipError> {
        match table.phase() {
            Phase::Idle => Ok(()),
            Phase::Playing => Err(ChipError::Lifecycle(LifecycleError::HandInProgress)),
            Phase::Archived => Err(ChipError::Lifecycle(LifecycleError::Archived)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lifecycle::{Game, LifecycleAction, Mode, TableLifecycle};
    use dekki_ledger::{AMOUNT_CEILING, Limits};

    // Member keys in these tests are the lifecycle's MemberId values.
    type TestChips = Chips<u8>;

    fn table_with_members() -> TableLifecycle {
        let mut table = TableLifecycle::create(Mode::Cloud, MemberId(1));
        table = table
            .apply(LifecycleAction::Join {
                member: MemberId(2),
                invite_epoch: 1,
            })
            .unwrap();
        table
    }

    fn playing_table() -> TableLifecycle {
        let table = table_with_members();
        let table = table
            .apply(LifecycleAction::SelectGame {
                actor: MemberId(1),
                game: Game::Holdem,
            })
            .unwrap();
        table
            .apply(LifecycleAction::BeginHand {
                actor: MemberId(1),
                computers: 0,
            })
            .unwrap()
    }

    fn chips() -> TestChips {
        TestChips::new(7, Limits::default()).unwrap()
    }

    fn chips_with_max(table_maximum: u64) -> TestChips {
        TestChips::new(
            7,
            Limits {
                table_maximum,
                ceiling: AMOUNT_CEILING,
            },
        )
        .unwrap()
    }

    // The production ledger instantiation must be serializable, so the
    // Firestore adapter can encode the real head type (#294): the bench
    // measures a `Ledger<u32, usize>` stand-in instead, because
    // `dekki-ledger` cannot depend on `dekki-table`.
    #[test]
    fn production_ledger_head_is_serializable() {
        fn assert_serialize<T: serde::Serialize>() {}
        assert_serialize::<Ledger<String, MemberId>>();
    }

    fn grant(member: MemberId, amount: i64) -> ChipCommand {
        ChipCommand::Adjust {
            member,
            kind: AdjustKind::Grant,
            amount,
            note: "welcome chips".to_string(),
        }
    }

    #[test]
    fn leader_grant_appends_entry() {
        let table = table_with_members();
        let (next, events) = chips()
            .apply(&table, MemberId(1), &grant(MemberId(2), 100))
            .unwrap();
        assert_eq!(next.stack(MemberId(2)), 100);
        assert_eq!(next.ledger().issued(), 100);
        assert!(next.ledger().is_conserved());
        assert_eq!(events.len(), 1);
        match &events[0] {
            ChipEvent::Adjusted(entry) => {
                assert_eq!(entry.member, MemberId(2));
                assert_eq!(entry.amount, 100);
                assert_eq!(entry.balance, 100);
                assert_eq!(entry.seq, 1);
                // The history names the acting leader, not just the target:
                // after a leadership transfer the row still says who acted.
                assert_eq!(entry.actor, Some(MemberId(1)));
            }
            ChipEvent::DefaultStackSet { .. } => panic!("unexpected event"),
        }
    }

    #[test]
    fn non_leader_adjust_is_refused() {
        let table = table_with_members();
        let err = chips()
            .apply(&table, MemberId(2), &grant(MemberId(2), 100))
            .unwrap_err();
        assert_eq!(err, ChipError::Lifecycle(LifecycleError::PermissionDenied));
        assert_eq!(err.status(), StatusClass::PermissionDenied);
    }

    #[test]
    fn adjust_refused_during_hand() {
        let table = playing_table();
        let err = chips()
            .apply(&table, MemberId(1), &grant(MemberId(2), 100))
            .unwrap_err();
        assert_eq!(err, ChipError::Lifecycle(LifecycleError::HandInProgress));
        assert_eq!(err.status(), StatusClass::FailedPrecondition);
    }

    #[test]
    fn adjust_refused_for_non_member() {
        let table = table_with_members();
        let err = chips()
            .apply(&table, MemberId(1), &grant(MemberId(9), 100))
            .unwrap_err();
        assert_eq!(err, ChipError::Lifecycle(LifecycleError::NotMember));
        assert_eq!(err.status(), StatusClass::PermissionDenied);
    }

    #[test]
    fn adjust_wrong_sign_missing_reason_and_zero_are_refused() {
        let table = table_with_members();
        let base = chips();
        let removal_as_grant = ChipCommand::Adjust {
            member: MemberId(2),
            kind: AdjustKind::Grant,
            amount: -10,
            note: "oops".to_string(),
        };
        assert_eq!(
            base.apply(&table, MemberId(1), &removal_as_grant)
                .unwrap_err(),
            ChipError::Ledger(LedgerError::WrongSign)
        );
        let no_reason = ChipCommand::Adjust {
            member: MemberId(2),
            kind: AdjustKind::Grant,
            amount: 10,
            note: "   ".to_string(),
        };
        assert_eq!(
            base.apply(&table, MemberId(1), &no_reason).unwrap_err(),
            ChipError::Ledger(LedgerError::MissingReason)
        );
        assert_eq!(
            base.apply(&table, MemberId(1), &grant(MemberId(2), 0))
                .unwrap_err(),
            ChipError::Ledger(LedgerError::ZeroAmount)
        );
        // Nothing applied by any of the refusals.
        assert_eq!(base.ledger().issued(), 0);
    }

    #[test]
    fn correction_and_removal() {
        let table = table_with_members();
        let (next, events) = chips()
            .apply(&table, MemberId(1), &grant(MemberId(2), 100))
            .unwrap();
        let mut count = events.len();
        let (next, events) = next
            .apply(
                &table,
                MemberId(1),
                &ChipCommand::Adjust {
                    member: MemberId(2),
                    kind: AdjustKind::Correction,
                    amount: -20,
                    note: "over-dealt".to_string(),
                },
            )
            .unwrap();
        count += events.len();
        assert_eq!(next.stack(MemberId(2)), 80);
        let (next, events) = next
            .apply(
                &table,
                MemberId(1),
                &ChipCommand::Adjust {
                    member: MemberId(2),
                    kind: AdjustKind::Removal,
                    amount: -80,
                    note: "cash out".to_string(),
                },
            )
            .unwrap();
        count += events.len();
        assert_eq!(next.stack(MemberId(2)), 0);
        assert_eq!(next.ledger().issued(), 0);
        assert!(next.ledger().is_conserved());
        assert_eq!(count, 3, "one event per adjustment");
    }

    #[test]
    fn grant_above_table_maximum_is_refused() {
        let table = table_with_members();
        let err = chips_with_max(50)
            .apply(&table, MemberId(1), &grant(MemberId(2), 60))
            .unwrap_err();
        assert_eq!(err, ChipError::Ledger(LedgerError::ExceedsTableMaximum));
    }

    #[test]
    fn set_default_stack() {
        let table = table_with_members();
        let (next, events) = chips()
            .apply(
                &table,
                MemberId(1),
                &ChipCommand::SetDefaultStack { amount: 500 },
            )
            .unwrap();
        assert_eq!(next.default_stack(), 500);
        assert_eq!(next.ledger().issued(), 0, "setting issues no chips");
        assert_eq!(
            events,
            vec![ChipEvent::DefaultStackSet {
                previous: 0,
                amount: 500
            }]
        );
    }

    #[test]
    fn set_default_stack_refusals() {
        let table = table_with_members();
        let base = chips_with_max(50);
        assert_eq!(
            base.apply(
                &table,
                MemberId(1),
                &ChipCommand::SetDefaultStack { amount: 0 },
            )
            .unwrap_err(),
            ChipError::Ledger(LedgerError::ZeroAmount)
        );
        assert_eq!(
            base.apply(
                &table,
                MemberId(1),
                &ChipCommand::SetDefaultStack { amount: 60 },
            )
            .unwrap_err(),
            ChipError::Ledger(LedgerError::ExceedsTableMaximum)
        );
        assert_eq!(
            base.apply(
                &table,
                MemberId(2),
                &ChipCommand::SetDefaultStack { amount: 10 },
            )
            .unwrap_err(),
            ChipError::Lifecycle(LifecycleError::PermissionDenied)
        );
        let playing = playing_table();
        assert_eq!(
            base.apply(
                &playing,
                MemberId(1),
                &ChipCommand::SetDefaultStack { amount: 10 },
            )
            .unwrap_err(),
            ChipError::Lifecycle(LifecycleError::HandInProgress)
        );
    }

    #[test]
    fn bulk_adjust_applies_all_atomically() {
        let table = table_with_members();
        let (next, events) = chips()
            .apply(
                &table,
                MemberId(1),
                &ChipCommand::BulkAdjust {
                    adjustments: vec![
                        Adjustment {
                            member: MemberId(1),
                            kind: AdjustKind::Grant,
                            amount: 100,
                            note: "host".to_string(),
                        },
                        Adjustment {
                            member: MemberId(2),
                            kind: AdjustKind::Grant,
                            amount: 250,
                            note: "host".to_string(),
                        },
                    ],
                },
            )
            .unwrap();
        assert_eq!(next.stack(MemberId(1)), 100);
        assert_eq!(next.stack(MemberId(2)), 250);
        assert_eq!(next.ledger().issued(), 350);
        assert!(next.ledger().is_conserved());
        assert_eq!(events.len(), 2);
        // Both entries name the acting leader, even the one that funds the
        // leader themself and the one that funds another member.
        for event in &events {
            match event {
                ChipEvent::Adjusted(entry) => assert_eq!(entry.actor, Some(MemberId(1))),
                ChipEvent::DefaultStackSet { .. } => panic!("unexpected event"),
            }
        }
    }

    #[test]
    fn bulk_adjust_refuses_whole_batch_on_one_failure() {
        let table = table_with_members();
        let base = chips_with_max(50);
        let err = base
            .apply(
                &table,
                MemberId(1),
                &ChipCommand::BulkAdjust {
                    adjustments: vec![
                        Adjustment {
                            member: MemberId(1),
                            kind: AdjustKind::Grant,
                            amount: 40,
                            note: "ok".to_string(),
                        },
                        Adjustment {
                            member: MemberId(2),
                            kind: AdjustKind::Grant,
                            amount: 60,
                            note: "over the maximum".to_string(),
                        },
                    ],
                },
            )
            .unwrap_err();
        assert_eq!(err, ChipError::Ledger(LedgerError::ExceedsTableMaximum));
        // The first, valid adjustment did not land either.
        assert_eq!(base.stack(MemberId(1)), 0);
        assert_eq!(base.ledger().issued(), 0);
    }

    #[test]
    fn empty_bulk_is_refused() {
        let table = table_with_members();
        let err = chips()
            .apply(
                &table,
                MemberId(1),
                &ChipCommand::BulkAdjust {
                    adjustments: vec![],
                },
            )
            .unwrap_err();
        assert_eq!(err, ChipError::EmptyBulk);
        assert_eq!(err.status(), StatusClass::InvalidArgument);
    }

    #[test]
    fn bulk_adjust_size_cap() {
        let table = table_with_members();
        // Exactly MAX_BULK_ADJUSTMENTS adjustments land.
        let at_cap = ChipCommand::BulkAdjust {
            adjustments: (0..MAX_BULK_ADJUSTMENTS)
                .map(|i| Adjustment {
                    member: if i % 2 == 0 { MemberId(1) } else { MemberId(2) },
                    kind: AdjustKind::Grant,
                    amount: 1,
                    note: "bulk".to_string(),
                })
                .collect(),
        };
        let (next, events) = chips().apply(&table, MemberId(1), &at_cap).unwrap();
        assert_eq!(events.len(), MAX_BULK_ADJUSTMENTS);
        assert_eq!(next.stack(MemberId(1)), (MAX_BULK_ADJUSTMENTS / 2) as u64);
        assert_eq!(next.stack(MemberId(2)), (MAX_BULK_ADJUSTMENTS / 2) as u64);
        // One more is refused outright, before anything is applied.
        let over_cap = ChipCommand::BulkAdjust {
            adjustments: (0..=MAX_BULK_ADJUSTMENTS)
                .map(|i| Adjustment {
                    member: if i % 2 == 0 { MemberId(1) } else { MemberId(2) },
                    kind: AdjustKind::Grant,
                    amount: 1,
                    note: "bulk".to_string(),
                })
                .collect(),
        };
        let base = chips();
        let err = base.apply(&table, MemberId(1), &over_cap).unwrap_err();
        assert_eq!(
            err,
            ChipError::BulkTooLarge {
                count: MAX_BULK_ADJUSTMENTS + 1
            }
        );
        assert_eq!(err.status(), StatusClass::InvalidArgument);
        assert_eq!(base.ledger().issued(), 0);
    }

    #[test]
    fn deposed_leader_cannot_commit_a_stale_adjust() {
        // The re-check from ChipLedger's NoRecheck alternative: the owner
        // leads while present; once the owner disconnects, a connected
        // member leads, and the owner's draft is refused at commit.
        let mut table = table_with_members();
        table = table.disconnect(MemberId(1), 0).unwrap();
        assert_eq!(table.leader(), Some(MemberId(2)));
        let err = chips()
            .apply(&table, MemberId(1), &grant(MemberId(2), 100))
            .unwrap_err();
        assert_eq!(err, ChipError::Lifecycle(LifecycleError::PermissionDenied));
        // The acting leader can.
        let (next, events) = chips()
            .apply(&table, MemberId(2), &grant(MemberId(2), 100))
            .unwrap();
        assert_eq!(next.stack(MemberId(2)), 100);
        // The new leader's grant is attributed to them, not the old leader.
        assert_eq!(events.len(), 1);
        match &events[0] {
            ChipEvent::Adjusted(entry) => assert_eq!(entry.actor, Some(MemberId(2))),
            ChipEvent::DefaultStackSet { .. } => panic!("unexpected event"),
        }
    }

    #[test]
    fn reset_restores_funded_members_to_the_default() {
        let table = table_with_members();
        let (chips, _) = chips()
            .apply(
                &table,
                MemberId(1),
                &ChipCommand::SetDefaultStack { amount: 500 },
            )
            .unwrap();
        let (chips, _) = chips
            .apply(&table, MemberId(1), &grant(MemberId(1), 700))
            .unwrap();
        let (chips, _) = chips
            .apply(&table, MemberId(1), &grant(MemberId(2), 100))
            .unwrap();
        let (chips, _) = chips
            .apply(
                &table,
                MemberId(1),
                &ChipCommand::Adjust {
                    member: MemberId(2),
                    kind: AdjustKind::Removal,
                    amount: -100,
                    note: "cash out".to_owned(),
                },
            )
            .unwrap();
        assert_eq!(chips.stack(MemberId(2)), 0);
        let (next, events) = chips
            .apply(&table, MemberId(1), &ChipCommand::Reset)
            .unwrap();
        assert_eq!(next.stack(MemberId(1)), 500);
        assert_eq!(next.stack(MemberId(2)), 500);
        assert_eq!(next.ledger().issued(), 1000);
        assert!(next.ledger().is_conserved());
        assert_eq!(events.len(), 2);
        // Each entry is a correction to the default, named as a reset.
        for event in &events {
            match event {
                ChipEvent::Adjusted(entry) => {
                    assert_eq!(entry.actor, Some(MemberId(1)));
                    assert_eq!(entry.balance, 500);
                }
                ChipEvent::DefaultStackSet { .. } => panic!("unexpected event"),
            }
        }
    }

    #[test]
    fn reset_skips_unfunded_members_and_members_already_at_default() {
        let table = table_with_members();
        let (chips, _) = chips()
            .apply(
                &table,
                MemberId(1),
                &ChipCommand::SetDefaultStack { amount: 500 },
            )
            .unwrap();
        let (chips, _) = chips
            .apply(&table, MemberId(1), &grant(MemberId(1), 500))
            .unwrap();
        // Member 2 has no entries; member 1 is already at the default.
        let (next, events) = chips
            .apply(&table, MemberId(1), &ChipCommand::Reset)
            .unwrap();
        assert_eq!(next.stack(MemberId(1)), 500);
        assert_eq!(next.stack(MemberId(2)), 0, "never funded, stays at 0");
        assert!(events.is_empty(), "no delta, no entry");
        assert_eq!(next.ledger().issued(), 500);
        assert!(next.ledger().is_conserved());
    }

    #[test]
    fn reset_is_refused_mid_hand() {
        // Counterexample replay for
        // spec/alternatives/SettlementIntegrationMidHandReset.cfg (expects
        // SettledStacksReflectAwards): a reset in the middle of a hand
        // would rewrite the stacks under the hand's pinned starting
        // stacks, so the settled stacks would no longer match the
        // module's awards. The reset is refused; the host ends the hand
        // first, then resets.
        let idle = table_with_members();
        let (chips, _) = chips()
            .apply(
                &idle,
                MemberId(1),
                &ChipCommand::SetDefaultStack { amount: 500 },
            )
            .unwrap();
        let (chips, _) = chips
            .apply(&idle, MemberId(1), &grant(MemberId(2), 100))
            .unwrap();
        let playing = playing_table();
        let err = chips
            .apply(&playing, MemberId(1), &ChipCommand::Reset)
            .unwrap_err();
        assert_eq!(err, ChipError::Lifecycle(LifecycleError::HandInProgress));
        assert_eq!(err.status(), StatusClass::FailedPrecondition);
        assert_eq!(chips.stack(MemberId(2)), 100, "nothing applied");
        assert!(chips.ledger().is_conserved());
    }

    #[test]
    fn settlement_commits_bets_and_pays_awards() {
        // The service path (#288) at the chips layer: open the hand,
        // commit the blinds and a call, settle the showdown awards.
        let idle = table_with_members();
        let (chips, _) = chips()
            .apply(&idle, MemberId(1), &grant(MemberId(1), 100))
            .unwrap();
        let (mut chips, _) = chips
            .apply(&idle, MemberId(1), &grant(MemberId(2), 100))
            .unwrap();
        assert_eq!(chips.begin_hand().unwrap(), 1);
        // Blinds: seat 1 posts 1, seat 2 posts 2; seat 1 calls 1.
        let commits = [
            chips.commit(MemberId(1), 1, RequestId(1)).unwrap(),
            chips.commit(MemberId(2), 2, RequestId(1)).unwrap(),
            chips.commit(MemberId(1), 1, RequestId(2)).unwrap(),
        ];
        assert_eq!(chips.stack(MemberId(1)), 98);
        assert_eq!(chips.stack(MemberId(2)), 98);
        assert_eq!(chips.escrow(MemberId(1)), 2);
        assert_eq!(chips.escrow(MemberId(2)), 2);
        assert!(chips.ledger().is_conserved());
        // A retry with the same request and amount returns the original
        // entry and changes nothing.
        let before = (chips.stack(MemberId(1)), chips.escrow(MemberId(1)));
        let retry = chips.commit(MemberId(1), 1, RequestId(2)).unwrap();
        assert_eq!(retry.amount, -1);
        assert_eq!(retry, commits[2], "the retry replays the logged entry");
        assert_eq!(
            (chips.stack(MemberId(1)), chips.escrow(MemberId(1))),
            before,
            "no duplicate entry"
        );
        // Showdown: seat 2 wins the 4-chip pot.
        let awards = chips
            .settle(&std::collections::BTreeMap::from([(MemberId(2), 4)]))
            .unwrap();
        assert_eq!(awards.len(), 1);
        assert_eq!(awards[0].member, MemberId(2));
        assert_eq!(awards[0].amount, 4);
        assert_eq!(awards[0].hand, Some(1));
        assert_eq!(chips.stack(MemberId(1)), 98);
        assert_eq!(chips.stack(MemberId(2)), 102);
        assert_eq!(chips.ledger().hand(), None, "the hand is closed");
        assert!(chips.ledger().is_conserved());
        // The hand's entries carry its hand number; the grants do not.
        assert!(
            commits.iter().all(|entry| entry.hand == Some(1)),
            "commits carry the hand"
        );
    }

    #[test]
    fn settlement_refunds_an_aborted_hand() {
        // The service path (#288) for an aborted hand: refund every
        // escrow, then settle with no awards to close the hand.
        let idle = table_with_members();
        let (chips, _) = chips()
            .apply(&idle, MemberId(1), &grant(MemberId(1), 100))
            .unwrap();
        let (mut chips, _) = chips
            .apply(&idle, MemberId(1), &grant(MemberId(2), 100))
            .unwrap();
        chips.begin_hand().unwrap();
        chips.commit(MemberId(1), 10, RequestId(1)).unwrap();
        chips.commit(MemberId(2), 10, RequestId(1)).unwrap();
        for member in [MemberId(1), MemberId(2)] {
            let held = chips.escrow(member);
            if held > 0 {
                chips.refund(member, held).unwrap();
            }
        }
        let closed = chips.settle(&std::collections::BTreeMap::new()).unwrap();
        assert!(closed.is_empty(), "no awards on an aborted hand");
        assert_eq!(chips.stack(MemberId(1)), 100);
        assert_eq!(chips.stack(MemberId(2)), 100);
        assert_eq!(chips.ledger().hand(), None, "the hand is closed");
        assert!(chips.ledger().is_conserved());
    }

    #[test]
    fn reset_is_leader_only() {
        let table = table_with_members();
        let (chips, _) = chips()
            .apply(
                &table,
                MemberId(1),
                &ChipCommand::SetDefaultStack { amount: 500 },
            )
            .unwrap();
        let err = chips
            .apply(&table, MemberId(2), &ChipCommand::Reset)
            .unwrap_err();
        assert_eq!(err, ChipError::Lifecycle(LifecycleError::PermissionDenied));
    }

    #[test]
    fn reset_without_a_default_is_refused() {
        let table = table_with_members();
        let (chips, _) = chips()
            .apply(&table, MemberId(1), &grant(MemberId(2), 100))
            .unwrap();
        let err = chips
            .apply(&table, MemberId(1), &ChipCommand::Reset)
            .unwrap_err();
        assert_eq!(err, ChipError::NoDefaultStack);
        assert_eq!(err.status(), StatusClass::InvalidArgument);
        assert_eq!(chips.stack(MemberId(2)), 100, "nothing applied");
    }

    #[test]
    fn ledger_error_statuses() {
        assert_eq!(
            ChipError::Ledger(LedgerError::HandInProgress).status(),
            StatusClass::FailedPrecondition
        );
        assert_eq!(
            ChipError::Ledger(LedgerError::MissingReason).status(),
            StatusClass::InvalidArgument
        );
        assert_eq!(
            ChipError::Ledger(LedgerError::UnknownMember).status(),
            StatusClass::NotFound
        );
        assert_eq!(
            ChipError::Ledger(LedgerError::RequestReused).status(),
            StatusClass::AlreadyExists
        );
        assert_eq!(
            ChipError::Ledger(LedgerError::Overflow).status(),
            StatusClass::OutOfRange
        );
    }
}
