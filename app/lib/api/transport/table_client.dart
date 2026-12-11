/// Live table reads, commands and history over Connect (#541).
///
/// [ConnectTableTransport] is the online counterpart of the local-host
/// read transport (#575): it serves [TableReadSync] and
/// [TableCommandSync] from the table service at the flavor's API base,
/// one ProtoJSON POST per RPC to
/// `/dekki.card.v1.CardTableService/<Method>` with the caller's bearer
/// token, following the shape of `invite_client`.
///
/// Failure mapping keeps the sync layers' contracts:
///
/// * Reads: `unauthenticated` is [TableReadFailure.authExpired] (the
///   read sync refreshes the token once and retries); anything else —
///   a refused read, a 5xx, a network error, a timeout, a malformed
///   body — is [TableReadFailure.unavailable], so the lobby and table
///   show the reconnecting banner and keep polling.
/// * Commands: `unauthenticated` is [TableCommandFailure.authExpired];
///   `aborted` (stale `expected_state_version`, see
///   `docs/api/errors.md`) is [TableCommandFailure.aborted], so the
///   command sync refetches the snapshot; a known refusal
///   (`failed_precondition`, `permission_denied`, `invalid_argument`,
///   `not_found`) is [TableCommandFailure.rejected]; a lost response —
///   network error, timeout, 5xx, malformed body — is
///   [TableCommandFailure.responseLost], so the exact payload stays
///   pending for an idempotent retry under the same `request_id`.
library;

import 'dart:async';
import 'dart:convert';

import 'package:fixnum/fixnum.dart';
import 'package:http/http.dart' as http;
import 'package:protobuf/protobuf.dart';

import '../gen/dekki/card/v1/commands.pb.dart';
import '../gen/dekki/card/v1/history.pb.dart';
import '../gen/dekki/card/v1/table.pb.dart';
import '../table_command_sync.dart';
import '../table_read_sync.dart';

/// Error returned by a Connect table endpoint, before mapping onto the
/// read/command failure enums. History callers see this directly.
final class TableConnectError implements Exception {
  TableConnectError._(this.status, this.code, this.message);

  final int status;
  final String code;
  final String message;

  static TableConnectError _fromResponse(http.Response response) {
    try {
      final Object? body = jsonDecode(utf8.decode(response.bodyBytes));
      if (body is Map<String, Object?> && body['code'] is String) {
        final message = body['message'];
        return TableConnectError._(
          response.statusCode,
          body['code']! as String,
          message is String ? message : '',
        );
      }
    } on FormatException {
      // A malformed response still exposes its HTTP status to callers.
    }
    return TableConnectError._(response.statusCode, 'unknown', '');
  }

  @override
  String toString() => 'TableConnectError($status $code): $message';
}

/// Table reads and commands against the online table service.
///
/// The caller owns [client] and closes it after use; one transport is
/// shared by every table the app opens in a run.
final class ConnectTableTransport
    implements TableReadTransport, TableCommandTransport {
  ConnectTableTransport({
    required this.apiBaseUrl,
    required this.client,
    this.timeout = const Duration(seconds: 10),
  });

  /// The flavor's table-service base URL.
  final Uri apiBaseUrl;

  /// The HTTP client; owned by the caller.
  final http.Client client;

  /// How long one call may take before it counts as lost/unavailable.
  final Duration timeout;

  @override
  Future<SessionView> getSession(String sessionId, String? token) async {
    final response = await _read(
      'GetSession',
      GetSessionRequest(sessionId: sessionId),
      GetSessionResponse(),
      token,
    );
    if (!response.hasSession()) throw TableReadFailure.unavailable;
    return response.session;
  }

  @override
  Future<ReadEventsResponse> readEvents(
    ReadEventsRequest request,
    String? token,
  ) => _read('ReadEvents', request, ReadEventsResponse(), token);

  @override
  Future<({Int64 cursor, Int64 version})> readHead(
    String sessionId,
    String? token,
  ) async {
    final session = await getSession(sessionId, token);
    return (cursor: session.eventCursor, version: session.stateVersion);
  }

  @override
  Future<ApplyCommandResponse> applyCommand(
    List<int> payload,
    String? token,
  ) async {
    // The command sync hands over the exact serialized request so a
    // retry resends the same `request_id`; decoding and re-encoding as
    // ProtoJSON preserves every field, so the replay stays idempotent.
    final ApplyCommandRequest request;
    try {
      request = ApplyCommandRequest.fromBuffer(payload);
    } on InvalidProtocolBufferException {
      throw TableCommandFailure.rejected;
    }
    try {
      return await _call(
        'ApplyCommand',
        request,
        ApplyCommandResponse(),
        token,
      );
    } on TableConnectError catch (error) {
      throw switch (error.code) {
        'unauthenticated' => TableCommandFailure.authExpired,
        'aborted' => TableCommandFailure.aborted,
        'failed_precondition' ||
        'permission_denied' ||
        'invalid_argument' ||
        'not_found' => TableCommandFailure.rejected,
        _ => TableCommandFailure.responseLost,
      };
    } on Object {
      // Network error, timeout, malformed body: the outcome is
      // unknown, so the payload stays pending for retry.
      throw TableCommandFailure.responseLost;
    }
  }

  /// `ListMySessions` for Recent tables and History (#257, #86).
  Future<ListMySessionsResponse> listMySessions(
    ListMySessionsRequest request,
    String? token,
  ) => _call('ListMySessions', request, ListMySessionsResponse(), token);

  /// `ListHands` for the History tab (#99).
  Future<ListHandsResponse> listHands(
    ListHandsRequest request,
    String? token,
  ) => _call('ListHands', request, ListHandsResponse(), token);

  /// `GetHand` for hand replay (#99).
  Future<GetHandResponse> getHand(GetHandRequest request, String? token) =>
      _call('GetHand', request, GetHandResponse(), token);

  /// `ListChipEntries` for the chip ledger (#99).
  Future<ListChipEntriesResponse> listChipEntries(
    ListChipEntriesRequest request,
    String? token,
  ) => _call('ListChipEntries', request, ListChipEntriesResponse(), token);

  Future<T> _read<T extends GeneratedMessage>(
    String method,
    GeneratedMessage request,
    T response,
    String? token,
  ) async {
    try {
      return await _call(method, request, response, token);
    } on TableConnectError catch (error) {
      throw error.code == 'unauthenticated'
          ? TableReadFailure.authExpired
          : TableReadFailure.unavailable;
    } on Object {
      throw TableReadFailure.unavailable;
    }
  }

  Future<T> _call<T extends GeneratedMessage>(
    String method,
    GeneratedMessage request,
    T response,
    String? token,
  ) async {
    final reply = await client
        .post(
          apiBaseUrl.resolve('/dekki.card.v1.CardTableService/$method'),
          headers: {
            'Content-Type': 'application/json',
            'Connect-Protocol-Version': '1',
            if (token != null && token.isNotEmpty)
              'Authorization': 'Bearer $token',
          },
          body: jsonEncode(request.toProto3Json()),
        )
        .timeout(timeout);
    if (reply.statusCode != 200) {
      throw TableConnectError._fromResponse(reply);
    }
    final Object? decoded = jsonDecode(utf8.decode(reply.bodyBytes));
    if (decoded is! Map<String, dynamic>) {
      throw const FormatException('Connect response is not an object');
    }
    return response..mergeFromProto3Json(decoded);
  }
}
