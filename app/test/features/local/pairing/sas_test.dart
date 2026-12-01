import 'package:dekki/features/local/pairing/sas.dart';
import 'package:flutter_test/flutter_test.dart';

/// The SAS derivation must match `crates/host/src/pairing/sas.rs`
/// exactly, including the shared test vector: both sides derive the
/// string from the same fingerprint, so a mismatch would strand every
/// pairing.
void main() {
  const fingerprint =
      '0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef';
  const otherFingerprint =
      'fedcba9876543210fedcba9876543210fedcba9876543210fedcba9876543210';

  group('shortAuthString', () {
    test('matches the shared Rust test vector', () {
      expect(shortAuthString(fingerprint), '055-050');
    });

    test('is stable and six digits', () {
      final first = shortAuthString(fingerprint);
      expect(shortAuthString(fingerprint), first);
      expect(first.length, 7);
      expect(first[3], '-');
      expect(
        first
            .replaceAll('-', '')
            .codeUnits
            .every((unit) => unit >= 0x30 && unit <= 0x39),
        isTrue,
      );
    });

    test('differs for a different fingerprint', () {
      expect(
        shortAuthString(fingerprint),
        isNot(shortAuthString(otherFingerprint)),
      );
      expect(shortAuthString(otherFingerprint), '907-973');
    });

    test('rejects bad fingerprints', () {
      for (final bad in [
        '',
        '0123',
        '0' * 63,
        '0' * 65,
        'g' * 64,
        fingerprint.toUpperCase(),
      ]) {
        expect(() => shortAuthString(bad), throwsArgumentError, reason: bad);
      }
    });
  });

  group('sasMatches', () {
    test('accepts the SAS, ignoring surrounding whitespace', () {
      expect(sasMatches(fingerprint, '055-050'), isTrue);
      expect(sasMatches(fingerprint, ' 055-050 '), isTrue);
    });

    test('rejects a mismatch', () {
      expect(sasMatches(fingerprint, '055-051'), isFalse);
      expect(sasMatches(fingerprint, '055050'), isFalse);
      expect(sasMatches(fingerprint, ''), isFalse);
      expect(sasMatches('not a fingerprint', '055-050'), isFalse);
    });
  });

  group('isValidFingerprint', () {
    test('accepts 64 lowercase hex chars only', () {
      expect(isValidFingerprint(fingerprint), isTrue);
      expect(isValidFingerprint(fingerprint.toUpperCase()), isFalse);
      expect(isValidFingerprint(''), isFalse);
    });
  });
}
