//! Generated protobuf types for dekki.card.v1.

/// Returns the crate identifier for smoke verification.
///
/// ```
/// assert_eq!(dekki_proto::crate_name(), "dekki-proto");
/// ```
#[must_use]
pub const fn crate_name() -> &'static str {
    "dekki-proto"
}

#[cfg(test)]
mod tests {
    use super::crate_name;

    #[test]
    fn placeholder_smoke() {
        assert_eq!(crate_name(), "dekki-proto");
    }
}
