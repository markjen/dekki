import 'package:dekki/features/local/pairing/discovery.dart';
import 'package:dekki/features/local/pairing/local_pairing_service.dart';
import 'package:flutter_test/flutter_test.dart';

/// Discovery record parsing and code matching. Matching only finds
/// candidates; every discovered host still goes through the SAS.
void main() {
  const fingerprint =
      '0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef';
  const other =
      'fedcba9876543210fedcba9876543210fedcba9876543210fedcba9876543210';

  LocalServiceRecord record({
    String name = 'dekki-host',
    String host = '192.168.1.10',
    int port = 8443,
    Map<String, String>? txt,
  }) => LocalServiceRecord(
    name: name,
    host: host,
    port: port,
    txt: txt ?? {'v': '1', 'code': 'ABCD-EFGH', 'fp': fingerprint},
  );

  group('DiscoveredLocalHost.fromRecord', () {
    test('reads a well-formed advertisement', () {
      final host = DiscoveredLocalHost.fromRecord(record())!;
      expect(host.fingerprint, fingerprint);
      expect(host.code, 'ABCD-EFGH');
      expect(host.endpoint, Uri.parse('https://192.168.1.10:8443'));
    });

    test('normalizes the advertised code', () {
      final host = DiscoveredLocalHost.fromRecord(
        record(txt: {'v': '1', 'code': 'abcdefgh', 'fp': fingerprint}),
      )!;
      expect(host.code, 'ABCD-EFGH');
    });

    test('brackets an IPv6 literal in the endpoint', () {
      final host = DiscoveredLocalHost.fromRecord(record(host: 'fe80::1'))!;
      expect(host.endpoint.host, 'fe80::1');
      expect(host.endpoint.port, 8443);
      expect(host.endpoint.toString(), 'https://[fe80::1]:8443');
    });

    test('ignores unknown TXT keys', () {
      expect(
        DiscoveredLocalHost.fromRecord(
          record(
            txt: {'v': '1', 'code': 'ABCD-EFGH', 'fp': fingerprint, 'x': 'y'},
          ),
        ),
        isNotNull,
      );
    });

    final rejected = <String, LocalServiceRecord>{
      'missing version': record(txt: {'code': 'ABCD-EFGH', 'fp': fingerprint}),
      'unknown version': record(
        txt: {'v': '2', 'code': 'ABCD-EFGH', 'fp': fingerprint},
      ),
      'missing fingerprint': record(txt: {'v': '1', 'code': 'ABCD-EFGH'}),
      'short fingerprint': record(
        txt: {'v': '1', 'code': 'ABCD-EFGH', 'fp': 'abc'},
      ),
      'uppercase fingerprint': record(
        txt: {'v': '1', 'code': 'ABCD-EFGH', 'fp': fingerprint.toUpperCase()},
      ),
      'missing code': record(txt: {'v': '1', 'fp': fingerprint}),
      'malformed code': record(
        txt: {'v': '1', 'code': 'AB!D-EFGH', 'fp': fingerprint},
      ),
      'empty host': record(host: ' '),
      'port zero': record(port: 0),
      'port too large': record(port: 65536),
    };
    for (final MapEntry(:key, :value) in rejected.entries) {
      test('rejects $key', () {
        expect(DiscoveredLocalHost.fromRecord(value), isNull);
      });
    }
  });

  group('hostsForCode', () {
    test('matches the typed code after normalization', () {
      final hosts = hostsForCode([record()], ' abcd efgh ');
      expect(hosts, hasLength(1));
      expect(hosts.single.fingerprint, fingerprint);
    });

    test('skips other codes and malformed records', () {
      final hosts = hostsForCode([
        record(txt: {'v': '1', 'code': 'WXYZ-2345', 'fp': other}),
        record(txt: {'v': '9', 'code': 'ABCD-EFGH', 'fp': other}),
        record(),
      ], 'ABCD-EFGH');
      expect(hosts.map((h) => h.fingerprint), [fingerprint]);
    });

    test('returns every distinct host advertising the code', () {
      // An impostor can advertise the same code; the SAS decides.
      final hosts = hostsForCode([
        record(),
        record(
          name: 'impostor',
          host: '192.168.1.66',
          txt: {'v': '1', 'code': 'ABCD-EFGH', 'fp': other},
        ),
      ], 'ABCD-EFGH');
      expect(hosts.map((h) => h.fingerprint), [fingerprint, other]);
    });

    test('reports a re-announced host once', () {
      final hosts = hostsForCode([record(), record(), record()], 'ABCD-EFGH');
      expect(hosts, hasLength(1));
    });

    test('matches nothing for a code that does not parse', () {
      expect(hostsForCode([record()], 'nope'), isEmpty);
    });
  });

  test('pairing uses the discovery trust path and pins the advertised key', () {
    final host = DiscoveredLocalHost.fromRecord(record())!;
    final pairing = host.pairing();
    expect(pairing.trust, LocalPairingTrust.discovered);
    expect(pairing.fingerprint, fingerprint);
    expect(pairing.endpoint, host.endpoint);
  });
}
