//! Separate cryptographic operations for indexed lookup and authorized sharing.

use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

use ring::{
    aead::{AES_256_GCM, Aad, LessSafeKey, NONCE_LEN, Nonce, UnboundKey},
    hmac,
    rand::{SecureRandom, SystemRandom},
};
use zeroize::Zeroizing;

use crate::InviteCode;

/// A cryptographic operation failed. Details omit keys, codes and plaintext.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KmsError {
    /// The requested index key version is not configured.
    UnknownIndexVersion,
    /// The same index key version was supplied twice.
    DuplicateIndexVersion,
    /// A cryptographic operation or authentication check failed.
    CryptographicFailure,
}

impl fmt::Display for KmsError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::UnknownIndexVersion => "unknown invite index key version",
            Self::DuplicateIndexVersion => "duplicate invite index key version",
            Self::CryptographicFailure => "invite cryptography failed",
        })
    }
}

impl Error for KmsError {}

/// Cryptographic operations supplied by a local host or a managed KMS.
pub trait Kms {
    /// Compute the HMAC under exactly the requested index key version.
    ///
    /// # Errors
    ///
    /// The key version is unavailable or signing failed.
    fn index_tag(&self, version: u32, code: &InviteCode) -> Result<[u8; 32], KmsError>;

    /// Encrypt a per-invite data key under a separate wrapping key.
    ///
    /// # Errors
    ///
    /// The wrapping key is unavailable or encryption failed.
    fn wrap_key(&self, context: &[u8], key: &[u8; 32]) -> Result<Vec<u8>, KmsError>;

    /// Recover the data key, authenticating the original context.
    ///
    /// # Errors
    ///
    /// The wrapping key is unavailable or decryption failed.
    fn unwrap_key(
        &self,
        context: &[u8],
        wrapped_key: &[u8],
    ) -> Result<Zeroizing<[u8; 32]>, KmsError>;
}

/// The index tag to look up or reserve atomically with the table invite.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct IndexTag {
    /// The HMAC key version.
    pub version: u32,
    /// HMAC of the canonical invite code.
    pub tag: [u8; 32],
}

/// HMAC values under the current and optional previous key versions.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct InviteIndexTags {
    /// The tag to reserve for a new invite.
    pub current: IndexTag,
    /// Check this tag for uniqueness before reserving the current tag.
    pub previous: Option<IndexTag>,
}

impl InviteIndexTags {
    /// Compute both tags for a lookup or a uniqueness check during rotation.
    /// Fails if either configured version is unavailable.
    ///
    /// # Errors
    ///
    /// The same version was supplied for both keys, or signing failed.
    pub fn compute(
        kms: &impl Kms,
        code: &InviteCode,
        current: u32,
        previous: Option<u32>,
    ) -> Result<Self, KmsError> {
        if previous == Some(current) {
            return Err(KmsError::DuplicateIndexVersion);
        }
        let sign = |version| {
            kms.index_tag(version, code)
                .map(|tag| IndexTag { version, tag })
        };
        Ok(Self {
            current: sign(current)?,
            previous: previous.map(sign).transpose()?,
        })
    }
}

/// Stored encrypted invite and wrapped data key. Neither field is plaintext.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct InviteEnvelope {
    /// Backend-specific wrapped key, including any provider key identifiers.
    pub wrapped_key: Vec<u8>,
    /// Authenticated ciphertext with its nonce prefix.
    pub ciphertext: Vec<u8>,
}

impl InviteEnvelope {
    /// Encrypt an invite with a new random data key. Bind `context` to the
    /// table and its invite generation using the caller's canonical encoding.
    ///
    /// # Errors
    ///
    /// Randomness, local encryption or key wrapping failed.
    pub fn seal(kms: &impl Kms, context: &[u8], code: &InviteCode) -> Result<Self, KmsError> {
        let rng = SystemRandom::new();
        let mut data_key = Zeroizing::new([0; 32]);
        rng.fill(data_key.as_mut())
            .map_err(|_| KmsError::CryptographicFailure)?;
        let ciphertext = seal(
            &rng,
            &aead_key(data_key.as_ref())?,
            context,
            code.normalized(),
        )?;
        let wrapped_key = kms.wrap_key(context, &data_key)?;
        Ok(Self {
            wrapped_key,
            ciphertext,
        })
    }

    /// Recover an invite for an authorized share operation.
    ///
    /// # Errors
    ///
    /// The wrapped key, ciphertext or associated context is invalid.
    pub fn open(&self, kms: &impl Kms, context: &[u8]) -> Result<InviteCode, KmsError> {
        let data_key = kms.unwrap_key(context, &self.wrapped_key)?;
        let plaintext = open(&aead_key(data_key.as_ref())?, context, &self.ciphertext)?;
        let code = std::str::from_utf8(&plaintext).map_err(|_| KmsError::CryptographicFailure)?;
        InviteCode::parse(code).ok_or(KmsError::CryptographicFailure)
    }
}

/// Local-host KMS backed by provisioned HMAC keys and a separate AES key.
/// Keep the wrapping key stable for as long as its envelopes are retained.
pub struct LocalKms {
    indexes: BTreeMap<u32, hmac::Key>,
    wrapping: LessSafeKey,
    rng: SystemRandom,
}

