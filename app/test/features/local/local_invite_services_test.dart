import 'dart:convert';

import 'package:dekki/features/join/invite_resolution.dart';
import 'package:dekki/features/local/local_invite_services.dart';
import 'package:dekki/features/local/pairing/local_join.dart';
import 'package:dekki/features/local/pairing/secure_credential_store.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';

/// The join screen's collaborators over a paired local host.
void main() {
  const fp = '0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef';

  Future<LocalInviteServices> services(
    MockClient client, {
    bool paired = true,
  }) async {
    final store = LocalCredentialStore(store: _MemoryStore());
    if (paired) {
      await store.save(fingerprint: fp, subject: 'lp-1', credential: 'jwt');
    }
    return LocalInviteServices(
      LocalJoinService(
        endpoint: Uri.parse('https://192.168.1.10:8443'),
        fingerprint: fp,
        client: client,
        credentialStore: store,
      ),
    );
  }

  http.Response error(String code, int status) =>
      http.Response(jsonEncode({'code': code, 'message': code}), status);

  test('resolves to a preview', () async {
    final local = await services(
      MockClient(
        (_) async => http.Response(jsonEncode({'title': 'Kitchen'}), 200),
      ),
    );
    final resolution = await local.resolveInvite('ABCD-EFGH');
    expect(resolution, isA<InviteResolved>());
    expect((resolution as InviteResolved).preview.title, 'Kitchen');
  });

  test('maps host refusals to the join screen outcomes', () async {
    for (final (response, failure) in [
      (error('failed_precondition', 400), InviteFailure.inactive),
      (error('resource_exhausted', 429), InviteFailure.rateLimited),
      (error('internal', 500), InviteFailure.unavailable),
    ]) {
      final local = await services(MockClient((_) async => response));
      final resolution = await local.resolveInvite('ABCD-EFGH');
      expect(
        (resolution as InviteNotResolved).failure,
        failure,
        reason: response.body,
      );
    }
  });

  test('an unpaired host is unavailable', () async {
    final local = await services(
      MockClient((_) async => fail('no request expected')),
      paired: false,
    );
    final resolution = await local.resolveInvite('ABCD-EFGH');
    expect(
      (resolution as InviteNotResolved).failure,
      InviteFailure.unavailable,
    );
  });

  test('joins as Guest when the name is blank and returns the table', () async {
    late Map<String, Object?> sent;
    final local = await services(
      MockClient((request) async {
        sent = jsonDecode(request.body) as Map<String, Object?>;
        return http.Response(
          jsonEncode({
            'session': {'sessionId': 's-1', 'title': 'Kitchen'},
          }),
          200,
        );
      }),
    );
    final joined = await local.joinTable(
      canonicalCode: 'ABCD-EFGH',
      displayName: ' ',
      requestId: '6f1c2a5e-7d0b-4c1e-9a8f-0b1c2d3e4f50',
    );
    expect(joined.sessionId, 's-1');
    expect(sent['displayName'], 'Guest');
    expect(sent['requestId'], '6f1c2a5e-7d0b-4c1e-9a8f-0b1c2d3e4f50');
  });

  test('a join refusal throws the mapped failure', () async {
    final local = await services(
      MockClient((_) async => error('failed_precondition', 400)),
    );
    await expectLater(
      local.joinTable(canonicalCode: 'ABCD-EFGH', displayName: 'Bob'),
      throwsA(
        isA<InviteException>().having(
          (e) => e.failure,
          'failure',
          InviteFailure.inactive,
        ),
      ),
    );
  });
}

final class _MemoryStore implements SecureValueStore {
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
