//! Per-table decisions for an authenticated account link. The caller verifies
//! control of both identities, reads current memberships and commits the
//! decision under the table head version (`spec/AccountLink.tla`).
//!
//! [`Link`](link::Link) carries one link across the guest's tables;
//! [`LinkStore`](store::LinkStore) persists its records, replaying an exact
//! `request_id` retry instead of creating a second link.

pub mod link;
pub mod store;

pub use link::{Conflict, Link, LinkError, LinkPhase, TableLink, TableLinkStatus};
pub use store::{LinkStore, LinkStoreError, MemoryLinkStore};

use crate::lifecycle::MemberId;

pub mod delete;

/// An active membership and whether it owns this table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LinkMember {
    /// Stable ID used by the seats, history, and ledger.
    pub id: MemberId,
    /// Whether retiring this membership would remove the owner.
    pub owns_table: bool,
}

/// Which membership the account holder explicitly wants to keep.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum KeepMembership {
    /// Keep the guest's membership and bind it to the account.
    Guest,
    /// Keep the account's existing membership.
    Account,
}

/// A per-table account-link decision made against the current head.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LinkDecision {
    /// No active guest membership remains to transfer.
    NoChange,
    /// The referenced account membership is no longer active.
    StaleResolution,
    /// Both memberships exist. Leave them alone until the account holder chooses.
    Held {
        /// The current guest membership.
        guest: MemberId,
        /// The current account membership.
        account: MemberId,
    },
    /// No retirement may take place until the active hand settles.
    WaitForSettlement,
    /// The selected resolution would retire the owner.
    OwnerMustRemain,
    /// Preserve these member IDs while updating the account binding.
    Apply {
        /// Bind this existing membership to the account.
        keep: MemberId,
        /// Retire this existing membership, preserving its ledger and history.
        retire: Option<MemberId>,
    },
}

/// Plan a transfer against one table. The optional choice applies only to
/// the exact pair returned in `Held`. A changed pair requires a fresh choice.
/// The plan never creates a member or transfers chips between members.
#[must_use]
pub fn plan_link(
    guest: Option<LinkMember>,
    account: Option<LinkMember>,
    hand_in_progress: bool,
    resolution: Option<(MemberId, MemberId, KeepMembership)>,
) -> LinkDecision {
    let Some(guest) = guest else {
        return LinkDecision::NoChange;
    };
    let Some(account) = account else {
        return if resolution.is_none() {
            LinkDecision::Apply {
                keep: guest.id,
                retire: None,
            }
        } else {
            LinkDecision::StaleResolution
        };
    };
    let choice = match resolution {
        Some((guest_id, account_id, keep)) if guest_id == guest.id && account_id == account.id => {
            keep
        }
        _ => {
            return LinkDecision::Held {
                guest: guest.id,
                account: account.id,
            };
        }
    };
    let (keep, retire) = match choice {
        KeepMembership::Guest => (guest, account),
        KeepMembership::Account => (account, guest),
    };
    if retire.owns_table {
        return LinkDecision::OwnerMustRemain;
    }
    if hand_in_progress {
        return LinkDecision::WaitForSettlement;
    }
    LinkDecision::Apply {
        keep: keep.id,
        retire: Some(retire.id),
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

    #[test]
    fn retry_of_completed_transfer_has_no_effect() {
        let transfer = LinkDecision::Apply {
            keep: GUEST.id,
            retire: None,
        };
        assert_eq!(plan_link(Some(GUEST), None, false, None), transfer);
        assert_eq!(
            plan_link(None, Some(GUEST), false, None),
            LinkDecision::NoChange
        );
    }

    #[test]
    fn eager_merge_counterexample_holds_the_existing_pair() {
        // AccountLinkEagerMerge.cfg states 2 and 3, after both identities
        // are verified, the table already contains an account membership.
        let held = LinkDecision::Held {
            guest: GUEST.id,
            account: ACCOUNT.id,
        };
        assert_eq!(plan_link(Some(GUEST), Some(ACCOUNT), false, None), held);
        let stale = Some((GUEST.id, MemberId(3), KeepMembership::Guest));
        assert_eq!(plan_link(Some(GUEST), Some(ACCOUNT), false, stale), held);
        assert_eq!(
            plan_link(Some(GUEST), None, false, stale),
            LinkDecision::StaleResolution
        );
    }

    #[test]
    fn resolution_preserves_member_ids_and_waits_for_settlement() {
        for (choice, kept, retired) in [
            (KeepMembership::Guest, GUEST, ACCOUNT),
            (KeepMembership::Account, ACCOUNT, GUEST),
        ] {
            let resolution = Some((GUEST.id, ACCOUNT.id, choice));
            assert_eq!(
                plan_link(Some(GUEST), Some(ACCOUNT), true, resolution),
                LinkDecision::WaitForSettlement
            );
            assert_eq!(
                plan_link(Some(GUEST), Some(ACCOUNT), false, resolution),
                LinkDecision::Apply {
                    keep: kept.id,
                    retire: Some(retired.id),
                }
            );
        }
    }

    #[test]
    fn conflict_resolution_preserves_table_ownership() {
        let owner = LinkMember {
            owns_table: true,
            ..ACCOUNT
        };
        let retire_owner = Some((GUEST.id, owner.id, KeepMembership::Guest));
        assert_eq!(
            plan_link(Some(GUEST), Some(owner), false, retire_owner),
            LinkDecision::OwnerMustRemain
        );
    }
}
