// A small public client for the Dekki table service (#96).
//
// It wraps the generated protobuf messages (lib/src/gen, produced by
// `buf generate api` from api/dekki/card/v1/*.proto) with the three things
// every caller needs: a Bearer token, request-ID retention for idempotent
// retries, cursor polling over ReadEvents, and Connect error decoding that
// surfaces the server's ErrorInfo detail instead of a bare HTTP status.
//
// Transport is Connect unary over HTTP with binary protobuf bodies, the same
// shape the #54 interop fixture exercises. No generated service stub is
// needed: each RPC is a POST to
// /dekki.card.v1.CardTableService/<Method>.
//
// This client only depends on the public proto, never on app internals.

// ignore_for_file: prefer_initializing_formals
// The public parameter names (baseUrl, token) intentionally differ from the
// private fields; initializing formals would rename the public API.

import 'dart:async';
import 'dart:convert';
import 'dart:math';

import 'package:fixnum/fixnum.dart';
import 'package:http/http.dart' as http;
import 'package:protobuf/protobuf.dart';

import 'gen/dekki/card/v1/commands.pb.dart';
import 'gen/dekki/card/v1/common.pb.dart';
import 'gen/dekki/card/v1/history.pb.dart';
import 'gen/dekki/card/v1/table.pb.dart';

/// A failed Connect call, decoded from the server's JSON error envelope.
///
/// [code] is the Connect code (`invalid_argument`, `unimplemented`, ...);
/// [details] carries the decoded `dekki.card.v1.ErrorInfo` entries, whose
/// metadata names the RPC and the blocker (for example an unimplemented
/// slice). Use [errorInfo] for the first detail, if any.
class DekkiException implements Exception {
  DekkiException(this.httpStatus, this.code, this.message, this.details);

  final int httpStatus;
  final String code;
  final String message;
  final List<ErrorInfo> details;

  ErrorInfo? get errorInfo => details.isEmpty ? null : details.first;

  @override
  String toString() => 'DekkiException($httpStatus $code): $message';
}

/// Options for the `ApplyCommand` helpers ([DekkiClient.selectGame],
/// [DekkiClient.setReady], [DekkiClient.startHand], [DekkiClient.setSeat],
/// [DekkiClient.act], [DekkiClient.endHand], [DekkiClient.leaveSession],
/// [DekkiClient.rotateInvite], [DekkiClient.archive],
/// [DekkiClient.restore], [DekkiClient.resetChips], [DekkiClient.moveDeal]
/// and [DekkiClient.setDefaultStack]).
class ApplyOptions {
  const ApplyOptions({
    this.requestId,
    this.expectedStateVersion,
    this.authorityEpoch,
    this.expectedTurnToken,
  });

  /// Idempotency key. Generated when omitted; pass your own to retry safely.
  final String? requestId;

  /// The state version the caller last saw, for optimistic concurrency: the
  /// server refuses the command when the session has moved on, naming the
  /// current version in the ErrorInfo detail. Defaults to 0, which is the
  /// fresh-session version — pass the last committed version (from the
  /// previous response or GetSession) for later commands.
  final Int64? expectedStateVersion;

  /// Authority epoch the session must be at (0 is the fresh-session epoch;
  /// it advances when the authority moves, for example on restore). Pass
  /// the epoch from the caller's latest view for later commands.
  final Int64? authorityEpoch;

  /// Expected turn token for system timeout actions. Defaults to 0, which
  /// means no turn-token check applies; real turn tokens are per-hand
  /// sequence numbers starting at 1, so a timeout action passes the token
  /// of the turn it is timing out.
  final Int64? expectedTurnToken;
}

/// A random UUIDv4-shaped request ID (an idempotency key).
String newRequestId() {
  final random = Random.secure();
  final bytes = List<int>.generate(16, (_) => random.nextInt(256));
  // A UUIDv4-shaped id: version and variant bits set, no dependency.
  bytes[6] = (bytes[6] & 0x0f) | 0x40;
  bytes[8] = (bytes[8] & 0x3f) | 0x80;
  final hex = bytes.map((b) => b.toRadixString(16).padLeft(2, '0')).join();
  return '${hex.substring(0, 8)}-${hex.substring(8, 12)}-'
      '${hex.substring(12, 16)}-${hex.substring(16, 20)}-${hex.substring(20)}';
}

