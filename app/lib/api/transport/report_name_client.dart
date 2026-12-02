/// Report a display name or table title over the Connect `ReportName`
/// RPC (#71).
///
/// The caller owns the HTTP client and closes it after use. The request
/// carries no game state: session and member identifiers, the reason and
/// the reporter's free text only. The server answers with the filed
/// report's ID; retries share it when the `request_id` matches.
library;

import 'dart:convert';
import 'dart:math';

import 'package:http/http.dart' as http;
import 'package:protobuf/protobuf.dart' show InvalidProtocolBufferException;

import '../gen/dekki/card/v1/common.pb.dart';
import '../gen/dekki/card/v1/table.pb.dart';

/// Error returned by the Connect `ReportName` endpoint.
final class ReportNameConnectError implements Exception {
  ReportNameConnectError._(this.status, this.code, this.message, this.details);

  final int status;
  final String code;
  final String message;
  final List<ErrorInfo> details;

  static ReportNameConnectError _fromResponse(http.Response response) {
    try {
      final Object? body = jsonDecode(utf8.decode(response.bodyBytes));
      if (body is Map<String, Object?>) {
        final code = body['code'];
        final message = body['message'];
        final details = body['details'];
        if (code is String) {
          return ReportNameConnectError._(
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
    return ReportNameConnectError._(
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

/// A `request_id` for one report: 32 hex characters, the same shape the
/// server accepts as a UUID. Retrying with the same ID returns the
/// original report instead of filing a second one.
String newReportRequestId() {
  final random = Random.secure();
  return List.generate(
    16,
    (_) => random.nextInt(256).toRadixString(16).padLeft(2, '0'),
  ).join();
}

/// File a name report over Connect protoJSON.
///
/// [request] must carry a [newReportRequestId] ID, the session, the
/// reported member (empty for the table title), a reason and at most 500
/// characters of detail. [token] is the caller's bearer token, or null
/// when the call is unauthenticated (the server refuses it).
Future<ReportNameResponse> reportName(
  http.Client client,
  Uri base, {
  required ReportNameRequest request,
  required String? token,
}) async {
  final response = await client.post(
    base.resolve('/dekki.card.v1.CardTableService/ReportName'),
    headers: {
      'Content-Type': 'application/json',
      'Connect-Protocol-Version': '1',
      if (token != null && token.isNotEmpty) 'Authorization': 'Bearer $token',
    },
    body: jsonEncode(request.toProto3Json()),
  );
  if (response.statusCode != 200) {
    throw ReportNameConnectError._fromResponse(response);
  }
  final Object? json = jsonDecode(utf8.decode(response.bodyBytes));
  return ReportNameResponse()..mergeFromProto3Json(json);
}
