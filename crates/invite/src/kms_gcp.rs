//! Cloud KMS implementation of the [`Kms`] trait.
//!
//! One [`GcpKms`] holds two key resource names, as Terraform declares
//! them in `infra/modules/app/main.tf` (`#52`):
//!
//! * the invite HMAC key (`invite-hmac`, purpose `MAC`, HMAC-SHA256):
//!   one `MacSign` per key version over the normalized code;
//! * one envelope key: `invite-code-envelope` for invite codes, or
//!   `audit-envelope` for the deck-and-salt audit envelope. Both envelopes
//!   use the same [`Kms::wrap_key`] / [`Kms::unwrap_key`] pair — the
//!   service builds one `GcpKms` per envelope key — with the caller's
//!   context as the additional authenticated data.
//!
//! The HMAC key never rotates on a schedule (Cloud KMS forbids rotation
//! schedules on MAC keys); rotation creates a new key version, and
//! lookups resolve both versions until reindexing finishes
//! ([`InviteIndexTags`]).
//!
//! The client is Google's official `google-cloud-kms-v1` client — unlike
//! Firestore, KMS does have an official Rust client — pinned to exactly
//! `1.17.0`. The [`Kms`] trait is synchronous and the client is async,
//! so calls run on one process-wide Tokio runtime owned by a dedicated
//! thread, as in `dekki-store-firestore`.

#[cfg(test)]
use std::collections::BTreeMap;

use google_cloud_gax::error::rpc::Code;
use google_cloud_kms_v1::client::KeyManagementService;
use google_cloud_kms_v1::model::{DecryptResponse, EncryptResponse, MacSignResponse};
#[cfg(test)]
use ring::{
    aead::{AES_256_GCM, Aad, LessSafeKey, NONCE_LEN, Nonce, UnboundKey},
    hmac,
};
use zeroize::Zeroizing;

use crate::{InviteCode, Kms, KmsError};

/// A KMS key resource name, for example
/// `projects/dekki-staging/locations/us-central1/keyRings/dekki-staging/cryptoKeys/invite-hmac`.
fn valid_key_name(name: &str) -> bool {
    name.starts_with("projects/")
        && name.contains("/cryptoKeys/")
        && !name.ends_with('/')
        && !name.contains("//")
}

/// Drive `future` on `handle`, from any calling context. See
/// `dekki-store-firestore` for why a call made from inside a runtime
/// runs on a plain thread instead.
fn block_on<F>(handle: &tokio::runtime::Handle, future: F) -> F::Output
where
    F: std::future::Future + Send,
    F::Output: Send,
{
    if tokio::runtime::Handle::try_current().is_ok() {
        std::thread::scope(|scope| {
            let joined = scope.spawn(|| handle.block_on(future)).join();
            match joined {
                Ok(output) => output,
                Err(_) => panic!("Cloud KMS worker thread failed"),
            }
        })
    } else {
        handle.block_on(future)
    }
}

fn runtime_handle() -> tokio::runtime::Handle {
    static HANDLE: std::sync::OnceLock<tokio::runtime::Handle> = std::sync::OnceLock::new();
    HANDLE
        .get_or_init(|| {
            let (sender, receiver) = std::sync::mpsc::channel();
            std::thread::Builder::new()
                .name("dekki-kms-runtime".to_string())
                .spawn(move || {
                    let runtime = tokio::runtime::Builder::new_multi_thread()
                        .enable_all()
                        .build()
                        .expect("Cloud KMS runtime");
                    let handle = runtime.handle().clone();
                    if sender.send(handle).is_err() {
                        return;
                    }
                    loop {
                        std::thread::park();
                    }
                })
                .expect("Cloud KMS runtime thread");
            receiver.recv().expect("Cloud KMS runtime handle")
        })
        .clone()
}

/// A Cloud KMS signing failure for a missing key version reads as
/// [`KmsError::UnknownIndexVersion`]; anything else is a
/// [`KmsError::CryptographicFailure`].
fn sign_error(error: google_cloud_gax::error::Error) -> KmsError {
    if error
        .status()
        .is_some_and(|status| status.code == Code::NotFound)
    {
        KmsError::UnknownIndexVersion
    } else {
        KmsError::CryptographicFailure
    }
}

