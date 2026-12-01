/// The pairing QR payload (#103).
///
/// Mirrors `crates/host/src/pairing/qr.rs` exactly: the host shows a QR
/// carrying everything a client needs to reach it and pin it, with the
/// local code alongside:
///
/// ```text
/// dekki://pair?v=1&host=192.168.1.10:8443&fp=<64 hex>&code=ABCD-EFGH
/// ```
///
/// * `v` is the payload version, `1` today. A client that does not
///   know the version refuses the payload rather than guessing.
/// * `host` is `host:port` (an IPv4 address, a `.local` name, or a
///   bracketed IPv6 address with a port). The endpoint is always
///   `https://<host>` — local hosts never serve plain HTTP.
/// * `fp` is the host fingerprint: lowercase hex SHA-256 of the host
///   public key. The client pins this fingerprint for TLS; it is what
///   authenticates the host when the QR is the trust path.
/// * `code` is the local code, the pairing secret the client presents
///   at `POST /local/v1/pair`. It never authenticates the host.
///
/// Values are percent-encoded on write and decoded on read, so an IPv6
/// host survives the round trip. Unknown query keys are refused: a
/// payload carrying a parameter this version does not understand may
/// mean something the client must not ignore. The two implementations
/// share the round-trip vectors in `qr_payload_test.dart`.
library;

import '../../join/invite_code.dart';
import 'sas.dart';

/// The QR payload: endpoint host, fingerprint and local code.
final class LocalPairQrPayload {
  /// Builds a payload from its parts, normalizing the code to its
  /// canonical `ABCD-EFGH` form.
  ///
  /// Throws [FormatException] for a bad fingerprint, code or host.
  factory LocalPairQrPayload({
    required String host,
    required String fingerprint,
    required String code,
  }) {
    if (!isValidFingerprint(fingerprint)) {
      throw const FormatException(
        'fingerprint must be 64 lowercase hex characters',
      );
    }
    final normalizedCode = normalizeInviteCode(code);
    if (normalizedCode == null) {
      throw const FormatException('code does not parse as a local code');
    }
    if (!_isValidHostPort(host)) {
      throw const FormatException('host must be host:port');
    }
    return LocalPairQrPayload._(
      host: host,
      fingerprint: fingerprint,
      code: normalizedCode,
    );
  }

  const LocalPairQrPayload._({
    required this.host,
    required this.fingerprint,
    required this.code,
  });

  /// Decodes a QR string into a payload.
  ///
  /// Throws [FormatException] for a malformed payload: wrong scheme,
  /// unknown version, a missing or duplicated parameter, an unknown
  /// parameter, a bad fingerprint, code or host.
  factory LocalPairQrPayload.decode(String input) {
    const prefix = 'dekki://pair?';
    if (!input.startsWith(prefix)) {
      throw const FormatException(
        'pairing payload must start with dekki://pair?',
      );
    }
    final query = input.substring(prefix.length);
    String? version;
    String? host;
    String? fingerprint;
    String? code;
    for (final pair in query.split('&')) {
      final equals = pair.indexOf('=');
      if (equals < 0) {
        throw const FormatException('pairing payload parameter has no value');
      }
      final String key;
      final String value;
      try {
        key = Uri.decodeComponent(pair.substring(0, equals));
        value = Uri.decodeComponent(pair.substring(equals + 1));
      } on ArgumentError {
        throw const FormatException('bad percent-encoding');
      }
      switch (key) {
        case 'v':
          if (version != null) {
            throw const FormatException('duplicated pairing payload parameter');
          }
          version = value;
        case 'host':
          if (host != null) {
            throw const FormatException('duplicated pairing payload parameter');
          }
          host = value;
        case 'fp':
          if (fingerprint != null) {
            throw const FormatException('duplicated pairing payload parameter');
          }
          fingerprint = value;
        case 'code':
          if (code != null) {
            throw const FormatException('duplicated pairing payload parameter');
          }
          code = value;
        default:
          throw const FormatException('unknown pairing payload parameter');
      }
    }
    if (version != '1') {
      throw const FormatException('unsupported pairing payload version');
    }
    if (host == null) {
      throw const FormatException('pairing payload has no host');
    }
    if (fingerprint == null) {
      throw const FormatException('pairing payload has no fp');
    }
    if (code == null) {
      throw const FormatException('pairing payload has no code');
    }
    return LocalPairQrPayload(host: host, fingerprint: fingerprint, code: code);
  }

  /// `host:port` for the HTTPS endpoint (no scheme).
  final String host;

  /// Lowercase hex SHA-256 of the host public key.
  final String fingerprint;

  /// The local code as shown (`ABCD-EFGH`).
  final String code;

  /// The HTTPS endpoint: `https://<host>`.
  Uri get endpoint => Uri.parse('https://$host');

  /// Encodes the payload as the QR string.
  String encode() {
    final encodedHost = Uri.encodeComponent(host);
    final encodedCode = Uri.encodeComponent(code);
    return 'dekki://pair?v=1&host=$encodedHost&fp=$fingerprint'
        '&code=$encodedCode';
  }

  @override
  bool operator ==(Object other) =>
      other is LocalPairQrPayload &&
      other.host == host &&
      other.fingerprint == fingerprint &&
      other.code == code;

  @override
  int get hashCode => Object.hash(host, fingerprint, code);
}

/// Whether [host] is `host:port` with a numeric port in range. IPv6
/// must arrive bracketed (`[::1]:8443`); a bare colon count is not
/// enough to tell an unbracketed IPv6 address from a missing port, so
/// unbracketed values with more than one colon are refused.
bool _isValidHostPort(String host) {
  final String portText;
  if (host.startsWith('[')) {
    final close = host.indexOf(']:');
    if (close < 0) return false;
    portText = host.substring(close + 2);
  } else {
    if (':'.allMatches(host).length != 1) return false;
    portText = host.split(':').last;
  }
  if (portText.isEmpty) return false;
  if (!portText.codeUnits.every((unit) => unit >= 0x30 && unit <= 0x39)) {
    return false;
  }
  final port = int.tryParse(portText);
  return port != null && port != 0 && port <= 65535;
}
