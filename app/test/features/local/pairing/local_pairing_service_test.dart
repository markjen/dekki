import 'dart:convert';

import 'package:dekki/features/local/pairing/local_pairing_service.dart';
import 'package:dekki/features/local/pairing/qr_payload.dart';
import 'package:dekki/features/local/pairing/sas.dart';
import 'package:dekki/features/local/pairing/secure_credential_store.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';

/// The pairing flow: trust paths, the SAS gate, and credential storage.
/// The HTTP layer is faked; the pinned-TLS layer is covered by
/// `test/api/local_tls_test.dart` against a real loopback TLS server.
void main() {
  const fingerprint =
      '0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef';
  final endpoint = Uri.parse('https://192.168.1.10:8443');

  LocalCredentialStore store(MemoryStore memory) =>
      LocalCredentialStore(store: memory);

  /// Counts the requests the service actually sends.
  var requests = 0;

  setUp(() {
    requests = 0;
  });

  MockClient fakeClient({String infoFingerprint = fingerprint}) {
    requests = 0;
    return MockClient((request) async {
      requests++;
      if (request.url.path == '/local/v1/info') {
        return http.Response(
          jsonEncode({'fingerprint': infoFingerprint, 'service': 'dekki-host'}),
          200,
        );
      }
      if (request.url.path == '/local/v1/pair') {
        final body = jsonDecode(request.body) as Map<String, Object?>;
        if (body['code'] != 'ABCD-EFGH') {
          return http.Response(
            jsonEncode({
              'code': 'unauthenticated',
              'message': 'wrong local code',
            }),
            401,
          );
        }
        return http.Response(
          jsonEncode({
            'subject': 'lp-0123456789abcdef0123456789abcdef',
            'credential': 'credential-for-lp-0123456789abcdef0123456789abcdef',
            'expires_in_s': 2592000,
          }),
          200,
        );
      }
      return http.Response('not found', 404);
    });
  }

  LocalPairingService discoveredService({
    required MemoryStore memory,
    MockClient? client,
  }) => LocalPairingService(
    endpoint: endpoint,
    fingerprint: fingerprint,
    trust: LocalPairingTrust.discovered,
    clientFactory: ({required endpoint, required fingerprint}) =>
        client ?? fakeClient(),
    credentialStore: store(memory),
  );

  group('discovery path', () {
    test('fetchSas returns the SAS for the pinned fingerprint', () async {
      final service = discoveredService(memory: MemoryStore());
      addTearDown(service.close);
      expect(await service.fetchSas(), shortAuthString(fingerprint));
      expect(requests, 1);
    });

    test('fetchSas rejects a different fingerprint in info', () async {
      final service = discoveredService(
        memory: MemoryStore(),
        client: fakeClient(infoFingerprint: 'f' * 64),
      );
      addTearDown(service.close);
      await expectLater(
        service.fetchSas(),
        throwsA(
          isA<LocalPairingException>().having(
            (error) => error.failure,
            'failure',
            LocalPairingFailure.wrongFingerprint,
          ),
        ),
      );
    });

    test('pairing without a SAS confirmation is refused', () async {
      final memory = MemoryStore();
      final service = discoveredService(memory: memory);
      addTearDown(service.close);
      await expectLater(
        service.pair(code: 'ABCD-EFGH'),
        throwsA(
          isA<LocalPairingException>().having(
            (error) => error.failure,
            'failure',
            LocalPairingFailure.sasMismatch,
          ),
        ),
      );
      // Nothing was sent to the host: the code never leaves the device.
      expect(requests, 0);
      expect(await store(memory).read(fingerprint), isNull);
    });

    test('a SAS mismatch aborts and no code is ever sent', () async {
      final memory = MemoryStore();
      final service = discoveredService(memory: memory);
      addTearDown(service.close);
      expect(await service.fetchSas(), shortAuthString(fingerprint));
      expect(service.confirmSas('000-000'), isFalse);
      expect(service.aborted, isTrue);
      await expectLater(
        service.pair(code: 'ABCD-EFGH'),
        throwsA(
          isA<LocalPairingException>().having(
            (error) => error.failure,
            'failure',
            LocalPairingFailure.aborted,
          ),
        ),
      );
      // One request (info) and nothing else: the pair call never ran.
      expect(requests, 1);
      expect(await store(memory).read(fingerprint), isNull);
    });

    test('a confirmed SAS pairs and stores the credential', () async {
      final memory = MemoryStore();
      final service = discoveredService(memory: memory);
      addTearDown(service.close);
      expect(service.confirmSas(shortAuthString(fingerprint)), isTrue);
      expect(
        await service.pair(code: 'ABCD-EFGH'),
        'credential-for-lp-0123456789abcdef0123456789abcdef',
      );
      expect(await store(memory).read(fingerprint), (
        subject: 'lp-0123456789abcdef0123456789abcdef',
        credential: 'credential-for-lp-0123456789abcdef0123456789abcdef',
      ));
    });

    test('a wrong code is refused and nothing is stored', () async {
      final memory = MemoryStore();
      final service = discoveredService(memory: memory);
      addTearDown(service.close);
      expect(service.confirmSas(shortAuthString(fingerprint)), isTrue);
      await expectLater(
        service.pair(code: 'XXXX-XXXX'),
        throwsA(
          isA<LocalPairingException>().having(
            (error) => error.failure,
            'failure',
            LocalPairingFailure.wrongCode,
          ),
        ),
      );
      expect(await store(memory).read(fingerprint), isNull);
    });
  });

  group('QR path', () {
    test('pairs without a SAS step and stores the credential', () async {
      final memory = MemoryStore();
      final payload = LocalPairQrPayload(
        host: '192.168.1.10:8443',
        fingerprint: fingerprint,
        code: 'ABCD-EFGH',
      );
      final service = pairingFromQr(
        payload,
        clientFactory: ({required endpoint, required fingerprint}) =>
            fakeClient(),
        credentialStore: store(memory),
      );
      addTearDown(service.close);
      expect(service.sasConfirmed, isTrue);
      expect(
        await service.pair(code: 'ABCD-EFGH'),
        'credential-for-lp-0123456789abcdef0123456789abcdef',
      );
      expect(await store(memory).read(fingerprint), (
        subject: 'lp-0123456789abcdef0123456789abcdef',
        credential: 'credential-for-lp-0123456789abcdef0123456789abcdef',
      ));
    });

    test('the pair request sends no subject: the host mints it', () async {
      final memory = MemoryStore();
      var sawSubjectField = false;
      final client = MockClient((request) async {
        if (request.url.path == '/local/v1/pair') {
          final body = jsonDecode(request.body) as Map<String, Object?>;
          sawSubjectField = body.containsKey('subject');
          return http.Response(
            jsonEncode({
              'subject': 'lp-0123456789abcdef0123456789abcdef',
              'credential':
                  'credential-for-lp-0123456789abcdef0123456789abcdef',
              'expires_in_s': 2592000,
            }),
            200,
          );
        }
        return http.Response('not found', 404);
      });
      final payload = LocalPairQrPayload(
        host: '192.168.1.10:8443',
        fingerprint: fingerprint,
        code: 'ABCD-EFGH',
      );
      final service = pairingFromQr(
        payload,
        clientFactory: ({required endpoint, required fingerprint}) => client,
        credentialStore: store(memory),
      );
      addTearDown(service.close);
      await service.pair(code: 'ABCD-EFGH');
      expect(sawSubjectField, isFalse);
      expect(await store(memory).read(fingerprint), (
        subject: 'lp-0123456789abcdef0123456789abcdef',
        credential: 'credential-for-lp-0123456789abcdef0123456789abcdef',
      ));
    });
  });

  group('LocalCredentialStore', () {
    test(
      'round-trips, forgets, and treats a half-written pair as absent',
      () async {
        final memory = MemoryStore();
        final credentials = store(memory);
        expect(await credentials.read(fingerprint), isNull);
        await credentials.save(
          fingerprint: fingerprint,
          subject: 'alice',
          credential: 'credential-for-lp-0123456789abcdef0123456789abcdef',
        );
        expect(await credentials.read(fingerprint), (
          subject: 'alice',
          credential: 'credential-for-lp-0123456789abcdef0123456789abcdef',
        ));
        // A pair with only the subject stored reads as absent.
        await memory.delete(
          LocalCredentialStore.keyFor(fingerprint, 'credential'),
        );
        expect(await credentials.read(fingerprint), isNull);
        await credentials.save(
          fingerprint: fingerprint,
          subject: 'alice',
          credential: 'credential-for-lp-0123456789abcdef0123456789abcdef',
        );
        await credentials.delete(fingerprint);
        expect(await credentials.read(fingerprint), isNull);
      },
    );
  });
}

/// An in-memory stand-in for secure storage.
final class MemoryStore implements SecureValueStore {
  final values = <String, String>{};

  @override
  Future<String?> read(String key) async => values[key];

  @override
  Future<void> write(String key, String value) async {
    values[key] = value;
  }

  @override
  Future<void> delete(String key) async {
    values.remove(key);
  }
}