ErrorInfo? _decodeErrorDetail(Object? detail) {
  if (detail is! Map<String, Object?>) {
    return null;
  }
  if (detail['type'] != 'dekki.card.v1.ErrorInfo' ||
      detail['value'] is! String) {
    return null;
  }
  try {
    return ErrorInfo.fromBuffer(
      base64.decode(base64.normalize(detail['value'] as String)),
    );
  } on FormatException {
    return null;
  } on InvalidProtocolBufferException {
    return null;
  }
}

DekkiException _dekkiExceptionFromResponse(http.Response response) {
  var code = 'unknown';
  var message = '';
  final details = <ErrorInfo>[];
  try {
    final body = jsonDecode(utf8.decode(response.bodyBytes));
    if (body is Map<String, Object?>) {
      if (body['code'] is String) {
        code = body['code'] as String;
      }
      if (body['message'] is String) {
        message = body['message'] as String;
      }
      if (body['details'] is List<Object?>) {
        for (final detail in body['details'] as List<Object?>) {
          final decoded = _decodeErrorDetail(detail);
          if (decoded != null) {
            details.add(decoded);
          }
        }
      }
    }
  } on FormatException {
    // A malformed error body still exposes its HTTP status and code.
  }
  return DekkiException(response.statusCode, code, message, details);
}

/// The Dekki table-service client.
///
/// ```dart
/// final dekki = DekkiClient(
///   baseUrl: Uri.parse('http://127.0.0.1:8080'),
///   token: 'test:alice',
/// );
/// final created = await dekki.createSession(
///   title: 'Friday Hearts',
///   displayName: 'Alice',
/// );
/// ```
class DekkiClient {
  DekkiClient({required Uri baseUrl, String? token, http.Client? httpClient})
    : _baseUrl = baseUrl,
      _token = token,
      _httpClient = httpClient ?? http.Client();

  final Uri _baseUrl;
  String? _token;
  final http.Client _httpClient;

  /// Replace the Bearer token (for example after a re-login).
  void setToken(String? token) {
    _token = token;
  }

  /// Close the underlying HTTP client.
  void close() {
    _httpClient.close();
  }

  Future<T> _call<T extends GeneratedMessage>(
    String method,
    GeneratedMessage request,
    T Function(List<int> bytes) decode,
  ) async {
    final url = _baseUrl.resolve('/dekki.card.v1.CardTableService/$method');
    final headers = <String, String>{
      'Content-Type': 'application/proto',
      'Connect-Protocol-Version': '1',
    };
    if (_token != null) {
      headers['Authorization'] = 'Bearer ${_token!}';
    }
    final response = await _httpClient.post(
      url,
      headers: headers,
      body: request.writeToBuffer(),
    );
    if (response.statusCode != 200) {
      throw _dekkiExceptionFromResponse(response);
    }
    return decode(response.bodyBytes);
  }

  /// The rule catalog: one option per game, with player counts and defaults.
  Future<GetRuleCatalogResponse> getRuleCatalog() => _call(
    'GetRuleCatalog',
    GetRuleCatalogRequest(),
    GetRuleCatalogResponse.fromBuffer,
  );

  /// Create a table as its owner. The returned `joinCode` is the live
  /// invite code for the table (only the owner sees it); the session ID
  /// is the stable handle either way.
  ///
  /// The request ID is the idempotency key: reusing it with the same command
  /// replays the original receipt instead of creating a second table.
  Future<CreateSessionResponse> createSession({
    required String title,
    required String displayName,
    String? requestId,
  }) => _call(
    'CreateSession',
    CreateSessionRequest(
      requestId: requestId ?? newRequestId(),
      title: title,
      displayName: displayName,
    ),
    CreateSessionResponse.fromBuffer,
  );

