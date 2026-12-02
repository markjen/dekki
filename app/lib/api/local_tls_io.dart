/// The pinned-TLS client for local hosts (#103), `dart:io` edition.
///
/// The daemon serves HTTPS with a self-signed certificate whose public
/// key *is* the host key, so the client pins the host fingerprint —
/// the lowercase hex SHA-256 of the raw public key — instead of
/// trusting a public CA (there is none for a LAN daemon). The
/// certificate is regenerated on every daemon start, so pinning the
/// whole certificate would break across restarts; pinning the public
/// key survives them.
///
/// The pin is enforced with `HttpClient.badCertificateCallback`, but
/// `dart:io` calls that callback only when normal chain validation
/// fails. A certificate chaining to a root the platform trusts — a
/// user- or MDM-installed CA, a corporate interception proxy, a
/// public CA — would skip the pin entirely (#296). The client is
/// therefore built on a `SecurityContext` with no trusted roots
/// (`withTrustedRoots: false`), so every certificate fails chain
/// validation and reaches the pin check: the pin, not the chain,
/// decides every connection.
///
/// The fingerprint is extracted from the presented certificate by
/// walking its DER: the outer `SEQUENCE` holds the `tbsCertificate`,
/// whose sixth element (after the optional `[0]` version and the
/// serial, signature, issuer, validity and subject) is the
/// `subjectPublicKeyInfo`; its `BIT STRING` holds the raw public key
/// after the leading unused-bits byte. For the daemon's P-256 key
/// that is 65 bytes (the uncompressed point), and the result is exactly
/// the fingerprint `dekki_auth::host_fingerprint` computes.
///
/// The host identity key is ECDSA P-256 (decision #103, Dec 1, 2026):
/// Dart's TLS client never offers Ed25519 (0x0807) in its ClientHello
/// `signature_algorithms`, so it could not complete a handshake with a
/// server whose only certificate key was Ed25519 — the server had no
/// mutually supported signature scheme for its CertificateVerify. With
/// the P-256 identity key the Dart client handshakes with the live
/// daemon. The pinning mechanics here are tested against a P-256
/// loopback server (which Dart does handshake with) and against the
/// daemon's P-256 certificate offline (see `docs/local-host.md`).
/// Web builds use `local_tls_stub.dart` instead: `dart:io` does not
/// exist there, and local play is native-only (see
/// `docs/architecture.md`).
library;

import 'dart:io';
import 'dart:typed_data';

import 'package:crypto/crypto.dart';
import 'package:http/http.dart' as http;
import 'package:http/io_client.dart';

import '../features/local/pairing/sas.dart';
import 'local_tls_error.dart';

/// Pinned TLS for local hosts.
final class LocalTls {
  const LocalTls._();

  /// The SHA-256 hex of the raw public key in [certificate].
  ///
  /// Throws [FormatException] when the certificate does not parse as
  /// an X.509 certificate carrying a public key.
  static String fingerprintOfCertificate(X509Certificate certificate) =>
      fingerprintOfCertificateDer(certificate.der);

  /// The SHA-256 hex of the raw public key in the DER-encoded
  /// certificate [der]. The same walk as [fingerprintOfCertificate],
  /// exposed so the daemon's certificate path can be tested offline
  /// (a Dart client cannot handshake with an Ed25519 server, so no
  /// live connection can produce such a certificate here — and the
  /// daemon's key is P-256; see the file docs).
  ///
  /// Throws [FormatException] when [der] does not parse as an X.509
  /// certificate carrying a public key.
  static String fingerprintOfCertificateDer(Uint8List der) {
    final outer = _DerReader(der)._read();
    final tbsElement = _DerReader(outer.value)._read();
    final tbs = _DerReader(tbsElement.value);
    var element = tbs._read();
    if (element.tag == 0xa0) {
      // Explicit [0] version; the serial follows.
      element = tbs._read();
    }
    // element is the serial; skip signature, issuer, validity and
    // subject to land on subjectPublicKeyInfo.
    for (var i = 0; i < 5; i++) {
      element = tbs._read();
    }
    if (element.tag != 0x30) {
      throw const FormatException('certificate has no subjectPublicKeyInfo');
    }
    final spki = _DerReader(element.value);
    spki._read(); // Algorithm identifier.
    final keyBits = spki._read();
    if (keyBits.tag != 0x03 || keyBits.value.isEmpty || keyBits.value[0] != 0) {
      throw const FormatException('certificate has no public key bits');
    }
    final publicKey = keyBits.value.sublist(1);
    return sha256.convert(publicKey).toString();
  }

