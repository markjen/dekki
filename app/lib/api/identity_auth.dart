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
/// a new one; only a refresh the Secure Token endpoint rejects with a
/// 400 (revoked, the user deleted, or any other deterministic refusal
/// of this credential) signs up a fresh guest (which is a new
/// principal — see docs/api/authentication.md). A transient refresh
/// failure (5xx, 429, network) keeps the stored credential at first,
/// so the next call retries the refresh instead of silently replacing
/// the guest and losing its tables. But a stored credential whose
/// refresh keeps failing must not answer "unavailable" forever
/// (#1750): after [_refreshFailureHealThreshold] consecutive refresh
/// failures in this session the provider falls back to a fresh
/// anonymous sign-up, exactly like a rejected refresh token. The
/// stored credential is only replaced once that sign-up succeeds, so
/// a failed recovery never discards the guest either.
/// Secure-storage failures are best-effort throughout: a store that
/// throws (web decryption, quota, private mode) must not brick token
/// acquisition (#737).
///
/// Every failure records [IdentityPlatformAuth.lastFailure] — which
/// step failed (token refresh vs anonymous sign-up vs missing
/// configuration), with the HTTP status or error type — and logs one
/// scrubbed line, so a create-table failure that never reaches the
/// API is diagnosable from the UI error code and the console (#1750).
/// The provider never logs tokens or the API key. A failure to
/// produce a token answers `null` (or rethrows a thrown network
/// error); callers map that to "unavailable" rather than retrying
/// sign-in in a loop.
library;

import 'dart:async';
import 'dart:convert';

import 'package:flutter/foundation.dart';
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

/// Consecutive stored-credential refresh failures after which token
/// acquisition self-heals via a fresh anonymous sign-up (#1750).
/// One user action already retries the token fetch once, so three
/// failures span at least two attempts: a momentary blip keeps the
/// guest (and its tables), a credential that can never refresh does
/// not brick the client.
const _refreshFailureHealThreshold = 3;

/// Which step of guest token acquisition failed (#1750), so callers
/// can surface a distinguishable diagnostic code instead of one
/// generic "unavailable" for every cause.
enum GuestTokenFailureStep {
  /// No Identity Platform API key was configured in this build.
  missingApiKey('guest-config'),

  /// Refreshing the stored guest credential failed.
  tokenRefresh('token-refresh'),

  /// Anonymous sign-up of a fresh guest failed.
  anonymousSignUp('anonymous-sign-up');

  const GuestTokenFailureStep(this.code);

  /// Stable diagnostic code for UI messages, logs and crash context.
  final String code;
}

/// The most recent guest token failure: the failing [step], plus the
/// HTTP [statusCode] when the endpoint answered or the [errorType]
/// (a type name only, never a message that could carry a credential)
/// when the call threw or answered a malformed body.
final class GuestTokenFailure {
  const GuestTokenFailure({
    required this.step,
    this.statusCode,
    this.errorType,
  });

  final GuestTokenFailureStep step;
  final int? statusCode;
  final String? errorType;

  /// Stable diagnostic code; see [GuestTokenFailureStep.code].
  String get code => step.code;