  /// Resolve a join code to its table title without joining. A code
  /// that is wrong, rotated or expired answers `failed_precondition` /
  /// `INVITE_INACTIVE`.
  Future<ResolveInviteResponse> resolveInvite(String joinCode) => _call(
    'ResolveInvite',
    ResolveInviteRequest(joinCode: joinCode),
    ResolveInviteResponse.fromBuffer,
  );

  /// Join a table with a join code. A guess against an unknown code
  /// answers `failed_precondition` / `INVITE_INACTIVE`; exceeding the
  /// per-code or per-IP failure budget answers `resource_exhausted` /
  /// `RATE_LIMITED`.
  Future<JoinSessionResponse> joinSession({
    required String joinCode,
    required String displayName,
    String? requestId,
  }) => _call(
    'JoinSession',
    JoinSessionRequest(
      requestId: requestId ?? newRequestId(),
      joinCode: joinCode,
      displayName: displayName,
    ),
    JoinSessionResponse.fromBuffer,
  );

  /// The authorized view of a session for the caller's token.
  Future<GetSessionResponse> getSession(String sessionId) => _call(
    'GetSession',
    GetSessionRequest(sessionId: sessionId),
    GetSessionResponse.fromBuffer,
  );

  /// Apply one command; see [selectGame], [startHand] and [act] for the
  /// common ones.
  Future<ApplyCommandResponse> applyCommand(ApplyCommandRequest request) =>
      _call('ApplyCommand', request, ApplyCommandResponse.fromBuffer);

  /// Pin the game (and rules version) for the next run.
  Future<ApplyCommandResponse> selectGame(
    String sessionId,
    GameRules rules, {
    ApplyOptions options = const ApplyOptions(),
  }) => applyCommand(
    ApplyCommandRequest(
      sessionId: sessionId,
      requestId: options.requestId ?? newRequestId(),
      expectedStateVersion: options.expectedStateVersion ?? Int64.ZERO,
      authorityEpoch: options.authorityEpoch ?? Int64.ZERO,
      expectedTurnToken: options.expectedTurnToken ?? Int64.ZERO,
      selectGame: rules,
    ),
  );

  /// Mark the caller ready (or not) for the next hand. A lobby signal
  /// only; it never gates a hand start.
  Future<ApplyCommandResponse> setReady(
    String sessionId,
    bool ready, {
    ApplyOptions options = const ApplyOptions(),
  }) => applyCommand(
    ApplyCommandRequest(
      sessionId: sessionId,
      requestId: options.requestId ?? newRequestId(),
      expectedStateVersion: options.expectedStateVersion ?? Int64.ZERO,
      authorityEpoch: options.authorityEpoch ?? Int64.ZERO,
      expectedTurnToken: options.expectedTurnToken ?? Int64.ZERO,
      setReady: SetReady(ready: ready),
    ),
  );

  /// Start a hand under the selected game.
  Future<ApplyCommandResponse> startHand(
    String sessionId, {
    ApplyOptions options = const ApplyOptions(),
  }) => applyCommand(
    ApplyCommandRequest(
      sessionId: sessionId,
      requestId: options.requestId ?? newRequestId(),
      expectedStateVersion: options.expectedStateVersion ?? Int64.ZERO,
      authorityEpoch: options.authorityEpoch ?? Int64.ZERO,
      expectedTurnToken: options.expectedTurnToken ?? Int64.ZERO,
      startHand: Empty(),
    ),
  );

  /// Seat a member at a numbered seat, or move them back to the rail when
  /// [seatNumber] is null (the proto omits `seat_number` for the rail).
  /// Leader only, except that a seated member may move themselves to the
  /// rail between hands.
  Future<ApplyCommandResponse> setSeat(
    String sessionId,
    String memberId,
    int? seatNumber, {
    ApplyOptions options = const ApplyOptions(),
  }) => applyCommand(
    ApplyCommandRequest(
      sessionId: sessionId,
      requestId: options.requestId ?? newRequestId(),
      expectedStateVersion: options.expectedStateVersion ?? Int64.ZERO,
      authorityEpoch: options.authorityEpoch ?? Int64.ZERO,
      expectedTurnToken: options.expectedTurnToken ?? Int64.ZERO,
      setSeat: SeatChange(memberId: memberId, seatNumber: seatNumber),
    ),
  );

