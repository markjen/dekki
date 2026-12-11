/// Table reads and commands over a paired local host (#575, #111).
///
/// [LocalTableReadTransport] serves `TableReadSync` and
/// `TableCommandSync` from the host at `https://<host:port>` over the
/// pinned-TLS client, with this device's pairing credential as the
/// bearer token ([LocalTableTokens]):
///
/// * `getSession` is `GetSession`;
/// * `listMySessions` is `ListMySessions`, the tables this device
///   hosts for the paired principal (offline Resume, #576);
/// * `readEvents` is `ReadEvents`;
/// * `readHead` is `GetSession`'s event cursor and state version (the
///   local host has no separate head read);
/// * `applyCommand` is `ApplyCommand`, so the lobby the creator and
///   joiners land in can pick a game, ready up and start.
///
/// Read failures map onto [TableReadFailure] so the existing banners
/// apply: a host that cannot be reached (connection refused or reset,
/// timeout, a TLS pin failure) is [TableReadFailure.hostUnavailable],
/// which the lobby and table show as "Waiting for host", keeping the
/// table visible and frozen. A refused credential (401) is
/// [TableReadFailure.authExpired]; anything else is
/// [TableReadFailure.unavailable]. Command failures mirror the online
/// transport: unreachable or malformed is
/// [TableCommandFailure.responseLost] (the exact payload stays pending
/// for an idempotent retry), 401 is [TableCommandFailure.authExpired],
/// `aborted` refetches, and a known refusal is
/// [TableCommandFailure.rejected].
library;

import 'dart:async';
import 'dart:convert';

import 'package:fixnum/fixnum.dart';
import 'package:http/http.dart' as http;
import 'package:protobuf/protobuf.dart';

import '../../api/gen/dekki/card/v1/commands.pb.dart';
import '../../api/gen/dekki/card/v1/history.pb.dart';
import '../../api/gen/dekki/card/v1/table.pb.dart';
import '../../api/local_tls_error.dart';
import '../../api/table_command_sync.dart';
import '../../api/table_read_sync.dart';
import 'pairing/secure_credential_store.dart';

/// Reads a table from a paired local host.
final class LocalTableReadTransport
    implements TableReadTransport, TableCommandTransport {
  /// Creates the transport for the host at [endpoint] over [client]
  /// (a pinned-TLS client for that host).
  LocalTableReadTransport({
    required this.endpoint,
    required this.client,
    this.timeout = const Duration(seconds: 5),
  });

  /// The host endpoint, `https://<host:port>`.
  final Uri endpoint;

  /// The pinned-TLS client for the host.
  final http.Client client;

  /// How long one call may take before the host counts as unreachable.
  final Duration timeout;

  @override
  Future<SessionView> getSession(String sessionId, String? token) async {
    final response = await _call(
      'GetSession',
      GetSessionRequest(sessionId: sessionId),
      GetSessionResponse(),
      token,
    );
    if (!response.hasSession()) throw TableReadFailure.unavailable;
    return response.session;
  }

  /// `ListMySessions` for the paired principal: every table this
  /// host holds for it, newest activity first (#576). Failures map
  /// like reads ([TableReadFailure]).
  Future<ListMySessionsResponse> listMySessions(String? token) => _call(
    'ListMySessions',
    ListMySessionsRequest(pageSize: 50),
    ListMySessionsResponse(),
    token,
  );

  @override
  Future<ReadEventsResponse> readEvents(
    ReadEventsRequest request,
    String? token,
  ) => _call('ReadEvents', request, ReadEventsResponse(), token);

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
    // ProtoJSON preserves every field, so the replay stays idempotent
    // (the online transport does the same).
    final ApplyCommandRequest request;
    try {
      request = ApplyCommandRequest.fromBuffer(payload);
    } on InvalidProtocolBufferException {
      throw TableCommandFailure.rejected;
    }
    final http.Response reply;
    try {
      reply = await _post('ApplyCommand', request, token);
    } on TableReadFailure {
      // Unreachable host, timeout or pin failure: the outcome is
      // unknown, so the payload stays pending for retry.
      throw TableCommandFailure.responseLost;
    }
    if (reply.statusCode == 200) {
      try {
        return _decode(reply, ApplyCommandResponse());
      } on TableReadFailure {
        throw TableCommandFailure.responseLost;
      }
    }
    if (reply.statusCode == 401) throw TableCommandFailure.authExpired;
    throw switch (_connectCode(reply)) {
      'aborted' => TableCommandFailure.aborted,
      'failed_precondition' ||
      'permission_denied' ||
      'invalid_argument' ||
      'not_found' => TableCommandFailure.rejected,
      _ => TableCommandFailure.responseLost,
    };
  }

  Future<T> _call<T extends GeneratedMessage>(
    String method,
    GeneratedMessage request,
    T response,
    String? token,
  ) async {
    final reply = await _post(method, request, token);
    switch (reply.statusCode) {
      case 200:
        return _decode(reply, response);
      case 401:
        throw TableReadFailure.authExpired;
      case 502 || 503 || 504:
        throw TableReadFailure.hostUnavailable;
      default:
        throw TableReadFailure.unavailable;
    }
  }

  /// One ProtoJSON POST; a host that cannot be reached (connection
  /// refused or reset, timeout, TLS pin failure) is
  /// [TableReadFailure.hostUnavailable].
  Future<http.Response> _post(
    String method,
    GeneratedMessage request,
    String? token,
  ) async {
    try {
      return await client
          .post(
            endpoint.resolve('/dekki.card.v1.CardTableService/$method'),
            headers: {
              'Content-Type': 'application/json',
              'Connect-Protocol-Version': '1',
              if (token != null && token.isNotEmpty)
                'Authorization': 'Bearer $token',
            },
            body: jsonEncode(request.toProto3Json()),
          )
          .timeout(timeout);
    } on TimeoutException {
      throw TableReadFailure.hostUnavailable;
    } on LocalTlsRejected {
      throw TableReadFailure.hostUnavailable;
    } on http.ClientException {
      throw TableReadFailure.hostUnavailable;
    }
  }

  T _decode<T extends GeneratedMessage>(http.Response reply, T response) {
    try {
      final decoded = jsonDecode(utf8.decode(reply.bodyBytes));
      if (decoded is! Map<String, dynamic>) {
        throw TableReadFailure.unavailable;
      }
      return response..mergeFromProto3Json(decoded);
    } on FormatException {
      throw TableReadFailure.unavailable;
    }
  }

  /// The Connect error `code` in [reply]'s body, or null when the body
  /// carries none.
  String? _connectCode(http.Response reply) {
    try {
      final decoded = jsonDecode(utf8.decode(reply.bodyBytes));
      if (decoded is Map<String, Object?> && decoded['code'] is String) {
        return decoded['code']! as String;
      }
    } on FormatException {
      // A malformed body carries no code; the caller maps by status.
    }
    return null;
  }
}

/// This device's pairing credential for the host with [fingerprint].
///
/// Local credentials are not refreshed: a refresh re-reads the store,
/// so a re-pair elsewhere in the app is picked up. With no credential
/// stored, the token is null and the host refuses the read
/// ([TableReadFailure.authExpired]).
final class LocalTableTokens implements TableTokenProvider {
  /// Creates the provider.
  LocalTableTokens({required this.fingerprint, required this.store});

  /// The host's fingerprint.
  final String fingerprint;

  /// Where pairing stored the credential.
  final LocalCredentialStore store;

  @override
  Future<String?> token({required bool refresh}) async =>
      (await store.read(fingerprint))?.credential;
}
