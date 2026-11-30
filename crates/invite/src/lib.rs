//! Invite code handling, admission and rolling failure limits.
//!
//! The pieces, in the order the table service uses them:
//!
//! * [`InviteCode`] parses and normalizes an eight-character Crockford
//!   code. Its `Debug` is redacted; the sharing form comes only from
//!   [`InviteCode::for_sharing`], and the share link only from
//!   [`InviteUrl::as_str`]. Neither may reach a log.
//! * [`Kms`] hides the keys: [`InviteIndexTags`] are the HMAC tags under
//!   the current and previous key versions, and [`InviteEnvelope`] is the
//!   recoverable code under a separate wrapping key.
//! * [`index`] turns tags and buckets into the store's [`IndexOp`](dekki_store::IndexOp)s:
//!   unique reservations with cross-version aliases, releases and
//!   reindexes, windowed `Count` backstops, and `Put`s for the durable
//!   rolling buckets.
//! * [`decide_guess`] is the one join-attempt decision. It admits only
//!   the session's current, unexpired code while neither bucket is locked,
//!   refuses a rotated or expired code as inactive without charging it,
//!   and charges every other well-formed guess to both buckets.
//! * [`FailureWindow`] is the rolling per-code and per-IP state, with a
//!   durable encoding for the keyed index and a one-hour lockout with an
//!   alert flag on the transition.
//!
//! See `spec/InviteLimits.tla` for the model: two buckets charged
//! atomically, rotation racing a guess and a join, and lockout alerts
//! recorded by the same step that starts the lockout.

mod admission;
mod code;
mod index;
mod kms;
#[cfg(feature = "gcp")]
mod kms_gcp;
mod limits;
mod share;

pub use admission::{Buckets, GuessDecision, PresentedCode, ResolvedInvite, decide_guess};
pub use code::InviteCode;
pub use index::{
    FAILURE_INDEX, INVITE_INDEX, code_bucket_key, code_counter, count_ops, hour_window,
    ip_bucket_key, ip_counter, persist_ops, reindex_ops, release_ops, reserve_ops, tag_key,
};
pub use kms::{IndexTag, InviteEnvelope, InviteIndexTags, Kms, KmsError, LocalKms};
#[cfg(feature = "gcp")]
pub use kms_gcp::GcpKms;
pub use limits::{
    CODE_FAILURE_LIMIT, FailureOutcome, FailureWindow, HOUR_MS, IP_FAILURE_LIMIT, record_failure,
};
pub use share::InviteUrl;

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
    use zeroize::Zeroizing;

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
    fn logs_never_carry_codes_or_invite_urls() {
        let kms = LocalKms::new(
            [(1, Zeroizing::new([1; 32])), (2, Zeroizing::new([2; 32]))],
            Zeroizing::new([3; 32]),
        )
        .unwrap();
        let code = InviteCode::parse("ABCD-EFGH").unwrap();
        let tags = InviteIndexTags::compute(&kms, &code, 2, Some(1)).unwrap();
        let envelope = InviteEnvelope::seal(&kms, b"table-a/1", &code).unwrap();
        let url = InviteUrl::new("https://dekki.games", &code);
        let mut code_window = FailureWindow::default();
        let mut ip_window = FailureWindow::default();
        let decision = decide_guess(
            Some(PresentedCode {
                code: &code,
                tags: &tags,
            }),
            None,
            &dekki_store::TableId("table-a".to_owned()),
            InviteGeneration {
                epoch: 1,
                created_at_ms: 0,
            },
            "203.0.113.7",
            &mut Buckets {
                code: &mut code_window,
                ip: &mut ip_window,
            },
            1_000,
        );
        // Everything a join attempt could hand to a log line, formatted the
        // way a logger would format it.
        let line = format!(
            "join tags={tags:?} envelope={envelope:?} url={url:?} \
             code={code:?} decision={decision:?}"
        );
        for secret in [
            "ABCD-EFGH",
            "ABCDEFGH",
            "dekki.games/join",
            "https://dekki.games",
        ] {
            assert!(!line.contains(secret), "log line leaks {secret}: {line}");
        }
        // The authorized forms still work: the secret is reachable only
        // through the explicit sharing accessors, never through formatting.
        assert_eq!(code.for_sharing(), "ABCD-EFGH");
        assert_eq!(url.as_str(), "https://dekki.games/join/ABCD-EFGH");
        assert_eq!(envelope.open(&kms, b"table-a/1"), Ok(code));
    }

    #[test]
    fn placeholder_smoke() {
        assert_eq!(crate_name(), "dekki-invite");
    }
}
