//! Authenticated principals and the token verifiers that produce them.
//!
//! Every request the service handles is authenticated first: a verifier
//! turns a bearer credential into a [`Principal`], which the command
//! processor (`dekki_table::command`) scopes request IDs to. Verification is
//! pure. Verifiers take the current time as an argument and never fetch
//! anything; the caller refreshes signing keys (see [`KeyCache`] and
//! [`IdentityPlatformVerifier::refresh`]) and owns network I/O.
//!
//! Each verifier implements [`Verifier`], the interface the service calls.
//!
//! | Verifier | Credential | Issuer and audience |
//! | --- | --- | --- |
//! | [`IdentityPlatformVerifier`] | Firebase / Identity Platform ID token (RS256) | `iss = https://securetoken.google.com/<project>`, `aud = <project>` |
//! | [`LocalHostVerifier`] | Reconnect credential signed by a local host's ECDSA P-256 key | `iss = dekki-host:<fingerprint>`, `aud = dekki-local` |
//! | `TestVerifier` (feature `test-principal`) | `test:<subject>` or `test-guest:<subject>` | `iss = dekki-test` |
//!
//! Third-party clients sign users in with Identity Platform for the target
//! project and send the ID token as `Authorization: Bearer <token>`
//! (documented for developers in #105).
//!
//! Errors never contain the credential, its claims or key material, so they
//! are safe to log. Every [`AuthError`] maps to `UNAUTHENTICATED`.

mod identity_platform;
mod local;
#[cfg(feature = "test-principal")]
mod test_principal;

pub use identity_platform::{IdentityPlatformVerifier, KeyCache, parse_max_age};
pub use local::{LocalCredentialIssuer, LocalHostVerifier, host_fingerprint};
#[cfg(feature = "test-principal")]
pub use test_principal::TestVerifier;

/// The service-facing interface: turn a bearer credential into a
/// [`Principal`] at time `now_s` (seconds since the Unix epoch).
///
/// The service holds one `Box<dyn Verifier>` per deployment: Identity
/// Platform in the cloud, the local-host verifier on a LAN host, and the
/// test verifier in tests. Implementations are pure and never do I/O.
pub trait Verifier {
    /// Verify `credential`.
    ///
    /// # Errors
    ///
    /// An [`AuthError`]; every variant maps to `UNAUTHENTICATED`.
    fn verify(&self, credential: &str, now_s: u64) -> Result<Principal, AuthError>;

    /// Whether the verifier has the keys it needs to serve. Verifiers
    /// with fixed keys (local host, test) are always ready; verifiers
    /// whose keys arrive from a refresh loop are ready only once a
    /// key set has ever loaded — the readiness probe reports unready
    /// until then, and never merely because the set is stale.
    #[must_use]
    fn keys_ready(&self) -> bool {
        true
    }
}

/// Allowed clock skew, in seconds, for `exp`, `iat` and `auth_time`.
pub const CLOCK_SKEW_S: u64 = 60;

/// Who is making a request, as established by a verifier.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Principal {
    /// The token issuer, for example `https://securetoken.google.com/dekki-prod`.
    pub issuer: String,
    /// The stable subject (Identity Platform user ID or local principal ID).
    pub subject: String,
    /// Whether the principal is a guest or a signed-in account.
    pub kind: PrincipalKind,
}

/// The kind of principal.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PrincipalKind {
    /// An anonymous guest (Identity Platform anonymous sign-in, or a local guest).
    Guest,
    /// A signed-in account, with its sign-in provider (for example `google.com`).
    Account {
        /// The `firebase.sign_in_provider` claim.
        provider: String,
    },
    /// A principal issued by a local host for its own tables.
    LocalMember,
}

