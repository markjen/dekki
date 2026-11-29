//! SQLite storage adapter.

/// Returns the crate identifier for smoke verification.
///
/// ```
/// assert_eq!(dekki_store_sqlite::crate_name(), "dekki-store-sqlite");
/// ```
#[must_use]
pub const fn crate_name() -> &'static str {
    "dekki-store-sqlite"
}

#[cfg(test)]
mod tests {
    use super::crate_name;

    #[test]
    fn placeholder_smoke() {
        assert_eq!(crate_name(), "dekki-store-sqlite");
    }
}
