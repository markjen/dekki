//! One guest-to-account link across the tables the guest belongs to.
//!
//! The state machine is pure: a [`Link`] is created by [`Link::begin`],
//! each table advances through [`Link::transfer`] and [`Link::resolve`],
//! and nothing here touches I/O, chips or the ledger. It ports
//! `spec/AccountLink.tla`:
//!
//! | TLA+ | Rust |
//! | --- | --- |
//! | `begun` | the `Link` exists; the store replays a repeated `request_id` |
//! | `status[t]` | [`TableLink::status`] |
//! | `Transfer(t)` | [`Link::transfer`] |
//! | `Resolve(t, keep)` | [`Link::resolve`] |
//! | `HandPhase(t)` | `hand_in_progress` supplied on each call |
//! | `conflictOwner` | [`LinkMember::owns_table`] becomes [`Conflict::required_choice`] |
//! | `retired` | [`TableLink::retired`] per table |
//! | `stacks` | never read or written: chips are conserved by construction |
//!
//! A transfer never creates a member and never moves chips. When a table
//! holds only the guest membership, the transfer binds that established
//! member ID to the account. When both memberships exist the pair is held
//! until the account holder picks one explicitly; the other is then retired
//! with its ledger and history intact, and the kept ID stays put. A hand in
//! progress defers every retirement until settlement, and a completed table
//! replays a repeated transfer as a no-op, so a lost response is safe to
//! retry. The service applies an [`LinkDecision::Apply`] to the table's
//! `Membership` under the table head version; this machine only records
//! what was decided.

use std::collections::BTreeMap;

use crate::lifecycle::MemberId;
use crate::status::StatusClass;

use super::{KeepMembership, LinkDecision, LinkMember, plan_link};

/// Per-table link outcome, mirroring `status` in `spec/AccountLink.tla`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum TableLinkStatus {
    /// No transfer attempted yet, or a retry is still in flight.
    Pending,
    /// Both memberships exist; the pair waits for an explicit choice.
    Held,
    /// The transfer is decided: nothing remains, or one member was kept.
    Done,
}

/// A conflicting pair held for explicit resolution.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct Conflict {
    /// The current guest membership.
    pub guest: MemberId,
    /// The current account membership.
    pub account: MemberId,
    /// The membership that must be kept when one of the pair owns the table.
    pub required_choice: Option<KeepMembership>,
}

/// Overall link phase, mirroring `AccountLinkPhase` in `account.proto`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LinkPhase {
    /// Transfers without conflicts may still be in progress.
    Pending,
    /// At least one table holds a conflicting pair.
    NeedsResolution,
    /// Every table is decided.
    Complete,
}

/// One table's part in a link.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct TableLink {
    /// The table's transfer outcome.
    pub status: TableLinkStatus,
    /// The conflicting pair, while the table is held.
    pub conflict: Option<Conflict>,
    /// The member kept by a completed transfer, when one applied.
    pub kept: Option<MemberId>,
    /// The member retired by a completed transfer, when one applied.
    pub retired: Option<MemberId>,
    /// Whether a hand was in progress at the last transfer or resolve call.
    /// Advisory only: the service rechecks the phase at commit time.
    pub hand_in_progress: bool,
}

impl TableLink {
    /// A fresh table entry: nothing decided yet.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            status: TableLinkStatus::Pending,
            conflict: None,
            kept: None,
            retired: None,
            hand_in_progress: false,
        }
    }

    /// Whether this table may be resolved now: held and between hands.
    #[must_use]
    pub fn can_resolve(&self) -> bool {
        self.status == TableLinkStatus::Held && !self.hand_in_progress
    }
}

impl Default for TableLink {
    fn default() -> Self {
        Self::new()
    }
}

/// Why a link step was refused. A refused step has no effect.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, thiserror::Error)]
pub enum LinkError {
    /// The link holds no table under this key.
    #[error("the link holds no table under this key")]
    UnknownSession,
    /// The table holds no conflict to resolve.
    #[error("the table holds no conflict to resolve")]
    NotHeld,
    /// The conflicting pair changed since the choice was made. The current
    /// pair is carried so the caller can return it and ask for a fresh
    /// explicit choice.
    #[error("the conflicting pair changed; a fresh choice is required")]
    StaleConflict {
        /// The current guest membership.
        guest: MemberId,
        /// The current account membership.
        account: MemberId,
    },
}

impl LinkError {
    /// The status class this refusal maps to on the wire.
    #[must_use]
    pub const fn status(self) -> StatusClass {
        match self {
            Self::UnknownSession => StatusClass::NotFound,
            Self::NotHeld | Self::StaleConflict { .. } => StatusClass::FailedPrecondition,
        }
    }
}