/// Why a credential was rejected. Never carries the credential itself.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum AuthError {
    /// No credential was presented.
    #[error("missing credential")]
    Missing,
    /// The credential is not a well-formed token.
    #[error("malformed credential")]
    Malformed,
    /// The token's algorithm is not the one this issuer uses.
    #[error("unexpected signing algorithm")]
    WrongAlgorithm,
    /// No key with the token's `kid` is known. The caller may refresh the
    /// key set once and retry.
    #[error("unknown signing key")]
    UnknownKey,
    /// The signature does not verify.
    #[error("invalid signature")]
    BadSignature,
    /// The token is past `exp`.
    #[error("credential expired")]
    Expired,
    /// The token was issued in the future (`iat` or `auth_time`).
    #[error("credential not yet valid")]
    NotYetValid,
    /// The `aud` claim is not this service.
    #[error("wrong audience")]
    WrongAudience,
    /// The `iss` claim is not the expected issuer.
    #[error("wrong issuer")]
    WrongIssuer,
    /// The `sub` claim is missing, empty or too long.
    #[error("invalid subject")]
    InvalidSubject,
    /// A key set or key could not be parsed.
    #[error("invalid key material")]
    InvalidKey,
}

impl AuthError {
    /// Whether refreshing the signing keys and retrying once could succeed.
    #[must_use]
    pub const fn retry_after_key_refresh(&self) -> bool {
        matches!(self, Self::UnknownKey)
    }
}

/// Check the time-based claims against `now_s`, allowing [`CLOCK_SKEW_S`].
pub(crate) fn check_times(
    now_s: u64,
    exp: u64,
    iat: u64,
    auth_time: Option<u64>,
) -> Result<(), AuthError> {
    if now_s >= exp.saturating_add(CLOCK_SKEW_S) {
        return Err(AuthError::Expired);
    }
    let latest = now_s.saturating_add(CLOCK_SKEW_S);
    if iat > latest || auth_time.is_some_and(|t| t > latest) {
        return Err(AuthError::NotYetValid);
    }
    Ok(())
}

/// Validate a subject: non-empty and at most 128 bytes, like Firebase UIDs.
pub(crate) fn check_subject(sub: &str) -> Result<(), AuthError> {
    if sub.is_empty() || sub.len() > 128 {
        Err(AuthError::InvalidSubject)
    } else {
        Ok(())
    }
}

/// Map a `jsonwebtoken` decode error to an [`AuthError`] without leaking detail.
pub(crate) fn map_jwt_error(error: &jsonwebtoken::errors::Error) -> AuthError {
    use jsonwebtoken::errors::ErrorKind as K;
    match error.kind() {
        K::InvalidSignature => AuthError::BadSignature,
        K::InvalidAlgorithm | K::InvalidAlgorithmName => AuthError::WrongAlgorithm,
        K::InvalidAudience => AuthError::WrongAudience,
        K::InvalidIssuer => AuthError::WrongIssuer,
        K::InvalidSubject => AuthError::InvalidSubject,
        K::ExpiredSignature => AuthError::Expired,
        K::ImmatureSignature => AuthError::NotYetValid,
        K::InvalidKeyFormat | K::InvalidRsaKey(_) | K::InvalidEcdsaKey => AuthError::InvalidKey,
        _ => AuthError::Malformed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn time_checks_allow_bounded_skew() {
        assert_eq!(check_times(1_000, 1_100, 900, Some(900)), Ok(()));
        assert_eq!(check_times(1_159, 1_100, 900, None), Ok(()), "within skew");
        assert_eq!(
            check_times(1_160, 1_100, 900, None),
            Err(AuthError::Expired)
        );
        assert_eq!(
            check_times(1_000, 2_000, 1_061, None),
            Err(AuthError::NotYetValid)
        );
        assert_eq!(
            check_times(1_000, 2_000, 900, Some(1_061)),
            Err(AuthError::NotYetValid)
        );
    }

    #[test]
    fn subjects_are_bounded() {
        assert_eq!(check_subject(""), Err(AuthError::InvalidSubject));
        assert_eq!(
            check_subject(&"a".repeat(129)),
            Err(AuthError::InvalidSubject)
        );
        assert_eq!(check_subject("uid-1"), Ok(()));
    }

    #[test]
    fn only_unknown_keys_suggest_a_refresh() {
        assert!(AuthError::UnknownKey.retry_after_key_refresh());
        assert!(!AuthError::BadSignature.retry_after_key_refresh());
    }
}
