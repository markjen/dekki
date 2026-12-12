//! Membership admission, voluntary leave and owner removal.

use std::collections::{BTreeMap, BTreeSet};

use super::{Capability, LifecycleAction, LifecycleError, MemberId, Mode, Phase, TableLifecycle};
use crate::account::{KeepMembership, LinkDecision, LinkMember, plan_link};

/// Access status for one stable membership ID.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MemberState {
    /// Can access live table state under the normal rules.
    Active,
    /// Away for the rest of this hand, with retirement queued.
    Leaving,
    /// Retained for historical references only.
    Retired,
}

/// Membership history plus the current live table lifecycle.
///
/// Commit changes with the table head. The caller clears seats for retired
/// IDs and leaves their ledger balances and history intact. Use `can_access_live`
/// before projecting a live view or admitting a seat or ledger operation.
/// What requesting account deletion does to one membership
/// (`spec/Membership.tla` `RequestDelete`, `docs/privacy-data.md` §4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeleteOutcome {
    /// The membership retired at once; the caller tombstones the name.
    Completed,
    /// The member went Away for the rest of this hand; the membership
    /// retires when the hand settles, and the caller tombstones the
    /// name then.
    PendingUntilSettlement,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(bound(deserialize = "P: serde::Deserialize<'de> + Ord"))]
pub struct Membership<P> {
    table: TableLifecycle,
    principals: BTreeMap<MemberId, P>,
    /// Stored as pairs: a principal has no JSON object-key form.
    #[serde(with = "crate::serde_pairs")]
    retired_at: BTreeMap<P, u32>,
    leaving: BTreeSet<MemberId>,
    /// Members whose deletion is pending until the hand in progress
    /// settles. A pending member is always in `leaving`.
    pending_delete: BTreeSet<MemberId>,
    /// Members whose pending deletion completed at a settlement.
    /// Drained by [`Self::take_completed_deletions`]; the caller
    /// tombstones their display names.
    completed_delete: BTreeSet<MemberId>,
}

impl<P: Ord + Clone> Membership<P> {
    /// Create a table and bind the owner’s stable member ID to their principal.
    #[must_use]
    pub fn create(mode: Mode, owner: MemberId, principal: P) -> Self {
        Self {
            table: TableLifecycle::create(mode, owner),
            principals: BTreeMap::from([(owner, principal)]),
            retired_at: BTreeMap::new(),
            leaving: BTreeSet::new(),
            pending_delete: BTreeSet::new(),
            completed_delete: BTreeSet::new(),
        }
    }

    /// Current authoritative lifecycle for this membership state.
    #[must_use]
    pub const fn table(&self) -> &TableLifecycle {
        &self.table
    }

    /// Update local authority availability without advancing the command version.
    pub fn set_authority_online(&mut self, online: bool) {
        self.table = self.table.with_authority_online(online);
    }

    /// The member’s current status, if its ID has been assigned.
    #[must_use]
    pub fn state(&self, member: MemberId) -> Option<MemberState> {
        if !self.principals.contains_key(&member) {
            None
        } else if self.leaving.contains(&member) {
            Some(MemberState::Leaving)
        } else if self.table.members.contains(&member) {
            Some(MemberState::Active)
        } else {
            Some(MemberState::Retired)
        }
    }

    /// Whether this authenticated member can use the live table.
    #[must_use]
    pub fn can_access_live(&self, member: MemberId) -> bool {
        self.state(member) == Some(MemberState::Active)
    }

    /// Resolve an authenticated principal to their current live membership ID.
    ///
    /// Resolution is by principal identity (`issuer`, `subject`) only
    /// (#292): the same user presenting as a guest or under another
    /// sign-in provider resolves to the same member, because `Principal`
    /// equality ignores kind.
    #[must_use]
    pub fn active_member(&self, principal: &P) -> Option<MemberId> {
        self.table.members.iter().copied().find(|member| {
            !self.leaving.contains(member) && self.principals.get(member) == Some(principal)
        })
    }

