/// The short authentication string (SAS) for local pairing (#103).
///
/// Mirrors `crates/host/src/pairing/sas.rs` exactly: both sides derive
/// the SAS from the host fingerprint — the lowercase hex SHA-256 of the
/// host public key — so a man in the middle who presents a different
/// key makes the two displays disagree and the user aborts:
///
/// ```text
/// sas = first-6-decimal-digits( SHA-256("dekki-sas-v1:" || fingerprint-hex) )
/// ```
///
/// The digest's first four bytes are read big-endian and reduced modulo
/// 1,000,000, then rendered as two groups of three digits (`123-456`).
/// Six digits are about 20 bits: the SAS is a human-comparable check
/// value, not a secret, and it only authenticates the exchange if the
/// user actually compares the two screens. The two implementations
/// share the test vector in `sas_test.dart`.
library;

import 'dart:convert';

import 'package:crypto/crypto.dart';

/// The domain separator for the SAS digest. Bumping the version
/// changes every SAS, so both sides must agree on it.
const String _sasDomain = 'dekki-sas-v1';

/// Whether [fingerprint] is 64 lowercase hex characters.
bool isValidFingerprint(String fingerprint) {
  if (fingerprint.length != 64) return false;
  for (final unit in fingerprint.codeUnits) {
    final isDigit = unit >= 0x30 && unit <= 0x39;
    final isLowerHex = unit >= 0x61 && unit <= 0x66;
    if (!isDigit && !isLowerHex) return false;
  }
  return true;
}

/// The short authentication string for [fingerprint] (lowercase hex
/// SHA-256 of the host public key), rendered `NNN-NNN`.
///
/// Throws [ArgumentError] when the fingerprint is not 64 lowercase
/// hex characters.
String shortAuthString(String fingerprint) {
  if (!isValidFingerprint(fingerprint)) {
    throw ArgumentError.value(
      fingerprint,
      'fingerprint',
      'must be 64 lowercase hex characters',
    );
  }
  final digest = sha256.convert(utf8.encode('$_sasDomain:$fingerprint'));
  final bytes = digest.bytes;
  final value =
      ((bytes[0] << 24) | (bytes[1] << 16) | (bytes[2] << 8) | bytes[3]) %
      1000000;
  final high = (value ~/ 1000).toString().padLeft(3, '0');
  final low = (value % 1000).toString().padLeft(3, '0');
  return '$high-$low';
}

/// Whether [presented] is the SAS for [fingerprint], compared without
/// early exit after trimming surrounding whitespace.
bool sasMatches(String fingerprint, String presented) {
  if (!isValidFingerprint(fingerprint)) return false;
  final expected = shortAuthString(fingerprint);
  final actual = presented.trim();
  if (expected.length != actual.length) return false;
  var diff = 0;
  for (var i = 0; i < expected.length; i++) {
    diff |= expected.codeUnitAt(i) ^ actual.codeUnitAt(i);
  }
  return diff == 0;
}