/// A guest-to-account link: the verified identity bindings plus one
/// per-table transfer outcome.
///
/// `S` is the session key (the table the membership belongs to) and `P`
/// the principal bound to each identity. The caller verifies control of
/// both identities before [`Link::begin`]; this machine only records the
/// verified bindings and the transfer decisions.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(bound(
    serialize = "S: serde::Serialize, P: serde::Serialize",
    deserialize = "S: serde::Deserialize<'de> + Ord, P: serde::Deserialize<'de>"
))]
pub struct Link<S, P> {
    /// Server-assigned link ID, stable across retries.
    id: String,
    /// Client-supplied idempotency key: an exact retry replays the link.
    request_id: String,
    /// The guest principal being upgraded.
    guest: P,
    /// The account principal the guest links to.
    account: P,
    /// One entry per table the guest belongs to.
    tables: BTreeMap<S, TableLink>,
}

impl<S: Ord + Clone, P: Clone> Link<S, P> {
    /// Begin a link over `sessions`. The caller guarantees both identities
    /// are verified and the `request_id` is new; the store replays an exact
    /// retry instead of creating a second link.
    #[must_use]
    pub fn begin(
        id: String,
        request_id: String,
        guest: P,
        account: P,
        sessions: impl IntoIterator<Item = S>,
    ) -> Self {
        Self {
            id,
            request_id,
            guest,
            account,
            tables: sessions
                .into_iter()
                .map(|s| (s, TableLink::new()))
                .collect(),
        }
    }

    /// The server-assigned link ID.
    #[must_use]
    pub fn id(&self) -> &str {
        &self.id
    }

    /// The idempotency key this link was begun with.
    #[must_use]
    pub fn request_id(&self) -> &str {
        &self.request_id
    }

    /// The guest principal being upgraded.
    #[must_use]
    pub fn guest(&self) -> &P {
        &self.guest
    }

    /// The account principal the guest links to.
    #[must_use]
    pub fn account(&self) -> &P {
        &self.account
    }

    /// The table's link entry, if the link covers it.
    #[must_use]
    pub fn table(&self, session: &S) -> Option<&TableLink> {
        self.tables.get(session)
    }

    /// The session keys this link covers, in order.
    #[must_use]
    pub fn sessions(&self) -> Vec<S> {
        self.tables.keys().cloned().collect()
    }

    /// The overall phase, derived from the per-table outcomes.
    #[must_use]
    pub fn phase(&self) -> LinkPhase {
        if self
            .tables
            .values()
            .any(|t| t.status == TableLinkStatus::Held)
        {
            LinkPhase::NeedsResolution
        } else if self
            .tables
            .values()
            .all(|t| t.status == TableLinkStatus::Done)
        {
            LinkPhase::Complete
        } else {
            LinkPhase::Pending
        }
    }

    /// Every held conflict, with its session and whether it may resolve now.
    #[must_use]
    pub fn conflicts(&self) -> Vec<(S, Conflict, bool)> {
        self.tables
            .iter()
            .filter_map(|(session, table)| {
                table
                    .conflict
                    .map(|conflict| (session.clone(), conflict, table.can_resolve()))
            })
            .collect()
    }

    /// Every member retired by a completed transfer, per session.
    #[must_use]
    pub fn retired_members(&self) -> Vec<(S, MemberId)> {
        self.tables
            .iter()
            .filter_map(|(session, table)| table.retired.map(|member| (session.clone(), member)))
            .collect()
    }

    /// Advance one table's transfer against its current memberships.
    /// Replaying a completed table is a no-op. A held pair is re-planned
    /// against the fresh snapshot, so a pair that dissolved on its own
    /// completes without a choice and a changed pair needs a fresh one.
    ///
    /// # Errors
    ///
    /// [`LinkError::UnknownSession`] when the link holds no such table.
    pub fn transfer(
        &mut self,
        session: &S,
        guest_member: Option<LinkMember>,
        account_member: Option<LinkMember>,
        hand_in_progress: bool,
    ) -> Result<LinkDecision, LinkError> {
        let table = self
            .tables
            .get_mut(session)
            .ok_or(LinkError::UnknownSession)?;
        if table.status == TableLinkStatus::Done {
            return Ok(LinkDecision::NoChange);
        }
        table.hand_in_progress = hand_in_progress;
        let decision = plan_link(guest_member, account_member, hand_in_progress, None);
        match decision {
            LinkDecision::Apply { keep, retire } => {
                table.status = TableLinkStatus::Done;
                table.conflict = None;
                table.kept = Some(keep);
                table.retired = retire;
            }
            LinkDecision::Held { guest, account } => {
                // `plan_link` holds only when both memberships are present,
                // so the snapshot members are the held pair.
                let guest_member = guest_member.expect("held pair has a guest member");
                let account_member = account_member.expect("held pair has an account member");
                debug_assert_eq!(guest_member.id, guest);
                debug_assert_eq!(account_member.id, account);
                table.status = TableLinkStatus::Held;
                table.conflict = Some(Conflict {
                    guest,
                    account,
                    required_choice: required_choice(guest_member, account_member),
                });
                table.kept = None;
                table.retired = None;
            }
            LinkDecision::NoChange => {
                table.status = TableLinkStatus::Done;
                table.conflict = None;
                table.kept = None;
                table.retired = None;
            }
            LinkDecision::StaleResolution
            | LinkDecision::WaitForSettlement
            | LinkDecision::OwnerMustRemain => {}
        }
        Ok(decision)
    }