  /// Take a turn action inside the active hand: exactly one per-game slot
  /// of [turn] is set, naming the hand it belongs to. Pass
  /// [ApplyOptions.expectedTurnToken] only for a system timeout action;
  /// ordinary play leaves it unset (no turn-token check).
  Future<ApplyCommandResponse> act(
    String sessionId,
    TurnCommand turn, {
    ApplyOptions options = const ApplyOptions(),
  }) => applyCommand(
    ApplyCommandRequest(
      sessionId: sessionId,
      requestId: options.requestId ?? newRequestId(),
      expectedStateVersion: options.expectedStateVersion ?? Int64.ZERO,
      authorityEpoch: options.authorityEpoch ?? Int64.ZERO,
      expectedTurnToken: options.expectedTurnToken ?? Int64.ZERO,
      act: turn,
    ),
  );

  /// Settle a finished hand: the hand's points move into the run scores.
  Future<ApplyCommandResponse> endHand(
    String sessionId, {
    ApplyOptions options = const ApplyOptions(),
  }) => applyCommand(
    ApplyCommandRequest(
      sessionId: sessionId,
      requestId: options.requestId ?? newRequestId(),
      expectedStateVersion: options.expectedStateVersion ?? Int64.ZERO,
      authorityEpoch: options.authorityEpoch ?? Int64.ZERO,
      expectedTurnToken: options.expectedTurnToken ?? Int64.ZERO,
      endHand: Empty(),
    ),
  );

  /// Leave the session: immediately when idle, or retire when the
  /// current hand ends.
  Future<ApplyCommandResponse> leaveSession(
    String sessionId, {
    ApplyOptions options = const ApplyOptions(),
  }) => applyCommand(
    ApplyCommandRequest(
      sessionId: sessionId,
      requestId: options.requestId ?? newRequestId(),
      expectedStateVersion: options.expectedStateVersion ?? Int64.ZERO,
      authorityEpoch: options.authorityEpoch ?? Int64.ZERO,
      expectedTurnToken: options.expectedTurnToken ?? Int64.ZERO,
      leaveSession: Empty(),
    ),
  );

  /// Invalidate the active invite and issue the next epoch. Owner only;
  /// the previous join code stops resolving and joining.
  Future<ApplyCommandResponse> rotateInvite(
    String sessionId, {
    ApplyOptions options = const ApplyOptions(),
  }) => applyCommand(
    ApplyCommandRequest(
      sessionId: sessionId,
      requestId: options.requestId ?? newRequestId(),
      expectedStateVersion: options.expectedStateVersion ?? Int64.ZERO,
      authorityEpoch: options.authorityEpoch ?? Int64.ZERO,
      expectedTurnToken: options.expectedTurnToken ?? Int64.ZERO,
      rotateInvite: Empty(),
    ),
  );

  /// Archive the table. Owner only, between hands.
  Future<ApplyCommandResponse> archive(
    String sessionId, {
    ApplyOptions options = const ApplyOptions(),
  }) => applyCommand(
    ApplyCommandRequest(
      sessionId: sessionId,
      requestId: options.requestId ?? newRequestId(),
      expectedStateVersion: options.expectedStateVersion ?? Int64.ZERO,
      authorityEpoch: options.authorityEpoch ?? Int64.ZERO,
      expectedTurnToken: options.expectedTurnToken ?? Int64.ZERO,
      archive: Empty(),
    ),
  );

  /// Reopen an archived table with a fresh invite epoch. Owner only.
  Future<ApplyCommandResponse> restore(
    String sessionId, {
    ApplyOptions options = const ApplyOptions(),
  }) => applyCommand(
    ApplyCommandRequest(
      sessionId: sessionId,
      requestId: options.requestId ?? newRequestId(),
      expectedStateVersion: options.expectedStateVersion ?? Int64.ZERO,
      authorityEpoch: options.authorityEpoch ?? Int64.ZERO,
      expectedTurnToken: options.expectedTurnToken ?? Int64.ZERO,
      restore: Empty(),
    ),
  );

