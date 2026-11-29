import 'dart:convert';

import 'package:http/http.dart' as http;

import '../gen/dekki/card/v1/table.pb.dart';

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
    throw http.ClientException(
      'GetRuleCatalog returned ${response.statusCode}',
    );
  }
  if (binary) return GetRuleCatalogResponse.fromBuffer(response.bodyBytes);
  final Object? json = jsonDecode(utf8.decode(response.bodyBytes));
  return GetRuleCatalogResponse()..mergeFromProto3Json(json);
}
