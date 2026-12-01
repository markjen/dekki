//! Account deletion decisions for one table, and the cross-table
//! coordinator that retires every membership before the account index
//! entry and credentials are removed.
//!
//! This is the Rust port of the deletion behavior pinned by
//! `spec/PrivacyData.tla` (cross-table ordering) and
//! `spec/Membership.tla` (one table racing a hand), per
//! `docs/privacy-data.md` §3–§4:
//!
//! * per table, a membership retires at once when the table is idle or
//!   the member is on the rail, and at settlement when the member is
//!   seated in a hand in progress;
//! * the account index entry and credentials are removed only after
//!   every table-side retirement has committed — never after the first
//!   one (`spec/alternatives/PrivacyDataEarlyCreds.cfg` shows what
//!   breaks otherwise);
//! * retirement freezes the stack, so the per-table chip total never
//!   moves; the member record's display name becomes the fixed
//!   [`TOMBSTONE_NAME`] at completion, never a user-supplied string.

use std::collections::BTreeMap;

/// The fixed display name a deleted member's record carries. It is a
/// constant, never user-supplied, so it needs no name-safety review
/// (#71). Other players' history renders this where the name was.
pub const TOMBSTONE_NAME: &str = "Deleted player";

/// What one table does with a deletion request for one membership.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeletePlan {
    /// This account holds no membership on the table: nothing to retire.
    NoMembership,
    /// Retire at once: the table is idle, or the member is on the rail.
    CompleteNow,
    /// Record the request and let the member go Away; the membership
    /// retires when the hand in progress settles.
    WaitForSettlement,
    /// The member owns a non-archived table. Deletion archives that
    /// table instead of retiring the owner (privacy-data.md §3); the
    /// archive counts as this table's retirement.
    OwnerMustArchive,
}

/// Decide what one table does with a deletion request, following
/// `Membership.tla` `RequestDelete`: the owner cannot delete while
/// owning the table, a seated member in a hand in progress waits for
/// settlement, and everyone else completes at once.
#[must_use]
pub fn plan_delete(
    is_member: bool,
    owns_table: bool,
    table_archived: bool,
    hand_in_progress: bool,
    seated: bool,
) -> DeletePlan {
    if !is_member {
        return DeletePlan::NoMembership;
    }
    if owns_table && !table_archived {
        return DeletePlan::OwnerMustArchive;
    }
    if hand_in_progress && seated {
        return DeletePlan::WaitForSettlement;
    }
    DeletePlan::CompleteNow
}

/// One table's deletion state in the cross-table coordinator.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TableDeleteState {
    /// A hand is in progress on this table.
    pub playing: bool,
    /// This table's membership has retired.
    pub retired: bool,
    /// The one conserved chip unit is held by the deleting member.
    /// While the membership is live and the table is idle the unit may
    /// move to the other members; retirement freezes it.
    pub stack_mine: bool,
}

impl TableDeleteState {
    /// A live membership on an idle table, holding its chip unit.
    #[must_use]
    pub const fn live() -> Self {
        Self {
            playing: false,
            retired: false,
            stack_mine: true,
        }
    }
}

/// Why the coordinator refused an action.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum CoordinatorError {
    /// No deletion has been requested, or it already completed.
    #[error("no deletion is in progress")]
    NotDeleting,
    /// A deletion has already been requested.
    #[error("deletion already requested")]
    AlreadyDeleting,
    /// The table is unknown to this coordinator.
    #[error("unknown table")]
    UnknownTable,
    /// A hand cannot start on a retired table.
    #[error("the table is retired")]
    Retired,
    /// Completion needs every table-side retirement to have committed.
    #[error("not every table has retired")]
    NotAllRetired,
}

/// The cross-table deletion coordinator: a Rust port of
/// `spec/PrivacyData.tla` over an explicit set of tables. The caller
/// supplies the tables (the account table index enumerates them once it
/// is maintained, #86); the coordinator decides the order and refuses
/// any step that would delete the account index entry or credentials
/// before every retirement commits.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeleteCoordinator<T> {
    tables: BTreeMap<T, TableDeleteState>,
    deleting: bool,
    deleted: bool,
    tombstone: bool,
    acct_index: bool,
    creds: bool,
}

impl<T: Ord + Clone> DeleteCoordinator<T> {
    /// A coordinator over `tables`, each with a live membership.
    /// The account index entry and credentials exist until completion.
    #[must_use]
    pub fn new(tables: impl IntoIterator<Item = T>) -> Self {
        Self {
            tables: tables
                .into_iter()
                .map(|table| (table, TableDeleteState::live()))
                .collect(),
            deleting: false,
            deleted: false,
            tombstone: false,
            acct_index: true,
            creds: true,
        }
    }