  /// Whether [certificate]'s public-key fingerprint is [fingerprint].
  /// A certificate that does not parse never matches.
  static bool certificateMatches(
    X509Certificate certificate,
    String fingerprint,
  ) {
    if (!isValidFingerprint(fingerprint)) return false;
    try {
      return fingerprintOfCertificate(certificate) == fingerprint;
    } on FormatException {
      return false;
    }
  }

  /// An [http.Client] that only talks TLS to the host pinned by
  /// [fingerprint]. Any other certificate — wrong key, expired,
  /// unparsable — refuses the connection with [LocalTlsRejected].
  ///
  /// The client is built on a [SecurityContext] with no trusted roots,
  /// so `dart:io` invokes the pin check for every certificate —
  /// including one signed by a CA the platform trusts — instead of
  /// only when chain validation fails (#296). A certificate that
  /// chains to a trusted root but carries a different key is refused
  /// just like a self-signed one with the wrong key.
  ///
  /// Throws [ArgumentError] when the fingerprint is not 64 lowercase
  /// hex characters. The caller owns the client and closes it after
  /// use.
  static http.Client pinnedClient({required String fingerprint}) {
    if (!isValidFingerprint(fingerprint)) {
      throw ArgumentError.value(
        fingerprint,
        'fingerprint',
        'must be 64 lowercase hex characters',
      );
    }
    final client = HttpClient(
      // The explicit `false` is the security decision (#296): the
      // default is also `false` today, but spelling it out keeps a
      // future reader (or a default change) from silently re-enabling
      // platform roots and skipping the pin.
      // ignore: avoid_redundant_argument_values
      context: SecurityContext(withTrustedRoots: false),
    );
    client.badCertificateCallback = (certificate, host, port) =>
        certificateMatches(certificate, fingerprint);
    return _PinnedClient(IOClient(client));
  }
}

/// An [http.Client] that reports a refused certificate as
/// [LocalTlsRejected] instead of a bare handshake error, so callers
/// can tell a wrong key from an unreachable host.
final class _PinnedClient extends http.BaseClient {
  _PinnedClient(this._inner);

  final http.Client _inner;

  @override
  Future<http.StreamedResponse> send(http.BaseRequest request) async {
    try {
      return await _inner.send(request);
    } on HandshakeException catch (error) {
      throw LocalTlsRejected(
        'the host certificate was rejected: ${error.message}',
      );
    }
  }

  @override
  void close() {
    _inner.close();
  }
}

/// One DER tag-length-value element.
typedef _DerElement = ({int tag, Uint8List value});

/// A minimal DER reader: single-byte tags, short- and long-form
/// lengths. Enough to walk a certificate to its public key; it is not
/// a general ASN.1 parser.
final class _DerReader {
  _DerReader(this._bytes) : _offset = 0;

  final Uint8List _bytes;
  int _offset;

  _DerElement _read() {
    if (_offset + 2 > _bytes.length) {
      throw const FormatException('truncated DER');
    }
    final tag = _bytes[_offset];
    _offset += 1;
    var length = _bytes[_offset];
    _offset += 1;
    if (length & 0x80 != 0) {
      final count = length & 0x7f;
      if (count == 0 || count > 4 || _offset + count > _bytes.length) {
        throw const FormatException('bad DER length');
      }
      length = 0;
      for (var i = 0; i < count; i++) {
        length = (length << 8) | _bytes[_offset];
        _offset += 1;
      }
    }
    if (_offset + length > _bytes.length) {
      throw const FormatException('truncated DER value');
    }
    final value = _bytes.sublist(_offset, _offset + length);
    _offset += length;
    return (tag: tag, value: value);
  }
}
