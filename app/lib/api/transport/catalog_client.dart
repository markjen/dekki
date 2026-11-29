import 'dart:convert';

import 'package:http/http.dart' as http;
import 'package:protobuf/protobuf.dart' show InvalidProtocolBufferException;

import '../gen/dekki/card/v1/common.pb.dart';
import '../gen/dekki/card/v1/table.pb.dart';

/// Error returned by the Connect catalog endpoint.
final class CatalogConnectError implements Exception {
  CatalogConnectError._(this.status, this.code, this.message, this.details);

  final int status;
  final String code;
  final String message;
  final List<ErrorInfo> details;

  static CatalogConnectError _fromResponse(http.Response response) {
    try {
      final Object? body = jsonDecode(utf8.decode(response.bodyBytes));
      if (body is Map<String, Object?>) {
        final code = body['code'];
        final message = body['message'];
        final details = body['details'];
        if (code is String) {
          return CatalogConnectError._(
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
    return CatalogConnectError._(response.statusCode, 'unknown', '', const []);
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

/// Fetch the catalog using Connect unary binary protobuf or ProtoJSON.
/// The caller owns the HTTP client and closes it after use.
Future<GetRuleCatalogResponse> getRuleCatalog(
  http.Client client,
  Uri base, {
  required bool binary,
}) async {
  final request = GetRuleCatalogRequest();
  final response = await client.post(
    base.resolve('/dekki.card.v1.CardTableService/GetRuleCatalog'),
    headers: {
      'Content-Type': binary ? 'application/proto' : 'application/json',
      'Connect-Protocol-Version': '1',
    },
    body: binary ? request.writeToBuffer() : '{}',
  );
  if (response.statusCode != 200) {
    throw CatalogConnectError._fromResponse(response);
  }
  if (binary) return GetRuleCatalogResponse.fromBuffer(response.bodyBytes);
  final Object? json = jsonDecode(utf8.decode(response.bodyBytes));
  return GetRuleCatalogResponse()..mergeFromProto3Json(json);
}
