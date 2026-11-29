//! A trivial verifier for tests and local development, behind the
//! `test-principal` cargo feature so it can never be built into a release.

use crate::{AuthError, Principal, PrincipalKind, check_subject};

/// The issuer test principals carry.
pub const TEST_ISSUER: &str = "dekki-test";

/// Accepts `test:<subject>` (an account) and `test-guest:<subject>` (a guest).
#[derive(Clone, Copy, Debug, Default)]
pub struct TestVerifier;

impl TestVerifier {
    /// Verify a test credential.
    ///
    /// # Errors
    ///
    /// [`AuthError::Missing`], [`AuthError::Malformed`] or [`AuthError::InvalidSubject`].
    pub fn verify(&self, token: &str) -> Result<Principal, AuthError> {
        if token.is_empty() {
            return Err(AuthError::Missing);
        }
        let (kind, subject) = if let Some(s) = token.strip_prefix("test-guest:") {
            (PrincipalKind::Guest, s)
        } else if let Some(s) = token.strip_prefix("test:") {
            (
                PrincipalKind::Account {
                    provider: "test".to_owned(),
                },
                s,
            )
        } else {
            return Err(AuthError::Malformed);
        };
        check_subject(subject)?;
        Ok(Principal {
            issuer: TEST_ISSUER.to_owned(),
            subject: subject.to_owned(),
            kind,
        })
    }
}