    /// Resolve an authenticated principal to their member ID, whether
    /// active, leaving or retired. History reads use this: a retired
    /// member keeps access to the history they took part in (#70, #86).
    /// Live access still requires [`Self::active_member`]. Like
    /// [`Self::active_member`], resolution is by principal identity
    /// (`issuer`, `subject`) only, so a provider change does not lose
    /// the member (#292).
    ///
    /// After an account link that kept the guest's membership (#66), the
    /// account principal is bound to two IDs: the kept live one and the
    /// retired one. The live binding (active or leaving) wins, then the
    /// most recent retired one.
    #[must_use]
    pub fn member_for(&self, principal: &P) -> Option<MemberId> {
        let mut bound = self
            .principals
            .iter()
            .filter(|(_, bound)| *bound == principal)
            .map(|(member, _)| *member);
        let first = bound.next()?;
        let mut latest = first;
        for member in std::iter::once(first).chain(bound) {
            if self.table.members.contains(&member) {
                return Some(member);
            }
            latest = latest.max(member);
        }
        Some(latest)
    }

    /// Every member ID ever bound to `principal` — active, leaving or
    /// retired, in ID order. History participation scoping (#86) uses
    /// this rather than [`Self::member_for`]: after an account link a
    /// principal can hold a retired ID that played earlier hands and a
    /// live ID that plays later ones, and both are the same person.
    #[must_use]
    pub fn members_for(&self, principal: &P) -> Vec<MemberId> {
        self.principals
            .iter()
            .filter(|(_, bound)| *bound == principal)
            .map(|(member, _)| *member)
            .collect()
    }

    /// Link the `guest` principal's membership to `account` on this
    /// table (#66, `spec/AccountLink.tla` `Transfer` and `Resolve`).
    ///
    /// The caller has verified control of both identities. The decision
    /// comes from [`plan_link`] against the current memberships, and only
    /// [`LinkDecision::Apply`] changes anything: the kept member ID is
    /// bound to `account` and marked account-backed, and the other one,
    /// if any, retires with its ledger and history intact. No member is
    /// created and no chips move. Every other decision returns unchanged,
    /// so a held pair, a stale choice or a retirement that must wait for
    /// settlement writes nothing. A member that is leaving (Away until the
    /// hand settles) on either side defers the link to settlement too.
    ///
    /// # Errors
    ///
    /// Refuses an unavailable or archived table, and a version overflow.
    pub fn link_account(
        &mut self,
        guest: &P,
        account: P,
        resolution: Option<(MemberId, MemberId, KeepMembership)>,
        entropy: u64,
    ) -> Result<LinkDecision, LifecycleError> {
        if !self.table.authority_online {
            return Err(LifecycleError::HostUnavailable);
        }
        self.table.require_not_archived()?;
        let leaving = |principal: &P| {
            self.leaving
                .iter()
                .any(|member| self.principals.get(member) == Some(principal))
        };
        if leaving(guest) || leaving(&account) {
            return Ok(LinkDecision::WaitForSettlement);
        }
        let owner = self.table.owner;
        let live = |principal: &P| {
            self.active_member(principal).map(|id| LinkMember {
                id,
                owns_table: id == owner,
            })
        };
        let decision = plan_link(
            live(guest),
            live(&account),
            self.table.phase == Phase::Playing,
            resolution,
        );
        let LinkDecision::Apply { keep, retire } = decision else {
            return Ok(decision);
        };
        let version = self
            .table
            .version
            .checked_add(1)
            .ok_or(LifecycleError::Overflow)?;
        if let Some(retired) = retire {
            self.retire(retired);
            self.table.leader = self.table.next_leader(entropy);
        }
        self.principals.insert(keep, account);
        self.table.accounts.insert(keep);
        self.table.version = version;
        Ok(decision)
    }

