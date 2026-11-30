//! Local LAN host daemon, pairing, and Nearby envelope.

pub mod envelope;

/// Returns the crate identifier for smoke verification.
///
/// ```
/// assert_eq!(dekki_host::crate_name(), "dekki-host");
/// ```
#[must_use]
pub const fn crate_name() -> &'static str {
    "dekki-host"
}

#[cfg(test)]
mod tests {
    use super::crate_name;

    #[test]
    fn placeholder_smoke() {
        assert_eq!(crate_name(), "dekki-host");
    }
}
