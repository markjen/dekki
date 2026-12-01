import 'package:dekki/features/local/pairing/qr_payload.dart';
import 'package:flutter_test/flutter_test.dart';

/// The QR payload must match `crates/host/src/pairing/qr.rs` exactly:
/// a payload the daemon prints is one the app decodes, and a payload
/// the app encodes is one the daemon accepts.
void main() {
  const fingerprint =
      '0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef';

  group('round trip', () {
    test('IPv4 and .local hosts', () {
      for (final host in [
        '192.168.1.10:8443',
        'dekki-host-01234567.local:8443',
      ]) {
        final payload = LocalPairQrPayload(
          host: host,
          fingerprint: fingerprint,
          code: 'ABCD-EFGH',
        );
        final encoded = payload.encode();
        expect(encoded, startsWith('dekki://pair?v=1&host='));
        expect(LocalPairQrPayload.decode(encoded), payload);
        expect(payload.endpoint, Uri.parse('https://$host'));
      }
    });

    test('IPv6 host survives percent-encoding', () {
      final payload = LocalPairQrPayload(
        host: '[::1]:8443',
        fingerprint: fingerprint,
        code: 'ABCD-EFGH',
      );
      final encoded = payload.encode();
      expect(encoded, contains('host=%5B%3A%3A1%5D%3A8443'));
      expect(LocalPairQrPayload.decode(encoded), payload);
    });

    test('code is normalized on decode', () {
      const encoded =
          'dekki://pair?v=1&host=192.168.1.10:8443&fp=$fingerprint'
          '&code=abcd%20efgh';
      expect(LocalPairQrPayload.decode(encoded).code, 'ABCD-EFGH');
    });
  });

  group('malformed payloads are refused', () {
    test('wrong scheme, version, missing, duplicated and unknown', () {
      final good = LocalPairQrPayload(
        host: '192.168.1.10:8443',
        fingerprint: fingerprint,
        code: 'ABCD-EFGH',
      ).encode();
      for (final bad in [
        'https://example.com/pair',
        good.replaceFirst('v=1', 'v=2'),
        good.replaceFirst('&code=ABCD-EFGH', ''),
        '$good&fp=$fingerprint',
        '$good&extra=1',
        good.replaceFirst('fp=0123', 'fp=zzzz'),
        good.replaceFirst('ABCD-EFGH', 'ABCD-EFGU'),
        // The host is percent-encoded in the payload (`:` is `%3A`).
        good.replaceFirst('192.168.1.10%3A8443', '192.168.1.10'),
        good.replaceFirst('192.168.1.10%3A8443', '192.168.1.10%3A0'),
        'dekki://pair?v=1&host=%ZZ',
        'dekki://pair?novalue',
      ]) {
        expect(
          () => LocalPairQrPayload.decode(bad),
          throwsFormatException,
          reason: bad,
        );
      }
    });

    test('constructor rejects bad parts', () {
      expect(
        () => LocalPairQrPayload(
          host: '192.168.1.10:8443',
          fingerprint: 'short',
          code: 'ABCD-EFGH',
        ),
        throwsFormatException,
      );
      expect(
        () => LocalPairQrPayload(
          host: '192.168.1.10:8443',
          fingerprint: fingerprint,
          code: 'ABCD-EFGU',
        ),
        throwsFormatException,
      );
      expect(
        () => LocalPairQrPayload(
          host: '192.168.1.10',
          fingerprint: fingerprint,
          code: 'ABCD-EFGH',
        ),
        throwsFormatException,
      );
      expect(
        () => LocalPairQrPayload(
          host: '::1',
          fingerprint: fingerprint,
          code: 'ABCD-EFGH',
        ),
        throwsFormatException,
      );
    });
  });
}