    /// Resolve a held conflict with the explicit choice. The expected pair
    /// must still match the conflict at commit time; a changed pair is
    /// refused and the current pair is returned for a fresh choice.
    ///
    /// # Errors
    ///
    /// [`LinkError::UnknownSession`] for an unknown table,
    /// [`LinkError::NotHeld`] when the table holds no conflict, and
    /// [`LinkError::StaleConflict`] when the pair has changed.
    #[allow(clippy::too_many_arguments)]
    pub fn resolve(
        &mut self,
        session: &S,
        expected_guest: MemberId,
        expected_account: MemberId,
        keep: KeepMembership,
        guest: LinkMember,
        account: LinkMember,
        hand_in_progress: bool,
    ) -> Result<LinkDecision, LinkError> {
        let table = self
            .tables
            .get_mut(session)
            .ok_or(LinkError::UnknownSession)?;
        table.hand_in_progress = hand_in_progress;
        let Some(conflict) = table.conflict else {
            return Err(LinkError::NotHeld);
        };
        if conflict.guest != expected_guest || conflict.account != expected_account {
            return Err(LinkError::StaleConflict {
                guest: conflict.guest,
                account: conflict.account,
            });
        }
        if guest.id != expected_guest || account.id != expected_account {
            return Err(LinkError::StaleConflict {
                guest: guest.id,
                account: account.id,
            });
        }
        let decision = plan_link(
            Some(guest),
            Some(account),
            hand_in_progress,
            Some((expected_guest, expected_account, keep)),
        );
        if let LinkDecision::Apply { keep: kept, retire } = decision {
            table.status = TableLinkStatus::Done;
            table.conflict = None;
            table.kept = Some(kept);
            table.retired = retire;
        }
        Ok(decision)
    }
}

