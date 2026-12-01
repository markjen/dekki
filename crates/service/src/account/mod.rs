//! Account-level service work: deletion (#97) and, later, linking (#66).
//!
//! The account table index (`ACCOUNT_INDEX`) holds one keyed entry per
//! user: the deletion record for their in-flight or completed deletion,
//! and (once #86 maintains it) their membership references. The index
//! is keyed, never enumerated by scan: the deletion driver takes the
//! account's table list from the caller, and the `DeleteAccount` RPC
//! stays unimplemented until the index is maintained (#86).

pub mod deletion;

pub use deletion::{ACCOUNT_INDEX, deletion_key, membership_key};