/// Cloud KMS implementation of [`Kms`].
pub struct GcpKms {
    client: KeyManagementService,
    handle: tokio::runtime::Handle,
    hmac_key: String,
    envelope_key: String,
}

impl GcpKms {
    /// Build from an existing client. Tests use
    /// [`KeyManagementService::from_stub`] with a fake; production uses
    /// [`GcpKms::open`].
    ///
    /// # Errors
    ///
    /// Either resource name is not a KMS key name.
    pub fn from_client(
        client: KeyManagementService,
        hmac_key: String,
        envelope_key: String,
    ) -> Result<Self, KmsError> {
        if !valid_key_name(&hmac_key) || !valid_key_name(&envelope_key) {
            return Err(KmsError::CryptographicFailure);
        }
        Ok(Self {
            client,
            handle: runtime_handle(),
            hmac_key,
            envelope_key,
        })
    }

    /// Open with Application Default Credentials, capturing the caller's
    /// runtime handle for the synchronous [`Kms`] calls.
    ///
    /// # Errors
    ///
    /// Either resource name is not a KMS key name, or the client cannot
    /// be built (no credentials).
    pub async fn open(hmac_key: String, envelope_key: String) -> Result<Self, KmsError> {
        if !valid_key_name(&hmac_key) || !valid_key_name(&envelope_key) {
            return Err(KmsError::CryptographicFailure);
        }
        let client = KeyManagementService::builder()
            .build()
            .await
            .map_err(|_| KmsError::CryptographicFailure)?;
        Ok(Self {
            client,
            handle: tokio::runtime::Handle::current(),
            hmac_key,
            envelope_key,
        })
    }
}

impl Kms for GcpKms {
    fn index_tag(&self, version: u32, code: &InviteCode) -> Result<[u8; 32], KmsError> {
        if version == 0 {
            return Err(KmsError::UnknownIndexVersion);
        }
        let name = format!("{}/cryptoKeyVersions/{version}", self.hmac_key);
        let response: MacSignResponse = block_on(
            &self.handle,
            self.client
                .mac_sign()
                .set_name(name.clone())
                .set_data(bytes::Bytes::copy_from_slice(code.normalized()))
                .send(),
        )
        .map_err(sign_error)?;
        if response.name != name {
            return Err(KmsError::CryptographicFailure);
        }
        response
            .mac
            .as_ref()
            .try_into()
            .map_err(|_| KmsError::CryptographicFailure)
    }

    fn wrap_key(&self, context: &[u8], key: &[u8; 32]) -> Result<Vec<u8>, KmsError> {
        let response: EncryptResponse = block_on(
            &self.handle,
            self.client
                .encrypt()
                .set_name(self.envelope_key.clone())
                .set_plaintext(bytes::Bytes::copy_from_slice(key))
                .set_additional_authenticated_data(bytes::Bytes::copy_from_slice(context))
                .send(),
        )
        .map_err(|_| KmsError::CryptographicFailure)?;
        let version_prefix = format!("{}/cryptoKeyVersions/", self.envelope_key);
        if !response.name.starts_with(&version_prefix) {
            return Err(KmsError::CryptographicFailure);
        }
        Ok(response.ciphertext.to_vec())
    }

