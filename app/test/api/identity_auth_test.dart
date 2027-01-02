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

    final logs = <String>[];
    final auth = IdentityPlatformAuth(
      apiKey: null,
      store: MemoryStore(),
      httpClient: client,
      log: logs.add,
    );
    expect(await auth.token(refresh: false), isNull);
    expect(calls, 0);
    expect(auth.lastFailure?.step, GuestTokenFailureStep.missingApiKey);
    expect(auth.lastFailure?.code, 'guest-config');
    expect(logs.single, contains('guest-config'));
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
    // The failing step is distinguishable (#1750).
    expect(auth.lastFailure?.step, GuestTokenFailureStep.tokenRefresh);
    expect(auth.lastFailure?.code, 'token-refresh');
    expect(auth.lastFailure?.statusCode, 503);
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

  test(
    'repeated transient refresh failures self-heal via sign-up (#1750)',
    () async {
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
      final logs = <String>[];
      final auth = IdentityPlatformAuth(
        apiKey: 'api-key',
        store: store,
        httpClient: client,
        log: logs.add,
      );
      // The first failures keep the guest: a blip must not replace it.
      expect(await auth.token(refresh: false), isNull);
      expect(await auth.token(refresh: false), isNull);
      expect(signUps, 0);
      expect(store.values['dekki.identity.idToken'], 'id-old');
      expect(auth.lastFailure?.code, 'token-refresh');
      // The third consecutive failure falls back to a fresh guest
      // instead of answering unavailable indefinitely.
      expect(await auth.token(refresh: false), 'id-new');
      expect(signUps, 1);
      expect(store.values['dekki.identity.idToken'], 'id-new');
      expect(store.values['dekki.identity.refreshToken'], 'rt-new');
      expect(auth.lastFailure, isNull);
      // Failures were logged with the step, never a token or the key.
      expect(logs, hasLength(3));
      expect(logs.first, contains('token-refresh'));
      expect(logs.join(' '), isNot(contains('rt-old')));
      expect(logs.join(' '), isNot(contains('api-key')));
    },
  );

  test('thrown refresh failures count toward self-heal (#1750)', () async {
    var signUps = 0;
    final client = MockClient((request) async {
      if (request.url.host == 'securetoken.googleapis.com') {
        throw http.ClientException('connection failed');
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
      log: (_) {},
    );
    // Below the threshold the throw propagates for caller retry.
    await expectLater(
      auth.token(refresh: false),
      throwsA(isA<http.ClientException>()),
    );
    expect(auth.lastFailure?.code, 'token-refresh');
    expect(auth.lastFailure?.errorType, 'ClientException');
    await expectLater(
      auth.token(refresh: false),
      throwsA(isA<http.ClientException>()),
    );
    expect(signUps, 0);
    // The third failure heals via the reachable sign-up endpoint,
    // e.g. when only the Secure Token host is blocked.
    expect(await auth.token(refresh: false), 'id-new');
    expect(signUps, 1);
    expect(store.values['dekki.identity.idToken'], 'id-new');
  });

  test(
    'a failed self-heal sign-up keeps the old guest and retries (#1750)',
    () async {
      var signUpStatus = 503;
      final client = MockClient((request) async {
        if (request.url.host == 'securetoken.googleapis.com') {
          return http.Response('Service Unavailable', 503);
        }
        if (signUpStatus != 200) {
          return http.Response('Service Unavailable', signUpStatus);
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
        log: (_) {},
      );
      expect(await auth.token(refresh: false), isNull);
      expect(await auth.token(refresh: false), isNull);
      // Third refresh failure tries to heal; the sign-up fails too,
      // so the old guest is kept and the final step is sign-up.
      expect(await auth.token(refresh: false), isNull);
      expect(store.values['dekki.identity.idToken'], 'id-old');
      expect(store.values['dekki.identity.refreshToken'], 'rt-old');
      expect(auth.lastFailure?.step, GuestTokenFailureStep.anonymousSignUp);
      expect(auth.lastFailure?.code, 'anonymous-sign-up');
      expect(auth.lastFailure?.statusCode, 503);
      // The next call retries the heal once sign-up recovers.
      signUpStatus = 200;
      expect(await auth.token(refresh: false), 'id-new');
      expect(store.values['dekki.identity.idToken'], 'id-new');
    },
  );

  test('a successful refresh resets the failure streak (#1750)', () async {
    var refreshStatus = 503;
    var signUps = 0;
    final client = MockClient((request) async {
      if (request.url.host == 'securetoken.googleapis.com') {
        if (refreshStatus != 200) {
          return http.Response('Service Unavailable', refreshStatus);
        }
        return http.Response(
          jsonEncode({
            'id_token': 'id-refreshed',
            'refresh_token': 'rt-refreshed',
            'expires_in': '3600',
          }),
          200,
        );
      }
      signUps++;
      return http.Response('{}', 200);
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
      log: (_) {},
    );
    expect(await auth.token(refresh: false), isNull);
    expect(await auth.token(refresh: false), isNull);
    refreshStatus = 200;
    expect(await auth.token(refresh: false), 'id-refreshed');
    // Expire again: two more failures are a fresh streak, not a heal.
    store.values['dekki.identity.expiresAtMs'] = '0';
    refreshStatus = 503;
    expect(await auth.token(refresh: false), isNull);
    expect(await auth.token(refresh: false), isNull);
    expect(signUps, 0);
    expect(store.values['dekki.identity.idToken'], 'id-refreshed');
  });

  test(
    'empty stored tokens sign up fresh instead of failing (#1750)',
    () async {
      final hosts = <String>[];
      final client = MockClient((request) async {
        hosts.add(request.url.host);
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

      // A poisoned partial write: empty tokens with a future expiry
      // must not hand out an empty bearer token forever.
      final store = MemoryStore()
        ..values['dekki.identity.idToken'] = ''
        ..values['dekki.identity.refreshToken'] = ''
        ..values['dekki.identity.expiresAtMs'] = '9999999999999';
      final auth = IdentityPlatformAuth(
        apiKey: 'api-key',
        store: store,
        httpClient: client,
        log: (_) {},
      );
      expect(await auth.token(refresh: false), 'id-new');
      expect(hosts, ['identitytoolkit.googleapis.com']);
      expect(store.values['dekki.identity.idToken'], 'id-new');
    },
  );

  test('sign-up failure records the sign-up step (#1750)', () async {
    final client = MockClient((request) async {
      return http.Response(
        jsonEncode({
          'error': {'message': 'OPERATION_NOT_ALLOWED'},
        }),
        400,
      );
    });
    addTearDown(client.close);

    final logs = <String>[];
    final auth = IdentityPlatformAuth(
      apiKey: 'api-key',
      store: MemoryStore(),
      httpClient: client,
      log: logs.add,
    );
    expect(await auth.token(refresh: false), isNull);
    expect(auth.lastFailure?.step, GuestTokenFailureStep.anonymousSignUp);
    expect(auth.lastFailure?.code, 'anonymous-sign-up');
    expect(auth.lastFailure?.statusCode, 400);
    expect(logs.single, contains('anonymous-sign-up'));
    expect(logs.single, isNot(contains('api-key')));
  });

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
