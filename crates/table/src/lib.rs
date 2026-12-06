//! Table lifecycle, seating, command processor, game flow, and timers.

pub mod account;
pub mod chips;
pub mod command;
pub mod flow;
pub mod lifecycle;
pub mod projection;
pub mod seating;
pub mod serde_pairs;
pub mod status;
pub mod timer;

#[cfg(feature = "testgame")]
pub mod testgame;

pub use status::StatusClass;

/// Returns the crate identifier for smoke verification.
///
/// ```
/// assert_eq!(dekki_table::crate_name(), "dekki-table");
/// ```
#[must_use]
pub const fn crate_name() -> &'static str {
    "dekki-table"
}

#[cfg(test)]
mod tests {
    use super::crate_name;

    #[test]
    fn placeholder_smoke() {
        assert_eq!(crate_name(), "dekki-table");
    }
}
