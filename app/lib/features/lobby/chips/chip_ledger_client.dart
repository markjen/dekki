/// Connect client for `ListChipEntries` (#100, over the #86 history
/// APIs).
///
/// Follows `app/lib/api/transport/catalog_client.dart`: a unary Connect
/// call with a binary protobuf body to
/// `/dekki.card.v1.CardTableService/ListChipEntries`. The caller owns
/// the HTTP client and closes it after use, and supplies the auth token
/// from the table token provider when the caller holds one — the service
/// reads the ledger as the authenticated member and returns only that
/// member's rows.
library;

import 'dart:convert';

import 'package:http/http.dart' as http;
import 'package:protobuf/protobuf.dart' show InvalidProtocolBufferException;

import '../../../api/gen/dekki/card/v1/history.pb.dart';

/// Error returned by the Connect `ListChipEntries` endpoint.
final class ChipLedgerError implements Exception {
  ChipLedgerError._(this.status, this.code, this.message);

  final int status;
  final String code;
  final String message;

  static ChipLedgerError _fromResponse(http.Response response) {
    try {
      final Object? body = jsonDecode(utf8.decode(response.bodyBytes));
      if (body is Map<String, Object?>) {
        final code = body['code'];
        final message = body['message'];
        if (code is String) {
          return ChipLedgerError._(
            response.statusCode,
            code,
            message is String ? message : '',
          );
        }
      }
    } on FormatException {
      // A malformed response still exposes its HTTP status to callers.
    }
    return ChipLedgerError._(response.statusCode, 'unknown', '');
  }
}

/// Fetches one page of the viewer's chip ledger, newest first.
///
/// [pageToken] pages from a previous response's `nextPageToken`;
/// [pageSize] defaults to 50 on the server and is clamped to 100.
Future<ListChipEntriesResponse> fetchChipEntries(
  http.Client client,
  Uri base, {
  required String sessionId,
  String? token,
  int pageSize = 50,
  String? pageToken,
}) async {
  final request = ListChipEntriesRequest(
    sessionId: sessionId,
    pageSize: pageSize,
    pageToken: pageToken ?? '',
  );
  final response = await client.post(
    base.resolve('/dekki.card.v1.CardTableService/ListChipEntries'),
    headers: {
      'Content-Type': 'application/proto',
      'Connect-Protocol-Version': '1',
      if (token != null && token.isNotEmpty) 'Authorization': 'Bearer $token',
    },
    body: request.writeToBuffer(),
  );
  if (response.statusCode != 200) {
    throw ChipLedgerError._fromResponse(response);
  }
  try {
    return ListChipEntriesResponse.fromBuffer(response.bodyBytes);
  } on InvalidProtocolBufferException {
    throw ChipLedgerError._(response.statusCode, 'invalid_response', '');
  }
}
