//! Texas Hold'em game module.

/// Returns the crate identifier for smoke verification.
///
/// ```
/// assert_eq!(dekki_game_holdem::crate_name(), "dekki-game-holdem");
/// ```
#[must_use]
pub const fn crate_name() -> &'static str {
    "dekki-game-holdem"
}

#[cfg(test)]
mod tests {
    use super::crate_name;

    #[test]
    fn placeholder_smoke() {
        assert_eq!(crate_name(), "dekki-game-holdem");
    }
}
