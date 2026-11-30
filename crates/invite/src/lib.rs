//! Invite code handling, admission and rolling failure limits.

mod code;
mod kms;
mod limits;

pub use code::InviteCode;
pub use kms::{IndexTag, InviteEnvelope, InviteIndexTags, Kms, KmsError, LocalKms};
pub use limits::{
    CODE_FAILURE_LIMIT, FailureOutcome, FailureWindow, HOUR_MS, IP_FAILURE_LIMIT, record_failure,
};

/// Maximum invite age in milliseconds.
pub const INVITE_LIFETIME_MS: u64 = 90 * 24 * HOUR_MS;

/// The current invitation generation read from the authoritative table head.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InviteGeneration {
    /// The version of the table invite, changed on rotation.
    pub epoch: u64,
    /// Creation time in Unix milliseconds.
    pub created_at_ms: u64,
}

impl InviteGeneration {
    /// Check an invite resolved earlier against the generation at commit time.
    #[must_use]
    pub const fn admits(self, resolved_epoch: u64, now_ms: u64) -> bool {
        self.epoch == resolved_epoch
            && now_ms >= self.created_at_ms
            && now_ms - self.created_at_ms < INVITE_LIFETIME_MS
    }
}

/// Returns the crate identifier for smoke verification.
///
/// ```
/// assert_eq!(dekki_invite::crate_name(), "dekki-invite");
/// ```
#[must_use]
pub const fn crate_name() -> &'static str {
    "dekki-invite"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn join_rechecks_rotation_and_expiration_at_commit() {
        // StaleRotation alternative: resolve the code, rotate, then join.
        let first = InviteGeneration {
            epoch: 1,
            created_at_ms: 10,
        };
        let current = InviteGeneration {
            epoch: 2,
            created_at_ms: 11,
        };
        assert!(first.admits(1, 10));
        assert!(!current.admits(first.epoch, 11));
        assert!(current.admits(2, 11 + INVITE_LIFETIME_MS - 1));
        assert!(!current.admits(2, 11 + INVITE_LIFETIME_MS));
    }

    #[test]
    fn placeholder_smoke() {
        assert_eq!(crate_name(), "dekki-invite");
    }
}
