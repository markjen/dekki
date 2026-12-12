/// Real [AccountAuthClient] over Identity Platform (#69).
///
/// Guest sign-in already uses the public Identity Toolkit REST flow
/// (`api/identity_auth.dart`, #73) rather than the Firebase SDK, so
/// the credential lives in one secure store and one token provider
/// serves every table-service call. Provider sign-in follows the
/// same shape: a platform [ProviderCredentialSource] obtains the
/// provider's ID token (Google Identity Services / native Google
/// sign-in, Sign in with Apple), and this client exchanges it at
/// `accounts:signInWithIdp`:
///
/// - With the guest's ID token attached, Identity Platform links the
///   provider credential to the guest in place — same UID, so the
///   guest's tables, seats and stacks carry over with no linking
///   flow (docs/api/authentication.md).
/// - When the credential already belongs to a different account the
///   link is refused (`FEDERATED_USER_ID_ALREADY_LINKED` /
///   `EMAIL_EXISTS`); the client then signs in *without* the guest
///   token only to prove control of the target account and hands the
///   target token to the #66 `AccountLinkService` flow. The guest
///   credential stays stored until the link completes, so cancelling
///   or failing mid-flow never strands the player.
/// - Cancellation at the provider prompt returns [SignInCancelled]
///   and touches nothing.
///
/// Until a provider is configured (OAuth client / Apple service ID
/// from the #69 checklist, plus the platform credential source), the
/// source answers unavailable and sign-in fails with a clear message
/// — guest play is never affected. Tokens are never logged.
library;

import 'dart:async';
import 'dart:convert';

import 'package:http/http.dart' as http;

import '../../api/identity_auth.dart';
import '../local/pairing/secure_credential_store.dart';
import 'account_auth.dart';

/// Identity Toolkit endpoint for federated sign-in / linking.
const _signInWithIdpUrl =
    'https://identitytoolkit.googleapis.com/v1/accounts:signInWithIdp';

/// Secure-storage keys for the signed-in session's display metadata.
/// The tokens themselves live in [IdentityPlatformAuth]'s store.
const _providerKey = 'dekki.account.provider';
const _emailKey = 'dekki.account.email';
const _displayNameKey = 'dekki.account.displayName';

/// A provider credential ready for `accounts:signInWithIdp`.
final class ProviderCredential {
  const ProviderCredential({required this.idToken, this.nonce});

  /// The provider-issued ID token (Google / Apple).
  final String idToken;

  /// Raw nonce for Apple credentials minted with a hashed nonce.
  final String? nonce;
}

/// The user dismissed the provider prompt.
final class ProviderSignInCancelled implements Exception {
  const ProviderSignInCancelled();
}

/// The provider is not configured on this build/platform yet.
final class ProviderSignInUnavailable implements Exception {
  const ProviderSignInUnavailable(this.message);

  final String message;
}

/// The provider flow failed (not cancellation, not missing
/// configuration). The guest session is untouched.
final class ProviderSignInFailed implements Exception {
  const ProviderSignInFailed(this.message);

  final String message;
}

/// Obtains a [ProviderCredential] from the platform provider UI.
///
/// Implementations land with the platform configuration (#69): web
/// Google Identity Services, native Google sign-in, Sign in with
/// Apple. Throws [ProviderSignInCancelled] when the user backs out
/// and [ProviderSignInUnavailable] when the provider is not
/// configured.
abstract interface class ProviderCredentialSource {
  Future<ProviderCredential> credentialFor(AccountProvider provider);
}

/// A source for builds with no provider configured yet: sign-in
/// explains itself instead of failing obscurely, guest play intact.
final class UnavailableProviderCredentialSource
    implements ProviderCredentialSource {
  const UnavailableProviderCredentialSource();

  @override
  Future<ProviderCredential> credentialFor(AccountProvider provider) async {
    throw ProviderSignInUnavailable(
      '${provider.label} sign-in is not available yet.',
    );
  }
}

/// [AccountAuthClient] backed by Identity Toolkit `signInWithIdp`.
final class IdentityToolkitAccountAuthClient implements AccountAuthClient {
  IdentityToolkitAccountAuthClient({
    required this.apiKey,
    required this.guestAuth,
    required this.credentialSource,
    required this.requestUri,
    SecureValueStore? store,
    http.Client? httpClient,
    AccountSession initialSession = const AccountSession.guest(),
  }) : _store = store ?? const FlutterSecureValueStore(),
       _client = httpClient ?? http.Client(),
       _session = initialSession;

  /// Identity Platform web API key (public client key), or null when
  /// the build defined none — sign-in is then unavailable.
  final String? apiKey;

