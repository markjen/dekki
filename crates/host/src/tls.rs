//! The daemon's HTTPS identity (#95).
//!
//! The TLS certificate is self-signed from the host key itself, so the
//! same fingerprint that identifies the host for pairing also
//! identifies its HTTPS endpoint: the certificate's public key is the
//! host key, and clients pin the fingerprint rather than trusting a
//! public CA (there is none for a LAN daemon). The certificate is
//! regenerated on every start — its bytes change, its public key never
//! does — and written to `host-cert.pem` (public, 0644) in the data
//! directory so clients and operators can pin it.
//!
//! Subject alternative names cover the ways a client reaches the
//! daemon: `localhost`, loopback IPs, and the mDNS host name
//! `dekki-host-<fingerprint-8>.local`, which is deterministic from the
//! key, so the name a client resolves from the advertisement always
//! matches the certificate. The shorter `dekki-<fingerprint-8>.local`
//! is covered as well, for clients that address the host that way.

use std::net::{Ipv4Addr, Ipv6Addr};
use std::path::Path;

use rcgen::{
    CertificateParams, DnType, ExtendedKeyUsagePurpose, IsCa, KeyPair, KeyUsagePurpose,
    PKCS_ECDSA_P256_SHA256,
};
use time::{Duration, OffsetDateTime};

use crate::error::HostError;
use crate::key::HostKey;

/// The file name of the PEM certificate inside the data directory.
pub const HOST_CERT_FILE: &str = "host-cert.pem";

/// How long a generated certificate stays valid.
const CERT_VALIDITY_YEARS: i64 = 10;

/// The daemon's TLS identity: a self-signed certificate for the host
/// key, plus the key bytes rustls needs to serve it.
pub struct TlsIdentity {
    cert_der: Vec<u8>,
    cert_pem: String,
    key_der: Vec<u8>,
}

impl TlsIdentity {
    /// Build the identity from the host key: a fresh self-signed
    /// certificate whose public key is the host key.
    ///
    /// # Errors
    ///
    /// [`HostError::Tls`] when the key cannot be loaded as a signing key
    /// or the certificate cannot be built.
    pub fn from_host_key(key: &HostKey) -> Result<Self, HostError> {
        let signing_key = KeyPair::from_pkcs8_der_and_sign_algo(
            &rustls_pki_types::PrivatePkcs8KeyDer::from(key.pkcs8_der()),
            &PKCS_ECDSA_P256_SHA256,
        )
        .map_err(|error| HostError::Tls(error.to_string()))?;
        let short = key.short_fingerprint();
        let mut params = CertificateParams::new(vec![
            "localhost".to_owned(),
            Ipv4Addr::LOCALHOST.to_string(),
            Ipv6Addr::LOCALHOST.to_string(),
            format!("dekki-{short}.local"),
            format!("dekki-host-{short}.local"),
        ])
        .map_err(|error| HostError::Tls(error.to_string()))?;
        params
            .distinguished_name
            .push(DnType::CommonName, format!("dekki-host-{short}"));
        params.is_ca = IsCa::NoCa;
        params.key_usages = vec![KeyUsagePurpose::DigitalSignature];
        params.extended_key_usages = vec![ExtendedKeyUsagePurpose::ServerAuth];
        let now = OffsetDateTime::now_utc();
        params.not_before = now;
        params.not_after = now + Duration::days(365 * CERT_VALIDITY_YEARS);
        let cert = params
            .self_signed(&signing_key)
            .map_err(|error| HostError::Tls(error.to_string()))?;
        Ok(Self {
            cert_der: cert.der().to_vec(),
            cert_pem: cert.pem(),
            key_der: key.pkcs8_der().to_vec(),
        })
    }

    /// The certificate, DER-encoded.
    #[must_use]
    pub fn cert_der(&self) -> &[u8] {
        &self.cert_der
    }

    /// The certificate, PEM-encoded, for pinning clients.
    #[must_use]
    pub fn cert_pem(&self) -> &str {
        &self.cert_pem
    }

    /// The PKCS#8 DER private key, for the rustls server config.
    #[must_use]
    pub fn key_der(&self) -> &[u8] {
        &self.key_der
    }

    /// The axum-server rustls config for this identity.
    ///
    /// # Errors
    ///
    /// [`HostError::Tls`] when rustls refuses the certificate or key.
    pub async fn rustls_config(&self) -> Result<axum_server::tls_rustls::RustlsConfig, HostError> {
        axum_server::tls_rustls::RustlsConfig::from_der(
            vec![self.cert_der.clone()],
            self.key_der.clone(),
        )
        .await
        .map_err(|error| HostError::Tls(error.to_string()))
    }

    /// Write the PEM certificate into the data directory (public, so the
    /// default permissions apply) for clients that pin it.
    ///
    /// # Errors
    ///
    /// [`HostError::Tls`] when the file cannot be written.
    pub fn write_cert_pem(&self, dir: &Path) -> Result<(), HostError> {
        std::fs::write(dir.join(HOST_CERT_FILE), self.cert_pem.as_bytes())
            .map_err(|error| HostError::Tls(error.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn certificate_carries_the_host_key() {
        let key = HostKey::generate().expect("key generation");
        let identity = TlsIdentity::from_host_key(&key).expect("TLS identity");
        // The raw P-256 public key (the 65-byte uncompressed point) is
        // embedded verbatim in the certificate's subjectPublicKeyInfo:
        // the cert's key is the host key, so the fingerprint pins the
        // endpoint.
        let public_key = key.public_key();
        assert!(
            identity
                .cert_der
                .windows(public_key.len())
                .any(|window| window == public_key),
            "certificate DER embeds the host public key"
        );
        assert!(identity.cert_pem.contains("-----BEGIN CERTIFICATE-----"));
        assert!(identity.key_der == key.pkcs8_der());
    }

    #[test]
    fn certificate_names_the_loopback_and_mdns_names() {
        let key = HostKey::generate().expect("key generation");
        let identity = TlsIdentity::from_host_key(&key).expect("TLS identity");
        let der = &identity.cert_der;
        assert!(der.windows(9).any(|w| w == b"localhost"), "SAN localhost");
        let mdns_name = format!("dekki-host-{}.local", key.short_fingerprint());
        assert!(
            der.windows(mdns_name.len())
                .any(|w| w == mdns_name.as_bytes()),
            "SAN {mdns_name} (the mDNS host name)"
        );
        let short_name = format!("dekki-{}.local", key.short_fingerprint());
        assert!(
            der.windows(short_name.len())
                .any(|w| w == short_name.as_bytes()),
            "SAN {short_name}"
        );
    }
}