    /// The tables this coordinator tracks.
    #[must_use]
    pub fn tables(&self) -> &BTreeMap<T, TableDeleteState> {
        &self.tables
    }

    /// Whether a deletion is in progress.
    #[must_use]
    pub const fn deleting(&self) -> bool {
        self.deleting
    }

    /// Whether the account is deleted.
    #[must_use]
    pub const fn deleted(&self) -> bool {
        self.deleted
    }

    /// Whether the display name is tombstoned.
    #[must_use]
    pub const fn tombstone(&self) -> bool {
        self.tombstone
    }

    /// Whether the account index entry still exists.
    #[must_use]
    pub const fn acct_index(&self) -> bool {
        self.acct_index
    }

    /// Whether the credentials still exist.
    #[must_use]
    pub const fn creds(&self) -> bool {
        self.creds
    }

    /// Whether every table-side retirement has committed.
    #[must_use]
    pub fn ready_to_complete(&self) -> bool {
        self.tables.values().all(|state| state.retired)
    }

    /// Record a deletion request. Nothing is retired, tombstoned, or
    /// removed yet.
    ///
    /// # Errors
    ///
    /// [`CoordinatorError::AlreadyDeleting`] when a deletion is already
    /// in progress or the account is deleted.
    pub fn request(&mut self) -> Result<(), CoordinatorError> {
        if self.deleting || self.deleted {
            return Err(CoordinatorError::AlreadyDeleting);
        }
        self.deleting = true;
        Ok(())
    }

    /// Start a hand on a table. A table may start a hand while deletion
    /// is pending on another table; the pending membership retires when
    /// this hand settles.
    ///
    /// # Errors
    ///
    /// [`CoordinatorError::UnknownTable`] for an untracked table, or
    /// [`CoordinatorError::Retired`] for a retired table.
    pub fn start_hand(&mut self, table: &T) -> Result<(), CoordinatorError> {
        let state = self
            .tables
            .get_mut(table)
            .ok_or(CoordinatorError::UnknownTable)?;
        if state.retired {
            return Err(CoordinatorError::Retired);
        }
        state.playing = true;
        Ok(())
    }

    /// Settle a hand on a table. A pending deletion retires the
    /// membership on this table in the same step, exactly as
    /// `Membership.tla` retires the leaving members at `End`.
    ///
    /// # Errors
    ///
    /// [`CoordinatorError::UnknownTable`] for an untracked table.
    pub fn settle_hand(&mut self, table: &T) -> Result<(), CoordinatorError> {
        let state = self
            .tables
            .get_mut(table)
            .ok_or(CoordinatorError::UnknownTable)?;
        state.playing = false;
        if self.deleting {
            state.retired = true;
        }
        Ok(())
    }

    /// Retire the membership on an idle table at once: the member is on
    /// the rail, or the table is between hands.
    ///
    /// # Errors
    ///
    /// [`CoordinatorError::NotDeleting`] when no deletion is in
    /// progress, [`CoordinatorError::UnknownTable`] for an untracked
    /// table.
    pub fn retire_table(&mut self, table: &T) -> Result<(), CoordinatorError> {
        if !self.deleting {
            return Err(CoordinatorError::NotDeleting);
        }
        let state = self
            .tables
            .get_mut(table)
            .ok_or(CoordinatorError::UnknownTable)?;
        if !state.playing {
            state.retired = true;
        }
        Ok(())
    }

    /// Move the one conserved chip unit between the deleting member and
    /// the other members while the hand is idle and the membership is
    /// live. Retirement freezes the stack, so no transfer is possible
    /// on a retired table.
    ///
    /// # Errors
    ///
    /// [`CoordinatorError::UnknownTable`] for an untracked table.
    pub fn transfer(&mut self, table: &T) -> Result<(), CoordinatorError> {
        let state = self
            .tables
            .get_mut(table)
            .ok_or(CoordinatorError::UnknownTable)?;
        if !state.playing && !state.retired {
            state.stack_mine = !state.stack_mine;
        }
        Ok(())
    }

    /// Complete the deletion: tombstone the name and remove the account
    /// index entry and credentials. Refuses until every table-side
    /// retirement has committed.
    ///
    /// # Errors
    ///
    /// [`CoordinatorError::NotDeleting`] when no deletion is in
    /// progress, or [`CoordinatorError::NotAllRetired`] while any table
    /// still holds a live membership.
    pub fn complete(&mut self) -> Result<(), CoordinatorError> {
        if !self.deleting {
            return Err(CoordinatorError::NotDeleting);
        }
        if !self.ready_to_complete() {
            return Err(CoordinatorError::NotAllRetired);
        }
        self.deleting = false;
        self.deleted = true;
        self.tombstone = true;
        self.acct_index = false;
        self.creds = false;
        Ok(())
    }

