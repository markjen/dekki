//! Table session lifecycle, ported from `spec/TableLifecycle.tla`.
//!
//! The state machine is pure: [`TableLifecycle::apply`] takes the current
//! state and one [`LifecycleAction`] and returns the next state or a
//! [`LifecycleError`], with no I/O. Each successful action is one committed
//! operation, so the store writes the returned state, its event and receipt
//! in one transaction conditioned on [`TableLifecycle::version`]
//! (see the action-to-code table in `docs/architecture.md`).
//!
//! | TLA+ | Rust |
//! | --- | --- |
//! | `s.members`, `s.accounts` | [`TableLifecycle::members`], [`TableLifecycle::accounts`] |
//! | `s.invite` | [`TableLifecycle::invite_epoch`] |
//! | `s.game`, `s.phase`, `s.hand` | [`TableLifecycle::game`], [`TableLifecycle::phase`], [`TableLifecycle::hands_started`] |
//! | `ops` | [`TableLifecycle::version`] |
//! | `online` | [`TableLifecycle::authority_online`] |
//! | `present`, `leader` | [`TableLifecycle::present`], [`TableLifecycle::leader`] |
//! | `DraftHost` / `CommitHost` | a client drafts from its view; [`TableLifecycle::apply`] re-checks at commit |
//!
//! Host actions are drafted from a client's view and re-checked against the
//! current leader and phase when they commit (`CheckAtCommit = TRUE`), so a
//! draft from a deposed leader, or one that went stale when a hand started,
//! is refused. `spec/alternatives/TableLifecycleNoRecheck.cfg` shows what
//! breaks without that re-check.

mod authority;
mod membership;

use std::collections::BTreeSet;

use serde::Serialize;

pub use crate::status::StatusClass;
pub use authority::{Capability, authorize};
pub use membership::{DeleteOutcome, MemberState, Membership};

/// Stable table-scoped member identity. Seats and display names live elsewhere.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, serde::Deserialize,
)]
pub struct MemberId(pub u64);

/// Which authority hosts the table for its lifetime.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum Mode {
    /// Cloud Run and Firestore. The authority is always reachable in the model.
    Cloud,
    /// A device-hosted table whose host can drop out and come back.
    Local,
}

/// A game a table can run. Matches `Games` in the model.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize,
)]
pub enum Game {
    /// Texas Hold'em.
    Holdem,
    /// Hearts.
    Hearts,
    /// Big Two.
    BigTwo,
    /// Euchre.
    Euchre,
}

impl Game {
    /// Every game in catalog order.
    pub const ALL: [Self; 4] = [Self::Holdem, Self::Hearts, Self::BigTwo, Self::Euchre];

    /// The seat count a fresh seat map uses for this game: the game's
    /// maximum (Hold'em 10, every other game 4), matching the counts
    /// [`Seating::new`](crate::seating::Seating::new) accepts. A future
    /// per-table seat-count setting can narrow this; it cannot widen it.
    #[must_use]
    pub const fn max_seats(self) -> u8 {
        match self {
            Self::Holdem => 10,
            Self::Hearts | Self::BigTwo | Self::Euchre => 4,
        }
    }
}

/// Lifecycle phase. Matches `Phases` in the model.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum Phase {
    /// Between hands: the lobby.
    Idle,
    /// A hand is in play; the game run is pinned.
    Playing,
    /// Archived: history stays readable, play and joins are refused.
    Archived,
}

/// One lifecycle command. Each variant maps to one action in the model.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LifecycleAction {
    /// `Join(p, code)`. `invite_epoch` is the epoch the presented code resolved to.
    Join {
        /// The joining principal's new member identity.
        member: MemberId,
        /// Invite epoch resolved from the presented code by `dekki-invite`.
        invite_epoch: u32,
    },
    /// `Link(p)`: attach an account credential to a guest member.
    Link {
        /// The member whose principal gained an account.
        member: MemberId,
    },
    /// `Rotate(p)`: invalidate the active invite and issue the next one.
    RotateInvite {
        /// Who asked.
        actor: MemberId,
    },
    /// `SetArchived(p, TRUE)`.
    Archive {
        /// Who asked.
        actor: MemberId,
    },
    /// `SetArchived(p, FALSE)`: reopen the table and issue a fresh invite epoch.
    Restore {
        /// Who asked.
        actor: MemberId,
    },
    /// `SelectGame(p, g)`: choose the game run between hands.
    SelectGame {
        /// Who asked.
        actor: MemberId,
        /// The new game.
        game: Game,
    },
    /// `BeginPlay(p)`: start a hand, pinning the selected game.
    BeginHand {
        /// Who asked.
        actor: MemberId,
        /// How many computer seats the hand deals to, read from the seat
        /// map at commit (#1582). A hand needs two occupants, members or
        /// computers, so one member with computer seats can play.
        computers: u8,
    },
    /// `EndPlay(p)`: settle the hand and return to the lobby.
    EndHand {
        /// Who asked.
        actor: MemberId,
    },
}

