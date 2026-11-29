//! Reconnect credentials issued by a local host (#95, #103).
//!
//! A local host has a long-lived Ed25519 key pair; its fingerprint is what
//! clients pin when pairing. When a client joins, the host issues it an
//! EdDSA-signed JWT (`iss = dekki-host:<fingerprint>`, `aud = dekki-local`,
//! `sub = <local principal ID>`). The client keeps it in secure storage and
//! presents it on reconnect.

use jsonwebtoken::{Algorithm, DecodingKey, EncodingKey, Header, Validation, decode, encode};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{AuthError, Principal, PrincipalKind, check_subject, check_times, map_jwt_error};

/// The audience every local credential carries.
pub const LOCAL_AUDIENCE: &str = "dekki-local";

/// The lowercase hex SHA-256 of a host's raw Ed25519 public key: the value
/// shown in the pairing QR and compared during pairing.
#[must_use]
pub fn host_fingerprint(public_key: &[u8]) -> String {
    Sha256::digest(public_key)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn issuer_for(fingerprint: &str) -> String {
    format!("dekki-host:{fingerprint}")
}

#[derive(Serialize, Deserialize)]
struct LocalClaims {
    iss: String,
    aud: String,
    sub: String,
    iat: u64,
    exp: u64,
}

/// Issues reconnect credentials on a local host.
pub struct LocalCredentialIssuer {
    issuer: String,
    key: EncodingKey,
}

impl std::fmt::Debug for LocalCredentialIssuer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LocalCredentialIssuer")
            .field("issuer", &self.issuer)
            .finish_non_exhaustive()
    }
}

impl LocalCredentialIssuer {
    /// An issuer from the host's PKCS#8 DER Ed25519 private key and its raw public key.
    #[must_use]
    pub fn new(pkcs8_der: &[u8], public_key: &[u8]) -> Self {
        Self {
            issuer: issuer_for(&host_fingerprint(public_key)),
            key: EncodingKey::from_ed_der(pkcs8_der),
        }
    }

    /// A credential for local principal `subject`, valid for `ttl_s` seconds.
    ///
    /// # Errors
    ///
    /// [`AuthError::InvalidSubject`] for an empty or oversized subject, or
    /// [`AuthError::InvalidKey`] if signing fails.
    pub fn issue(&self, subject: &str, now_s: u64, ttl_s: u64) -> Result<String, AuthError> {
        check_subject(subject)?;
        let claims = LocalClaims {
            iss: self.issuer.clone(),
            aud: LOCAL_AUDIENCE.to_owned(),
            sub: subject.to_owned(),
            iat: now_s,
            exp: now_s.saturating_add(ttl_s),
        };
        encode(&Header::new(Algorithm::EdDSA), &claims, &self.key)
            .map_err(|_| AuthError::InvalidKey)
    }
}

/// Verifies reconnect credentials for one local host.
#[derive(Clone)]
pub struct LocalHostVerifier {
    issuer: String,
    key: DecodingKey,
}

impl std::fmt::Debug for LocalHostVerifier {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LocalHostVerifier")
            .field("issuer", &self.issuer)
            .finish_non_exhaustive()
    }
}

impl LocalHostVerifier {
    /// A verifier for the host with this raw Ed25519 public key.
    #[must_use]
    pub fn new(public_key: &[u8]) -> Self {
        Self {
            issuer: issuer_for(&host_fingerprint(public_key)),
            key: DecodingKey::from_ed_der(public_key),
        }
    }

    /// The `iss` value credentials from this host carry.
    #[must_use]
    pub fn issuer(&self) -> &str {
        &self.issuer
    }

    /// Verify `token` at time `now_s`.
    ///
    /// # Errors
    ///
    /// An [`AuthError`] for any failed check.
    pub fn verify(&self, token: &str, now_s: u64) -> Result<Principal, AuthError> {
        if token.is_empty() {
            return Err(AuthError::Missing);
        }
        let mut validation = Validation::new(Algorithm::EdDSA);
        validation.set_audience(&[LOCAL_AUDIENCE]);
        validation.set_issuer(&[&self.issuer]);
        validation.set_required_spec_claims(&["exp", "iat", "sub", "aud", "iss"]);
        validation.validate_exp = false;
        validation.validate_nbf = false;
        let claims = decode::<LocalClaims>(token, &self.key, &validation)
            .map_err(|e| map_jwt_error(&e))?
            .claims;
        check_times(now_s, claims.exp, claims.iat, None)?;
        check_subject(&claims.sub)?;
        Ok(Principal {
            issuer: self.issuer.clone(),
            subject: claims.sub,
            kind: PrincipalKind::LocalMember,
        })
    }
}
