//! The pairing QR payload (#103).
//!
//! The host shows a QR carrying everything a client needs to reach it
//! and pin it, with the local code alongside — the format the Dart
//! client decodes (`app/lib/features/local/pairing/qr_payload.dart`):
//!
//! ```text
//! dekki://pair?v=1&host=192.168.1.10:8443&fp=<64 hex>&code=ABCD-EFGH
//! ```
//!
//! * `v` is the payload version, `1` today. A client that does not
//!   know the version refuses the payload rather than guessing.
//! * `host` is `host:port` (an IPv4 address, a `.local` name, or a
//!   bracketed IPv6 address with a port). The endpoint is always
//!   `https://<host>` — local hosts never serve plain HTTP.
//! * `fp` is the host fingerprint: lowercase hex SHA-256 of the host
//!   public key. The client pins this fingerprint for TLS; it is what
//!   authenticates the host when the QR is the trust path.
//! * `code` is the local code, the pairing secret the client presents
//!   at `POST /local/v1/pair`. It never authenticates the host.
//!
//! Values are percent-encoded on write (everything but the unreserved
//! set) and decoded on read, so an IPv6 host survives the round trip.
//! Unknown query keys are refused: a payload carrying a parameter this
//! version does not understand may mean something the client must not
//! ignore.

use crate::code::LocalCode;
use crate::error::HostError;

/// The URI scheme and path for a pairing payload.
const PAIR_PREFIX: &str = "dekki://pair?";

/// The payload version this code writes and reads.
const PAYLOAD_VERSION: &str = "1";

/// The QR payload: endpoint host, fingerprint and local code.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QrPayload {
    /// `host:port` for the HTTPS endpoint (no scheme).
    host: String,
    /// Lowercase hex SHA-256 of the host public key.
    fingerprint: String,
    /// The local code, as shown (`ABCD-EFGH`).
    code: String,
}

impl QrPayload {
    /// Build a payload from its parts. The fingerprint must be 64
    /// lowercase hex chars and the code must parse as a local code.
    ///
    /// # Errors
    ///
    /// [`HostError::LocalCode`] for a bad fingerprint or code, or
    /// [`HostError::BindAddress`] for a host without a port.
    pub fn new(host: &str, fingerprint: &str, code: &str) -> Result<Self, HostError> {
        if !(fingerprint.len() == 64
            && fingerprint
                .chars()
                .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()))
        {
            return Err(HostError::LocalCode(
                "fingerprint must be 64 lowercase hex characters".to_owned(),
            ));
        }
        if LocalCode::parse(code).is_none() {
            return Err(HostError::LocalCode(
                "code does not parse as a local code".to_owned(),
            ));
        }
        if !valid_host_port(host) {
            return Err(HostError::BindAddress(
                host.to_owned(),
                "host must be host:port".to_owned(),
            ));
        }
        Ok(Self {
            host: host.to_owned(),
            fingerprint: fingerprint.to_owned(),
            code: LocalCode::parse(code).expect("code parses").for_sharing(),
        })
    }

    /// The `host:port` of the HTTPS endpoint.
    #[must_use]
    pub fn host(&self) -> &str {
        &self.host
    }

    /// The host fingerprint (lowercase hex).
    #[must_use]
    pub fn fingerprint(&self) -> &str {
        &self.fingerprint
    }

    /// The local code as shown (`ABCD-EFGH`).
    #[must_use]
    pub fn code(&self) -> &str {
        &self.code
    }

    /// The HTTPS endpoint: `https://<host>`.
    #[must_use]
    pub fn endpoint(&self) -> String {
        format!("https://{}", self.host)
    }

    /// Encode the payload as the QR string.
    #[must_use]
    pub fn encode(&self) -> String {
        format!(
            "{PAIR_PREFIX}v={}&host={}&fp={}&code={}",
            PAYLOAD_VERSION,
            percent_encode(&self.host),
            self.fingerprint,
            percent_encode(&self.code),
        )
    }

    /// Decode a QR string into a payload.
    ///
    /// # Errors
    ///
    /// [`HostError::LocalCode`] for a malformed payload: wrong scheme,
    /// unknown version, a missing or duplicated parameter, an unknown
    /// parameter, a bad fingerprint, code or host.
    pub fn decode(input: &str) -> Result<Self, HostError> {
        let bad = |message: &str| HostError::LocalCode(message.to_owned());
        let query = input
            .strip_prefix(PAIR_PREFIX)
            .ok_or_else(|| bad("pairing payload must start with dekki://pair?"))?;
        let mut version: Option<String> = None;
        let mut host: Option<String> = None;
        let mut fingerprint: Option<String> = None;
        let mut code: Option<String> = None;
        for pair in query.split('&') {
            let (raw_key, raw_value) = pair
                .split_once('=')
                .ok_or_else(|| bad("pairing payload parameter has no value"))?;
            let key = percent_decode(raw_key).ok_or_else(|| bad("bad percent-encoding"))?;
            let value = percent_decode(raw_value).ok_or_else(|| bad("bad percent-encoding"))?;
            let slot = match key.as_str() {
                "v" => &mut version,
                "host" => &mut host,
                "fp" => &mut fingerprint,
                "code" => &mut code,
                _ => return Err(bad("unknown pairing payload parameter")),
            };
            if slot.is_some() {
                return Err(bad("duplicated pairing payload parameter"));
            }
            *slot = Some(value);
        }
        if version.as_deref() != Some(PAYLOAD_VERSION) {
            return Err(bad("unsupported pairing payload version"));
        }
        let host = host.ok_or_else(|| bad("pairing payload has no host"))?;
        let fingerprint = fingerprint.ok_or_else(|| bad("pairing payload has no fp"))?;
        let code = code.ok_or_else(|| bad("pairing payload has no code"))?;
        Self::new(&host, &fingerprint, &code)
    }
}

