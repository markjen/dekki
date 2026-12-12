//! Account-level service work: deletion (#97) and guest-to-account
//! linking (#66).
//!
//! The account table index (`ACCOUNT_INDEX`) holds one keyed entry per
//! user: the deletion record for their in-flight or completed deletion,
//! and one membership entry per table (maintained with the head since
//! #279, enumerated by prefix scan for `DeleteAccount` and, later,
//! `ListMySessions`).

pub mod deletion;
pub mod identity_deleter;
pub mod link;

pub use deletion::{ACCOUNT_INDEX, deletion_key};
pub use identity_deleter::IdentityToolkitDeleter;
