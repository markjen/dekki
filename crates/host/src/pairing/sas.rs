//! The short authentication string (SAS) for local pairing (#103).
//!
//! The SAS is what the user compares on the two screens to authenticate
//! the host key exchange. Both sides derive it from the same input —
//! the host fingerprint, the lowercase hex SHA-256 of the host public
//! key — so a man in the middle who presents a different key makes the
//! two displays disagree and the user aborts:
//!
//! ```text
//! sas = first-6-decimal-digits( SHA-256("dekki-sas-v1:" || fingerprint-hex) )
//! ```
//!
//! The digest's first four bytes are read big-endian and reduced modulo
//! 1,000,000, then rendered as two groups of three digits (`123-456`).
//! Six digits are about 20 bits: the SAS is a human-comparable check
//! value, not a secret, and it only authenticates the exchange if the
//! user actually compares the two screens. The fingerprint itself is
//! never a secret either — it is served by `/local/v1/info` and carried
//! in the mDNS TXT records — but the local code alone never
//! authenticates the host: the code proves the *client* to the host at
//! `POST /local/v1/pair`, while the SAS (or the QR fingerprint) proves
//! the *host* to the client.
//!
//! The Dart client implements the same derivation
//! (`app/lib/features/local/pairing/sas.dart`); the two share the test
//! vector in [`tests::sas_matches_the_shared_test_vector`].

use sha2::{Digest, Sha256};

use crate::error::HostError;

/// The domain separator for the SAS digest. Bumping the version
/// changes every SAS, so both sides must agree on it.
const SAS_DOMAIN: &str = "dekki-sas-v1";

/// The number of decimal digits in a SAS.
const SAS_DIGITS: u32 = 1_000_000;

/// A host fingerprint must be 64 lowercase hex chars.
fn valid_fingerprint(fingerprint: &str) -> bool {
    fingerprint.len() == 64
        && fingerprint
            .chars()
            .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
}

/// The short authentication string for `fingerprint` (lowercase hex
/// SHA-256 of the host public key), rendered `NNN-NNN`.
///
/// # Errors
///
/// [`HostError::LocalCode`] when the fingerprint is not 64 lowercase
/// hex characters. (The error variant is reused because the SAS is a
/// pairing input derived from the host identity; no new variant is
/// needed for a pure validation failure.)
pub fn short_auth_string(fingerprint: &str) -> Result<String, HostError> {
    if !valid_fingerprint(fingerprint) {
        return Err(HostError::LocalCode(
            "fingerprint must be 64 lowercase hex characters".to_owned(),
        ));
    }
    let mut digest = Sha256::new();
    digest.update(SAS_DOMAIN.as_bytes());
    digest.update(b":");
    digest.update(fingerprint.as_bytes());
    let hash = digest.finalize();
    let value = u32::from_be_bytes([hash[0], hash[1], hash[2], hash[3]]) % SAS_DIGITS;
    Ok(format!("{:03}-{:03}", value / 1000, value % 1000))
}

/// Whether `presented` is the SAS for `fingerprint`, compared without
/// early exit after the same normalization the host uses.
#[must_use]
pub fn sas_matches(fingerprint: &str, presented: &str) -> bool {
    let Ok(expected) = short_auth_string(fingerprint) else {
        return false;
    };
    let presented = presented.trim();
    let a = expected.as_bytes();
    let b = presented.as_bytes();
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for i in 0..a.len() {
        diff |= a[i] ^ b[i];
    }
    diff == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    // The shared cross-language test vector: the Dart implementation
    // must produce the same SAS for this fingerprint.
    const VECTOR_FINGERPRINT: &str =
        "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
    const VECTOR_SAS: &str = "055-050";

    #[test]
    fn sas_matches_the_shared_test_vector() {
        assert_eq!(
            short_auth_string(VECTOR_FINGERPRINT).expect("sas"),
            VECTOR_SAS
        );
    }

    #[test]
    fn sas_is_stable_and_six_digits() {
        let first = short_auth_string(VECTOR_FINGERPRINT).expect("sas");
        let second = short_auth_string(VECTOR_FINGERPRINT).expect("sas");
        assert_eq!(first, second);
        assert_eq!(first.len(), 7);
        assert_eq!(first.chars().nth(3), Some('-'));
        assert!(
            first
                .chars()
                .filter(|c| *c != '-')
                .all(|c| c.is_ascii_digit())
        );
    }

    #[test]
    fn sas_differs_for_a_different_fingerprint() {
        let other = "fedcba9876543210fedcba9876543210fedcba9876543210fedcba9876543210";
        assert_ne!(
            short_auth_string(VECTOR_FINGERPRINT).expect("sas"),
            short_auth_string(other).expect("sas")
        );
    }

    #[test]
    fn sas_matches_is_constant_time_and_rejects_mismatch() {
        assert!(sas_matches(VECTOR_FINGERPRINT, VECTOR_SAS));
        assert!(sas_matches(VECTOR_FINGERPRINT, " 055-050 "));
        assert!(!sas_matches(VECTOR_FINGERPRINT, "055-051"));
        assert!(!sas_matches(VECTOR_FINGERPRINT, "055050"));
        assert!(!sas_matches(VECTOR_FINGERPRINT, ""));
    }

    #[test]
    fn bad_fingerprints_are_errors() {
        assert!(short_auth_string("").is_err());
        assert!(short_auth_string("0123").is_err());
        assert!(short_auth_string(&"0".repeat(63)).is_err());
        assert!(short_auth_string(&"0".repeat(65)).is_err());
        assert!(short_auth_string(&"g".repeat(64)).is_err());
        assert!(short_auth_string(VECTOR_FINGERPRINT.to_uppercase().as_str()).is_err());
        assert!(!sas_matches("not a fingerprint", VECTOR_SAS));
    }
}
