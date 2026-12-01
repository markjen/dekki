//! The long-lived ECDSA P-256 host key (#95, #103).
//!
//! One key pair identifies a host for its lifetime: its fingerprint is the
//! SHA-256 of the raw public key ([`dekki_auth::host_fingerprint`]), the
//! value clients pin when pairing and the issuer of every reconnect
//! credential. The key lives in the host data directory as PKCS#8 DER in
//! `host-key.der`, created on first start with permissions restricted to
//! the daemon user (0600 on Unix). A corrupt key file is an error: the
//! daemon never silently replaces an identity, because every paired
//! client pins the old fingerprint.
//!
//! The key is ECDSA P-256, not Ed25519: Dart's `dart:io` TLS client never
//! offers Ed25519 in its ClientHello, so it cannot handshake with a
//! server whose only certificate key is Ed25519 (#103). A key file from
//! before the switch holds an Ed25519 key and is refused at load with an
//! explicit error; delete it to generate a fresh P-256 identity, then
//! re-pair clients.

use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};

use dekki_auth::{LocalCredentialIssuer, LocalHostVerifier, host_fingerprint};
use ring::rand::SystemRandom;
use ring::signature::{EcdsaKeyPair, Ed25519KeyPair, KeyPair};

use crate::error::HostError;

/// The file name of the persisted host key inside the data directory.
pub const HOST_KEY_FILE: &str = "host-key.der";

/// The host's ECDSA P-256 key pair: PKCS#8 DER plus the raw public key.
#[derive(Clone)]
pub struct HostKey {
    pkcs8_der: Vec<u8>,
    public_key: Vec<u8>,
}

impl std::fmt::Debug for HostKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HostKey")
            .field("fingerprint", &self.fingerprint())
            .finish_non_exhaustive()
    }
}

impl HostKey {
    /// Generate a fresh key pair from the OS random source.
    ///
    /// # Errors
    ///
    /// [`HostError::HostKey`] when the OS random source fails.
    pub fn generate() -> Result<Self, HostError> {
        let rng = SystemRandom::new();
        let pkcs8 =
            EcdsaKeyPair::generate_pkcs8(&ring::signature::ECDSA_P256_SHA256_FIXED_SIGNING, &rng)
                .map_err(|error| HostError::HostKey(error.to_string()))?;
        Self::from_pkcs8_der(pkcs8.as_ref())
    }

    /// Load a key pair from PKCS#8 DER bytes.
    ///
    /// # Errors
    ///
    /// [`HostError::HostKey`] when the bytes are not a P-256 PKCS#8 key.
    /// A file holding the retired Ed25519 format is refused with an
    /// explicit error naming the format and the recovery: delete
    /// `host-key.der` to generate a fresh P-256 identity, then re-pair
    /// clients. The daemon never silently replaces an identity.
    pub fn from_pkcs8_der(der: &[u8]) -> Result<Self, HostError> {
        // The pre-P-256 format: an Ed25519 key parses as Ed25519 but
        // never as P-256. Probe for it first so the error can name the
        // retired format instead of reporting a corrupt key. The probe
        // only parses; no Ed25519 key is ever used after this.
        if Ed25519KeyPair::from_pkcs8(der).is_ok() {
            return Err(HostError::HostKey(
                "retired Ed25519 host key: delete host-key.der to generate a fresh P-256 identity, then re-pair clients".to_owned(),
            ));
        }
        let rng = SystemRandom::new();
        let pair =
            EcdsaKeyPair::from_pkcs8(&ring::signature::ECDSA_P256_SHA256_FIXED_SIGNING, der, &rng)
                .map_err(|error| HostError::HostKey(error.to_string()))?;
        let public_key: Vec<u8> = pair.public_key().as_ref().to_vec();
        if public_key.len() != 65 {
            return Err(HostError::HostKey(
                "P-256 public key is not 65 bytes".to_owned(),
            ));
        }
        Ok(Self {
            pkcs8_der: der.to_vec(),
            public_key,
        })
    }

    /// Load the key from `dir/host-key.der`, or generate, persist and
    /// return a fresh one when the file does not exist yet.
    ///
    /// # Errors
    ///
    /// [`HostError::HostKey`] for a corrupt key file or an I/O failure.
    pub fn load_or_create(dir: &Path) -> Result<Self, HostError> {
        let path = dir.join(HOST_KEY_FILE);
        match std::fs::read(&path) {
            Ok(der) => Self::from_pkcs8_der(&der),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                let key = Self::generate()?;
                write_restricted(&path, &key.pkcs8_der)
                    .map_err(|error| HostError::HostKey(error.to_string()))?;
                Ok(key)
            }
            Err(error) => Err(HostError::HostKey(error.to_string())),
        }
    }

    /// The PKCS#8 DER bytes, for the credential issuer and the TLS key.
    #[must_use]
    pub fn pkcs8_der(&self) -> &[u8] {
        &self.pkcs8_der
    }

    /// The raw 65-byte P-256 public key (the uncompressed point).
    #[must_use]
    pub fn public_key(&self) -> &[u8] {
        &self.public_key
    }

    /// The lowercase hex SHA-256 of the raw public key: the host identity
    /// clients pin.
    #[must_use]
    pub fn fingerprint(&self) -> String {
        host_fingerprint(&self.public_key)
    }

    /// The first eight hex chars of the fingerprint, for the mDNS instance
    /// name and the TLS certificate's `.local` name.
    #[must_use]
    pub fn short_fingerprint(&self) -> String {
        self.fingerprint().chars().take(8).collect()
    }

    /// The reconnect-credential issuer for this host.
    #[must_use]
    pub fn issuer(&self) -> LocalCredentialIssuer {
        LocalCredentialIssuer::new(&self.pkcs8_der, &self.public_key)
    }

    /// The verifier for this host's reconnect credentials.
    #[must_use]
    pub fn verifier(&self) -> LocalHostVerifier {
        LocalHostVerifier::new(&self.public_key)
    }
}

