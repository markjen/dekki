//! Local LAN host daemon, pairing, and Nearby envelope.
//!
//! [`Host`] is one authority for local tables (#95, following #43):
//! the shared `dekki-service` handlers over a store, served as HTTPS
//! with a host key whose fingerprint identifies the host, advertised
//! over mDNS (`_dekki._tcp`), with local principals issued through the
//! pairing endpoint and turn deadlines delivered by the in-process
//! timer loop.

pub mod code;
pub mod envelope;
pub mod error;
pub mod host;
pub mod key;
pub mod mdns;
pub mod pairing;
pub mod shared_store;
pub mod timer;
pub mod tls;

pub use code::LocalCode;
pub use error::HostError;
pub use host::{BoundHost, Host, HostConfig, STORE_FILE, memory_host, sqlite_host};
pub use key::{HostKey, data_dir, ensure_data_dir};
pub use shared_store::SharedStore;
pub use timer::TimerLoop;
pub use tls::TlsIdentity;

/// Returns the crate identifier for smoke verification.
///
/// ```
/// assert_eq!(dekki_host::crate_name(), "dekki-host");
/// ```
#[must_use]
pub const fn crate_name() -> &'static str {
    "dekki-host"
}

#[cfg(test)]
mod tests {
    use super::crate_name;

    #[test]
    fn placeholder_smoke() {
        assert_eq!(crate_name(), "dekki-host");
    }
}
