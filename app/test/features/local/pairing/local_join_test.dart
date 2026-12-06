import 'dart:convert';

import 'package:dekki/api/gen/dekki/card/v1/common.pbenum.dart';
import 'package:dekki/api/transport/invite_client.dart';
import 'package:dekki/features/local/pairing/local_join.dart';
import 'package:dekki/features/local/pairing/secure_credential_store.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';

/// Joining after pairing: the stored credential is the bearer token,
/// and the invite RPCs go to the paired host.
void main() {
  const fingerprint =
      '0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef';
  final endpoint = Uri.parse('https://192.168.1.10:8443');

  late MemoryStore memory;
  late List<http.Request> sent;

  setUp(() {
    memory = MemoryStore();
    sent = [];
  });

  MockClient host() => MockClient((request) async {
    sent.add(request);
    if (request.headers['authorization'] != 'Bearer local-jwt') {
      return http.Response(
        jsonEncode({'code': 'unauthenticated', 'message': 'no credential'}),
        401,
      );
    }
    final body = jsonDecode(request.body) as Map<String, Object?>;
    if (body['joinCode'] != 'ABCD-EFGH') {
      return http.Response(
        jsonEncode({'code': 'not_found', 'message': 'no such invite'}),
        404,
      );
    }
    if (request.url.path.endsWith('/ResolveInvite')) {
      return http.Response(
        jsonEncode({'title': 'Kitchen table', 'authority': 'AUTHORITY_LOCAL'}),
        200,
      );
    }
    if (request.url.path.endsWith('/JoinSession')) {
      return http.Response(jsonEncode({'session': <String, Object?>{}}), 200);
    }
    return http.Response('not found', 404);
  });

  Future<LocalJoinService> paired() async {
    final store = LocalCredentialStore(store: memory);
    await store.save(
      fingerprint: fingerprint,
      subject: 'lp-0123456789abcdef0123456789abcdef',
      credential: 'local-jwt',
    );
    return LocalJoinService(
      endpoint: endpoint,
      fingerprint: fingerprint,
      client: host(),
      credentialStore: store,
    );
  }

  test('resolves with the stored credential and a normalized code', () async {
    final service = await paired();
    expect(await service.isPaired, isTrue);
    final resolved = await service.resolve('abcd efgh');
    expect(resolved.title, 'Kitchen table');
    expect(resolved.authority, Authority.AUTHORITY_LOCAL);
    expect(sent.single.url.host, '192.168.1.10');
  });

  test('joins with the caller-supplied idempotency key', () async {
    final service = await paired();
    const requestId = '6f1c2a5e-7d0b-4c1e-9a8f-0b1c2d3e4f50';
    await service.join('ABCD-EFGH', displayName: 'Bob', requestId: requestId);
    final body = jsonDecode(sent.single.body) as Map<String, Object?>;
    expect(body['requestId'], requestId);
    expect(body['displayName'], 'Bob');
  });

  test('refuses to call the host before pairing', () async {
    final service = LocalJoinService(
      endpoint: endpoint,
      fingerprint: fingerprint,
      client: host(),
      credentialStore: LocalCredentialStore(store: memory),
    );
    expect(await service.isPaired, isFalse);
    await expectLater(
      service.resolve('ABCD-EFGH'),
      throwsA(
        isA<LocalJoinException>().having(
          (e) => e.failure,
          'failure',
          LocalJoinFailure.notPaired,
        ),
      ),
    );
    expect(sent, isEmpty);
  });

  test('rejects a malformed code without a request', () async {
    final service = await paired();
    await expectLater(
      service.join('nope', displayName: 'Bob'),
      throwsA(
        isA<LocalJoinException>().having(
          (e) => e.failure,
          'failure',
          LocalJoinFailure.invalidCode,
        ),
      ),
    );
    expect(sent, isEmpty);
  });

  test('surfaces host errors as InviteConnectError', () async {
    final service = await paired();
    await expectLater(
      service.resolve('WXYZ-2345'),
      throwsA(isA<InviteConnectError>()),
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
