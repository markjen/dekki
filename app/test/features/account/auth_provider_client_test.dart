import 'dart:convert';

import 'package:dekki/api/identity_auth.dart';
import 'package:dekki/features/account/account_auth.dart';
import 'package:dekki/features/account/auth_provider_client.dart';
import 'package:dekki/features/local/pairing/secure_credential_store.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';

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

final class FakeCredentialSource implements ProviderCredentialSource {
  FakeCredentialSource(this.result);

  final Future<ProviderCredential> Function() result;

  @override
  Future<ProviderCredential> credentialFor(AccountProvider provider) =>
      result();
}

void main() {
  late MemoryStore store;
  late List<http.Request> requests;

  IdentityToolkitAccountAuthClient buildClient(
    http.Client httpClient, {
    ProviderCredentialSource? source,
  }) {
    final guestAuth = IdentityPlatformAuth(
      apiKey: 'api-key',
      store: store,
      httpClient: httpClient,
    );
    return IdentityToolkitAccountAuthClient(
      apiKey: 'api-key',
      guestAuth: guestAuth,
      credentialSource:
          source ??
          FakeCredentialSource(
            () async => const ProviderCredential(idToken: 'provider-token'),
          ),
      requestUri: Uri.parse('https://play.staging.dekki.games'),
      store: store,
      httpClient: httpClient,
    );
  }

  Future<void> seedGuest(http.Client httpClient) async {
    final guestAuth = IdentityPlatformAuth(
      apiKey: 'api-key',
      store: store,
      httpClient: httpClient,
    );
    await guestAuth.adoptCredential(
      idToken: 'guest-id-token',
      refreshToken: 'guest-refresh',
      expiresInSeconds: 3600,
    );
  }

  setUp(() {
    store = MemoryStore();
    requests = [];
  });

  test('links provider to guest in place and adopts the credential', () async {
    final httpClient = MockClient((request) async {
      requests.add(request);
      return http.Response(
        jsonEncode({
          'idToken': 'signed-in-id-token',
          'refreshToken': 'signed-in-refresh',
          'localId': 'guest-uid',
          'expiresIn': '3600',
          'email': 'player@example.com',
          'displayName': 'Priya',
        }),
        200,
      );
    });
    addTearDown(httpClient.close);
    await seedGuest(httpClient);
    final client = buildClient(httpClient);

    final outcome = await client.signInOrUpgrade(AccountProvider.google);

    expect(outcome, isA<SignInCompleted>());
    final session = (outcome as SignInCompleted).session;
    expect(session.isGuest, isFalse);
    expect(session.provider, AccountProvider.google);
    expect(session.statusLabel, 'Priya · Google');
    // The guest token was attached so Identity Platform links in
    // place (same UID, tables kept).
    final body = jsonDecode(requests.single.body) as Map<String, Object?>;
    expect(body['idToken'], 'guest-id-token');
    expect(body['requestUri'], 'https://play.staging.dekki.games');
    expect(body['postBody'], contains('providerId=google.com'));
    // The shared credential store now carries the signed-in tokens.
    expect(store.values['dekki.identity.idToken'], 'signed-in-id-token');
    expect(store.values['dekki.identity.refreshToken'], 'signed-in-refresh');
    expect(store.values['dekki.account.provider'], 'google');
  });

  test('cancellation returns cancelled and touches nothing', () async {
    final httpClient = MockClient((request) async {
      requests.add(request);
      return http.Response('{}', 200);
    });
    addTearDown(httpClient.close);
    await seedGuest(httpClient);
    final client = buildClient(
      httpClient,
      source: FakeCredentialSource(
        () async => throw const ProviderSignInCancelled(),
      ),
    );

    final outcome = await client.signInOrUpgrade(AccountProvider.apple);

    expect(outcome, isA<SignInCancelled>());
    expect(requests, isEmpty);
    expect(store.values['dekki.identity.idToken'], 'guest-id-token');
    expect(client.currentSession.isGuest, isTrue);
  });

  test('unconfigured provider fails clearly, guest intact', () async {
    final httpClient = MockClient((request) async {
      requests.add(request);
      return http.Response('{}', 200);
    });
    addTearDown(httpClient.close);
    await seedGuest(httpClient);
    final client = buildClient(
      httpClient,
      source: const UnavailableProviderCredentialSource(),
    );

    final outcome = await client.signInOrUpgrade(AccountProvider.google);

    expect(outcome, isA<SignInFailed>());
    expect(
      (outcome as SignInFailed).message,
      'Google sign-in is not available yet.',
    );
    expect(requests, isEmpty);
    expect(store.values['dekki.identity.idToken'], 'guest-id-token');
  });

  test('existing account routes to link flow without adopting early', () async {
    var calls = 0;
    final httpClient = MockClient((request) async {
      requests.add(request);
      calls++;
      if (calls == 1) {
        return http.Response(
          jsonEncode({
            'error': {'message': 'FEDERATED_USER_ID_ALREADY_LINKED'},
          }),
          400,
        );
      }
      return http.Response(
        jsonEncode({
          'idToken': 'target-id-token',
          'refreshToken': 'target-refresh',
          'localId': 'existing-uid',
          'expiresIn': '3600',
          'email': 'player@example.com',
        }),
        200,
      );
    });
    addTearDown(httpClient.close);
    await seedGuest(httpClient);
    final client = buildClient(httpClient);

    final outcome = await client.signInOrUpgrade(AccountProvider.google);

    expect(outcome, isA<SignInExistingAccount>());
    final existing = outcome as SignInExistingAccount;
    expect(existing.targetAccountId, 'existing-uid');
    expect(existing.targetIdentityToken, 'target-id-token');
    // Second call proves control of the target: no guest token.
    final secondBody = jsonDecode(requests[1].body) as Map<String, Object?>;
    expect(secondBody.containsKey('idToken'), isFalse);
    // Guest credential still stored until the link completes.
    expect(store.values['dekki.identity.idToken'], 'guest-id-token');

    await client.completeAccountLink(existing.targetSession);
    expect(store.values['dekki.identity.idToken'], 'target-id-token');
    expect(client.currentSession.isGuest, isFalse);
  });

  test('provider failure keeps the guest session', () async {
    final httpClient = MockClient((request) async {
      requests.add(request);
      return http.Response(
        jsonEncode({
          'error': {'message': 'INVALID_IDP_RESPONSE'},
        }),
        400,
      );
    });
    addTearDown(httpClient.close);
    await seedGuest(httpClient);
    final client = buildClient(httpClient);

    final outcome = await client.signInOrUpgrade(AccountProvider.google);

    expect(outcome, isA<SignInFailed>());
    expect(store.values['dekki.identity.idToken'], 'guest-id-token');
    expect(client.currentSession.isGuest, isTrue);
  });

  test('sign out clears credential and session metadata', () async {
    final httpClient = MockClient(
      (request) async => http.Response(
        jsonEncode({
          'idToken': 'signed-in-id-token',
          'refreshToken': 'signed-in-refresh',
          'localId': 'guest-uid',
          'expiresIn': '3600',
          'email': 'player@example.com',
        }),
        200,
      ),
    );
    addTearDown(httpClient.close);
    await seedGuest(httpClient);
    final client = buildClient(httpClient);
    await client.signInOrUpgrade(AccountProvider.google);
    expect(client.currentSession.isGuest, isFalse);

    await client.signOut();

    expect(client.currentSession.isGuest, isTrue);
    expect(store.values.containsKey('dekki.identity.idToken'), isFalse);
    expect(store.values.containsKey('dekki.account.provider'), isFalse);
  });

  test('restore reloads signed-in metadata', () async {
    store.values['dekki.identity.idToken'] = 'signed-in-id-token';
    store.values['dekki.identity.refreshToken'] = 'signed-in-refresh';
    store.values['dekki.identity.expiresAtMs'] = '9999999999999';
    store.values['dekki.account.provider'] = 'apple';
    store.values['dekki.account.email'] = 'player@example.com';
    final httpClient = MockClient((request) async => http.Response('{}', 200));
    addTearDown(httpClient.close);
    final client = buildClient(httpClient);

    await client.restore();

    expect(client.currentSession.isGuest, isFalse);
    expect(client.currentSession.provider, AccountProvider.apple);
    expect(client.currentSession.email, 'player@example.com');
  });

  test('unavailable guest token aborts instead of orphaning tables', () async {
    // Stored guest credential is expired and refresh fails
    // transiently (500): token() answers null and keeps the guest.
    store.values['dekki.identity.idToken'] = 'expired-guest-token';
    store.values['dekki.identity.refreshToken'] = 'guest-refresh';
    store.values['dekki.identity.expiresAtMs'] = '0';
    final httpClient = MockClient((request) async {
      requests.add(request);
      return http.Response('{}', 500);
    });
    addTearDown(httpClient.close);
    final client = buildClient(httpClient);

    final outcome = await client.signInOrUpgrade(AccountProvider.google);

    expect(outcome, isA<SignInFailed>());
    // Only the refresh attempt happened; no signInWithIdp call.
    expect(requests, hasLength(1));
    expect(requests.single.url.host, 'securetoken.googleapis.com');
    expect(store.values['dekki.identity.idToken'], 'expired-guest-token');
    expect(client.currentSession.isGuest, isTrue);
  });

  test('throwing guest token lookup fails cleanly', () async {
    store.values['dekki.identity.idToken'] = 'expired-guest-token';
    store.values['dekki.identity.refreshToken'] = 'guest-refresh';
    store.values['dekki.identity.expiresAtMs'] = '0';
    final httpClient = MockClient((request) async {
      requests.add(request);
      throw http.ClientException('offline');
    });
    addTearDown(httpClient.close);
    final client = buildClient(httpClient);

    final outcome = await client.signInOrUpgrade(AccountProvider.google);

    expect(outcome, isA<SignInFailed>());
    expect(store.values['dekki.identity.idToken'], 'expired-guest-token');
  });

  test('restore ignores metadata with no stored credential', () async {
    store.values['dekki.account.provider'] = 'google';
    store.values['dekki.account.email'] = 'player@example.com';
    final httpClient = MockClient((request) async => http.Response('{}', 200));
    addTearDown(httpClient.close);
    final client = buildClient(httpClient);

    await client.restore();

    expect(client.currentSession.isGuest, isTrue);
  });
}
