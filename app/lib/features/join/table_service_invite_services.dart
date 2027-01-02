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
///
/// An `unavailable` failure carries a diagnostic code naming the
/// failing step (#1750): the guest token step (`token-refresh` /
/// `anonymous-sign-up` / `guest-config`, from
/// [IdentityPlatformAuth.lastFailure]) when no token could be
/// produced, or `api-call` when the table-service call itself
/// failed. The create screen surfaces the code and the crash report
/// carries it, so a failure that never reaches the API is
/// distinguishable from one that does.
library;

import 'dart:async';

import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';

import '../../api/gen/dekki/card/v1/common.pb.dart';
import '../../api/gen/dekki/card/v1/history.pb.dart';
import '../../api/gen/dekki/card/v1/table.pb.dart';
import '../../api/identity_auth.dart';
import '../../api/table_command_sync.dart';
import '../../api/table_read_sync.dart';
import '../../api/transport/invite_client.dart' as transport;
import '../../api/transport/table_client.dart';
import '../../app_config.dart';
import '../history/history_source.dart';
import '../home/recent_tables.dart';
import '../lobby/report_name_validation.dart';
import '../table/block_member_submitter.dart';
import '../table/live_table.dart';
import '../table/report_name_submitter.dart';
import 'invite_resolution.dart';

/// Display name sent when the player leaves the name blank.
const defaultGuestDisplayName = 'Guest';