  /// Restore every funded member's stack to the table's default stack.
  /// Leader only, between hands; refused when no default stack is set.
  Future<ApplyCommandResponse> resetChips(
    String sessionId, {
    ApplyOptions options = const ApplyOptions(),
  }) => applyCommand(
    ApplyCommandRequest(
      sessionId: sessionId,
      requestId: options.requestId ?? newRequestId(),
      expectedStateVersion: options.expectedStateVersion ?? Int64.ZERO,
      authorityEpoch: options.authorityEpoch ?? Int64.ZERO,
      expectedTurnToken: options.expectedTurnToken ?? Int64.ZERO,
      resetChips: Empty(),
    ),
  );

  /// Move the dealer button to [seatNumber], the flow seat (1-based, in
  /// hand order). Leader only, available in any phase; the moved seat is
  /// the rotation origin for the next deal.
  Future<ApplyCommandResponse> moveDeal(
    String sessionId,
    int seatNumber, {
    ApplyOptions options = const ApplyOptions(),
  }) => applyCommand(
    ApplyCommandRequest(
      sessionId: sessionId,
      requestId: options.requestId ?? newRequestId(),
      expectedStateVersion: options.expectedStateVersion ?? Int64.ZERO,
      authorityEpoch: options.authorityEpoch ?? Int64.ZERO,
      expectedTurnToken: options.expectedTurnToken ?? Int64.ZERO,
      moveDeal: MoveDeal(seatNumber: seatNumber),
    ),
  );

  /// Set the default stack for newly funded players to [stack]. Leader
  /// only, between hands; moves no chips. This is the stack [resetChips]
  /// restores funded members to.
  Future<ApplyCommandResponse> setDefaultStack(
    String sessionId,
    Int64 stack, {
    ApplyOptions options = const ApplyOptions(),
  }) => applyCommand(
    ApplyCommandRequest(
      sessionId: sessionId,
      requestId: options.requestId ?? newRequestId(),
      expectedStateVersion: options.expectedStateVersion ?? Int64.ZERO,
      authorityEpoch: options.authorityEpoch ?? Int64.ZERO,
      expectedTurnToken: options.expectedTurnToken ?? Int64.ZERO,
      setDefaultStack: stack,
    ),
  );

  /// Remove another member ([memberId]) from the session. Owner only,
  /// between hands; the removed member becomes retired (no seat, no live
  /// views, frozen stack) and rejoining needs a fresh invite and a new ID.
  Future<ApplyCommandResponse> removeMember(
    String sessionId,
    String memberId, {
    ApplyOptions options = const ApplyOptions(),
  }) => applyCommand(
    ApplyCommandRequest(
      sessionId: sessionId,
      requestId: options.requestId ?? newRequestId(),
      expectedStateVersion: options.expectedStateVersion ?? Int64.ZERO,
      authorityEpoch: options.authorityEpoch ?? Int64.ZERO,
      expectedTurnToken: options.expectedTurnToken ?? Int64.ZERO,
      removeMember: RemoveMember(memberId: memberId),
    ),
  );

  /// Grant, correct or remove chips for one member ([memberId]):
  /// [delta] is the signed chip change, [reason] the host's required
  /// note (recorded as the ledger reason), and [kind] must match the
  /// sign of [delta] (grant positive, correction either sign, removal
  /// negative). Leader only, between hands.
  Future<ApplyCommandResponse> adjustStack(
    String sessionId,
    String memberId,
    Int64 delta,
    String reason,
    AdjustKind kind, {
    ApplyOptions options = const ApplyOptions(),
  }) => applyCommand(
    ApplyCommandRequest(
      sessionId: sessionId,
      requestId: options.requestId ?? newRequestId(),
      expectedStateVersion: options.expectedStateVersion ?? Int64.ZERO,
      authorityEpoch: options.authorityEpoch ?? Int64.ZERO,
      expectedTurnToken: options.expectedTurnToken ?? Int64.ZERO,
      adjustStack: AdjustStack(
        memberId: memberId,
        delta: delta,
        reason: reason,
        kind: kind,
      ),
    ),
  );

