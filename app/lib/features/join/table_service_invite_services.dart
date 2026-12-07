/// The real table-service client behind create, resolve and join (#73).
///
/// Implements the [InviteServices] the create/share/join screens already
/// use, backed by the Connect transport in `api/transport/invite_client`
/// and the anonymous Identity Platform sign-in in `api/identity_auth`.
/// The dev flavor keeps [FakeInviteServices]; staging and prod use this.
///
/// A display name the player leaves blank is sent as `Guest`: the
/// create/join screens present the name as optional, but the service
/// rejects an empty display name (#71), so the client supplies the
/// default instead of failing an explicitly optional field.
///
/// Nearby tables are not served here: the create page intercepts the
/// Nearby mode before calling, and the local host lands with #31. A
/// direct call with [TableMode.nearby] answers `unavailable` rather
/// than pretending to pair.
library;

import 'package:http/http.dart' as http;

import '../../api/gen/dekki/card/v1/common.pb.dart';
import '../../api/gen/dekki/card/v1/table.pb.dart';
import '../../api/identity_auth.dart';
import '../../api/table_read_sync.dart';
import '../../api/transport/invite_client.dart' as transport;
import '../../app_config.dart';
import 'invite_resolution.dart';

/// Display name sent when the player leaves the name blank.
const defaultGuestDisplayName = 'Guest';

/// [InviteServices] backed by the live table service.
final class TableServiceInviteServices extends InviteServices {
  TableServiceInviteServices({
    required this.apiBaseUrl,
    required this.tokens,
    http.Client? httpClient,
  }) : _client = httpClient ?? http.Client();

  /// Build the services for an app flavor: the flavor's API base and
  /// its Identity Platform web API key (a build-time define; null in
  /// dev, where the fake is used instead).
  factory TableServiceInviteServices.forConfig(AppConfig config) =>
      TableServiceInviteServices(
        apiBaseUrl: config.apiBaseUrl,
        tokens: IdentityPlatformAuth(apiKey: config.identityApiKey),
      );

  final Uri apiBaseUrl;
  final TableTokenProvider tokens;
  final http.Client _client;

  /// Delay before the single retry of a missing token (#579): long
  /// enough for a momentary network blip to clear, short enough to
  /// stay invisible on the failure path.
  static const _tokenRetryDelay = Duration(milliseconds: 500);

  /// Run [attempt] with a bearer token, refreshing once and retrying
  /// when the service answers `unauthenticated`. A missing token (no
  /// Identity Platform key configured, or sign-in failed) answers
  /// `unavailable` without a network call — but only after one retry
  /// of the token fetch: a transient sign-in/refresh failure (a blip
  /// to Identity Platform) must not fail the whole call before the
  /// service is ever tried (#579).
  Future<T> _call<T>(Future<T> Function(String? token) attempt) async {
    var token = await tokens.token(refresh: false);
    if (token == null) {
      await Future<void>.delayed(_tokenRetryDelay);
      token = await tokens.token(refresh: false);
    }
    if (token == null) {
      throw const InviteException(InviteFailure.unavailable);
    }
    try {
      return await attempt(token);
    } on transport.InviteConnectError catch (error) {
      if (error.code != 'unauthenticated') rethrow;
      final refreshed = await tokens.token(refresh: true);
      if (refreshed == null) {
        throw const InviteException(InviteFailure.unavailable);
      }
      return attempt(refreshed);
    }
  }

  /// Map a transport failure to the invite outcome the screens show.
  /// Keys on the server's `ErrorInfo` reason, not on the message:
  /// `failed_precondition` / `INVITE_INACTIVE` means the code is not
  /// the session's active code, `resource_exhausted` / `RATE_LIMITED`
  /// means the guess lockout fired. Anything else — including a network
  /// failure — is `unavailable`.
  static InviteFailure _failureFromError(Object error) {
    if (error is transport.InviteConnectError) {
      final reason = error.errorInfo?.reason;
      if (reason == ErrorReason.ERROR_REASON_INVITE_INACTIVE ||
          (reason == null && error.code == 'failed_precondition')) {
        return InviteFailure.inactive;
      }
      if (reason == ErrorReason.ERROR_REASON_RATE_LIMITED ||
          (reason == null && error.code == 'resource_exhausted')) {
        return InviteFailure.rateLimited;
      }
    }
    return InviteFailure.unavailable;
  }

  @override
  Future<InviteResolution> resolveInvite(String canonicalCode) async {
    try {
      final response = await _call(
        (token) => transport.resolveInvite(
          _client,
          apiBaseUrl,
          request: ResolveInviteRequest(joinCode: canonicalCode),
          token: token,
        ),
      );
      return InviteResolved(
        TablePreview(code: canonicalCode, title: response.title),
      );
    } on InviteException {
      // A missing token answers unavailable without a network call.
      return const InviteNotResolved(InviteFailure.unavailable);
    } on Object catch (error) {
      return InviteNotResolved(_failureFromError(error));
    }
  }

  @override
  Future<CreatedTable> createTable({
    required String title,
    required TableMode mode,
    required String displayName,
    String? requestId,
  }) async {
    if (mode == TableMode.nearby) {
      throw const InviteException(InviteFailure.unavailable);
    }
    try {
      // Minted once per user action, outside [_call], so the retry
      // after `unauthenticated` replays the original receipt with the
      // same ID instead of creating a second table. A caller that
      // already minted one for this attempt (a screen-level retry)
      // passes it in, so the retry replays instead of minting fresh.
      final id = requestId ?? transport.newInviteRequestId();
      final response = await _call(
        (token) => transport.createSession(
          _client,
          apiBaseUrl,
          request: CreateSessionRequest(
            requestId: id,
            title: title,
            displayName: displayName.trim().isEmpty
                ? defaultGuestDisplayName
                : displayName,
          ),
          token: token,
        ),
      );
      if (!response.hasSession() ||
          response.session.sessionId.isEmpty ||
          response.joinCode.isEmpty) {
        throw const InviteException(InviteFailure.unavailable);
      }
      return CreatedTable(
        sessionId: response.session.sessionId,
        title: response.session.title,
        joinCode: response.joinCode,
        mode: mode,
      );
    } on InviteException {
      rethrow;
    } on Object catch (error) {
      throw InviteException(_failureFromError(error));
    }
  }

  @override
  Future<JoinedTable> joinTable({
    required String canonicalCode,
    required String displayName,
    String? requestId,
  }) async {
    try {
      // Minted once per user action, outside [_call], so the retry
      // after `unauthenticated` replays the original receipt with the
      // same ID instead of joining a second time. A caller that
      // already minted one for this attempt (a screen-level retry)
      // passes it in, so the retry replays instead of minting fresh.
      final id = requestId ?? transport.newInviteRequestId();
      final response = await _call(
        (token) => transport.joinSession(
          _client,
          apiBaseUrl,
          request: JoinSessionRequest(
            requestId: id,
            joinCode: canonicalCode,
            displayName: displayName.trim().isEmpty
                ? defaultGuestDisplayName
                : displayName,
          ),
          token: token,
        ),
      );
      if (!response.hasSession() || response.session.sessionId.isEmpty) {
        throw const InviteException(InviteFailure.unavailable);
      }
      return JoinedTable(
        sessionId: response.session.sessionId,
        title: response.session.title,
      );
    } on InviteException {
      rethrow;
    } on Object catch (error) {
      throw InviteException(_failureFromError(error));
    }
  }
}
