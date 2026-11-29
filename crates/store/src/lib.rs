//! Storage traits, contract tests, and in-memory adapter.

/// Returns the crate identifier for smoke verification.
///
/// ```
/// assert_eq!(dekki_store::crate_name(), "dekki-store");
/// ```
#[must_use]
pub const fn crate_name() -> &'static str {
    "dekki-store"
}

#[cfg(test)]
mod tests {
    use super::crate_name;

    #[test]
    fn placeholder_smoke() {
        assert_eq!(crate_name(), "dekki-store");
    }
}