  /// The shared guest credential/token provider. Adopting the
  /// signed-in credential here is what keeps the same table session
  /// working after sign-in.
  final IdentityPlatformAuth guestAuth;

  final ProviderCredentialSource credentialSource;

  /// Origin Identity Platform validates against authorized domains
  /// (the flavor's play host, #69).
  final Uri requestUri;

  final SecureValueStore _store;
  final http.Client _client;
  AccountSession _session;

  /// Target credential held between an existing-account result and
  /// [completeAccountLink]; never stored until the link completes.
  ({String idToken, String refreshToken, int expiresInSeconds})? _pendingTarget;

  @override
  AccountSession get currentSession => _session;

  /// Restores the signed-in session's display metadata from secure
  /// storage (the credential itself is restored by [guestAuth]).
  /// Call once at startup before building the account controller.
  Future<void> restore() async {
    final providerName = await _store.read(_providerKey);
    final provider = AccountProvider.values
        .where((value) => value.name == providerName)
        .firstOrNull;
    if (provider == null) return;
    // Metadata without a stored credential is stale (e.g. guest data
    // was cleared); do not present a signed-in session for it.
    if (!await guestAuth.hasStoredCredential()) return;
    _session = AccountSession.signedIn(
      provider: provider,
      email: await _store.read(_emailKey),
      displayName: await _store.read(_displayNameKey),
    );
  }

  @override
  Future<SignInOutcome> signInOrUpgrade(AccountProvider provider) async {
    // A fresh attempt supersedes any target credential held from an
    // abandoned link flow; never retain it across attempts.
    _pendingTarget = null;
    final apiKey = this.apiKey;
    if (apiKey == null || apiKey.isEmpty) {
      return const SignInFailed('Sign-in is not available yet.');
    }
    final ProviderCredential credential;
    try {
      credential = await credentialSource.credentialFor(provider);
    } on ProviderSignInCancelled {
      return const SignInCancelled();
    } on ProviderSignInUnavailable catch (error) {
      return SignInFailed(error.message);
    } on ProviderSignInFailed catch (error) {
      return SignInFailed(error.message);
    }

    // Attach the guest token so the provider credential links to the
    // guest in place (same UID) when it is not already taken. If the
    // guest token is unavailable (transient refresh failure), abort:
    // signing in without it would create/enter the provider account
    // standalone and adopting it would orphan the guest's tables.
    final String? guestToken;
    try {
      guestToken = await guestAuth.token(refresh: false);
    } on Object {
      return const SignInFailed('Couldn’t sign in. Please try again.');
    }
    if (guestToken == null || guestToken.isEmpty) {
      return const SignInFailed('Couldn’t sign in. Please try again.');
    }
    final linked = await _signInWithIdp(
      apiKey,
      provider,
      credential,
      guestIdToken: guestToken,
    );
    switch (linked) {
      case _IdpSuccess(:final body):
        return _adopt(provider, body);
      case _IdpFailure(:final code)
          when code == 'FEDERATED_USER_ID_ALREADY_LINKED' ||
              code == 'EMAIL_EXISTS':
        // The credential belongs to an existing account. Prove
        // control of it (without adopting it) for the #66 flow; the
        // guest credential stays in place until the link completes.
        final target = await _signInWithIdp(apiKey, provider, credential);
        return switch (target) {
          _IdpSuccess(:final body) => _existingAccount(provider, body),
          _IdpFailure() => const SignInFailed(
            'Couldn’t sign in. Please try again.',
          ),
        };
      case _IdpFailure():
        return const SignInFailed('Couldn’t sign in. Please try again.');
    }
  }

  @override
  Future<void> completeAccountLink(AccountSession targetSession) async {
    final pending = _pendingTarget;
    _pendingTarget = null;
    // Without the held target credential there is nothing to adopt;
    // do not claim a signed-in session over the guest credential.
    if (pending == null) return;
    await guestAuth.adoptCredential(
      idToken: pending.idToken,
      refreshToken: pending.refreshToken,
      expiresInSeconds: pending.expiresInSeconds,
    );
    _session = targetSession;
    await _saveSessionMetadata(targetSession);
  }

  @override
  Future<void> signOut() async {
    _pendingTarget = null;
    _session = const AccountSession.guest();
    await guestAuth.clearCredential();
    await _store.delete(_providerKey);
    await _store.delete(_emailKey);
    await _store.delete(_displayNameKey);
  }

  Future<SignInOutcome> _adopt(
    AccountProvider provider,
    Map<String, Object?> body,
  ) async {
    final credential = _credentialFrom(body);
    if (credential == null) {
      return const SignInFailed('Couldn’t sign in. Please try again.');
    }
    await guestAuth.adoptCredential(
      idToken: credential.idToken,
      refreshToken: credential.refreshToken,
      expiresInSeconds: credential.expiresInSeconds,
    );
    _session = _sessionFrom(provider, body);
    await _saveSessionMetadata(_session);
    return SignInCompleted(_session);
  }