impl LifecycleAction {
    /// The member whose authority or membership the action checks.
    #[must_use]
    pub const fn actor(&self) -> MemberId {
        match *self {
            Self::Join { member, .. } | Self::Link { member } => member,
            Self::RotateInvite { actor }
            | Self::Archive { actor }
            | Self::Restore { actor }
            | Self::SelectGame { actor, .. }
            | Self::BeginHand { actor, .. }
            | Self::EndHand { actor } => actor,
        }
    }
}

/// Why a lifecycle action was refused. A refused action has no effect.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, thiserror::Error)]
pub enum LifecycleError {
    /// The local host is unreachable, so no operation can commit (`online` is false).
    #[error("the table's host is unavailable")]
    HostUnavailable,
    /// The table is archived.
    #[error("the table is archived")]
    Archived,
    /// The table is not archived, so it cannot be restored.
    #[error("the table is not archived")]
    NotArchived,
    /// The principal already has a membership on this table.
    #[error("already a member of this table")]
    AlreadyMember,
    /// The actor is not a member of this table.
    #[error("not a member of this table")]
    NotMember,
    /// The member already has a linked account.
    #[error("the member already has a linked account")]
    AlreadyLinked,
    /// The presented invite is not the table's active invite.
    #[error("the invite is not active")]
    InviteInactive,
    /// The actor lacks the capability for this action.
    #[error("not permitted for this member")]
    PermissionDenied,
    /// The action needs the table between hands.
    #[error("only allowed between hands")]
    HandInProgress,
    /// The action needs a hand in progress.
    #[error("no hand is in progress")]
    NoHandInProgress,
    /// The member is already connected.
    #[error("the member is already connected")]
    AlreadyPresent,
    /// The member is not connected.
    #[error("the member is not connected")]
    NotPresent,
    /// The requested game is already selected.
    #[error("that game is already selected")]
    GameUnchanged,
    /// A hand cannot start before a game is selected.
    #[error("no game is selected")]
    NoGameSelected,
    /// A hand needs at least two occupants: members, or one member and
    /// computer seats.
    #[error("at least two players are needed to start a hand")]
    NotEnoughMembers,
    /// A counter would overflow. Unreachable in practice; checked arithmetic refuses it.
    #[error("a table counter would overflow")]
    Overflow,
}

impl LifecycleError {
    /// The status class this refusal maps to on the wire.
    #[must_use]
    pub const fn status(self) -> StatusClass {
        match self {
            Self::HostUnavailable => StatusClass::Unavailable,
            Self::NotMember | Self::PermissionDenied => StatusClass::PermissionDenied,
            Self::AlreadyMember | Self::AlreadyLinked => StatusClass::AlreadyExists,
            Self::Overflow => StatusClass::OutOfRange,
            Self::Archived
            | Self::NotArchived
            | Self::InviteInactive
            | Self::HandInProgress
            | Self::NoHandInProgress
            | Self::GameUnchanged
            | Self::NoGameSelected
            | Self::NotEnoughMembers
            | Self::AlreadyPresent
            | Self::NotPresent => StatusClass::FailedPrecondition,
        }
    }
}

/// The durable lifecycle state of one table session (`s`, `ops` and `online`).
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct TableLifecycle {
    mode: Mode,
    owner: MemberId,
    members: BTreeSet<MemberId>,
    accounts: BTreeSet<MemberId>,
    invite_epoch: u32,
    game: Option<Game>,
    phase: Phase,
    hands_started: u32,
    version: u64,
    authority_online: bool,
    present: BTreeSet<MemberId>,
    leader: Option<MemberId>,
}

