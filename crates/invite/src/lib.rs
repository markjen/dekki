//! Invite codes, HMAC index, rate limits, and KMS traits.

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
    use super::crate_name;

    #[test]
    fn placeholder_smoke() {
        assert_eq!(crate_name(), "dekki-invite");
    }
}
