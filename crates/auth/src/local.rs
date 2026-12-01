//! Reconnect credentials issued by a local host (#95, #103).
//!
//! A local host has a long-lived ECDSA P-256 key pair; its fingerprint is what
//! clients pin when pairing. When a client joins, the host issues it an
//! ES256-signed JWT (`iss = dekki-host:<fingerprint>`, `aud = dekki-local`,
//! `sub = <local principal ID>`). The client keeps it in secure storage and
//! presents it on reconnect.
//!
//! The key is P-256, not Ed25519: Dart's `dart:io` TLS client never offers
//! Ed25519 in its ClientHello, so it cannot handshake with a server whose
//! only certificate key is Ed25519 (#103). The JWT algorithm follows the
//! host key: ES256.

use jsonwebtoken::{Algorithm, DecodingKey, EncodingKey, Header, Validation, decode, encode};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{
    AuthError, Principal, PrincipalKind, Verifier, check_subject, check_times, map_jwt_error,
};

/// The audience every local credential carries.
pub const LOCAL_AUDIENCE: &str = "dekki-local";

/// The lowercase hex SHA-256 of a host's raw P-256 public key (the 65-byte
/// uncompressed point): the value shown in the pairing QR and compared
/// during pairing.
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
    /// An issuer from the host's PKCS#8 DER P-256 private key and its raw public key.
    #[must_use]
    pub fn new(pkcs8_der: &[u8], public_key: &[u8]) -> Self {
        Self {
            issuer: issuer_for(&host_fingerprint(public_key)),
            key: EncodingKey::from_ec_der(pkcs8_der),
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
        encode(&Header::new(Algorithm::ES256), &claims, &self.key)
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
    /// A verifier for the host with this raw P-256 public key.
    ///
    /// The key is the 65-byte uncompressed point: that is what
    /// [`DecodingKey::from_ec_der`] expects for ES256 verification
    /// (jsonwebtoken passes it straight to ring's
    /// `ECDSA_P256_SHA256_FIXED` verifier).
    #[must_use]
    pub fn new(public_key: &[u8]) -> Self {
        Self {
            issuer: issuer_for(&host_fingerprint(public_key)),
            key: DecodingKey::from_ec_der(public_key),
        }
    }

    /// The `iss` value credentials from this host carry.
    #[must_use]
    pub fn issuer(&self) -> &str {
        &self.issuer
    }
}

impl Verifier for LocalHostVerifier {
    fn verify(&self, token: &str, now_s: u64) -> Result<Principal, AuthError> {
        if token.is_empty() {
            return Err(AuthError::Missing);
        }
        let mut validation = Validation::new(Algorithm::ES256);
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