impl LocalKms {
    /// Load independently provisioned keys for local use.
    ///
    /// # Errors
    ///
    /// The key configuration has duplicate index versions or an invalid wrapping key.
    pub fn new(
        indexes: impl IntoIterator<Item = (u32, Zeroizing<[u8; 32]>)>,
        wrapping: Zeroizing<[u8; 32]>,
    ) -> Result<Self, KmsError> {
        let mut keys = BTreeMap::new();
        for (version, index) in indexes {
            if keys
                .insert(version, hmac::Key::new(hmac::HMAC_SHA256, index.as_ref()))
                .is_some()
            {
                return Err(KmsError::DuplicateIndexVersion);
            }
        }
        Ok(Self {
            indexes: keys,
            wrapping: aead_key(wrapping.as_ref())?,
            rng: SystemRandom::new(),
        })
    }
}

impl Kms for LocalKms {
    fn index_tag(&self, version: u32, code: &InviteCode) -> Result<[u8; 32], KmsError> {
        let key = self
            .indexes
            .get(&version)
            .ok_or(KmsError::UnknownIndexVersion)?;
        hmac::sign(key, code.normalized())
            .as_ref()
            .try_into()
            .map_err(|_| KmsError::CryptographicFailure)
    }

    fn wrap_key(&self, context: &[u8], key: &[u8; 32]) -> Result<Vec<u8>, KmsError> {
        seal(&self.rng, &self.wrapping, context, key)
    }

    fn unwrap_key(
        &self,
        context: &[u8],
        wrapped_key: &[u8],
    ) -> Result<Zeroizing<[u8; 32]>, KmsError> {
        let key = open(&self.wrapping, context, wrapped_key)?;
        let bytes = key
            .as_slice()
            .try_into()
            .map_err(|_| KmsError::CryptographicFailure)?;
        Ok(Zeroizing::new(bytes))
    }
}

fn aead_key(bytes: &[u8]) -> Result<LessSafeKey, KmsError> {
    UnboundKey::new(&AES_256_GCM, bytes)
        .map(LessSafeKey::new)
        .map_err(|_| KmsError::CryptographicFailure)
}

fn seal(
    rng: &SystemRandom,
    key: &LessSafeKey,
    context: &[u8],
    plaintext: &[u8],
) -> Result<Vec<u8>, KmsError> {
    let mut nonce = [0; NONCE_LEN];
    rng.fill(&mut nonce)
        .map_err(|_| KmsError::CryptographicFailure)?;
    let mut bytes = Zeroizing::new(plaintext.to_vec());
    let tag = key
        .seal_in_place_separate_tag(
            Nonce::assume_unique_for_key(nonce),
            Aad::from(context),
            &mut bytes,
        )
        .map_err(|_| KmsError::CryptographicFailure)?;
    let mut sealed = nonce.to_vec();
    sealed.extend_from_slice(&bytes);
    sealed.extend_from_slice(tag.as_ref());
    Ok(sealed)
}

fn open(key: &LessSafeKey, context: &[u8], sealed: &[u8]) -> Result<Zeroizing<Vec<u8>>, KmsError> {
    let (nonce, ciphertext) = sealed
        .split_at_checked(NONCE_LEN)
        .ok_or(KmsError::CryptographicFailure)?;
    let nonce =
        Nonce::try_assume_unique_for_key(nonce).map_err(|_| KmsError::CryptographicFailure)?;
    let mut bytes = Zeroizing::new(ciphertext.to_vec());
    let len = key
        .open_in_place(nonce, Aad::from(context), &mut bytes)
        .map_err(|_| KmsError::CryptographicFailure)?
        .len();
    bytes.truncate(len);
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kms() -> LocalKms {
        LocalKms::new(
            [(1, Zeroizing::new([1; 32])), (2, Zeroizing::new([2; 32]))],
            Zeroizing::new([3; 32]),
        )
        .unwrap()
    }

    #[test]
    fn tags_cover_both_versions_and_normalize_aliases() {
        let kms = kms();
        let code = InviteCode::parse("01ZX-2345").unwrap();
        let alias = InviteCode::parse("olzx2345").unwrap();
        let old = InviteIndexTags::compute(&kms, &code, 1, None).unwrap();
        let rotated = InviteIndexTags::compute(&kms, &alias, 2, Some(1)).unwrap();
        assert_eq!(rotated.previous, Some(old.current));
        assert_ne!(rotated.current.tag, old.current.tag);
        assert_eq!(
            InviteIndexTags::compute(&kms, &code, 2, Some(3)),
            Err(KmsError::UnknownIndexVersion)
        );
        assert_eq!(
            InviteIndexTags::compute(&kms, &code, 2, Some(2)),
            Err(KmsError::DuplicateIndexVersion)
        );
    }

    #[test]
    fn envelope_requires_its_original_context_and_authenticates_both_parts() {
        let kms = kms();
        let code = InviteCode::parse("ABCD-EFGH").unwrap();
        let envelope = InviteEnvelope::seal(&kms, b"table-a/1", &code).unwrap();
        let second = InviteEnvelope::seal(&kms, b"table-a/1", &code).unwrap();
        assert_ne!(envelope, second);
        assert_eq!(envelope.open(&kms, b"table-a/1"), Ok(code));
        assert_eq!(
            envelope.open(&kms, b"table-b/1"),
            Err(KmsError::CryptographicFailure)
        );
        let mut tampered = envelope.clone();
        tampered.ciphertext[NONCE_LEN] ^= 1;
        assert_eq!(
            tampered.open(&kms, b"table-a/1"),
            Err(KmsError::CryptographicFailure)
        );
        let mut tampered = envelope;
        tampered.wrapped_key[NONCE_LEN] ^= 1;
        assert_eq!(
            tampered.open(&kms, b"table-a/1"),
            Err(KmsError::CryptographicFailure)
        );
    }
}