    fn unwrap_key(
        &self,
        context: &[u8],
        wrapped_key: &[u8],
    ) -> Result<Zeroizing<[u8; 32]>, KmsError> {
        let response: DecryptResponse = block_on(
            &self.handle,
            self.client
                .decrypt()
                .set_name(self.envelope_key.clone())
                .set_ciphertext(bytes::Bytes::copy_from_slice(wrapped_key))
                .set_additional_authenticated_data(bytes::Bytes::copy_from_slice(context))
                .send(),
        )
        .map_err(|_| KmsError::CryptographicFailure)?;
        let key: [u8; 32] = response
            .plaintext
            .as_ref()
            .try_into()
            .map_err(|_| KmsError::CryptographicFailure)?;
        Ok(Zeroizing::new(key))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{InviteEnvelope, InviteIndexTags};
    use google_cloud_kms_v1::stub::KeyManagementService as KmsStub;
    use ring::rand::{SecureRandom, SystemRandom};

    const HMAC_KEY: &str =
        "projects/test/locations/us-central1/keyRings/dekki-test/cryptoKeys/invite-hmac";
    const ENVELOPE_KEY: &str =
        "projects/test/locations/us-central1/keyRings/dekki-test/cryptoKeys/invite-code-envelope";

    /// A fake KMS stub: HMAC-SHA256 for `MacSign`, AES-256-GCM envelope
    /// encryption for `Encrypt`/`Decrypt`, with the request's context as
    /// AAD. It checks the resource names and AAD exactly like the real
    /// service would, without credentials.
    #[derive(Debug)]
    struct FakeKms {
        indexes: BTreeMap<u32, hmac::Key>,
        wrapping: LessSafeKey,
    }

    impl FakeKms {
        fn version(name: &str) -> Option<u32> {
            name.rsplit("/cryptoKeyVersions/").next()?.parse().ok()
        }

        fn seal(&self, context: &[u8], plaintext: &[u8]) -> Vec<u8> {
            let rng = SystemRandom::new();
            let mut nonce = [0; NONCE_LEN];
            rng.fill(&mut nonce).expect("random nonce");
            let mut bytes = Zeroizing::new(plaintext.to_vec());
            let tag = self
                .wrapping
                .seal_in_place_separate_tag(
                    Nonce::assume_unique_for_key(nonce),
                    Aad::from(context),
                    &mut bytes,
                )
                .expect("seal");
            let mut sealed = nonce.to_vec();
            sealed.extend_from_slice(&bytes);
            sealed.extend_from_slice(tag.as_ref());
            sealed
        }

        fn open(&self, context: &[u8], sealed: &[u8]) -> Result<Vec<u8>, ()> {
            let (nonce, ciphertext) = sealed.split_at_checked(NONCE_LEN).ok_or(())?;
            let nonce = Nonce::try_assume_unique_for_key(nonce).map_err(|_| ())?;
            let mut bytes = Zeroizing::new(ciphertext.to_vec());
            let len = self
                .wrapping
                .open_in_place(nonce, Aad::from(context), &mut bytes)
                .map_err(|_| ())?
                .len();
            bytes.truncate(len);
            Ok(bytes.to_vec())
        }
    }

    impl KmsStub for FakeKms {
        fn mac_sign(
            &self,
            req: google_cloud_kms_v1::model::MacSignRequest,
            _options: google_cloud_gax::options::RequestOptions,
        ) -> impl std::future::Future<
            Output = google_cloud_kms_v1::Result<
                google_cloud_gax::response::Response<MacSignResponse>,
            >,
        > + Send {
            let result = (|| {
                let version = Self::version(&req.name).ok_or(())?;
                let key = self.indexes.get(&version).ok_or(())?;
                let tag = hmac::sign(key, &req.data);
                // The models are `#[non_exhaustive]`, so build them from
                // `Default` and assign the fields.
                let mut response = MacSignResponse::default();
                response.name = req.name.clone();
                response.mac = bytes::Bytes::copy_from_slice(tag.as_ref());
                Ok(response)
            })();
            async move {
                match result {
                    Ok(response) => Ok(google_cloud_gax::response::Response::from(response)),
                    Err(()) => Err(google_cloud_gax::error::Error::service(
                        google_cloud_gax::error::rpc::Status::default()
                            .set_code(Code::NotFound)
                            .set_message("key version not found"),
                    )),
                }
            }
        }

        fn encrypt(
            &self,
            req: google_cloud_kms_v1::model::EncryptRequest,
            _options: google_cloud_gax::options::RequestOptions,
        ) -> impl std::future::Future<
            Output = google_cloud_kms_v1::Result<
                google_cloud_gax::response::Response<EncryptResponse>,
            >,
        > + Send {
            let sealed = self.seal(&req.additional_authenticated_data, &req.plaintext);
            let mut response = EncryptResponse::default();
            response.name = format!("{ENVELOPE_KEY}/cryptoKeyVersions/1");
            response.ciphertext = bytes::Bytes::from(sealed);
            async move { Ok(google_cloud_gax::response::Response::from(response)) }
        }

        fn decrypt(
            &self,
            req: google_cloud_kms_v1::model::DecryptRequest,
            _options: google_cloud_gax::options::RequestOptions,
        ) -> impl std::future::Future<
            Output = google_cloud_kms_v1::Result<
                google_cloud_gax::response::Response<DecryptResponse>,
            >,
        > + Send {
            let result = self
                .open(&req.additional_authenticated_data, &req.ciphertext)
                .map(|plaintext| {
                    let mut response = DecryptResponse::default();
                    response.plaintext = bytes::Bytes::from(plaintext);
                    response
                });
            async move {
                match result {
                    Ok(response) => Ok(google_cloud_gax::response::Response::from(response)),
                    Err(()) => Err(google_cloud_gax::error::Error::service(
                        google_cloud_gax::error::rpc::Status::default()
                            .set_code(Code::FailedPrecondition)
                            .set_message("decryption failed"),
                    )),
                }
            }
        }
    }

    fn kms() -> GcpKms {
        let fake = FakeKms {
            indexes: BTreeMap::from([
                (1, hmac::Key::new(hmac::HMAC_SHA256, &[1; 32])),
                (2, hmac::Key::new(hmac::HMAC_SHA256, &[2; 32])),
            ]),
            wrapping: LessSafeKey::new(
                UnboundKey::new(&AES_256_GCM, &[3; 32]).expect("wrapping key"),
            ),
        };
        let client = KeyManagementService::from_stub::<FakeKms>(std::sync::Arc::new(fake));
        GcpKms::from_client(client, HMAC_KEY.into(), ENVELOPE_KEY.into()).expect("fake KMS")
    }

    #[test]
    fn tags_cover_both_versions_and_reject_unknown_ones() {
        let kms = kms();
        let code = InviteCode::parse("01ZX-2345").unwrap();
        let alias = InviteCode::parse("olzx2345").unwrap();
        let old = InviteIndexTags::compute(&kms, &code, 1, None).unwrap();
        let rotated = InviteIndexTags::compute(&kms, &alias, 2, Some(1)).unwrap();
        assert_eq!(rotated.previous, Some(old.current));
        assert_ne!(rotated.current.tag, old.current.tag);
        // The tag is a plain HMAC-SHA256 over the normalized code.
        let expected = hmac::sign(
            &hmac::Key::new(hmac::HMAC_SHA256, &[1; 32]),
            code.normalized(),
        );
        assert_eq!(old.current.tag.as_slice(), expected.as_ref());
        assert_eq!(
            InviteIndexTags::compute(&kms, &code, 2, Some(3)),
            Err(KmsError::UnknownIndexVersion),
            "a version the key does not have reads as unknown"
        );
        assert_eq!(
            kms.index_tag(0, &code),
            Err(KmsError::UnknownIndexVersion),
            "version 0 is never a KMS version"
        );
    }

    #[test]
    fn envelope_requires_its_original_context() {
        let kms = kms();
        let code = InviteCode::parse("ABCD-EFGH").unwrap();
        let envelope = InviteEnvelope::seal(&kms, b"table-a/1", &code).unwrap();
        let second = InviteEnvelope::seal(&kms, b"table-a/1", &code).unwrap();
        assert_ne!(envelope, second, "a fresh data key each seal");
        assert_eq!(envelope.open(&kms, b"table-a/1"), Ok(code));
        assert_eq!(
            envelope.open(&kms, b"table-b/1"),
            Err(KmsError::CryptographicFailure),
            "the context authenticates the unwrap"
        );
        let mut tampered = envelope.clone();
        tampered.ciphertext[NONCE_LEN] ^= 1;
        assert_eq!(
            tampered.open(&kms, b"table-a/1"),
            Err(KmsError::CryptographicFailure)
        );
    }

    #[test]
    fn key_names_are_validated_at_construction() {
        let client = KeyManagementService::from_stub::<FakeKms>(std::sync::Arc::new(FakeKms {
            indexes: BTreeMap::new(),
            wrapping: LessSafeKey::new(UnboundKey::new(&AES_256_GCM, &[3; 32]).unwrap()),
        }));
        assert!(
            matches!(
                GcpKms::from_client(client, "invite-hmac".into(), ENVELOPE_KEY.into()),
                Err(KmsError::CryptographicFailure)
            ),
            "a bare key name is not a resource name"
        );
    }
}