/// Whether `host` is `host:port` with a numeric port in range. IPv6
/// must arrive bracketed (`[::1]:8443`); a bare colon count is not
/// enough to tell an unbracketed IPv6 address from a missing port, so
/// unbracketed values with more than one colon are refused.
fn valid_host_port(host: &str) -> bool {
    let port = if let Some(bracketed) = host.strip_prefix('[') {
        let Some((_, after)) = bracketed.split_once("]:") else {
            return false;
        };
        after
    } else {
        if host.matches(':').count() != 1 {
            return false;
        }
        host.rsplit(':').next().unwrap_or("")
    };
    !port.is_empty()
        && port.chars().all(|c| c.is_ascii_digit())
        && port.parse::<u16>().is_ok_and(|port| port != 0)
}

/// Percent-encode everything outside the unreserved set
/// (`A-Z a-z 0-9 - _ . ~`).
fn percent_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for byte in input.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

/// Percent-decode `%XX` sequences; `None` on a truncated or non-hex
/// escape. A literal `+` stays a plus: this is a URI query, not a
/// form encoding.
fn percent_decode(input: &str) -> Option<String> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            if i + 2 >= bytes.len() {
                return None;
            }
            let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).ok()?;
            let byte = u8::from_str_radix(hex, 16).ok()?;
            out.push(byte);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

/// The LAN endpoint for a QR: the primary non-loopback address the
/// daemon advertises, else loopback, with `port`.
#[must_use]
pub fn lan_endpoint(port: u16) -> String {
    let addresses = crate::mdns::advertise_addresses();
    let lan = addresses
        .iter()
        .find(|address| !address.is_loopback())
        .or_else(|| addresses.first());
    match lan {
        Some(address) if address.is_ipv6() => format!("[{address}]:{port}"),
        Some(address) => format!("{address}:{port}"),
        None => format!("127.0.0.1:{port}"),
    }
}

/// A socket address as `host:port`, with IPv6 bracketed.
#[must_use]
pub fn host_port(addr: std::net::SocketAddr) -> String {
    if addr.ip().is_ipv6() {
        format!("[{}]:{}", addr.ip(), addr.port())
    } else {
        format!("{}:{}", addr.ip(), addr.port())
    }
}

