//! Append-only chip ledger with checked arithmetic and receipts.

/// Returns the crate identifier for smoke verification.
///
/// ```
/// assert_eq!(dekki_ledger::crate_name(), "dekki-ledger");
/// ```
#[must_use]
pub const fn crate_name() -> &'static str {
    "dekki-ledger"
}

#[cfg(test)]
mod tests {
    use super::crate_name;

    #[test]
    fn placeholder_smoke() {
        assert_eq!(crate_name(), "dekki-ledger");
    }
}
