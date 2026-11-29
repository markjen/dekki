//! Big Two game module.

/// Returns the crate identifier for smoke verification.
///
/// ```
/// assert_eq!(dekki_game_bigtwo::crate_name(), "dekki-game-bigtwo");
/// ```
#[must_use]
pub const fn crate_name() -> &'static str {
    "dekki-game-bigtwo"
}

#[cfg(test)]
mod tests {
    use super::crate_name;

    #[test]
    fn placeholder_smoke() {
        assert_eq!(crate_name(), "dekki-game-bigtwo");
    }
}
