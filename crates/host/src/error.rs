//! Why the local host daemon failed to start or serve.

use std::path::PathBuf;

/// A host failure. Key material, invite codes and credentials never appear
/// in these messages.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum HostError {
    /// The data directory could not be created or entered.
    #[error("cannot use data directory {0}: {1}")]
    DataDir(PathBuf, String),
    /// The host key file could not be read, written or parsed.
    #[error("host key unusable: {0}")]
    HostKey(String),
    /// The local code file could not be read, written or parsed.
    #[error("local code unusable: {0}")]
    LocalCode(String),
    /// The TLS identity could not be built from the host key.
    #[error("TLS identity unusable: {0}")]
    Tls(String),
    /// The bind address could not be parsed.
    #[error("bad bind address {0}: {1}")]
    BindAddress(String, String),
    /// The HTTPS listener could not start or serve.
    #[error("HTTPS listener failed: {0}")]
    Serve(String),
    /// mDNS advertisement failed.
    #[error("mDNS advertisement failed: {0}")]
    Mdns(String),
    /// The SQLite store could not be opened.
    #[error("store unavailable: {0}")]
    Store(String),
    /// The configured CORS origin could not be parsed.
    #[error("bad CORS origin {0}: {1}")]
    Origin(String, String),
}