impl TableLifecycle {
    /// `Init`: a new table with its owner as the only member and invite epoch 1.
    #[must_use]
    pub fn create(mode: Mode, owner: MemberId) -> Self {
        Self {
            mode,
            owner,
            members: BTreeSet::from([owner]),
            accounts: BTreeSet::new(),
            invite_epoch: 1,
            game: None,
            phase: Phase::Idle,
            hands_started: 0,
            version: 0,
            authority_online: true,
            present: BTreeSet::from([owner]),
            leader: Some(owner),
        }
    }

    /// Cloud or local, fixed for the table's lifetime.
    #[must_use]
    pub const fn mode(&self) -> Mode {
        self.mode
    }

    /// The table's owner (its creator).
    #[must_use]
    pub const fn owner(&self) -> MemberId {
        self.owner
    }

    /// Current members. Membership only grows through lifecycle actions.
    #[must_use]
    pub const fn members(&self) -> &BTreeSet<MemberId> {
        &self.members
    }

    /// Members whose principal is linked to an account.
    #[must_use]
    pub const fn accounts(&self) -> &BTreeSet<MemberId> {
        &self.accounts
    }

    /// The active invite's epoch. Rotation advances it and retires the old code.
    #[must_use]
    pub const fn invite_epoch(&self) -> u32 {
        self.invite_epoch
    }

    /// The selected game, if any.
    #[must_use]
    pub const fn game(&self) -> Option<Game> {
        self.game
    }

    /// The lifecycle phase.
    #[must_use]
    pub const fn phase(&self) -> Phase {
        self.phase
    }

    /// How many hands have started on this table.
    #[must_use]
    pub const fn hands_started(&self) -> u32 {
        self.hands_started
    }

    /// The monotonic state version: the number of committed operations.
    #[must_use]
    pub const fn version(&self) -> u64 {
        self.version
    }

    /// Whether the table's authority can commit. Always true for cloud tables.
    #[must_use]
    pub const fn authority_online(&self) -> bool {
        self.authority_online
    }

    /// Connected members (`present`).
    #[must_use]
    pub const fn present(&self) -> &BTreeSet<MemberId> {
        &self.present
    }

    /// The current leader: the owner while connected, otherwise a connected
    /// member, or `None` when nobody is connected.
    #[must_use]
    pub const fn leader(&self) -> Option<MemberId> {
        self.leader
    }

    /// `Connect(p)`: a member's session became active.
    ///
    /// Presence is not a committed operation, so the version is unchanged.
    /// The owner takes the lead back at once.
    ///
    /// # Errors
    ///
    /// [`LifecycleError::NotMember`] or [`LifecycleError::AlreadyPresent`].
    pub fn connect(&self, member: MemberId) -> Result<Self, LifecycleError> {
        self.require_member(member)?;
        if self.present.contains(&member) {
            return Err(LifecycleError::AlreadyPresent);
        }
        let mut next = self.clone();
        next.present.insert(member);
        next.leader = next.next_leader(0);
        Ok(next)
    }

    /// `Disconnect(p)`: a member's session went away.
    ///
    /// When the leader leaves and the owner is away, the new leader is the
    /// connected member at index `entropy % count` in member order. The
    /// caller passes entropy from the table's entropy source, and reuses it
    /// on a transaction retry.
    ///
    /// # Errors
    ///
    /// [`LifecycleError::NotPresent`] when the member is not connected.
    pub fn disconnect(&self, member: MemberId, entropy: u64) -> Result<Self, LifecycleError> {
        if !self.present.contains(&member) {
            return Err(LifecycleError::NotPresent);
        }
        let mut next = self.clone();
        next.present.remove(&member);
        next.leader = next.next_leader(entropy);
        Ok(next)
    }

    /// `NextLeaders(present)`, resolving the model's choice with `entropy`.
    fn next_leader(&self, entropy: u64) -> Option<MemberId> {
        if self.present.contains(&self.owner) {
            return Some(self.owner);
        }
        if let Some(leader) = self.leader.filter(|l| self.present.contains(l)) {
            return Some(leader);
        }
        let count = u64::try_from(self.present.len()).ok()?;
        let index = usize::try_from(entropy.checked_rem(count)?).ok()?;
        self.present.iter().nth(index).copied()
    }

    /// `HostAvailability`: a local host dropped out or came back.
    ///
    /// This is presence, not a committed operation, so the version is unchanged.
    /// Cloud tables ignore it, matching the model's `s.mode = "local"` guard.
    #[must_use]
    pub fn with_authority_online(&self, online: bool) -> Self {
        let mut next = self.clone();
        if self.mode == Mode::Local {
            next.authority_online = online;
        }
        next
    }