  /// Apply several host stack adjustments atomically: [adjustments] is
  /// the ordered batch (each entry as in [adjustStack]), applied as a
  /// whole or refused as a whole. Must be non-empty, at most 100
  /// entries. Leader only, between hands.
  Future<ApplyCommandResponse> bulkAdjustStack(
    String sessionId,
    Iterable<AdjustStack> adjustments, {
    ApplyOptions options = const ApplyOptions(),
  }) => applyCommand(
    ApplyCommandRequest(
      sessionId: sessionId,
      requestId: options.requestId ?? newRequestId(),
      expectedStateVersion: options.expectedStateVersion ?? Int64.ZERO,
      authorityEpoch: options.authorityEpoch ?? Int64.ZERO,
      expectedTurnToken: options.expectedTurnToken ?? Int64.ZERO,
      bulkAdjustStack: BulkAdjustStack(adjustments: adjustments),
    ),
  );

  /// Page the caller's own sessions (their Recent tables), newest first.
  /// Pass the previous page's `nextPageToken` as [pageToken] to continue;
  /// an empty `nextPageToken` means there are no more pages. [pageSize]
  /// defaults to 50; the server clamps larger values to 100.
  ///
  /// The server currently answers `unimplemented` until the store gains
  /// enumeration (#86).
  Future<ListMySessionsResponse> listMySessions({
    String? pageToken,
    int pageSize = 50,
  }) => _call(
    'ListMySessions',
    ListMySessionsRequest(pageToken: pageToken ?? '', pageSize: pageSize),
    ListMySessionsResponse.fromBuffer,
  );

  /// Page a session's hand summaries, newest first. The hand in
  /// progress is included, with outcome
  /// `HandOutcome.HAND_OUTCOME_UNSPECIFIED`. Pass the previous page's
  /// `nextPageToken` as [pageToken] to continue; an empty
  /// `nextPageToken` means there are no more pages. [pageSize]
  /// defaults to 50; the server clamps larger values to 100.
  Future<ListHandsResponse> listHands(
    String sessionId, {
    String? pageToken,
    int pageSize = 50,
  }) => _call(
    'ListHands',
    ListHandsRequest(
      sessionId: sessionId,
      pageToken: pageToken ?? '',
      pageSize: pageSize,
    ),
    ListHandsResponse.fromBuffer,
  );

  /// Fetch one hand's summary and a page of its events, in cursor
  /// order. Pass the previous page's `nextPageToken` as [pageToken]
  /// to continue; an empty `nextPageToken` means there are no more
  /// pages. [pageSize] defaults to 50; the server clamps larger
  /// values to 100.
  Future<GetHandResponse> getHand(
    String sessionId,
    String handId, {
    String? pageToken,
    int pageSize = 50,
  }) => _call(
    'GetHand',
    GetHandRequest(
      sessionId: sessionId,
      handId: handId,
      pageToken: pageToken ?? '',
      pageSize: pageSize,
    ),
    GetHandResponse.fromBuffer,
  );

  /// Page a session's chip ledger entries. Pass the previous page's
  /// `nextPageToken` as [pageToken] to continue; an empty
  /// `nextPageToken` means there are no more pages. [pageSize]
  /// defaults to 50; the server clamps larger values to 100.
  Future<ListChipEntriesResponse> listChipEntries(
    String sessionId, {
    String? pageToken,
    int pageSize = 50,
  }) => _call(
    'ListChipEntries',
    ListChipEntriesRequest(
      sessionId: sessionId,
      pageToken: pageToken ?? '',
      pageSize: pageSize,
    ),
    ListChipEntriesResponse.fromBuffer,
  );

  /// Report a member's display name, or the table title when
  /// [reportedMemberId] is omitted. [detail] is free text, at most 500
  /// characters. The request ID is the idempotency key: reusing it with
  /// the same report replays the original receipt instead of recording a
  /// second report. Returns the recorded report's ID.
  Future<ReportNameResponse> reportName({
    required String sessionId,
    String? reportedMemberId,
    required ReportReason reason,
    String? detail,
    String? requestId,
  }) => _call(
    'ReportName',
    ReportNameRequest(
      requestId: requestId ?? newRequestId(),
      sessionId: sessionId,
      reportedMemberId: reportedMemberId ?? '',
      reason: reason,
      detail: detail ?? '',
    ),
    ReportNameResponse.fromBuffer,
  );

