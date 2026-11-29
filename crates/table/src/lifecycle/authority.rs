//! The single authorization hook for lifecycle host actions.
//!
//! Every host-only lifecycle action asks [`authorize`] for its
//! [`Capability`], so a change to who holds a capability lands in one
//! place. `spec/TableLifecycle.tla` gives every capability to the owner.
//! Issue #20 moves game selection and hand control to the acting leader;
//! when its model lands, only this function changes.

use super::{LifecycleError, MemberId, TableLifecycle};

/// A host capability checked by [`authorize`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Capability {
    /// Rotate the table's invite (`Rotate`). Stays owner-only.
    RotateInvite,
    /// Archive or restore the table (`SetArchived`). Stays owner-only.
    Archive,
    /// Select or switch the game run between hands (`SelectGame`).
    SelectGame,
    /// Start a hand (`BeginPlay`).
    StartHand,
    /// End a hand (`EndPlay`). In the service this is the settlement step.
    EndHand,
}

/// Whether `actor` holds `capability` on `table`.
///
/// # Errors
///
/// Returns [`LifecycleError::PermissionDenied`] when the actor lacks it.
pub fn authorize(
    table: &TableLifecycle,
    actor: MemberId,
    capability: Capability,
) -> Result<(), LifecycleError> {
    match capability {
        Capability::RotateInvite
        | Capability::Archive
        | Capability::SelectGame
        | Capability::StartHand
        | Capability::EndHand => {
            if actor == table.owner() {
                Ok(())
            } else {
                Err(LifecycleError::PermissionDenied)
            }
        }
    }
}
