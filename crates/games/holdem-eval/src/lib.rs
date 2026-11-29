//! Texas Hold'em seven-card hand evaluator.

/// Returns the crate identifier for smoke verification.
///
/// ```
/// assert_eq!(dekki_holdem_eval::crate_name(), "dekki-holdem-eval");
/// ```
#[must_use]
pub const fn crate_name() -> &'static str {
    "dekki-holdem-eval"
}

#[cfg(test)]
mod tests {
    use super::crate_name;

    #[test]
    fn placeholder_smoke() {
        assert_eq!(crate_name(), "dekki-holdem-eval");
    }
}
