/// Create, resolve and join tables over the Connect `CreateSession`,
/// `ResolveInvite` and `JoinSession` RPCs (#73).
///
/// Follows the shape of the other Dart transports (`report_name_client`,
/// `catalog_client`): one POST per RPC to
/// `/dekki.card.v1.CardTableService/<Method>` with ProtoJSON bodies,
/// `Connect-Protocol-Version: 1`, and the caller's bearer token. The
/// caller owns the HTTP client and closes it after use.
///
/// Errors come back as the Connect JSON envelope; the decoded
/// [ErrorInfo] details carry the machine-readable reason (for example
/// `ERROR_REASON_INVITE_INACTIVE`), which callers key on instead of the
/// human-readable message.
library;

import 'dart:convert';
import 'dart:math';

import 'package:http/http.dart' as http;
import 'package:protobuf/protobuf.dart' show InvalidProtocolBufferException;

import '../gen/dekki/card/v1/common.pb.dart';
import '../gen/dekki/card/v1/table.pb.dart';

/// Error returned by the Connect invite endpoints.
final class InviteConnectError implements Exception {
  InviteConnectError._(this.status, this.code, this.message, this.details);

  final int status;
  final String code;
  final String message;
  final List<ErrorInfo> details;

  /// The first `dekki.card.v1.ErrorInfo` detail, if the server sent one.
  ErrorInfo? get errorInfo => details.isEmpty ? null : details.first;

  static InviteConnectError _fromResponse(http.Response response) {
    try {
      final Object? body = jsonDecode(utf8.decode(response.bodyBytes));
      if (body is Map<String, Object?>) {
        final code = body['code'];
        final message = body['message'];
        final details = body['details'];
        if (code is String) {
          return InviteConnectError._(
            response.statusCode,
            code,
            message is String ? message : '',
            List.unmodifiable(
              details is List<Object?>
                  ? details.map(_decodeDetail).whereType<ErrorInfo>()
                  : const <ErrorInfo>[],
            ),
          );
        }
      }
    } on FormatException {
      // A malformed response still exposes its HTTP status to callers.
    }
    return InviteConnectError._(response.statusCode, 'unknown', '', const []);
  }

  static ErrorInfo? _decodeDetail(Object? detail) {
    if (detail is! Map<String, Object?> ||
        detail['type'] != 'dekki.card.v1.ErrorInfo') {
      return null;
    }
    final value = detail['value'];
    if (value is! String) return null;
    try {
      return ErrorInfo.fromBuffer(base64.decode(base64.normalize(value)));
    } on FormatException {
      return null;
    } on InvalidProtocolBufferException {
      return null;
    }
  }
}

/// A `request_id` for one create or join: a UUID v4, the shape the
/// server accepts as an idempotency key. Retrying with the same ID
/// replays the original receipt instead of creating a second table.
String newInviteRequestId() {
  final random = Random.secure();
  final bytes = List.generate(16, (_) => random.nextInt(256));
  // Version 4 and the RFC 4122 variant bits.
  bytes[6] = (bytes[6] & 0x0f) | 0x40;
  bytes[8] = (bytes[8] & 0x3f) | 0x80;
  final hex = bytes
      .map((byte) => byte.toRadixString(16).padLeft(2, '0'))
      .join();
  return '${hex.substring(0, 8)}-${hex.substring(8, 12)}-'
      '${hex.substring(12, 16)}-${hex.substring(16, 20)}-'
      '${hex.substring(20)}';
}

/// The Connect headers for one call: ProtoJSON, protocol version 1, and
/// the caller's bearer token when one is available.
Map<String, String> _headers(String? token) => {
  'Content-Type': 'application/json',
  'Connect-Protocol-Version': '1',
  if (token != null && token.isNotEmpty) 'Authorization': 'Bearer $token',
};

/// Default timeout for invite/session RPCs, matching
/// `ConnectTableTransport` so stalled mobile connections fail into the
/// caller's retry instead of hanging indefinitely (#737).
const Duration defaultInviteTimeout = Duration(seconds: 15);

/// Create a session (table) over Connect ProtoJSON.
///
/// [request] must carry a [newInviteRequestId] ID, the title and the
/// creating member's display name. [token] is the caller's bearer token.
Future<CreateSessionResponse> createSession(
  http.Client client,
  Uri base, {
  required CreateSessionRequest request,
  required String? token,
  Duration timeout = defaultInviteTimeout,
}) async {
  final response = await client
      .post(
        base.resolve('/dekki.card.v1.CardTableService/CreateSession'),
        headers: _headers(token),
        body: jsonEncode(request.toProto3Json()),
      )
      .timeout(timeout);
  if (response.statusCode != 200) {
    throw InviteConnectError._fromResponse(response);
  }
  final Object? json = jsonDecode(utf8.decode(response.bodyBytes));
  return CreateSessionResponse()..mergeFromProto3Json(json);
}

/// Resolve an invite code to its table title over Connect ProtoJSON.
///
/// [request] carries the code. [token] is the caller's bearer token.
Future<ResolveInviteResponse> resolveInvite(
  http.Client client,
  Uri base, {
  required ResolveInviteRequest request,
  required String? token,
  Duration timeout = defaultInviteTimeout,
}) async {
  final response = await client
      .post(
        base.resolve('/dekki.card.v1.CardTableService/ResolveInvite'),
        headers: _headers(token),
        body: jsonEncode(request.toProto3Json()),
      )
      .timeout(timeout);
  if (response.statusCode != 200) {
    throw InviteConnectError._fromResponse(response);
  }
  final Object? json = jsonDecode(utf8.decode(response.bodyBytes));
  return ResolveInviteResponse()..mergeFromProto3Json(json);
}

/// Join a session with an invite code over Connect ProtoJSON.
///
/// [request] must carry a [newInviteRequestId] ID, the code and the
/// joining member's display name. [token] is the caller's bearer token.
Future<JoinSessionResponse> joinSession(
  http.Client client,
  Uri base, {
  required JoinSessionRequest request,
  required String? token,
  Duration timeout = defaultInviteTimeout,
}) async {
  final response = await client
      .post(
        base.resolve('/dekki.card.v1.CardTableService/JoinSession'),
        headers: _headers(token),
        body: jsonEncode(request.toProto3Json()),
      )
      .timeout(timeout);
  if (response.statusCode != 200) {
    throw InviteConnectError._fromResponse(response);
  }
  final Object? json = jsonDecode(utf8.decode(response.bodyBytes));
  return JoinSessionResponse()..mergeFromProto3Json(json);
}
