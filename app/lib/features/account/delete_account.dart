import 'dart:convert';
import 'dart:math';

import 'package:http/http.dart' as http;
import 'package:protobuf/protobuf.dart' show InvalidProtocolBufferException;

import '../../api/gen/dekki/card/v1/account.pb.dart';
import '../../api/gen/dekki/card/v1/common.pb.dart';

/// Error returned by the account-deletion endpoint.
final class DeleteAccountConnectError implements Exception {
  DeleteAccountConnectError._(
    this.status,
    this.code,
    this.message,
    this.details,
  );

  final int status;
  final String code;
  final String message;
  final List<ErrorInfo> details;

  static DeleteAccountConnectError _fromResponse(http.Response response) {
    try {
      final Object? body = jsonDecode(utf8.decode(response.bodyBytes));
      if (body is Map<String, Object?>) {
        final code = body['code'];
        final message = body['message'];
        final details = body['details'];
        if (code is String) {
          return DeleteAccountConnectError._(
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
    return DeleteAccountConnectError._(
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

/// A new request ID for a deletion request, as a version 4 UUID. The
/// server replays an exact retry under the same ID instead of retiring
/// twice, so the caller keeps the ID for the request's lifetime.
String newDeleteAccountRequestId() {
  final random = Random.secure();
  final bytes = List<int>.generate(16, (_) => random.nextInt(256));
  bytes[6] = (bytes[6] & 0x0f) | 0x40;
  bytes[8] = (bytes[8] & 0x3f) | 0x80;
  final hex = bytes
      .map((byte) => byte.toRadixString(16).padLeft(2, '0'))
      .join();
  return '${hex.substring(0, 8)}-${hex.substring(8, 12)}-'
      '${hex.substring(12, 16)}-${hex.substring(16, 20)}-${hex.substring(20)}';
}

/// Delete the signed-in account, using Connect unary binary protobuf.
/// The caller owns the HTTP client and closes it after use. [idToken]
/// is the signed-in account's Identity Platform ID token, supplied by
/// the accounts flow (#88); [requestId] is a fresh ID from
/// [newDeleteAccountRequestId], kept for retries of this request.
Future<DeleteAccountResponse> deleteAccount(
  http.Client client,
  Uri base, {
  required String idToken,
  required String requestId,
}) async {
  final request = DeleteAccountRequest(requestId: requestId);
  final response = await client.post(
    base.resolve('/dekki.card.v1.AccountDeletionService/DeleteAccount'),
    headers: {
      'Content-Type': 'application/proto',
      'Connect-Protocol-Version': '1',
      'Authorization': 'Bearer $idToken',
    },
    body: request.writeToBuffer(),
  );
  if (response.statusCode != 200) {
    throw DeleteAccountConnectError._fromResponse(response);
  }
  return DeleteAccountResponse.fromBuffer(response.bodyBytes);
}

/// Read the recorded deletion status for the signed-in account.
Future<GetAccountDeletionStatusResponse> getAccountDeletionStatus(
  http.Client client,
  Uri base, {
  required String idToken,
}) async {
  final request = GetAccountDeletionStatusRequest();
  final response = await client.post(
    base.resolve(
      '/dekki.card.v1.AccountDeletionService/GetAccountDeletionStatus',
    ),
    headers: {
      'Content-Type': 'application/proto',
      'Connect-Protocol-Version': '1',
      'Authorization': 'Bearer $idToken',
    },
    body: request.writeToBuffer(),
  );
  if (response.statusCode != 200) {
    throw DeleteAccountConnectError._fromResponse(response);
  }
  return GetAccountDeletionStatusResponse.fromBuffer(response.bodyBytes);
}
