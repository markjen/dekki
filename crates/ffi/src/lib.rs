//! C ABI bindings for the embedded mobile host.

/// Returns the crate identifier for smoke verification.
///
/// ```
/// assert_eq!(dekki_ffi::crate_name(), "dekki-ffi");
/// ```
#[must_use]
pub const fn crate_name() -> &'static str {
    "dekki-ffi"
}

#[cfg(test)]
mod tests {
    use super::crate_name;

    #[test]
    fn placeholder_smoke() {
        assert_eq!(crate_name(), "dekki-ffi");
    }
}
