import 'dart:async';
import 'dart:convert';

import 'package:dekki/api/identity_auth.dart';
import 'package:dekki/features/local/pairing/secure_credential_store.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';

/// In-memory [SecureValueStore] for tests.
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

/// [SecureValueStore] whose every operation throws, like web secure
/// storage failing decryption/quota/private-mode checks (#737).
final class ThrowingStore implements SecureValueStore {
  @override
  Future<String?> read(String key) async => throw StateError('store read');

  @override
  Future<void> write(String key, String value) async =>
      throw StateError('store write');

  @override
  Future<void> delete(String key) async => throw StateError('store delete');
}

/// [SecureValueStore] whose reads work but writes throw, like quota or
/// private-mode failures over a previously stored credential (#737).
final class WriteThrowingStore implements SecureValueStore {
  final values = <String, String>{};

  @override
  Future<String?> read(String key) async => values[key];

  @override
  Future<void> write(String key, String value) async =>
      throw StateError('store write');

  @override
  Future<void> delete(String key) async {
    values.remove(key);
  }
}

void main() {
  test('no API key answers null without a network call', () async {
    var calls = 0;
    final client = MockClient((request) async {
      calls++;
      return http.Response('{}', 200);
    });
    addTearDown(client.close);

    final auth = IdentityPlatformAuth(
      apiKey: null,
      store: MemoryStore(),
      httpClient: client,
    );
    expect(await auth.token(refresh: false), isNull);
    expect(calls, 0);
  });

  test('signs up anonymously and caches the token', () async {
    final requests = <http.Request>[];
    final client = MockClient((request) async {
      requests.add(request);
      return http.Response(
        jsonEncode({
          'idToken': 'id-1',
          'refreshToken': 'rt-1',
          'localId': 'user-1',
          'expiresIn': '3600',
        }),
        200,
      );
    });
    addTearDown(client.close);

    final store = MemoryStore();
    final auth = IdentityPlatformAuth(
      apiKey: 'api-key',
      store: store,
      httpClient: client,
    );
    expect(await auth.token(refresh: false), 'id-1');
    // A second call reuses the stored token: no second sign-up.
    expect(await auth.token(refresh: false), 'id-1');
    expect(requests, hasLength(1));
    expect(requests.single.url.host, 'identitytoolkit.googleapis.com');
    expect(requests.single.url.path, '/v1/accounts:signUp');
    expect(requests.single.url.queryParameters['key'], 'api-key');
    final body = jsonDecode(requests.single.body) as Map<String, Object?>;
    expect(body['returnSecureToken'], isTrue);
    expect(store.values['dekki.identity.idToken'], 'id-1');
    expect(store.values['dekki.identity.refreshToken'], 'rt-1');
    expect(store.values['dekki.identity.expiresAtMs'], isNotNull);
  });

  test('refreshes an expired token instead of signing up again', () async {
    final requests = <http.Request>[];
    final client = MockClient((request) async {
      requests.add(request);
      if (request.url.host == 'identitytoolkit.googleapis.com') {
        return http.Response(
          jsonEncode({
            'idToken': 'id-1',
            'refreshToken': 'rt-1',
            'localId': 'user-1',
            'expiresIn': '3600',
          }),
          200,
        );
      }
      return http.Response(
        jsonEncode({
          'id_token': 'id-2',
          'refresh_token': 'rt-2',
          'expires_in': '3600',
        }),
        200,
      );
    });
    addTearDown(client.close);

    final store = MemoryStore();
    final auth = IdentityPlatformAuth(
      apiKey: 'api-key',
      store: store,
      httpClient: client,
    );
    expect(await auth.token(refresh: false), 'id-1');
    // Expire the stored token, then ask again: the refresh endpoint
    // mints a new ID token for the same guest.
    store.values['dekki.identity.expiresAtMs'] = '0';
    expect(await auth.token(refresh: false), 'id-2');
    expect(store.values['dekki.identity.refreshToken'], 'rt-2');
    expect(requests.map((request) => request.url.host), [
      'identitytoolkit.googleapis.com',
      'securetoken.googleapis.com',
    ]);
    final refresh = requests.last;
    expect(refresh.url.path, '/v1/token');
    expect(
      refresh.headers['Content-Type'],
      'application/x-www-form-urlencoded',
    );
    expect(refresh.body, contains('grant_type=refresh_token'));
    expect(refresh.body, contains('refresh_token=rt-1'));
  });

  test('a dead refresh token signs up a fresh guest', () async {
    final client = MockClient((request) async {
      if (request.url.host == 'securetoken.googleapis.com') {
        return http.Response(jsonEncode({'error': 'invalid_grant'}), 400);
      }
      return http.Response(
        jsonEncode({
          'idToken': 'id-new',
          'refreshToken': 'rt-new',
          'localId': 'user-2',
          'expiresIn': '3600',
        }),
        200,
      );
    });
    addTearDown(client.close);

    final store = MemoryStore()
      ..values['dekki.identity.idToken'] = 'id-old'
      ..values['dekki.identity.refreshToken'] = 'rt-old'
      ..values['dekki.identity.expiresAtMs'] = '0';
    final auth = IdentityPlatformAuth(
      apiKey: 'api-key',
      store: store,
      httpClient: client,
    );
    expect(await auth.token(refresh: false), 'id-new');
    expect(store.values['dekki.identity.idToken'], 'id-new');
  });

  test(
    'a dead refresh token with a detail suffix signs up a fresh guest',
    () async {
      final client = MockClient((request) async {
        if (request.url.host == 'securetoken.googleapis.com') {
          return http.Response(
            jsonEncode({
              'error': {
                'message': 'USER_DISABLED : The user account has been disabled by an administrator.',
              },
            }),
            400,
          );
        }
        return http.Response(
          jsonEncode({
            'idToken': 'id-new',
            'refreshToken': 'rt-new',
            'localId': 'user-2',
            'expiresIn': '3600',
          }),
          200,
        );
      });
      addTearDown(client.close);

      final store = MemoryStore()
        ..values['dekki.identity.idToken'] = 'id-old'
        ..values['dekki.identity.refreshToken'] = 'rt-old'
        ..values['dekki.identity.expiresAtMs'] = '0';
      final auth = IdentityPlatformAuth(
        apiKey: 'api-key',
        store: store,
        httpClient: client,
      );
      expect(await auth.token(refresh: false), 'id-new');
      expect(store.values['dekki.identity.idToken'], 'id-new');
    },
  );

  test('a transient refresh failure keeps the stored credential', () async {
    var signUps = 0;
    final client = MockClient((request) async {
      if (request.url.host == 'securetoken.googleapis.com') {
        return http.Response('Service Unavailable', 503);
      }
      signUps++;
      return http.Response(
        jsonEncode({
          'idToken': 'id-new',
          'refreshToken': 'rt-new',
          'localId': 'user-2',
          'expiresIn': '3600',
        }),
        200,
      );
    });
    addTearDown(client.close);

    final store = MemoryStore()
      ..values['dekki.identity.idToken'] = 'id-old'
      ..values['dekki.identity.refreshToken'] = 'rt-old'
      ..values['dekki.identity.expiresAtMs'] = '0';
    final auth = IdentityPlatformAuth(
      apiKey: 'api-key',
      store: store,
      httpClient: client,
    );
    // A 503 is transient: the guest is kept, no fresh sign-up happens,
    // and the next call retries the refresh.
    expect(await auth.token(refresh: false), isNull);
    expect(signUps, 0);
    expect(store.values['dekki.identity.idToken'], 'id-old');
    expect(store.values['dekki.identity.refreshToken'], 'rt-old');
    expect(store.values['dekki.identity.expiresAtMs'], '0');
  });

  test('an unrecognized refresh 400 signs up a fresh guest (#737)', () async {
    // A 400 is a deterministic refusal of this credential: retrying
    // the same refresh token can never succeed, so even an error
    // code we do not recognize recovers via fresh sign-up instead
    // of answering unavailable forever.
    final client = MockClient((request) async {
      if (request.url.host == 'securetoken.googleapis.com') {
        return http.Response(jsonEncode({'error': 'SOME_OTHER_ERROR'}), 400);
      }
      return http.Response(
        jsonEncode({
          'idToken': 'id-new',
          'refreshToken': 'rt-new',
          'localId': 'user-2',
          'expiresIn': '3600',
        }),
        200,
      );
    });
    addTearDown(client.close);

    final store = MemoryStore()
      ..values['dekki.identity.idToken'] = 'id-old'
      ..values['dekki.identity.refreshToken'] = 'rt-old'
      ..values['dekki.identity.expiresAtMs'] = '0';
    final auth = IdentityPlatformAuth(
      apiKey: 'test-key',
      store: store,
      httpClient: client,
    );
    expect(await auth.token(refresh: false), 'id-new');
    expect(store.values['dekki.identity.idToken'], 'id-new');
    expect(store.values['dekki.identity.refreshToken'], 'rt-new');
  });

  test(
    'a rejected refresh keeps the credential when sign-up fails (#737)',
    () async {
      final client = MockClient((request) async {
        if (request.url.host == 'securetoken.googleapis.com') {
          return http.Response(jsonEncode({'error': 'SOME_OTHER_ERROR'}), 400);
        }
        return http.Response('Service Unavailable', 503);
      });
      addTearDown(client.close);

      final store = MemoryStore()
        ..values['dekki.identity.idToken'] = 'id-old'
        ..values['dekki.identity.refreshToken'] = 'rt-old'
        ..values['dekki.identity.expiresAtMs'] = '0';
      final auth = IdentityPlatformAuth(
        apiKey: 'test-key',
        store: store,
        httpClient: client,
      );
      // Recovery failed: the old guest is not discarded.
      expect(await auth.token(refresh: false), isNull);
      expect(store.values['dekki.identity.idToken'], 'id-old');
      expect(store.values['dekki.identity.refreshToken'], 'rt-old');
    },
  );

  test('a throwing secure store still signs up fresh (#737)', () async {
    final client = MockClient((request) async {
      return http.Response(
        jsonEncode({
          'idToken': 'id-new',
          'refreshToken': 'rt-new',
          'localId': 'user-2',
          'expiresIn': '3600',
        }),
        200,
      );
    });
    addTearDown(client.close);

    final auth = IdentityPlatformAuth(
      apiKey: 'test-key',
      store: ThrowingStore(),
      httpClient: client,
    );
    // Read throws -> treated as no credential; save throws -> the
    // minted token is still returned instead of discarded.
    expect(await auth.token(refresh: false), 'id-new');
  });
  test('a forced refresh chains after a plain lookup in flight', () async {
    var refreshes = 0;
    var signUps = 0;
    final client = MockClient((request) async {
      if (request.url.host == 'securetoken.googleapis.com') {
        refreshes++;
        return http.Response(
          jsonEncode({
            'id_token': 'id-$refreshes',
            'refresh_token': 'rt-$refreshes',
            'expires_in': '3600',
          }),
          200,
        );
      }
      signUps++;
      return http.Response(
        jsonEncode({
          'idToken': 'id-new',
          'refreshToken': 'rt-new',
          'localId': 'user-2',
          'expiresIn': '3600',
        }),
        200,
      );
    });
    addTearDown(client.close);

    final store = MemoryStore()
      ..values['dekki.identity.idToken'] = 'id-old'
      ..values['dekki.identity.refreshToken'] = 'rt-old'
      ..values['dekki.identity.expiresAtMs'] = '0';
    final auth = IdentityPlatformAuth(
      apiKey: 'api-key',
      store: store,
      httpClient: client,
    );
    // The plain lookup starts a refresh; the forced refresh arriving
    // while it is in flight must not share that token — it chains a
    // second refresh after the first settles.
    final first = auth.token(refresh: false);
    final second = auth.token(refresh: true);
    expect(await first, 'id-1');
    expect(await second, 'id-2');
    expect(refreshes, 2);
    expect(signUps, 0);
  });

  test('sign-up failure answers null', () async {
    final client = MockClient((request) async {
      return http.Response(
        jsonEncode({
          'error': {'message': 'OPERATION_NOT_ALLOWED'},
        }),
        400,
      );
    });
    addTearDown(client.close);

    final auth = IdentityPlatformAuth(
      apiKey: 'api-key',
      store: MemoryStore(),
      httpClient: client,
    );
    expect(await auth.token(refresh: false), isNull);
  });

  test('a throwing secure store keeps the same guest principal in memory (#737)', () async {
    var signUps = 0;
    final client = MockClient((request) async {
      signUps++;
      return http.Response(
        jsonEncode({
          'idToken': 'id-$signUps',
          'refreshToken': 'rt-$signUps',
          'localId': 'user-$signUps',
          'expiresIn': '3600',
        }),
        200,
      );
    });
    addTearDown(client.close);

    final auth = IdentityPlatformAuth(
      apiKey: 'test-key',
      store: ThrowingStore(),
      httpClient: client,
    );
    // CreateSession mints Guest 1; GetSession / ReadEvents reuse Guest 1
    // from memory instead of minting a fresh guest that gets PERMISSION_DENIED.
    expect(await auth.token(refresh: false), 'id-1');
    expect(await auth.token(refresh: false), 'id-1');
    expect(signUps, 1);

    // Sign-out clears the in-memory fallback too.
    await auth.clearCredential();
    expect(await auth.token(refresh: false), 'id-2');
    expect(signUps, 2);
  });

  test(
    'a working store cleared externally is not resurrected from memory (#737)',
    () async {
      var signUps = 0;
      final client = MockClient((request) async {
        signUps++;
        return http.Response(
          jsonEncode({
            'idToken': 'id-$signUps',
            'refreshToken': 'rt-$signUps',
            'localId': 'user-$signUps',
            'expiresIn': '3600',
          }),
          200,
        );
      });
      addTearDown(client.close);

      final store = MemoryStore();
      final auth = IdentityPlatformAuth(
        apiKey: 'test-key',
        store: store,
        httpClient: client,
      );
      expect(await auth.token(refresh: false), 'id-1');
      // Simulate "Clear guest data" clearing durable storage directly.
      store.values.clear();
      expect(await auth.token(refresh: false), 'id-2');
      expect(signUps, 2);
    },
  );

  test(
    'a write-throwing store does not flip back to the old guest (#737)',
    () async {
      var signUps = 0;
      final client = MockClient((request) async {
        if (request.url.host == 'securetoken.googleapis.com') {
          // The stored guest's refresh token is dead.
          return http.Response('{}', 400);
        }
        signUps++;
        return http.Response(
          jsonEncode({
            'idToken': 'id-$signUps',
            'refreshToken': 'rt-$signUps',
            'localId': 'user-$signUps',
            'expiresIn': '3600',
          }),
          200,
        );
      });
      addTearDown(client.close);

      // Reads work and return the old, expired guest; writes throw, so
      // the fresh guest can only live in memory.
      final store = WriteThrowingStore()
        ..values['dekki.identity.idToken'] = 'id-old'
        ..values['dekki.identity.refreshToken'] = 'rt-old'
        ..values['dekki.identity.expiresAtMs'] = '0';
      final auth = IdentityPlatformAuth(
        apiKey: 'test-key',
        store: store,
        httpClient: client,
      );
      expect(await auth.token(refresh: false), 'id-1');
      // The next call must keep the fresh principal from memory, not
      // re-read the old stored guest and mint yet another one.
      expect(await auth.token(refresh: false), 'id-1');
      expect(signUps, 1);
    },
  );

  test('a stalled sign-up throws TimeoutException (#737)', () async {
    final stalled = Completer<http.Response>();
    final client = MockClient((request) => stalled.future);
    addTearDown(client.close);

    final auth = IdentityPlatformAuth(
      apiKey: 'test-key',
      store: MemoryStore(),
      httpClient: client,
      timeout: const Duration(milliseconds: 20),
    );
    await expectLater(
      auth.token(refresh: false),
      throwsA(isA<TimeoutException>()),
    );
  });
}
