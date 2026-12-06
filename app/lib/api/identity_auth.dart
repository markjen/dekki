/// Anonymous Identity Platform sign-in for the table-service client (#73).
///
/// The table service verifies Identity Platform ID tokens (#173); guests
/// sign in anonymously, no account required. The sign-in is the public
/// Identity Toolkit flow, not a service-account key: the web API key only
/// identifies the Firebase project, and it arrives as a build-time
/// `--dart-define=DEKKI_IDENTITY_API_KEY` (see `AppConfig`).
///
/// The guest credential is kept across sessions: the ID token, refresh
/// token and expiry go into secure storage, so the same guest principal
/// keeps its tables. When the ID token is expired the refresh token mints
/// a new one; only a dead refresh token (revoked, or the user deleted)
/// signs up a fresh guest (which is a new principal — see
/// docs/api/authentication.md). A transient refresh failure keeps the
/// stored credential, so the next call retries the refresh instead of
/// silently replacing the guest and losing its tables.
///
/// The provider never logs tokens. A failure to produce a token answers
/// `null`; callers map that to "unavailable" rather than retrying
/// sign-in in a loop.
library;

import 'dart:async';
import 'dart:convert';

import 'package:http/http.dart' as http;

import '../features/local/pairing/secure_credential_store.dart';
import 'table_read_sync.dart';

/// Identity Toolkit endpoint for anonymous sign-up.
const _signUpUrl = 'https://identitytoolkit.googleapis.com/v1/accounts:signUp';

/// Secure Token endpoint for refreshing an ID token.
const _refreshUrl = 'https://securetoken.googleapis.com/v1/token';

/// Secure-storage keys for the guest credential.
const _idTokenKey = 'dekki.identity.idToken';
const _refreshTokenKey = 'dekki.identity.refreshToken';
const _expiresAtKey = 'dekki.identity.expiresAtMs';

/// Refresh this far before the token actually expires, so a token handed
/// out is still valid when the request reaches the service.
const _expiryMargin = Duration(seconds: 60);

/// A stored guest credential: the ID token, its refresh token, and the
/// ID token's expiry as milliseconds since the Unix epoch.
typedef _GuestCredential = ({
  String idToken,
  String refreshToken,
  int expiresAtMs,
});

/// Anonymous Identity Platform sign-in, as a [TableTokenProvider].
///
/// The caller owns the HTTP client when one is injected; otherwise the
/// provider creates its own client for the app's lifetime.
final class IdentityPlatformAuth implements TableTokenProvider {
  IdentityPlatformAuth({
    required this.apiKey,
    SecureValueStore? store,
    http.Client? httpClient,
  }) : _store = store ?? const FlutterSecureValueStore(),
       _client = httpClient ?? http.Client();

  /// Identity Platform web API key: the public client key that only
  /// identifies the Firebase project. Null when the build defined none.
  final String? apiKey;
  final SecureValueStore _store;
  final http.Client _client;

  /// A sign-in or refresh already in flight; concurrent callers share it
  /// instead of minting a second guest. [_inFlightRefresh] records
  /// whether the in-flight call forces a refresh: a `refresh: true` call
  /// arriving while a plain lookup is in flight chains a forced refresh
  /// after it, instead of sharing the token the server just rejected.
  Future<String?>? _inFlight;
  bool _inFlightRefresh = false;

  @override
  Future<String?> token({required bool refresh}) {
    final inFlight = _inFlight;
    if (inFlight == null) {
      return _track(_token(refresh: refresh), refresh: refresh);
    }
    if (refresh && !_inFlightRefresh) {
      return _track(_refreshAfter(inFlight), refresh: true);
    }
    return inFlight;
  }

  /// Force a refresh once [inFlight] settles, even if it failed.
  Future<String?> _refreshAfter(Future<String?> inFlight) async {
    try {
      await inFlight;
    } on Object {
      // The in-flight lookup failed; the forced refresh still runs.
    }
    return _token(refresh: true);
  }

  /// Share [started] with concurrent callers, clearing the slot when
  /// exactly this future settles, so a chained replacement is not
  /// dropped by the earlier future finishing first.
  Future<String?> _track(Future<String?> started, {required bool refresh}) {
    _inFlight = started;
    _inFlightRefresh = refresh;
    started.then<void>(
      (_) => _clearIfCurrent(started),
      onError: (_) => _clearIfCurrent(started),
    );
    return started;
  }

  void _clearIfCurrent(Future<String?> started) {
    if (identical(_inFlight, started)) {
      _inFlight = null;
      _inFlightRefresh = false;
    }
  }

  Future<String?> _token({required bool refresh}) async {
    final apiKey = this.apiKey;
    if (apiKey == null || apiKey.isEmpty) return null;
    final stored = await _readStored();
    if (!refresh && stored != null && !_expired(stored)) {
      return stored.idToken;
    }
    if (stored != null) {
      final attempt = await _refresh(apiKey, stored.refreshToken);
      if (attempt.idToken != null) return attempt.idToken;
      // A transient refresh failure (5xx, 429, a malformed body) keeps
      // the stored credential: answer null so callers map it to
      // unavailable, and the next call retries the refresh.
      if (!attempt.dead) return null;
      // A dead refresh token (revoked, or the user was deleted) must
      // not keep failing: drop the stored credential and sign up fresh.
      await _clearStored();
    }
    return _signUp(apiKey);
  }

