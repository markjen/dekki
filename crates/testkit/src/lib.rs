//! Shared reference-model and seeded random-walk test helpers.

/// Returns the crate identifier for smoke verification.
///
/// ```
/// assert_eq!(dekki_testkit::crate_name(), "dekki-testkit");
/// ```
#[must_use]
pub const fn crate_name() -> &'static str {
    "dekki-testkit"
}

#[cfg(test)]
mod tests {
    use super::crate_name;

    #[test]
    fn placeholder_smoke() {
        assert_eq!(crate_name(), "dekki-testkit");
    }
}
