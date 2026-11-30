//! Authorized sharing of an invite code as a link.
//!
//! The link is `{base}/join/{code}`, with the code in its `ABCD-EFGH`
//! sharing form. That path is the invite crate's canonical share-link
//! format; the client builds share sheets from it when the share slice
//! lands. The type never prints the link: it has no [`Display`](std::fmt::Display)
//! implementation and its [`Debug`](std::fmt::Debug) is redacted, so a
//! code or invite URL can only reach a log through an explicit
//! [`InviteUrl::as_str`] call at an authorized sharing site.

use std::fmt;

use crate::InviteCode;

/// An invite link for an authorized share sheet. Formatting with `Debug`
/// conceals it.
#[derive(Clone, PartialEq, Eq)]
pub struct InviteUrl(String);

impl InviteUrl {
    /// Build the share link for `code` under `base`, for example
    /// `https://dekki.games/join/ABCD-EFGH`.
    #[must_use]
    pub fn new(base: &str, code: &InviteCode) -> Self {
        Self(format!(
            "{}/join/{}",
            base.trim_end_matches('/'),
            code.for_sharing()
        ))
    }

    /// The link itself, for authorized sharing only. Never log the result.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for InviteUrl {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("InviteUrl([redacted])")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn share_link_carries_the_code_but_debug_conceals_it() {
        let code = InviteCode::parse("abcd-efgh").unwrap();
        let url = InviteUrl::new("https://dekki.games/", &code);
        assert_eq!(url.as_str(), "https://dekki.games/join/ABCD-EFGH");
        assert_eq!(format!("{url:?}"), "InviteUrl([redacted])");
        assert_eq!(url, InviteUrl::new("https://dekki.games", &code));
    }
}