  SignInOutcome _existingAccount(
    AccountProvider provider,
    Map<String, Object?> body,
  ) {
    final credential = _credentialFrom(body);
    final localId = body['localId'];
    if (credential == null || localId is! String || localId.isEmpty) {
      return const SignInFailed('Couldn’t sign in. Please try again.');
    }
    _pendingTarget = credential;
    return SignInExistingAccount(
      targetAccountId: localId,
      targetIdentityToken: credential.idToken,
      targetSession: _sessionFrom(provider, body),
    );
  }

  AccountSession _sessionFrom(
    AccountProvider provider,
    Map<String, Object?> body,
  ) => AccountSession.signedIn(
    provider: provider,
    email: body['email'] is String ? body['email'] as String : null,
    displayName: body['displayName'] is String
        ? body['displayName'] as String
        : null,
  );

  Future<void> _saveSessionMetadata(AccountSession session) async {
    final provider = session.provider;
    if (provider == null) return;
    // Metadata without a stored credential is stale (e.g. guest data
    // was cleared); do not present a signed-in session for it.
    if (!await guestAuth.hasStoredCredential()) return;
    await _store.write(_providerKey, provider.name);
    // Delete rather than keep a previous account's metadata when the
    // new session has none.
    if (session.email != null) {
      await _store.write(_emailKey, session.email!);
    } else {
      await _store.delete(_emailKey);
    }
    if (session.displayName != null) {
      await _store.write(_displayNameKey, session.displayName!);
    } else {
      await _store.delete(_displayNameKey);
    }
  }

  Future<_IdpResult> _signInWithIdp(
    String apiKey,
    AccountProvider provider,
    ProviderCredential credential, {
    String? guestIdToken,
  }) async {
    final providerId = switch (provider) {
      AccountProvider.google => 'google.com',
      AccountProvider.apple => 'apple.com',
    };
    final postBody = StringBuffer(
      'id_token=${Uri.encodeQueryComponent(credential.idToken)}'
      '&providerId=$providerId',
    );
    if (credential.nonce != null) {
      postBody.write('&nonce=${Uri.encodeQueryComponent(credential.nonce!)}');
    }
    final http.Response response;
    try {
      response = await _client.post(
        Uri.parse('$_signInWithIdpUrl?key=${Uri.encodeQueryComponent(apiKey)}'),
        headers: {'Content-Type': 'application/json'},
        body: jsonEncode({
          'requestUri': requestUri.toString(),
          'postBody': postBody.toString(),
          'returnSecureToken': true,
          'returnIdpCredential': false,
          if (guestIdToken != null && guestIdToken.isNotEmpty)
            'idToken': guestIdToken,
        }),
      );
    } on Object {
      return const _IdpFailure('NETWORK');
    }
    final Object? decoded;
    try {
      decoded = jsonDecode(utf8.decode(response.bodyBytes));
    } on FormatException {
      return const _IdpFailure('MALFORMED');
    }
    if (decoded is! Map<String, Object?>) {
      return const _IdpFailure('MALFORMED');
    }
    if (response.statusCode == 200) return _IdpSuccess(decoded);
    final error = decoded['error'];
    final message = error is Map<String, Object?> ? error['message'] : null;
    final code = message is String ? message.split(' : ').first.trim() : '';
    return _IdpFailure(code);
  }

  static ({String idToken, String refreshToken, int expiresInSeconds})?
  _credentialFrom(Map<String, Object?> body) {
    final idToken = body['idToken'];
    final refreshToken = body['refreshToken'];
    final expiresIn = body['expiresIn'];
    if (idToken is! String ||
        idToken.isEmpty ||
        refreshToken is! String ||
        refreshToken.isEmpty ||
        expiresIn is! String) {
      return null;
    }
    final expiresInSeconds = int.tryParse(expiresIn);
    if (expiresInSeconds == null) return null;
    return (
      idToken: idToken,
      refreshToken: refreshToken,
      expiresInSeconds: expiresInSeconds,
    );
  }
}

sealed class _IdpResult {
  const _IdpResult();
}

final class _IdpSuccess extends _IdpResult {
  const _IdpSuccess(this.body);

  final Map<String, Object?> body;
}

final class _IdpFailure extends _IdpResult {
  const _IdpFailure(this.code);

  /// Identity Toolkit error code (`FEDERATED_USER_ID_ALREADY_LINKED`,
  /// `EMAIL_EXISTS`, …), never shown to the player as-is.
  final String code;
}