    /// Apply one action. On success the result is the next committed state,
    /// with the version advanced by one; on refusal nothing changes.
    ///
    /// # Errors
    ///
    /// Returns the [`LifecycleError`] for the first precondition that fails.
    pub fn apply(&self, action: LifecycleAction) -> Result<Self, LifecycleError> {
        if !self.authority_online {
            return Err(LifecycleError::HostUnavailable);
        }
        let mut next = self.clone();
        match action {
            LifecycleAction::Join {
                member,
                invite_epoch,
            } => {
                self.require_not_archived()?;
                if self.members.contains(&member) {
                    return Err(LifecycleError::AlreadyMember);
                }
                if invite_epoch != self.invite_epoch {
                    return Err(LifecycleError::InviteInactive);
                }
                next.members.insert(member);
                next.present.insert(member);
                next.leader = next.next_leader(0);
            }
            LifecycleAction::Link { member } => {
                self.require_member(member)?;
                if self.accounts.contains(&member) {
                    return Err(LifecycleError::AlreadyLinked);
                }
                next.accounts.insert(member);
            }
            LifecycleAction::RotateInvite { actor } => {
                self.require(actor, Capability::RotateInvite)?;
                self.require_not_archived()?;
                next.invite_epoch = self
                    .invite_epoch
                    .checked_add(1)
                    .ok_or(LifecycleError::Overflow)?;
            }
            LifecycleAction::Archive { actor } => {
                self.require(actor, Capability::Archive)?;
                match self.phase {
                    Phase::Idle => next.phase = Phase::Archived,
                    Phase::Playing => return Err(LifecycleError::HandInProgress),
                    Phase::Archived => return Err(LifecycleError::Archived),
                }
            }
            LifecycleAction::Restore { actor } => {
                self.require(actor, Capability::Archive)?;
                if self.phase != Phase::Archived {
                    return Err(LifecycleError::NotArchived);
                }
                next.invite_epoch = self
                    .invite_epoch
                    .checked_add(1)
                    .ok_or(LifecycleError::Overflow)?;
                next.phase = Phase::Idle;
            }
            LifecycleAction::SelectGame { actor, game } => {
                self.require(actor, Capability::SelectGame)?;
                self.require_idle()?;
                if self.game == Some(game) {
                    return Err(LifecycleError::GameUnchanged);
                }
                next.game = Some(game);
            }
            LifecycleAction::BeginHand { actor, computers } => {
                self.require(actor, Capability::StartHand)?;
                self.require_idle()?;
                if self.game.is_none() {
                    return Err(LifecycleError::NoGameSelected);
                }
                // spec/TableLifecycle.tla `begin`: two occupants, members
                // or computer seats. The owner is always a member, so a
                // hand always has one.
                if self.members.len() + usize::from(computers) < 2 {
                    return Err(LifecycleError::NotEnoughMembers);
                }
                next.phase = Phase::Playing;
                next.hands_started = self
                    .hands_started
                    .checked_add(1)
                    .ok_or(LifecycleError::Overflow)?;
            }
            LifecycleAction::EndHand { actor } => {
                self.require(actor, Capability::EndHand)?;
                if self.phase != Phase::Playing {
                    return Err(LifecycleError::NoHandInProgress);
                }
                next.phase = Phase::Idle;
            }
        }
        next.version = self
            .version
            .checked_add(1)
            .ok_or(LifecycleError::Overflow)?;
        Ok(next)
    }

    fn require(&self, actor: MemberId, capability: Capability) -> Result<(), LifecycleError> {
        self.require_member(actor)?;
        authorize(self, actor, capability)
    }

    fn require_member(&self, member: MemberId) -> Result<(), LifecycleError> {
        if self.members.contains(&member) {
            Ok(())
        } else {
            Err(LifecycleError::NotMember)
        }
    }

    fn require_not_archived(&self) -> Result<(), LifecycleError> {
        if self.phase == Phase::Archived {
            Err(LifecycleError::Archived)
        } else {
            Ok(())
        }
    }

    fn require_idle(&self) -> Result<(), LifecycleError> {
        match self.phase {
            Phase::Idle => Ok(()),
            Phase::Playing => Err(LifecycleError::HandInProgress),
            Phase::Archived => Err(LifecycleError::Archived),
        }
    }
}