  @override
  String toString() =>
      'GuestTokenFailure(step: ${step.code}'
      '${statusCode == null ? '' : ', status: $statusCode'}'
      '${errorType == null ? '' : ', error: $errorType'})';
}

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
    this.timeout = const Duration(seconds: 15),
    void Function(String message)? log,
  }) : _store = store ?? const FlutterSecureValueStore(),
       _client = httpClient ?? http.Client(),
       _log = log ?? debugPrint;

  /// Identity Platform web API key: the public client key that only
  /// identifies the Firebase project. Null when the build defined none.
  final String? apiKey;
  final SecureValueStore _store;
  final http.Client _client;

  /// Receives one scrubbed line per token failure (step, status or
  /// error type — never a token or the API key). Defaults to
  /// [debugPrint], which reaches the browser console on web.
  final void Function(String message) _log;

  GuestTokenFailure? _lastFailure;

  /// Why the most recent [token] call failed to produce a token, or
  /// null when the last call succeeded (or none ran yet). Callers
  /// read this to surface the failing step (#1750).
  GuestTokenFailure? get lastFailure => _lastFailure;

  /// Refresh failures in a row for the stored credential, in this
  /// session; reset by any successful token acquisition. Reaching
  /// [_refreshFailureHealThreshold] triggers the fresh sign-up
  /// fallback (#1750).
  int _consecutiveRefreshFailures = 0;

  /// Bound on sign-up and refresh HTTP calls so a stalled mobile
  /// connection surfaces a [TimeoutException] instead of hanging.
  final Duration timeout;

  /// In-memory credential fallback used only when secure storage fails
  /// to read or write (e.g. broken web crypto / private mode, #737), so
  /// a tab keeps one guest principal across CreateSession → GetSession
  /// instead of minting a fresh guest on every call. Never overrides a
  /// working store that was cleared externally (e.g. Clear guest data).
  _GuestCredential? _cached;
  bool _storeWriteFailed = false;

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

  /// Adopts a credential minted outside anonymous sign-up — the
  /// Google/Apple sign-in flow (#69) links a provider credential to
  /// the guest (same UID) or, after the #66 account-link flow,
  /// switches to the existing account's credential. Either way the
  /// adopted tokens replace the stored guest credential so every
  /// table-service call carries the signed-in principal.
  Future<void> adoptCredential({
    required String idToken,
    required String refreshToken,
    required int expiresInSeconds,
  }) => _saveStored((
    idToken: idToken,
    refreshToken: refreshToken,
    expiresAtMs:
        DateTime.now().millisecondsSinceEpoch + expiresInSeconds * 1000,
  ));

  /// Whether a credential is stored, without minting or refreshing
  /// one. Used to tell a restored signed-in session from stale
  /// display metadata after guest data was cleared (#69).
  Future<bool> hasStoredCredential() async => await _readStored() != null;

  /// Drops the stored credential (sign-out, #69). The next [token]
  /// call signs up a fresh guest — a new principal with no tables.
  Future<void> clearCredential() async {
    _cached = null;
    _storeWriteFailed = false;
    _consecutiveRefreshFailures = 0;
    _lastFailure = null;
    // Best-effort, matching _saveStored (#737): a store that throws
    // must not fail sign-out.
    try {
      await _store.delete(_idTokenKey);
      await _store.delete(_refreshTokenKey);
      await _store.delete(_expiresAtKey);
    } on Object {
      // Nothing else to do; the next sign-up overwrites.
    }
  }

  Future<String?> _token({required bool refresh}) async {
    final apiKey = this.apiKey;
    if (apiKey == null || apiKey.isEmpty) {
      _recordFailure(GuestTokenFailureStep.missingApiKey);
      return null;
    }
    final stored = await _readStored();
    if (!refresh && stored != null && !_expired(stored)) {
      _consecutiveRefreshFailures = 0;
      _lastFailure = null;
      return stored.idToken;
    }
    if (stored != null) {
      final ({String? idToken, bool dead, int? statusCode}) attempt;
      try {
        attempt = await _refresh(apiKey, stored.refreshToken);
      } on Object catch (error) {
        // A thrown refresh (network, timeout, malformed body) counts
        // toward self-heal like an answered failure; below the
        // threshold it rethrows, preserving the callers' retry.
        _recordFailure(GuestTokenFailureStep.tokenRefresh, error: error);
        if (_noteRefreshFailure()) return _signUp(apiKey);
        rethrow;
      }
      if (attempt.idToken != null) return attempt.idToken;
      _recordFailure(
        GuestTokenFailureStep.tokenRefresh,
        statusCode: attempt.statusCode,
      );
      // A rejected refresh token (revoked, the user was deleted, or
      // any other deterministic 400) must not keep failing forever
      // (#737): sign up fresh. The stored credential is replaced
      // only when that sign-up succeeds (its save overwrites), so a
      // failed recovery keeps the old guest for the next attempt.
      if (attempt.dead) return _signUp(apiKey);
      // A transient refresh failure (5xx, 429, a malformed body)
      // keeps the stored credential at first: answer null so callers
      // map it to unavailable, and the next call retries the
      // refresh. Repeated failures self-heal via fresh sign-up
      // (#1750) instead of answering unavailable indefinitely; the
      // old guest is still only replaced if that sign-up succeeds.
      if (_noteRefreshFailure()) return _signUp(apiKey);
      return null;
    }
    return _signUp(apiKey);
  }

  /// Count one stored-credential refresh failure; true when the
  /// count reaches the self-heal threshold (#1750).
  bool _noteRefreshFailure() =>
      ++_consecutiveRefreshFailures >= _refreshFailureHealThreshold;

  /// Record and log one token failure, scrubbed: the step, the HTTP
  /// status, or the thrown error's type name only.
  void _recordFailure(
    GuestTokenFailureStep step, {
    int? statusCode,
    Object? error,
  }) {
    final failure = GuestTokenFailure(
      step: step,
      statusCode: statusCode,
      errorType: error?.runtimeType.toString(),
    );
    _lastFailure = failure;
    _log('dekki guest token failure: $failure');
  }

  bool _expired(_GuestCredential credential) =>
      DateTime.now().millisecondsSinceEpoch + _expiryMargin.inMilliseconds >=
      credential.expiresAtMs;

  Future<_GuestCredential?> _readStored() async {
    // A store that throws (web secure storage can fail decryption,
    // quota, or private-mode checks) falls back to the in-memory
    // credential minted earlier in this tab, or null if none yet (#737).
    final String? idToken;
    final String? refreshToken;
    final String? expiresAt;
    try {
      idToken = await _store.read(_idTokenKey);
      refreshToken = await _store.read(_refreshTokenKey);
      expiresAt = await _store.read(_expiresAtKey);
    } on Object {
      return _cached;
    }
    // A failed write means durable storage does not hold the current
    // credential — it may hold a previous guest or a mixed triple
    // from a partial write — so the in-memory credential wins (#737).
    if (_storeWriteFailed && _cached != null) return _cached;
    // An empty token is a poisoned partial write, not a credential:
    // treat it as absent so sign-up overwrites it (#1750) instead of
    // handing out an empty bearer token.
    if (idToken == null ||
        idToken.isEmpty ||
        refreshToken == null ||
        refreshToken.isEmpty ||
        expiresAt == null) {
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

  /// Persist [credential], best-effort: always keep it in memory for
  /// this tab and attempt durable storage so a store that throws
  /// neither discards the minted token nor forces a fresh guest on the
  /// next call (#737).
  Future<void> _saveStored(_GuestCredential credential) async {
    _cached = credential;
    // A minted or adopted credential ends any failure streak.
    _consecutiveRefreshFailures = 0;
    _lastFailure = null;
    try {
      await _store.write(_idTokenKey, credential.idToken);
      await _store.write(_refreshTokenKey, credential.refreshToken);
      await _store.write(_expiresAtKey, credential.expiresAtMs.toString());
      _storeWriteFailed = false;
    } on Object {
      // Persistence is an optimization; the in-memory fallback keeps
      // this principal alive for the tab.
      _storeWriteFailed = true;
    }
  }

  /// Anonymous sign-up: one fresh Identity Platform user. A failure
  /// records the sign-up step (#1750); a thrown network error still
  /// propagates for the callers' retry.
  Future<String?> _signUp(String apiKey) async {
    final http.Response response;
    final Object? body;
    try {
      response = await _client
          .post(
            Uri.parse('$_signUpUrl?key=${Uri.encodeQueryComponent(apiKey)}'),
            headers: {'Content-Type': 'application/json'},
            body: jsonEncode({'returnSecureToken': true}),
          )
          .timeout(timeout);
      if (response.statusCode != 200) {
        _recordFailure(
          GuestTokenFailureStep.anonymousSignUp,
          statusCode: response.statusCode,
        );
        return null;
      }
      body = jsonDecode(utf8.decode(response.bodyBytes));
    } on Object catch (error) {
      _recordFailure(GuestTokenFailureStep.anonymousSignUp, error: error);
      rethrow;
    }
    final credential = body is Map<String, Object?>
        ? _credentialFromSignUp(body)
        : null;
    if (credential == null) {
      _recordFailure(
        GuestTokenFailureStep.anonymousSignUp,
        statusCode: response.statusCode,
      );
      return null;
    }
    await _saveStored(credential);
    return credential.idToken;
  }

  /// Outcome of a refresh attempt: the fresh ID token when it
  /// succeeded, whether the stored refresh token is dead, and the
  /// HTTP status for the diagnostic (#1750). A dead token signs up a
  /// fresh guest at once; any other failure keeps the stored
  /// credential until the self-heal threshold.
  ///
  /// The Secure Token endpoint rejects a dead token with a 400
  /// (`invalid_grant`, `INVALID_REFRESH_TOKEN`, `TOKEN_EXPIRED`,
  /// `USER_NOT_FOUND`, `USER_DISABLED`, …). Every 400 is a
  /// deterministic refusal of this credential: retrying the same
  /// refresh token can never succeed, so an unrecognized 400 is
  /// treated as dead too instead of looping "unavailable" forever
  /// (#737). Transient failures answer 5xx/429 or throw, and keep
  /// the credential at first.
  ///
  /// Mint a fresh ID token from a stored refresh token. A thrown
  /// network error propagates without clearing anything.
  Future<({String? idToken, bool dead, int? statusCode})> _refresh(
    String apiKey,
    String refreshToken,
  ) async {
    final response = await _client
        .post(
          Uri.parse('$_refreshUrl?key=${Uri.encodeQueryComponent(apiKey)}'),
          headers: {'Content-Type': 'application/x-www-form-urlencoded'},
          body:
              'grant_type=refresh_token&refresh_token=${Uri.encodeQueryComponent(refreshToken)}',
        )
        .timeout(timeout);
    if (response.statusCode != 200) {
      return (
        idToken: null,
        dead: response.statusCode == 400,
        statusCode: response.statusCode,
      );
    }
    final Object? body = jsonDecode(utf8.decode(response.bodyBytes));
    final credential = body is Map<String, Object?>
        ? _credentialFromRefresh(body)
        : null;
    if (credential == null) {
      return (idToken: null, dead: false, statusCode: response.statusCode);
    }
    await _saveStored(credential);
    return (idToken: credential.idToken, dead: false, statusCode: null);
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