/// Write `bytes` to `path`, creating it with owner-only permissions.
/// On Unix the file is created mode 0600 before any byte is written, so
/// the key is never briefly world-readable; on other platforms the OS
/// default applies and the data directory itself carries the restriction.
/// Shared with [`crate::code`], whose `host.json` needs the same
/// treatment.
pub(crate) fn write_restricted(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(path)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))?;
    }
    Ok(())
}

/// The host data directory: `DEKKI_HOST_DATA_DIR` when set, else the
/// platform data directory for `dekki-host`, created on demand.
///
/// # Errors
///
/// [`HostError::DataDir`] when no home directory can be found or the
/// directory cannot be created.
pub fn data_dir() -> Result<PathBuf, HostError> {
    if let Ok(dir) = std::env::var("DEKKI_HOST_DATA_DIR")
        && !dir.is_empty()
    {
        return ensure_data_dir(PathBuf::from(dir));
    }
    #[cfg(windows)]
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("LOCALAPPDATA").map(PathBuf::from));
    #[cfg(not(windows))]
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let home = home.ok_or_else(|| {
        HostError::DataDir(
            PathBuf::new(),
            "no home directory; set DEKKI_HOST_DATA_DIR".to_owned(),
        )
    })?;
    let path = if cfg!(target_os = "macos") {
        home.join("Library")
            .join("Application Support")
            .join("dekki-host")
    } else if let Ok(xdg) = std::env::var("XDG_DATA_HOME") {
        if xdg.is_empty() {
            home.join(".local").join("share").join("dekki-host")
        } else {
            PathBuf::from(xdg).join("dekki-host")
        }
    } else {
        home.join(".local").join("share").join("dekki-host")
    };
    ensure_data_dir(path)
}

/// Create `path` (and parents) if missing, and report it. The CLI uses
/// this for an explicit `--data-dir`, so an override gets the same
/// treatment as the default.
///
/// # Errors
///
/// [`HostError::DataDir`] when the directory cannot be created.
pub fn ensure_data_dir(path: PathBuf) -> Result<PathBuf, HostError> {
    std::fs::create_dir_all(&path)
        .map_err(|error| HostError::DataDir(path.clone(), error.to_string()))?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generated_keys_round_trip_and_fingerprint() {
        let key = HostKey::generate().expect("key generation");
        assert_eq!(key.fingerprint().len(), 64);
        assert!(key.fingerprint().chars().all(|c| c.is_ascii_hexdigit()));
        let again = HostKey::from_pkcs8_der(key.pkcs8_der()).expect("DER reload");
        assert_eq!(again.fingerprint(), key.fingerprint());
        assert_eq!(again.public_key(), key.public_key());
        assert_eq!(key.short_fingerprint().len(), 8);
        assert!(key.fingerprint().starts_with(&key.short_fingerprint()));
    }

    #[test]
    fn bad_der_is_refused() {
        assert!(HostKey::from_pkcs8_der(b"not a key").is_err());
        assert!(HostKey::from_pkcs8_der(&[]).is_err());
    }

    #[test]
    fn load_or_create_persists_one_identity() {
        let dir = tempfile::tempdir().expect("temp dir");
        let first = HostKey::load_or_create(dir.path()).expect("first load");
        let second = HostKey::load_or_create(dir.path()).expect("second load");
        assert_eq!(first.fingerprint(), second.fingerprint());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(dir.path().join(HOST_KEY_FILE))
                .expect("key file")
                .permissions()
                .mode()
                & 0o777;
            assert_eq!(mode, 0o600, "the host key is owner-only");
        }
    }

    #[test]
    fn corrupt_key_file_is_an_error_not_a_new_identity() {
        let dir = tempfile::tempdir().expect("temp dir");
        std::fs::write(dir.path().join(HOST_KEY_FILE), b"corrupt").expect("write");
        assert!(HostKey::load_or_create(dir.path()).is_err());
    }

    #[test]
    fn retired_ed25519_key_file_is_refused_with_a_clear_error() {
        let rng = SystemRandom::new();
        let pkcs8 = Ed25519KeyPair::generate_pkcs8(&rng).expect("Ed25519 key");
        let dir = tempfile::tempdir().expect("temp dir");
        std::fs::write(dir.path().join(HOST_KEY_FILE), pkcs8.as_ref()).expect("write");
        let error = HostKey::load_or_create(dir.path()).expect_err("old format refused");
        let shown = error.to_string();
        assert!(
            shown.contains("retired Ed25519"),
            "names the retired format: {shown}"
        );
        assert!(
            shown.contains("delete host-key.der"),
            "names the recovery: {shown}"
        );
        // The file is untouched: the daemon never silently replaces an
        // identity, even a retired one.
        assert_eq!(
            std::fs::read(dir.path().join(HOST_KEY_FILE)).expect("key file"),
            pkcs8.as_ref()
        );
    }

    #[test]
    fn issuer_and_verifier_agree() {
        use dekki_auth::Verifier;
        let key = HostKey::generate().expect("key generation");
        let issuer = key.issuer();
        let token = issuer
            .issue("alice", 1_700_000_000, 2_592_000)
            .expect("issue");
        let principal = key
            .verifier()
            .verify(&token, 1_700_000_100)
            .expect("verify");
        assert_eq!(principal.subject, "alice");
        assert_eq!(
            principal.issuer,
            format!("dekki-host:{}", key.fingerprint())
        );
    }
}
