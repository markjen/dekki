//! Cards, zones, deck, shuffle commitment, visibility, and GameModule trait.

/// Returns the crate identifier for smoke verification.
///
/// ```
/// assert_eq!(dekki_rules_core::crate_name(), "dekki-rules-core");
/// ```
#[must_use]
pub const fn crate_name() -> &'static str {
    "dekki-rules-core"
}

#[cfg(test)]
mod tests {
    use super::crate_name;

    #[test]
    fn placeholder_smoke() {
        assert_eq!(crate_name(), "dekki-rules-core");
    }
}
