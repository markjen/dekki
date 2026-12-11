/// Block or unblock a member over the Connect `BlockMember` /
/// `UnblockMember` RPCs (#71).
///
/// The caller owns the HTTP client and closes it after use. Blocking
/// is per-account: the server hides the blocked member from the
/// caller's Recent tables and refuses shared new tables in either
/// direction, without removing anyone already seated and without
/// telling the blocked member. Both operations are naturally
/// idempotent, so a retry with a fresh `request_id` returns the same
/// resulting state.
library;

import 'dart:convert';
import 'dart:math';

import 'package:http/http.dart' as http;
import 'package:protobuf/protobuf.dart' show InvalidProtocolBufferException;

import '../gen/dekki/card/v1/common.pb.dart';
import '../gen/dekki/card/v1/table.pb.dart';

/// Error returned by the Connect block endpoints.
final class BlockMemberConnectError implements Exception {
  BlockMemberConnectError._(this.status, this.code, this.message, this.details);

  final int status;
  final String code;
  final String message;
  final List<ErrorInfo> details;

  static BlockMemberConnectError _fromResponse(http.Response response) {
    try {
      final Object? body = jsonDecode(utf8.decode(response.bodyBytes));
      if (body is Map<String, Object?>) {
        final code = body['code'];
        final message = body['message'];
        final details = body['details'];
        if (code is String) {
          return BlockMemberConnectError._(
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
    return BlockMemberConnectError._(
      response.statusCode,
      'unknown',
      '',
      const [],
    );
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

/// A `request_id` for one block or unblock: 32 hex characters, the
/// same shape the server accepts as a UUID.
String newBlockRequestId() {
  final random = Random.secure();
  return List.generate(
    16,
    (_) => random.nextInt(256).toRadixString(16).padLeft(2, '0'),
  ).join();
}

/// Block the member named by [request] over Connect protoJSON.
/// [token] is the caller's bearer token, or null when the call is
/// unauthenticated (the server refuses it).
Future<BlockMemberResponse> blockMember(
  http.Client client,
  Uri base, {
  required BlockMemberRequest request,
  required String? token,
}) async {
  final response = await _post(
    client,
    base,
    'BlockMember',
    jsonEncode(request.toProto3Json()),
    token,
  );
  final Object? json = jsonDecode(utf8.decode(response.bodyBytes));
  return BlockMemberResponse()..mergeFromProto3Json(json);
}

/// Unblock the member named by [request] over Connect protoJSON.
Future<UnblockMemberResponse> unblockMember(
  http.Client client,
  Uri base, {
  required UnblockMemberRequest request,
  required String? token,
}) async {
  final response = await _post(
    client,
    base,
    'UnblockMember',
    jsonEncode(request.toProto3Json()),
    token,
  );
  final Object? json = jsonDecode(utf8.decode(response.bodyBytes));
  return UnblockMemberResponse()..mergeFromProto3Json(json);
}

Future<http.Response> _post(
  http.Client client,
  Uri base,
  String method,
  String body,
  String? token,
) async {
  final response = await client.post(
    base.resolve('/dekki.card.v1.CardTableService/$method'),
    headers: {
      'Content-Type': 'application/json',
      'Connect-Protocol-Version': '1',
      if (token != null && token.isNotEmpty) 'Authorization': 'Bearer $token',
    },
    body: body,
  );
  if (response.statusCode != 200) {
    throw BlockMemberConnectError._fromResponse(response);
  }
  return response;
}
