//! The single authorization hook for lifecycle host actions.
//!
//! Every host action asks [`authorize`] for its [`Capability`], so who holds
//! a capability is decided in one place. This follows
//! `spec/TableLifecycle.tla`: invite rotation and archiving stay with the
//! owner (`OnlyOwnerControlsTable`), and game selection, hand start/end,
//! host chip management and the admin actions (reset chips, move deal)
//! belong to the current leader (`OnlyLeaderHostActions`). The check runs in
//! [`super::TableLifecycle::apply`], at commit, against the leader at that
//! moment, never against the leader the client saw when it drafted.

use super::{LifecycleError, MemberId, TableLifecycle};

/// A host capability checked by [`authorize`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Capability {
    /// Rotate the table's invite (`Rotate`). Owner only.
    RotateInvite,
    /// Archive or restore the table (`SetArchived`). Owner only.
    Archive,
    /// Remove another member between hands. Owner only.
    RemoveMember,
    /// Select or switch the game run between hands (`select`). Current leader.
    SelectGame,
    /// Start a hand (`begin`). Current leader.
    StartHand,
    /// Assign or move a table seat. Current leader.
    MoveSeat,
    /// End a hand (`end`). Current leader; in the service this is the settlement step.
    EndHand,
    /// Adjust a member's stack between hands (`adjust`). Current leader (#63).
    AdjustChips,
    /// Set the default stack for newly funded players. Current leader (#63).
    SetDefaultStack,
    /// Restore every funded member's stack to the table's default stack.
    /// Current leader; an admin action, always available — including
    /// mid-hand, unlike `AdjustChips` (#73).
    ResetChips,
    /// Move the dealer button to another seat. Current leader; an admin
    /// action, always available in any phase (#73).
    MoveDeal,
    /// Set the Euchre variant options for the next hand (#42). The
    /// session owner or the current leader; an admin action, between
    /// hands only.
    SetEuchreConfig,
    /// Set the Big Two variant options for the next hand (#550). The
    /// session owner or the current leader; an admin action, between
    /// hands only.
    SetBigTwoConfig,
    /// Set the turn-timer table setting (#581). The session owner or
    /// the current leader; an admin action, between hands only, so a
    /// hand keeps the timer it was dealt under.
    SetTurnTimer,
}

/// Whether `actor` holds `capability` on `table` right now.
///
/// # Errors
///
/// Returns [`LifecycleError::PermissionDenied`] when the actor lacks it.
pub fn authorize(
    table: &TableLifecycle,
    actor: MemberId,
    capability: Capability,
) -> Result<(), LifecycleError> {
    let allowed = match capability {
        Capability::RotateInvite | Capability::Archive | Capability::RemoveMember => {
            actor == table.owner()
        }
        Capability::SelectGame
        | Capability::StartHand
        | Capability::MoveSeat
        | Capability::EndHand
        | Capability::AdjustChips
        | Capability::SetDefaultStack
        | Capability::ResetChips
        | Capability::MoveDeal => table.leader() == Some(actor),
        Capability::SetEuchreConfig | Capability::SetBigTwoConfig | Capability::SetTurnTimer => {
            actor == table.owner() || table.leader() == Some(actor)
        }
    };
    if allowed {
        Ok(())
    } else {
        Err(LifecycleError::PermissionDenied)
    }
}
