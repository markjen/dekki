//! mDNS/DNS-SD advertisement of the local host (#95).
//!
//! The daemon advertises `_dekki._tcp` so clients on the LAN can find
//! it without typing an address. The TXT records carry the protocol
//! version, the local code and the host fingerprint, exactly what a
//! client needs to match the discovered host to the code its owner
//! shows and to pin the fingerprint before pairing:
//!
//! ```text
//! v=1
//! code=ABCD-EFGH
//! fp=<64 hex chars of SHA-256(public key)>
//! ```
//!
//! The instance name is deterministic from the key
//! (`dekki-host-<fingerprint-8>`), so the same host re-advertises
//! under the same name after a restart, and the mDNS host name is the
//! same name the TLS certificate covers.

use std::net::{IpAddr, Ipv4Addr, UdpSocket};

use mdns_sd::{ServiceDaemon, ServiceInfo};

use crate::code::LocalCode;
use crate::error::HostError;
use crate::key::HostKey;

/// The advertised service type.
/// The DNS-SD service type, in full domain form: mdns-sd builds the
/// instance name as `{instance}.{type}`, and the daemon's `register`
/// rejects a type that does not end in `._tcp.local.`.
pub const SERVICE_TYPE: &str = "_dekki._tcp.local.";

/// The TXT record keys in the advertisement.
pub const TXT_VERSION: &str = "v";
pub const TXT_CODE: &str = "code";
pub const TXT_FINGERPRINT: &str = "fp";

/// Build the mDNS instance name for a host key.
#[must_use]
pub fn instance_name(key: &HostKey) -> String {
    format!("dekki-host-{}", key.short_fingerprint())
}

/// Build the mDNS host name for a host key: the name the TLS
/// certificate covers.
#[must_use]
pub fn mdns_host_name(key: &HostKey) -> String {
    format!("{}.local.", instance_name(key))
}

/// Build the advertised [`ServiceInfo`]: instance, host, addresses,
/// port and the TXT records carrying the version, local code and
/// fingerprint. Pure construction, so tests assert the advertisement
/// without touching the network.
///
/// # Errors
///
/// [`HostError::Mdns`] when the service info cannot be built.
pub fn service_info(
    key: &HostKey,
    code: &LocalCode,
    addresses: &[IpAddr],
    port: u16,
) -> Result<ServiceInfo, HostError> {
    let properties: &[(&str, &str)] = &[
        (TXT_VERSION, "1"),
        (TXT_CODE, &code.for_sharing()),
        (TXT_FINGERPRINT, &key.fingerprint()),
    ];
    ServiceInfo::new(
        SERVICE_TYPE,
        &instance_name(key),
        &mdns_host_name(key),
        addresses,
        port,
        properties,
    )
    .map_err(|error| HostError::Mdns(error.to_string()))
}

/// The addresses to advertise: the primary LAN IPv4 (found by asking
/// the OS which source address it would use for an outbound packet)
/// plus loopback, so the host is reachable both on the LAN and locally.
/// Without a route the list is just loopback.
#[must_use]
pub fn advertise_addresses() -> Vec<IpAddr> {
    let mut addresses = vec![IpAddr::V4(Ipv4Addr::LOCALHOST)];
    if let Ok(socket) = UdpSocket::bind("0.0.0.0:0")
        && let Ok(()) = socket.connect("8.8.8.8:80")
        && let Ok(local) = socket.local_addr()
        && !local.ip().is_loopback()
    {
        addresses.push(local.ip());
    }
    addresses
}

/// A live advertisement: the daemon plus the registered service's full
/// name, for unregistration on shutdown.
pub struct Advertisement {
    daemon: ServiceDaemon,
    fullname: String,
}

impl Advertisement {
    /// Register the host on the LAN and return the live advertisement.
    ///
    /// # Errors
    ///
    /// [`HostError::Mdns`] when the daemon cannot start or the service
    /// cannot be registered.
    pub fn register(key: &HostKey, code: &LocalCode, port: u16) -> Result<Self, HostError> {
        let daemon = ServiceDaemon::new().map_err(|error| HostError::Mdns(error.to_string()))?;
        let info = service_info(key, code, &advertise_addresses(), port)?;
        let fullname = info.get_fullname().to_owned();
        daemon
            .register(info)
            .map_err(|error| HostError::Mdns(error.to_string()))?;
        Ok(Self { daemon, fullname })
    }

    /// The registered service's full name.
    #[must_use]
    pub fn fullname(&self) -> &str {
        &self.fullname
    }

    /// Unregister the service and stop the daemon. Best-effort: errors
    /// are returned for the caller to log, never to fail shutdown.
    pub fn unregister(self) -> Result<(), HostError> {
        let receiver = self
            .daemon
            .unregister(&self.fullname)
            .map_err(|error| HostError::Mdns(error.to_string()))?;
        // The unregister completes asynchronously; the daemon shuts down
        // with the process, so there is nothing to wait on.
        drop(receiver);
        self.daemon
            .shutdown()
            .map_err(|error| HostError::Mdns(error.to_string()))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn advertisement_carries_code_and_fingerprint() {
        let key = HostKey::generate().expect("key generation");
        let code = LocalCode::generate().expect("code generation");
        let addresses = vec![IpAddr::V4(Ipv4Addr::new(192, 168, 1, 10))];
        let info = service_info(&key, &code, &addresses, 8443).expect("service info");
        assert_eq!(info.get_type(), "_dekki._tcp.local.");
        assert_eq!(
            info.get_property_val_str(TXT_VERSION),
            Some("1"),
            "protocol version"
        );
        assert_eq!(
            info.get_property_val_str(TXT_CODE),
            Some(code.for_sharing()).as_deref(),
            "local code"
        );
        assert_eq!(
            info.get_property_val_str(TXT_FINGERPRINT),
            Some(key.fingerprint()).as_deref(),
            "host fingerprint"
        );
        assert_eq!(info.get_port(), 8443);
        assert_eq!(
            info.get_hostname(),
            format!("dekki-host-{}.local.", key.short_fingerprint())
        );
    }

    #[test]
    fn instance_name_is_stable_for_a_key() {
        let key = HostKey::generate().expect("key generation");
        assert_eq!(instance_name(&key), instance_name(&key));
        assert!(instance_name(&key).starts_with("dekki-host-"));
        assert_eq!(
            mdns_host_name(&key),
            format!("{}.local.", instance_name(&key))
        );
    }
}