    /// The `PrivacyData.tla` invariants, checked as plain assertions so
    /// the seeded random walk can verify them after every step:
    ///
    /// * `AccountDeletionOrdered`: a deleted account has every table
    ///   retired, the tombstone set, and no index entry or credentials;
    /// * `DeletionDefersWhilePlaying`: no deletion completes while any
    ///   table still has a hand in progress with the member unretired;
    /// * `ChipsConserved`: the one unit per table never moves once its
    ///   membership retires, and the total never changes (the unit is
    ///   either held by the deleting member or by the others).
    #[must_use]
    pub fn invariants_hold(&self) -> bool {
        if self.deleted
            && !(self.ready_to_complete() && self.tombstone && !self.acct_index && !self.creds)
        {
            return false;
        }
        if self.deleted
            && self
                .tables
                .values()
                .any(|state| state.playing && !state.retired)
        {
            return false;
        }
        // The unit is exactly one boolean per table by construction; the
        // conservation that matters here is that a retired table's stack
        // never moves again, which `transfer` enforces. The walk checks
        // that separately against the pre-step state.
        true
    }
}

/// Which phase a recorded deletion request is in. The record lives in
/// the account table index under the deleting principal, carried on the
/// per-table retirement commits, so a retry or crash resumes from the
/// committed retirements instead of starting over.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeletionPhase {
    /// Retirements are still in progress; some tables may be waiting
    /// for a hand to settle.
    Pending,
    /// Every table-side retirement has committed and the account index
    /// entry is deleted; the Identity Platform user deletion is still
    /// to run (it happens after the retirements commit, in that order).
    Retired,
    /// The Identity Platform user is deleted too: the deletion is done.
    Complete,
}

/// The durable record of one account-deletion request, keyed by the
/// deleting principal in the account table index.
///
/// The encoding is five `|`-separated fields, `v1|<request_id>|<phase>
/// |<retired table IDs, comma-separated>|<total tables>`. Request IDs
/// and table IDs must not contain `|` or `,`; decoding rejects anything
/// else, so a corrupt entry is refused instead of resumed. `total` is
/// the number of tables the deletion spans, so a status read can report
/// the pending count as `total - retired` without enumerating tables.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeletionRecord {
    /// The request that started this deletion; an exact retry replays
    /// this record instead of retiring twice.
    pub request_id: String,
    /// Where the deletion has reached.
    pub phase: DeletionPhase,
    /// Tables whose retirement has committed, in retirement order.
    pub retired_tables: Vec<String>,
    /// Tables the deletion spans in total.
    pub total_tables: u32,
}

impl DeletionRecord {
    /// A fresh pending record for `request_id` over `total_tables` tables.
    #[must_use]
    pub fn pending(request_id: String, total_tables: u32) -> Self {
        Self {
            request_id,
            phase: DeletionPhase::Pending,
            retired_tables: Vec::new(),
            total_tables,
        }
    }