    /// The principal bound to `member`, whether active, leaving or
    /// retired. The binding survives retirement (`retire` keeps the
    /// map), so the service can still resolve a removed member's
    /// principal to maintain their account table index entry (#257).
    #[must_use]
    pub fn principal_for(&self, member: MemberId) -> Option<&P> {
        self.principals.get(&member)
    }

    /// Bind a new member ID to an authenticated principal using an active invite.
    /// # Errors
    /// Refuses reused IDs, a principal with a live membership, a stale invite or an unavailable table.
    pub fn join(
        &mut self,
        principal: P,
        member: MemberId,
        invite_epoch: u32,
    ) -> Result<(), LifecycleError> {
        if self.principals.contains_key(&member)
            || self
                .table
                .members
                .iter()
                .any(|id| self.principals.get(id) == Some(&principal))
        {
            return Err(LifecycleError::AlreadyMember);
        }
        if self
            .retired_at
            .get(&principal)
            .is_some_and(|epoch| invite_epoch <= *epoch)
        {
            return Err(LifecycleError::InviteInactive);
        }
        self.table = self.table.apply(LifecycleAction::Join {
            member,
            invite_epoch,
        })?;
        self.principals.insert(member, principal);
        Ok(())
    }

    /// Apply a non-admission lifecycle command, returning IDs retired at settlement.
    /// # Errors
    /// Refuses direct joins, inactive actors and ordinary lifecycle violations.
    pub fn apply(
        &mut self,
        action: LifecycleAction,
        entropy: u64,
    ) -> Result<Vec<MemberId>, LifecycleError> {
        if matches!(action, LifecycleAction::Join { .. }) || !self.can_access_live(action.actor()) {
            return Err(LifecycleError::PermissionDenied);
        }
        let settles = matches!(action, LifecycleAction::EndHand { .. });
        self.table = self.table.apply(action)?;
        if !settles {
            return Ok(Vec::new());
        }
        let retired: Vec<_> = std::mem::take(&mut self.leaving).into_iter().collect();
        for &member in &retired {
            self.retire(member);
        }
        // A pending deletion completes in the same step that retires
        // the leaving members at settlement (`Membership.tla` `End`).
        // The caller drains these with `take_completed_deletions` and
        // tombstones their display names.
        for member in retired.iter().filter(|m| self.pending_delete.remove(*m)) {
            self.completed_delete.insert(*member);
        }
        self.table.leader = self.table.next_leader(entropy);
        Ok(retired)
    }

    /// Leave now if idle, or go away and retire when the current hand ends.
    /// # Errors
    /// Refuses the owner, inactive members, and unavailable or archived tables.
    pub fn leave(&mut self, member: MemberId, entropy: u64) -> Result<MemberState, LifecycleError> {
        self.check_target(member)?;
        let version = self
            .table
            .version
            .checked_add(1)
            .ok_or(LifecycleError::Overflow)?;
        self.table.present.remove(&member);
        let state = if self.table.phase == Phase::Playing {
            self.leaving.insert(member);
            MemberState::Leaving
        } else {
            self.retire(member);
            MemberState::Retired
        };
        self.table.leader = self.table.next_leader(entropy);
        self.table.version = version;
        Ok(state)
    }

    /// Request account deletion for one member: retire now if idle,
    /// or go away and retire when the current hand ends, exactly as
    /// [`Self::leave`] does. The caller tombstones the display name
    /// when the outcome is [`DeleteOutcome::Completed`], or when the
    /// member is reported by [`Self::take_completed_deletions`] after
    /// settlement.
    /// # Errors
    /// Refuses the owner, inactive members, and unavailable or archived tables.
    pub fn request_delete(
        &mut self,
        member: MemberId,
        entropy: u64,
    ) -> Result<DeleteOutcome, LifecycleError> {
        match self.leave(member, entropy)? {
            MemberState::Retired => Ok(DeleteOutcome::Completed),
            MemberState::Leaving => {
                self.pending_delete.insert(member);
                Ok(DeleteOutcome::PendingUntilSettlement)
            }
            MemberState::Active => {
                unreachable!("leave never returns Active")
            }
        }
    }