  /// Block a member of a session. Blocking is per-account, not
  /// per-table: the caller blocks the principal bound to [memberId] on
  /// this session. A blocked member is hidden from the caller's Recent
  /// tables, and neither side can join a new table where the other is
  /// already a member. Blocking never removes anyone already seated
  /// and is not visible to the blocked member. Re-blocking is a no-op.
  /// The request ID is the idempotency key; the operation is naturally
  /// idempotent, so retrying returns the same resulting state.
  /// Returns the resulting block state.
  Future<BlockMemberResponse> blockMember({
    required String sessionId,
    required String memberId,
    String? requestId,
  }) => _call(
    'BlockMember',
    BlockMemberRequest(
      requestId: requestId ?? newRequestId(),
      sessionId: sessionId,
      memberId: memberId,
    ),
    BlockMemberResponse.fromBuffer,
  );

  /// Unblock a member the caller previously blocked. Unblocking a
  /// member who is not blocked is a no-op. The request ID is the
  /// idempotency key; the operation is naturally idempotent, so
  /// retrying returns the same resulting state. Returns the resulting
  /// block state.
  Future<UnblockMemberResponse> unblockMember({
    required String sessionId,
    required String memberId,
    String? requestId,
  }) => _call(
    'UnblockMember',
    UnblockMemberRequest(
      requestId: requestId ?? newRequestId(),
      sessionId: sessionId,
      memberId: memberId,
    ),
    UnblockMemberResponse.fromBuffer,
  );

  /// Page events after a cursor. `nextCursor` is the cursor to pass next;
  /// `hasMore` says another page follows. When the cursor has fallen out of
  /// the retained log the server answers with a `resetSnapshot` instead of
  /// events: replace local state with it and resume from its cursor.
  Future<ReadEventsResponse> readEvents(
    String sessionId, {
    Int64? afterCursor,
    int limit = 100,
  }) => _call(
    'ReadEvents',
    ReadEventsRequest(
      sessionId: sessionId,
      afterCursor: afterCursor ?? Int64.ZERO,
      limit: limit,
    ),
    ReadEventsResponse.fromBuffer,
  );

  /// Poll ReadEvents (or until [onEvent] returns false, or [timeout]
  /// elapses), invoking [onEvent] for each new event in cursor order.
  /// Returns the last cursor seen, so a caller can resume with
  /// `afterCursor` after a restart instead of replaying from zero.
  /// The timeout controls whether another read starts. A read already
  /// in progress and its callbacks can finish.
  /// Polling waits for [onReset] to replace local state with a reset snapshot
  /// and throws a [StateError] if a reset arrives without this callback.
  Future<Int64> pollEvents(
    String sessionId, {
    Int64? afterCursor,
    Duration pollInterval = const Duration(milliseconds: 500),
    Duration? timeout,
    required bool Function(EventView event) onEvent,
    FutureOr<void> Function(SessionView snapshot)? onReset,
  }) async {
    var cursor = afterCursor ?? Int64.ZERO;
    final stopwatch = Stopwatch()..start();
    for (;;) {
      if (timeout != null && stopwatch.elapsed >= timeout) {
        return cursor;
      }
      final page = await readEvents(sessionId, afterCursor: cursor);
      if (page.hasResetSnapshot()) {
        if (onReset == null) {
          throw StateError(
            'pollEvents received a reset snapshot without an onReset callback',
          );
        }
        await onReset(page.resetSnapshot);
      }
      for (final event in page.events) {
        if (!onEvent(event)) {
          return event.cursor;
        }
      }
      cursor = page.nextCursor;
      if (page.hasMore) {
        continue;
      }
      final remaining = timeout == null
          ? pollInterval
          : timeout - stopwatch.elapsed;
      if (timeout != null && remaining <= Duration.zero) {
        return cursor;
      }
      await Future<void>.delayed(
        remaining < pollInterval ? remaining : pollInterval,
      );
    }
  }
}
