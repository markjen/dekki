//! A trivial verifier for tests and local development, behind the
//! `test-principal` cargo feature so it can never be built into a release.

use crate::{AuthError, Principal, PrincipalKind, Verifier, check_subject};

/// The issuer test principals carry.
pub const TEST_ISSUER: &str = "dekki-test";

/// Accepts `test:<subject>` (an account) and `test-guest:<subject>` (a guest).
#[derive(Clone, Copy, Debug, Default)]
pub struct TestVerifier;

impl Verifier for TestVerifier {
    /// Verify a test credential; the clock is ignored.
    fn verify(&self, token: &str, _now_s: u64) -> Result<Principal, AuthError> {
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