    /// Whether this member's deletion is pending until settlement.
    #[must_use]
    pub fn deletion_pending(&self, member: MemberId) -> bool {
        self.pending_delete.contains(&member)
    }

    /// Drain the members whose pending deletion completed at the last
    /// settlement. The caller tombstones their display names; a
    /// drained member is never reported twice.
    #[must_use]
    pub fn take_completed_deletions(&mut self) -> Vec<MemberId> {
        std::mem::take(&mut self.completed_delete)
            .into_iter()
            .collect()
    }

    /// Let the owner remove another member between hands.
    /// # Errors
    /// Refuses unauthorized callers, inactive targets, and removal during play.
    pub fn remove(
        &mut self,
        actor: MemberId,
        member: MemberId,
        entropy: u64,
    ) -> Result<(), LifecycleError> {
        self.table.require(actor, Capability::RemoveMember)?;
        self.check_target(member)?;
        self.table.require_idle()?;
        self.table.version = self
            .table
            .version
            .checked_add(1)
            .ok_or(LifecycleError::Overflow)?;
        self.retire(member);
        self.table.leader = self.table.next_leader(entropy);
        Ok(())
    }

    /// Mark an active member connected, without advancing the command version.
    /// # Errors
    /// Refuses inactive or already connected members.
    pub fn connect(&mut self, member: MemberId) -> Result<(), LifecycleError> {
        if !self.can_access_live(member) {
            return Err(LifecycleError::NotMember);
        }
        self.table = self.table.connect(member)?;
        Ok(())
    }

    /// Mark an active member disconnected with injected leader-selection entropy.
    /// # Errors
    /// Refuses members that are not currently connected.
    pub fn disconnect(&mut self, member: MemberId, entropy: u64) -> Result<(), LifecycleError> {
        self.table = self.table.disconnect(member, entropy)?;
        Ok(())
    }

    /// Sync lifecycle presence from a presence snapshot (#87,
    /// `spec/PresenceLeadership.tla`): effective presence is
    /// `((present ∪ seen) \ away)` over active members, so a delivered
    /// Away sweep disconnects, authenticated activity connects, and a
    /// never-seen member keeps their durable presence status. The
    /// leader recomputes by the `NextLeaders` rule — the owner when
    /// present, else the current leader when still present, else the
    /// present member at `entropy % count` in member order. Presence
    /// is not a committed operation, so the version is unchanged; the
    /// caller folds the sync into a command commit (or projects it in
    /// a view) rather than writing it on its own. Leaving members are
    /// never reconnected: they retire at settlement.
    pub fn sync_presence(
        &mut self,
        seen: &BTreeSet<MemberId>,
        away: &BTreeSet<MemberId>,
        entropy: u64,
    ) {
        let present: BTreeSet<MemberId> = self
            .table
            .present
            .union(seen)
            .copied()
            .filter(|member| {
                self.table.members.contains(member)
                    && !self.leaving.contains(member)
                    && !away.contains(member)
            })
            .collect();
        self.table.present = present;
        self.table.leader = self.table.next_leader(entropy);
    }

    fn check_target(&self, member: MemberId) -> Result<(), LifecycleError> {
        if !self.table.authority_online {
            return Err(LifecycleError::HostUnavailable);
        }
        self.table.require_not_archived()?;
        if member == self.table.owner || !self.can_access_live(member) {
            return Err(LifecycleError::PermissionDenied);
        }
        Ok(())
    }

    fn retire(&mut self, member: MemberId) {
        self.table.members.remove(&member);
        self.table.accounts.remove(&member);
        self.table.present.remove(&member);
        let principal = self.principals[&member].clone();
        self.retired_at.insert(principal, self.table.invite_epoch);
    }
}
