//! The host's local code (#95).
//!
//! A stable eight-character Crockford code (`ABCD-EFGH`, the same format
//! as invite codes) identifies one host in the UI and on the wire: it
//! travels in the mDNS TXT records so a client can match a discovered
//! host to the code its owner shows, and it gates the pairing endpoint
//! that issues reconnect credentials. The code is generated once on
//! first start and persisted in `host.json` (owner-only, 0600 on Unix)
//! next to the host key; it changes only when the operator deletes that
//! file. The code by itself does not authenticate the host — clients
//! pin the host fingerprint for that — but guessing it is rate-limited
//! by the pairing guard.

use std::path::{Path, PathBuf};

use dekki_invite::InviteCode;
use ring::rand::{SecureRandom, SystemRandom};
use serde::{Deserialize, Serialize};

use crate::error::HostError;

/// The file name of the persisted local code inside the data directory.
pub const HOST_CODE_FILE: &str = "host.json";

/// A host's local code: one [`InviteCode`], compared by its normalized
/// bytes. `Debug` never prints the code itself.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct LocalCode(InviteCode);

impl std::fmt::Debug for LocalCode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("LocalCode([redacted])")
    }
}

impl LocalCode {
    /// A fresh code from the OS random source.
    ///
    /// # Errors
    ///
    /// [`HostError::LocalCode`] when the OS random source fails.
    pub fn generate() -> Result<Self, HostError> {
        let mut entropy = [0u8; 5];
        SystemRandom::new()
            .fill(&mut entropy)
            .map_err(|error| HostError::LocalCode(error.to_string()))?;
        Ok(Self(InviteCode::from_entropy(entropy)))
    }

    /// Parse a presented code, normalizing case, whitespace, hyphens and
    /// Crockford aliases the same way invite codes are parsed.
    #[must_use]
    pub fn parse(input: &str) -> Option<Self> {
        InviteCode::parse(input).map(Self)
    }

    /// The code as shown to the host owner (`ABCD-EFGH`).
    #[must_use]
    pub fn for_sharing(&self) -> String {
        self.0.for_sharing()
    }

    /// Constant-time equality against a presented code string: the parse
    /// normalizes first, then the eight canonical bytes are compared
    /// without early exit.
    #[must_use]
    pub fn matches(&self, presented: &str) -> bool {
        let Some(other) = Self::parse(presented) else {
            return false;
        };
        let a = self.0.normalized();
        let b = other.0.normalized();
        let mut diff = 0u8;
        for i in 0..8 {
            diff |= a[i] ^ b[i];
        }
        diff == 0
    }

    /// Load the code from `dir/host.json`, or generate, persist and
    /// return a fresh one when the file does not exist yet.
    ///
    /// # Errors
    ///
    /// [`HostError::LocalCode`] for a corrupt code file or an I/O failure.
    pub fn load_or_create(dir: &Path) -> Result<Self, HostError> {
        let path = dir.join(HOST_CODE_FILE);
        match std::fs::read_to_string(&path) {
            Ok(text) => {
                let stored: StoredCode = serde_json::from_str(&text)
                    .map_err(|error| HostError::LocalCode(error.to_string()))?;
                Self::parse(&stored.code).ok_or_else(|| {
                    HostError::LocalCode("stored local code does not parse".to_owned())
                })
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                let code = Self::generate()?;
                let stored = StoredCode {
                    code: code.for_sharing(),
                };
                let text = serde_json::to_string(&stored)
                    .map_err(|error| HostError::LocalCode(error.to_string()))?;
                write_restricted(&path, text.as_bytes())
                    .map_err(|error| HostError::LocalCode(error.to_string()))?;
                Ok(code)
            }
            Err(error) => Err(HostError::LocalCode(error.to_string())),
        }
    }
}

/// The `host.json` shape: the code only, so a future rotation just
/// rewrites this file.
#[derive(Serialize, Deserialize)]
struct StoredCode {
    code: String,
}

/// Write `bytes` to `path`, creating it owner-only on Unix (see
/// [`crate::key`] for the same helper's rationale). Kept local: the key
/// module's writer is private to that module.
fn write_restricted(path: &PathBuf, bytes: &[u8]) -> std::io::Result<()> {
    use std::fs::OpenOptions;
    use std::io::Write;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generated_codes_are_stable_and_match() {
        let code = LocalCode::generate().expect("code generation");
        let shown = code.for_sharing();
        assert_eq!(shown.len(), 9);
        assert_eq!(shown.chars().nth(4), Some('-'));
        assert!(code.matches(&shown));
        assert!(code.matches(&shown.to_lowercase()));
        assert!(code.matches(&shown.replace('-', " ")));
        assert!(!code.matches("0000-0000"));
        assert!(!code.matches("not a code"));
        assert!(!code.matches(""));
        assert_eq!(format!("{code:?}"), "LocalCode([redacted])");
    }

    #[test]
    fn load_or_create_persists_one_code() {
        let dir = tempfile::tempdir().expect("temp dir");
        let first = LocalCode::load_or_create(dir.path()).expect("first load");
        let second = LocalCode::load_or_create(dir.path()).expect("second load");
        assert_eq!(first, second);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(dir.path().join(HOST_CODE_FILE))
                .expect("code file")
                .permissions()
                .mode()
                & 0o777;
            assert_eq!(mode, 0o600, "the local code is owner-only");
        }
    }

    #[test]
    fn corrupt_code_file_is_an_error() {
        let dir = tempfile::tempdir().expect("temp dir");
        std::fs::write(dir.path().join(HOST_CODE_FILE), b"{not json").expect("write");
        assert!(LocalCode::load_or_create(dir.path()).is_err());
    }
}