/// The membership that must be kept when one of the pair owns the table:
/// retiring the owner is refused, so the owner's side is required.
fn required_choice(guest: LinkMember, account: LinkMember) -> Option<KeepMembership> {
    match (guest.owns_table, account.owns_table) {
        (true, false) => Some(KeepMembership::Guest),
        (false, true) => Some(KeepMembership::Account),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GUEST: LinkMember = LinkMember {
        id: MemberId(1),
        owns_table: false,
    };
    const ACCOUNT: LinkMember = LinkMember {
        id: MemberId(2),
        owns_table: false,
    };

    fn link() -> Link<u32, &'static str> {
        Link::begin(
            "link-1".to_string(),
            "req-1".to_string(),
            "guest",
            "account",
            [1, 2],
        )
    }

    #[test]
    fn upgrade_without_conflict_keeps_the_guest_member() {
        let mut link = link();
        assert_eq!(link.phase(), LinkPhase::Pending);
        assert_eq!(
            link.transfer(&1, Some(GUEST), None, false),
            Ok(LinkDecision::Apply {
                keep: GUEST.id,
                retire: None,
            })
        );
        let table = link.table(&1).unwrap();
        assert_eq!(table.status, TableLinkStatus::Done);
        assert_eq!(table.kept, Some(GUEST.id));
        assert_eq!(table.retired, None);
        assert_eq!(link.phase(), LinkPhase::Pending);
    }

    #[test]
    fn retry_of_a_completed_transfer_is_a_no_op() {
        let mut link = link();
        link.transfer(&1, Some(GUEST), None, false).unwrap();
        assert_eq!(
            link.transfer(&1, Some(GUEST), None, false),
            Ok(LinkDecision::NoChange)
        );
        assert_eq!(
            link.transfer(&1, None, Some(GUEST), false),
            Ok(LinkDecision::NoChange)
        );
        assert_eq!(link.table(&1).unwrap().kept, Some(GUEST.id));
    }

    #[test]
    fn conflicting_pair_is_held_until_an_explicit_choice() {
        let mut link = link();
        assert_eq!(
            link.transfer(&2, Some(GUEST), Some(ACCOUNT), false),
            Ok(LinkDecision::Held {
                guest: GUEST.id,
                account: ACCOUNT.id,
            })
        );
        assert_eq!(link.phase(), LinkPhase::NeedsResolution);
        assert_eq!(link.conflicts().len(), 1);
        let (session, conflict, can_resolve) = link.conflicts()[0];
        assert_eq!(session, 2);
        assert_eq!(conflict.guest, GUEST.id);
        assert_eq!(conflict.account, ACCOUNT.id);
        assert_eq!(conflict.required_choice, None);
        assert!(can_resolve);
        // No member is lost while held: nothing kept, nothing retired.
        let table = link.table(&2).unwrap();
        assert_eq!(table.kept, None);
        assert_eq!(table.retired, None);
    }

    #[test]
    fn resolve_keeps_the_chosen_member_and_retires_the_other() {
        let mut link = link();
        link.transfer(&2, Some(GUEST), Some(ACCOUNT), false)
            .unwrap();
        assert_eq!(
            link.resolve(
                &2,
                GUEST.id,
                ACCOUNT.id,
                KeepMembership::Account,
                GUEST,
                ACCOUNT,
                false,
            ),
            Ok(LinkDecision::Apply {
                keep: ACCOUNT.id,
                retire: Some(GUEST.id),
            })
        );
        assert_eq!(link.phase(), LinkPhase::Pending);
        assert_eq!(
            link.retired_members(),
            vec![(2, GUEST.id)],
            "the retired ID stays recorded with its history intact"
        );
    }

    #[test]
    fn resolve_refuses_a_changed_pair_and_reports_the_current_one() {
        let mut link = link();
        link.transfer(&2, Some(GUEST), Some(ACCOUNT), false)
            .unwrap();
        let changed = LinkMember {
            id: MemberId(3),
            owns_table: false,
        };
        assert_eq!(
            link.resolve(
                &2,
                GUEST.id,
                MemberId(3),
                KeepMembership::Guest,
                GUEST,
                changed,
                false,
            ),
            Err(LinkError::StaleConflict {
                guest: GUEST.id,
                account: ACCOUNT.id,
            })
        );
        assert_eq!(link.table(&2).unwrap().status, TableLinkStatus::Held);
    }

    #[test]
    fn resolve_refuses_when_nothing_is_held() {
        let mut link = link();
        assert_eq!(
            link.resolve(
                &1,
                GUEST.id,
                ACCOUNT.id,
                KeepMembership::Guest,
                GUEST,
                ACCOUNT,
                false,
            ),
            Err(LinkError::NotHeld)
        );
        assert_eq!(
            link.transfer(&9, Some(GUEST), None, false),
            Err(LinkError::UnknownSession)
        );
    }

    #[test]
    fn hand_in_progress_defers_retirement_until_settlement() {
        let mut link = link();
        link.transfer(&2, Some(GUEST), Some(ACCOUNT), false)
            .unwrap();
        assert_eq!(
            link.resolve(
                &2,
                GUEST.id,
                ACCOUNT.id,
                KeepMembership::Guest,
                GUEST,
                ACCOUNT,
                true,
            ),
            Ok(LinkDecision::WaitForSettlement)
        );
        assert_eq!(link.table(&2).unwrap().status, TableLinkStatus::Held);
        assert!(!link.table(&2).unwrap().can_resolve());
        // Settling the hand lets the same choice commit.
        assert_eq!(
            link.resolve(
                &2,
                GUEST.id,
                ACCOUNT.id,
                KeepMembership::Guest,
                GUEST,
                ACCOUNT,
                false,
            ),
            Ok(LinkDecision::Apply {
                keep: GUEST.id,
                retire: Some(ACCOUNT.id),
            })
        );
    }

    #[test]
    fn owner_membership_is_never_retired() {
        let mut link = link();
        let owner = LinkMember {
            owns_table: true,
            ..ACCOUNT
        };
        assert_eq!(
            link.transfer(&2, Some(GUEST), Some(owner), false),
            Ok(LinkDecision::Held {
                guest: GUEST.id,
                account: ACCOUNT.id,
            })
        );
        let conflict = link.table(&2).unwrap().conflict.unwrap();
        assert_eq!(
            conflict.required_choice,
            Some(KeepMembership::Account),
            "the owner must be kept"
        );
        assert_eq!(
            link.resolve(
                &2,
                GUEST.id,
                ACCOUNT.id,
                KeepMembership::Guest,
                GUEST,
                owner,
                false,
            ),
            Ok(LinkDecision::OwnerMustRemain)
        );
        assert_eq!(link.table(&2).unwrap().status, TableLinkStatus::Held);
    }

    #[test]
    fn link_completes_when_every_table_is_decided() {
        let mut link = link();
        link.transfer(&1, Some(GUEST), None, false).unwrap();
        link.transfer(&2, None, Some(ACCOUNT), false).unwrap();
        assert_eq!(link.phase(), LinkPhase::Complete);
        assert!(link.conflicts().is_empty());
    }
}