/// [InviteServices] backed by the live table service.
///
/// Also the live [RecentTablesSource] and [HistorySource] (#541):
/// Recent tables and the History tab read `ListMySessions` (and the
/// hand/chip history RPCs) from the same service instead of the empty
/// / unavailable placeholders, and [liveTable] builds the lobby/table
/// page Create and Join land on.
final class TableServiceInviteServices extends InviteServices
    implements RecentTablesSource, HistorySource {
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

  /// Live table reads/commands/history over the same client and base.
  late final ConnectTableTransport _table = ConnectTableTransport(
    apiBaseUrl: apiBaseUrl,
    client: _client,
  );

  /// [LiveTableBuilder] for Create/Join/Home: the lobby/table page
  /// over the live read+command syncs, with name reports and member
  /// blocks filed over the same service (#71).
  Widget liveTable(
    BuildContext context,
    LiveTableHandle table, {
    VoidCallback? onClosed,
  }) {
    final sync = TableReadSync(
      sessionId: table.sessionId,
      transport: _table,
      tokens: tokens,
    );
    return LiveTablePage(
      table: table,
      onClosed: onClosed,
      sync: sync,
      commands: TableCommandSync(
        reads: sync,
        transport: _table,
        tokens: tokens,
      ),
      onReportName: ReportNameSubmitter(
        client: _client,
        base: apiBaseUrl,
        tokens: tokens,
      ).call,
      onBlockPlayer: BlockMemberSubmitter(
        client: _client,
        base: apiBaseUrl,
        tokens: tokens,
      ).call,
      chipLedgerSource: (sessionId) async {
        final response = await listChipEntries(sessionId: sessionId);
        return response.entries;
      },
    );
  }

  /// Delay before the single retry of a transient failure (#579): long
  /// enough for a momentary network blip to clear, short enough to
  /// stay invisible on the failure path.
  static const _retryDelay = Duration(milliseconds: 500);

  /// Run [attempt] with a bearer token, refreshing once and retrying
  /// when the service answers `unauthenticated`.
  ///
  /// Two transient paths each get one retry before answering
  /// `unavailable` (#579): a token fetch that comes back empty *or
  /// throws* (a blip to Identity Platform), and an RPC attempt that
  /// throws a network error or answers 5xx. Retrying the RPC replays
  /// the same request — same idempotency key — so a lost response
  /// replays the original receipt instead of creating a second table
  /// (#529). A known rejection (4xx, including a name the server
  /// refuses) is never retried. The retry re-reads the token first:
  /// the first attempt may have refreshed it, and the retry must use
  /// the refreshed token instead of replaying the stale one through
  /// another 401 and refresh.
  Future<T> _call<T>(Future<T> Function(String? token) attempt) async {
    final token = await _tokenWithRetry();
    if (token == null) {
      throw InviteException(
        InviteFailure.unavailable,
        diagnosticCode: _tokenDiagnosticCode(),
      );
    }
    try {
      return await _attemptWithRefresh(attempt, token);
    } on InviteException {
      rethrow;
    } on Object catch (error) {
      if (!_isTransient(error)) rethrow;
      await Future<void>.delayed(_retryDelay);
      String? current;
      try {
        current = await tokens.token(refresh: false);
      } on Object {
        // A failed re-read keeps the original token: the retry still
        // runs, and a 401 there refreshes once as usual.
      }
      return _attemptWithRefresh(attempt, current ?? token);
    }
  }

  /// Fetch a token, retrying once after [_retryDelay] when the fetch
  /// comes back empty or throws. A second failure answers null, so the
  /// caller maps it to `unavailable` instead of retrying sign-in in a
  /// loop.
  Future<String?> _tokenWithRetry() async {
    try {
      final token = await tokens.token(refresh: false);
      if (token != null) return token;
    } on Object {
      // A thrown fetch retries once below, like an empty one.
    }
    await Future<void>.delayed(_retryDelay);
    try {
      return await tokens.token(refresh: false);
    } on Object {
      return null;
    }
  }

  /// Diagnostic code for a token that could not be produced: the
  /// guest sign-in step that failed (#1750), or `guest-token` when
  /// the provider does not report one.
  String _tokenDiagnosticCode() {
    final provider = tokens;
    if (provider is IdentityPlatformAuth) {
      return provider.lastFailure?.code ?? 'guest-token';
    }
    return 'guest-token';
  }

  /// Run [attempt] with [token], refreshing once and retrying when the
  /// service answers `unauthenticated`. A missing refreshed token
  /// answers `unavailable` without a network call.
  Future<T> _attemptWithRefresh<T>(
    Future<T> Function(String? token) attempt,
    String token,
  ) async {
    try {
      return await attempt(token);
    } on transport.InviteConnectError catch (error) {
      if (error.code != 'unauthenticated') rethrow;
      return attempt(await _refreshedToken());
    } on TableConnectError catch (error) {
      // History/recent reads share this path (#541).
      if (error.code != 'unauthenticated') rethrow;
      return attempt(await _refreshedToken());
    }
  }

  /// Force-refresh the token after `unauthenticated`. A missing or
  /// thrown refresh answers `unavailable` with the token step's
  /// diagnostic code (#1750), without a network call to the API.
  Future<String> _refreshedToken() async {
    final String? refreshed;
    try {
      refreshed = await tokens.token(refresh: true);
    } on Object {
      throw InviteException(
        InviteFailure.unavailable,
        diagnosticCode: _tokenDiagnosticCode(),
      );
    }
    if (refreshed == null) {
      throw InviteException(
        InviteFailure.unavailable,
        diagnosticCode: _tokenDiagnosticCode(),
      );
    }
    return refreshed;
  }

  /// Whether [error] is a transient failure worth one retry: a thrown
  /// network error (no HTTP response at all) or a 5xx from the service.
  /// Only [http.ClientException] and [TimeoutException] count as a
  /// thrown network error: the `http` package surfaces socket failures
  /// as [http.ClientException] on every platform, so no `dart:io`
  /// import is needed here (web has none). A decode or programming
  /// error ([FormatException], [StateError]) raised after a successful
  /// response is a final answer, not a blip, and is never retried.
  /// Anything else — a 4xx, a known rejection, an [InviteException] —
  /// is a final answer, not a blip.
  static bool _isTransient(Object error) {
    if (error is transport.InviteConnectError) {
      return error.status >= 500;
    }
    return error is http.ClientException || error is TimeoutException;
  }

  /// Map a transport failure to the invite outcome the screens show.
  /// Keys on the server's `ErrorInfo` reason, not on the message:
  /// `failed_precondition` / `INVITE_INACTIVE` means the code is not
  /// the session's active code, `resource_exhausted` / `RATE_LIMITED`
  /// means the guess lockout fired, `INVALID_NAME` means a display name
  /// or table title failed name validation — the `name_kind` /
  /// `name_reason` metadata says which name and why (#579), so the
  /// screen can show the rejection instead of a connectivity error.
  /// Anything else — including a network failure — is `unavailable`.
  static InviteException _exceptionFromError(Object error) {
    if (error is transport.InviteConnectError) {
      final info = error.errorInfo;
      if (info != null) {
        final reason = info.reason;
        if (reason == ErrorReason.ERROR_REASON_INVITE_INACTIVE ||
            (reason == ErrorReason.ERROR_REASON_UNSPECIFIED &&
                error.code == 'failed_precondition')) {
          return const InviteException(InviteFailure.inactive);
        }
        if (reason == ErrorReason.ERROR_REASON_RATE_LIMITED ||
            (reason == ErrorReason.ERROR_REASON_UNSPECIFIED &&
                error.code == 'resource_exhausted')) {
          return const InviteException(InviteFailure.rateLimited);
        }
        if (reason == ErrorReason.ERROR_REASON_INVALID_NAME) {
          return InviteException(
            InviteFailure.invalidName,
            nameKind: _nameKindFromCode(info.metadata['name_kind']),
            nameRejection: _nameRejectionFromCode(info.metadata['name_reason']),
          );
        }
      } else {
        if (error.code == 'failed_precondition') {
          return const InviteException(InviteFailure.inactive);
        }
        if (error.code == 'resource_exhausted') {
          return const InviteException(InviteFailure.rateLimited);
        }
      }
    }
    // The call reached (or tried to reach) the API: distinguish it
    // from a guest token failure that never did (#1750).
    return const InviteException(
      InviteFailure.unavailable,
      diagnosticCode: 'api-call',
    );
  }

  /// Parse a `name_kind` metadata value back to its [NameKind].
  static NameKind? _nameKindFromCode(String? code) {
    if (code == null) return null;
    for (final kind in NameKind.values) {
      if (kind.code == code) return kind;
    }
    return null;
  }

  /// Parse a `name_reason` metadata value back to its [NameRejection].
  static NameRejection? _nameRejectionFromCode(String? code) {
    if (code == null) return null;
    for (final rejection in NameRejection.values) {
      if (rejection.code == code) return rejection;
    }
    return null;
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
      return InviteNotResolved(_exceptionFromError(error).failure);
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
        throw const InviteException(
          InviteFailure.unavailable,
          diagnosticCode: 'api-call',
        );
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
      throw _exceptionFromError(error);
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
        throw const InviteException(
          InviteFailure.unavailable,
          diagnosticCode: 'api-call',
        );
      }
      return JoinedTable(
        sessionId: response.session.sessionId,
        title: response.session.title,
      );
    } on InviteException {
      rethrow;
    } on Object catch (error) {
      throw _exceptionFromError(error);
    }
  }

  @override
  Future<ListMySessionsResponse> listMySessions({
    String pageToken = '',
    int pageSize = 50,
  }) => _call(
    (token) => _table.listMySessions(
      ListMySessionsRequest(pageToken: pageToken, pageSize: pageSize),
      token,
    ),
  );

  @override
  Future<ListHandsResponse> listHands({
    required String sessionId,
    String pageToken = '',
    int pageSize = 50,
  }) => _call(
    (token) => _table.listHands(
      ListHandsRequest(
        sessionId: sessionId,
        pageToken: pageToken,
        pageSize: pageSize,
      ),
      token,
    ),
  );

  @override
  Future<GetHandResponse> getHand({
    required String sessionId,
    required String handId,
    String pageToken = '',
    int pageSize = 50,
  }) => _call(
    (token) => _table.getHand(
      GetHandRequest(
        sessionId: sessionId,
        handId: handId,
        pageToken: pageToken,
        pageSize: pageSize,
      ),
      token,
    ),
  );

  @override
  Future<ListChipEntriesResponse> listChipEntries({
    required String sessionId,
    String pageToken = '',
    int pageSize = 50,
  }) => _call(
    (token) => _table.listChipEntries(
      ListChipEntriesRequest(
        sessionId: sessionId,
        pageToken: pageToken,
        pageSize: pageSize,
      ),
      token,
    ),
  );
}