  bool _expired(_GuestCredential credential) =>
      DateTime.now().millisecondsSinceEpoch + _expiryMargin.inMilliseconds >=
      credential.expiresAtMs;

  Future<_GuestCredential?> _readStored() async {
    final idToken = await _store.read(_idTokenKey);
    final refreshToken = await _store.read(_refreshTokenKey);
    final expiresAt = await _store.read(_expiresAtKey);
    if (idToken == null || refreshToken == null || expiresAt == null) {
      return null;
    }
    final expiresAtMs = int.tryParse(expiresAt);
    if (expiresAtMs == null) return null;
    return (
      idToken: idToken,
      refreshToken: refreshToken,
      expiresAtMs: expiresAtMs,
    );
  }

  Future<void> _saveStored(_GuestCredential credential) async {
    await _store.write(_idTokenKey, credential.idToken);
    await _store.write(_refreshTokenKey, credential.refreshToken);
    await _store.write(_expiresAtKey, credential.expiresAtMs.toString());
  }

  Future<void> _clearStored() async {
    await _store.delete(_idTokenKey);
    await _store.delete(_refreshTokenKey);
    await _store.delete(_expiresAtKey);
  }

  /// Anonymous sign-up: one fresh Identity Platform user.
  Future<String?> _signUp(String apiKey) async {
    final response = await _client.post(
      Uri.parse('$_signUpUrl?key=${Uri.encodeQueryComponent(apiKey)}'),
      headers: {'Content-Type': 'application/json'},
      body: jsonEncode({'returnSecureToken': true}),
    );
    if (response.statusCode != 200) return null;
    final Object? body = jsonDecode(utf8.decode(response.bodyBytes));
    if (body is! Map<String, Object?>) return null;
    final credential = _credentialFromSignUp(body);
    if (credential == null) return null;
    await _saveStored(credential);
    return credential.idToken;
  }

  /// Outcome of a refresh attempt: the fresh ID token when it
  /// succeeded, and whether the stored refresh token is dead. Only a
  /// dead token may drop the stored credential and sign up a fresh
  /// guest; any other failure keeps it for the next call to retry.
  ///
  /// The Secure Token endpoint reports a dead token with a 400 whose
  /// error names the reason: `invalid_grant`, or `INVALID_REFRESH_TOKEN`
  /// / `TOKEN_EXPIRED` / `USER_NOT_FOUND` / `USER_DISABLED`. The reason
  /// may arrive as `<CODE> : <detail>`; only the code before the
  /// separator is matched.
  static const _deadRefreshErrors = {
    'invalid_grant',
    'INVALID_REFRESH_TOKEN',
    'TOKEN_EXPIRED',
    'USER_NOT_FOUND',
    'USER_DISABLED',
  };

  /// Mint a fresh ID token from a stored refresh token. A thrown
  /// network error propagates without clearing anything.
  Future<({String? idToken, bool dead})> _refresh(
    String apiKey,
    String refreshToken,
  ) async {
    final response = await _client.post(
      Uri.parse('$_refreshUrl?key=${Uri.encodeQueryComponent(apiKey)}'),
      headers: {'Content-Type': 'application/x-www-form-urlencoded'},
      body:
          'grant_type=refresh_token&refresh_token=${Uri.encodeQueryComponent(refreshToken)}',
    );
    if (response.statusCode != 200) {
      return (idToken: null, dead: _isDeadRefresh(response));
    }
    final Object? body = jsonDecode(utf8.decode(response.bodyBytes));
    if (body is! Map<String, Object?>) {
      return (idToken: null, dead: false);
    }
    final credential = _credentialFromRefresh(body);
    if (credential == null) {
      return (idToken: null, dead: false);
    }
    await _saveStored(credential);
    return (idToken: credential.idToken, dead: false);
  }

  /// Whether a failed refresh means the stored token is dead. Only a
  /// 400 whose error names a dead-token reason counts (matching the code
  /// before any ` : ` detail suffix); every other failure (5xx, 429, an
  /// unrecognized 400) is transient.
  static bool _isDeadRefresh(http.Response response) {
    if (response.statusCode != 400) return false;
    try {
      final Object? body = jsonDecode(utf8.decode(response.bodyBytes));
      if (body is! Map<String, Object?>) return false;
      final error = body['error'];
      final message = error is String
          ? error
          : error is Map<String, Object?>
          ? error['message']
          : null;
      if (message is! String) return false;
      final code = message.split(' : ').first.trim();
      return _deadRefreshErrors.contains(code);
    } on FormatException {
      return false;
    }
  }

  static _GuestCredential? _credentialFromSignUp(Map<String, Object?> body) {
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
      expiresAtMs:
          DateTime.now().millisecondsSinceEpoch + expiresInSeconds * 1000,
    );
  }

  static _GuestCredential? _credentialFromRefresh(Map<String, Object?> body) {
    final idToken = body['id_token'];
    final refreshToken = body['refresh_token'];
    final expiresIn = body['expires_in'];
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
      expiresAtMs:
          DateTime.now().millisecondsSinceEpoch + expiresInSeconds * 1000,
    );
  }
}
