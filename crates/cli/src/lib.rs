//! Command-line test client for Dekki tables.

/// Returns the crate identifier for smoke verification.
///
/// ```
/// assert_eq!(dekki_cli::crate_name(), "dekki-cli");
/// ```
#[must_use]
pub const fn crate_name() -> &'static str {
    "dekki-cli"
}

#[cfg(test)]
mod tests {
    use super::crate_name;

    #[test]
    fn placeholder_smoke() {
        assert_eq!(crate_name(), "dekki-cli");
    }
}