/// The `host:port` for a QR on bind address `addr`: the bound host
/// when it is concrete, else the LAN endpoint — a daemon bound to
/// `0.0.0.0` is reached on its LAN address, never on `0.0.0.0`.
#[must_use]
pub fn qr_host(addr: std::net::SocketAddr) -> String {
    if addr.ip().is_unspecified() {
        lan_endpoint(addr.port())
    } else {
        host_port(addr)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FINGERPRINT: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

    #[test]
    fn round_trip_ipv4_and_local_name() {
        for host in ["192.168.1.10:8443", "dekki-host-01234567.local:8443"] {
            let payload = QrPayload::new(host, FINGERPRINT, "ABCD-EFGH").expect("payload");
            let encoded = payload.encode();
            assert!(encoded.starts_with("dekki://pair?v=1&host="), "{encoded}");
            assert_eq!(QrPayload::decode(&encoded).expect("decode"), payload);
            assert_eq!(payload.endpoint(), format!("https://{host}"));
        }
    }

    #[test]
    fn round_trip_ipv6() {
        let payload = QrPayload::new("[::1]:8443", FINGERPRINT, "ABCD-EFGH").expect("payload");
        let encoded = payload.encode();
        assert!(encoded.contains("host=%5B%3A%3A1%5D%3A8443"), "{encoded}");
        assert_eq!(QrPayload::decode(&encoded).expect("decode"), payload);
    }

    #[test]
    fn code_is_normalized_on_decode() {
        let encoded =
            format!("dekki://pair?v=1&host=192.168.1.10:8443&fp={FINGERPRINT}&code=abcd%20efgh");
        let payload = QrPayload::decode(&encoded).expect("decode");
        assert_eq!(payload.code(), "ABCD-EFGH");
    }

    #[test]
    fn malformed_payloads_are_refused() {
        let good = QrPayload::new("192.168.1.10:8443", FINGERPRINT, "ABCD-EFGH")
            .expect("payload")
            .encode();
        // Wrong scheme, wrong version, missing, duplicated, unknown.
        assert!(QrPayload::decode("https://example.com/pair").is_err());
        assert!(
            QrPayload::decode(&good.replace("v=1", "v=2")).is_err(),
            "unknown version"
        );
        assert!(
            QrPayload::decode(&good.replace("&code=ABCD-EFGH", "")).is_err(),
            "missing code"
        );
        assert!(
            QrPayload::decode(&format!("{good}&fp={FINGERPRINT}")).is_err(),
            "duplicated fp"
        );
        assert!(
            QrPayload::decode(&format!("{good}&extra=1")).is_err(),
            "unknown parameter"
        );
        assert!(QrPayload::decode(&good.replace("fp=0123", "fp=zzzz")).is_err());
        assert!(QrPayload::decode(&good.replace("ABCD-EFGH", "ABCD-EFGU")).is_err());
        assert!(QrPayload::decode(&good.replace("192.168.1.10%3A8443", "192.168.1.10")).is_err());
        assert!(
            QrPayload::decode(&good.replace("192.168.1.10%3A8443", "192.168.1.10%3A0")).is_err()
        );
        assert!(QrPayload::decode("dekki://pair?v=1&host=%ZZ").is_err());
        assert!(QrPayload::decode("dekki://pair?novalue").is_err());
    }

    #[test]
    fn new_rejects_bad_parts() {
        assert!(QrPayload::new("192.168.1.10:8443", "short", "ABCD-EFGH").is_err());
        assert!(QrPayload::new("192.168.1.10:8443", FINGERPRINT, "ABCD-EFGU").is_err());
        assert!(QrPayload::new("192.168.1.10", FINGERPRINT, "ABCD-EFGH").is_err());
        assert!(QrPayload::new("::1", FINGERPRINT, "ABCD-EFGH").is_err());
    }

    #[test]
    fn lan_endpoint_has_a_port() {
        let endpoint = lan_endpoint(8443);
        assert!(endpoint.ends_with(":8443"), "{endpoint}");
        assert!(QrPayload::new(&endpoint, FINGERPRINT, "ABCD-EFGH").is_ok());
    }

    #[test]
    fn qr_host_prefers_the_bound_host() {
        use std::net::SocketAddr;
        assert_eq!(
            qr_host("192.168.1.10:8443".parse::<SocketAddr>().expect("addr")),
            "192.168.1.10:8443"
        );
        assert_eq!(
            qr_host("[::1]:8443".parse::<SocketAddr>().expect("addr")),
            "[::1]:8443"
        );
        let wildcard = qr_host("0.0.0.0:8443".parse::<SocketAddr>().expect("addr"));
        assert!(wildcard.ends_with(":8443"), "{wildcard}");
        assert!(!wildcard.starts_with("0.0.0.0"), "{wildcard}");
    }
}