    /// Encode the record for the keyed index.
    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        let phase = match self.phase {
            DeletionPhase::Pending => "pending",
            DeletionPhase::Retired => "retired",
            DeletionPhase::Complete => "complete",
        };
        format!(
            "v1|{}|{}|{}|{}",
            self.request_id,
            phase,
            self.retired_tables.join(","),
            self.total_tables,
        )
        .into_bytes()
    }

    /// Decode a record from the keyed index.
    ///
    /// Returns `None` for anything that is not exactly one record in
    /// the current encoding, so corrupt entries are never resumed.
    #[must_use]
    pub fn decode(bytes: &[u8]) -> Option<Self> {
        let text = std::str::from_utf8(bytes).ok()?;
        let mut parts = text.split('|');
        if parts.next()? != "v1" {
            return None;
        }
        let request_id = parts.next()?;
        if request_id.is_empty() || request_id.contains(',') || request_id.contains('\n') {
            return None;
        }
        let phase = match parts.next()? {
            "pending" => DeletionPhase::Pending,
            "retired" => DeletionPhase::Retired,
            "complete" => DeletionPhase::Complete,
            _ => return None,
        };
        let retired = parts.next()?;
        let total_tables: u32 = parts.next()?.parse().ok()?;
        if parts.next().is_some() {
            return None;
        }
        let retired_tables = if retired.is_empty() {
            Vec::new()
        } else {
            let tables: Vec<String> = retired.split(',').map(str::to_owned).collect();
            if tables.iter().any(String::is_empty) {
                return None;
            }
            tables
        };
        if retired_tables.len() > total_tables as usize {
            return None;
        }
        Some(Self {
            request_id: request_id.to_owned(),
            phase,
            retired_tables,
            total_tables,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn plan_delete_covers_every_membership_state() {
        // No membership on the table: nothing to retire.
        assert_eq!(
            plan_delete(false, false, false, false, false),
            DeletePlan::NoMembership
        );
        // An owner keeps the table until it is archived; archiving is
        // this table's retirement.
        assert_eq!(
            plan_delete(true, true, false, false, false),
            DeletePlan::OwnerMustArchive
        );
        assert_eq!(
            plan_delete(true, true, true, false, false),
            DeletePlan::CompleteNow,
            "an archived table retires its owner at once"
        );
        // Seated in a hand in progress: wait for settlement.
        assert_eq!(
            plan_delete(true, false, false, true, true),
            DeletePlan::WaitForSettlement
        );
        // On the rail during a hand, or idle: complete at once.
        assert_eq!(
            plan_delete(true, false, false, true, false),
            DeletePlan::CompleteNow
        );
        assert_eq!(
            plan_delete(true, false, false, false, true),
            DeletePlan::CompleteNow
        );
    }

    #[test]
    fn coordinator_completes_only_after_every_table_retires() {
        let mut coordinator = DeleteCoordinator::new(["t1", "t2"]);
        assert_eq!(
            coordinator.complete(),
            Err(CoordinatorError::NotDeleting),
            "nothing requested yet"
        );
        coordinator.request().unwrap();
        assert_eq!(
            coordinator.complete(),
            Err(CoordinatorError::NotAllRetired),
            "no table retired yet"
        );
        coordinator.retire_table(&"t1").unwrap();
        assert_eq!(
            coordinator.complete(),
            Err(CoordinatorError::NotAllRetired),
            "one table still holds a live membership"
        );
        coordinator.retire_table(&"t2").unwrap();
        assert!(coordinator.ready_to_complete());
        coordinator.complete().unwrap();
        assert!(coordinator.deleted());
        assert!(coordinator.tombstone());
        assert!(!coordinator.acct_index());
        assert!(!coordinator.creds());
        assert!(coordinator.invariants_hold());
    }

    #[test]
    fn early_credentials_replay_is_refused() {
        // Counterexample replay for spec/alternatives/PrivacyDataEarlyCreds.cfg:
        // TLC rejects it (exit 12, invariant AccountDeletionOrdered) after
        // RequestDelete -> RetireTable(t1) -> CompleteDelete, i.e. the
        // account completes after the FIRST table retires. The built
        // coordinator must refuse that same step: completing with t2
        // still live would delete the index and credentials while a
        // table still points at the account.
        let mut coordinator = DeleteCoordinator::new(["t1", "t2"]);
        coordinator.request().unwrap();
        coordinator.retire_table(&"t1").unwrap();
        assert_eq!(coordinator.complete(), Err(CoordinatorError::NotAllRetired));
        assert!(!coordinator.deleted());
        assert!(
            coordinator.acct_index(),
            "index entry stays until all retire"
        );
        assert!(coordinator.creds(), "credentials stay until all retire");
        assert!(!coordinator.tombstone(), "no tombstone before completion");
    }

    #[test]
    fn deletion_waits_for_the_hand_to_settle() {
        let mut coordinator = DeleteCoordinator::new(["t1", "t2"]);
        coordinator.request().unwrap();
        coordinator.start_hand(&"t1").unwrap();
        coordinator.retire_table(&"t1").unwrap();
        assert!(
            !coordinator.tables()[&"t1"].retired,
            "an idle retire is a no-op while the hand plays"
        );
        assert_eq!(coordinator.complete(), Err(CoordinatorError::NotAllRetired));
        coordinator.settle_hand(&"t1").unwrap();
        assert!(
            coordinator.tables()[&"t1"].retired,
            "settlement retires the pending membership"
        );
        coordinator.retire_table(&"t2").unwrap();
        coordinator.complete().unwrap();
        assert!(coordinator.invariants_hold());
    }

    #[test]
    fn retirement_freezes_the_stack() {
        let mut coordinator = DeleteCoordinator::new(["t1"]);
        coordinator.request().unwrap();
        coordinator.transfer(&"t1").unwrap();
        assert!(!coordinator.tables()[&"t1"].stack_mine);
        coordinator.retire_table(&"t1").unwrap();
        coordinator.transfer(&"t1").unwrap();
        assert!(
            !coordinator.tables()[&"t1"].stack_mine,
            "a retired stack never moves again"
        );
        coordinator.complete().unwrap();
    }

    #[test]
    fn deletion_record_round_trips_and_rejects_corruption() {
        let record = DeletionRecord {
            request_id: "req-1".to_owned(),
            phase: DeletionPhase::Retired,
            retired_tables: vec!["t1".to_owned(), "t2".to_owned()],
            total_tables: 2,
        };
        let encoded = record.encode();
        assert_eq!(
            DeletionRecord::decode(&encoded),
            Some(record),
            "the record survives the index"
        );
        assert_eq!(
            DeletionRecord::decode(b"v1|req-1|pending||0"),
            Some(DeletionRecord::pending("req-1".to_owned(), 0))
        );
        for corrupt in [
            "v2|req-1|pending||0",
            "v1||pending||0",
            "v1|req-1|done||0",
            "v1|req-1|pending|t1,,t2|2",
            "v1|req-1|pending|t1|extra",
            "v1|req-1|pending",
            "v1|req-1|pending||x",
            "v1|req-1|pending|t1,t2|1",
            "not a record",
        ] {
            assert_eq!(
                DeletionRecord::decode(corrupt.as_bytes()),
                None,
                "{corrupt} must not decode"
            );
        }
        assert_eq!(DeletionRecord::decode(&[0xff, 0xfe]), None);
    }

    /// One random-walk action over a small coordinator.
    #[derive(Clone, Debug)]
    enum WalkAction {
        Request,
        StartHand(usize),
        SettleHand(usize),
        RetireTable(usize),
        Transfer(usize),
        Complete,
    }

    fn walk_strategy() -> impl Strategy<Value = Vec<WalkAction>> {
        let action = prop_oneof![
            Just(WalkAction::Request),
            (0..3usize).prop_map(WalkAction::StartHand),
            (0..3usize).prop_map(WalkAction::SettleHand),
            (0..3usize).prop_map(WalkAction::RetireTable),
            (0..3usize).prop_map(WalkAction::Transfer),
            Just(WalkAction::Complete),
        ];
        prop::collection::vec(action, 0..40)
    }

    proptest! {
        /// Seeded random walk from `PrivacyData.tla`: every action
        /// sequence over three tables keeps the model invariants, and
        /// retirement stays terminal — a retired table's stack never
        /// moves again and a deleted account never comes back.
        #[test]
        fn random_walk_keeps_the_privacy_data_invariants(actions in walk_strategy()) {
            let tables = ["t1", "t2", "t3"];
            let mut coordinator = DeleteCoordinator::new(tables);
            let mut previous = coordinator.clone();
            for action in actions {
                match action {
                    WalkAction::Request => { let _ = coordinator.request(); }
                    WalkAction::StartHand(i) => { let _ = coordinator.start_hand(&tables[i]); }
                    WalkAction::SettleHand(i) => { let _ = coordinator.settle_hand(&tables[i]); }
                    WalkAction::RetireTable(i) => { let _ = coordinator.retire_table(&tables[i]); }
                    WalkAction::Transfer(i) => { let _ = coordinator.transfer(&tables[i]); }
                    WalkAction::Complete => { let _ = coordinator.complete(); }
                }
                prop_assert!(
                    coordinator.invariants_hold(),
                    "invariants broke: {:?}",
                    coordinator
                );
                // RetirementStable: retired stays retired, and a retired
                // stack never moves again.
                for table in tables {
                    if previous.tables()[&table].retired {
                        prop_assert!(
                            coordinator.tables()[&table].retired,
                            "retirement is terminal"
                        );
                        prop_assert_eq!(
                            coordinator.tables()[&table].stack_mine,
                            previous.tables()[&table].stack_mine
                        );
                    }
                }
                // DeletionStable: deleted stays deleted, tombstoned, and
                // without an index entry or credentials.
                if previous.deleted() {
                    prop_assert!(coordinator.deleted(), "deletion is terminal");
                    prop_assert!(coordinator.tombstone(), "tombstone stays");
                    prop_assert!(!coordinator.acct_index(), "index stays deleted");
                    prop_assert!(!coordinator.creds(), "credentials stay deleted");
                }
                previous = coordinator.clone();
            }
            // Completion is exact: it succeeds if and only if a deletion
            // was requested and every table retired.
            let mut again = coordinator.clone();
            let outcome = again.complete();
            if coordinator.deleting() && coordinator.ready_to_complete() {
                prop_assert!(outcome.is_ok(), "ready deletion must complete");
            } else {
                prop_assert!(outcome.is_err(), "unready deletion must refuse");
            }
        }
    }
}
