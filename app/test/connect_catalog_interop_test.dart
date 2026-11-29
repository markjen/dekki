import 'dart:convert';

import 'package:dekki/api/gen/dekki/card/v1/common.pb.dart';
import 'package:dekki/api/transport/catalog_client.dart';
import 'package:fixnum/fixnum.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';

const _server = String.fromEnvironment('DEKKI_INTEROP_URL');

void main() {
  test('decodes a typed Connect error detail', () async {
    final detail = ErrorInfo(
      domain: 'dekki.card.v1',
      metadata: {'method': 'GetRuleCatalog'},
    );
    final client = MockClient(
      (_) async => http.Response(
        jsonEncode({
          'code': 'invalid_argument',
          'message': 'invalid request',
          'details': [
            {'type': 'other.Detail', 'value': ''},
            {
              'type': 'dekki.card.v1.ErrorInfo',
              'value': base64Encode(detail.writeToBuffer()).replaceAll('=', ''),
            },
          ],
        }),
        400,
      ),
    );
    addTearDown(client.close);
    await expectLater(
      getRuleCatalog(client, Uri.parse('http://localhost'), binary: false),
      throwsA(
        isA<CatalogConnectError>()
            .having((error) => error.status, 'status', 400)
            .having((error) => error.code, 'code', 'invalid_argument')
            .having((error) => error.details, 'details', [detail]),
      ),
    );
  });

  test(
    'matches binary and ProtoJSON catalog responses from the Rust server',
    () => expectCatalogInterop(Uri.parse(_server)),
    skip: _server.isEmpty ? 'Run with DEKKI_INTEROP_URL set' : false,
  );
}

Future<void> expectCatalogInterop(Uri base) async {
  final client = http.Client();
  addTearDown(client.close);
  final binary = await getRuleCatalog(client, base, binary: true);
  final json = await getRuleCatalog(client, base, binary: false);
  expect(json, binary);
  final rules = binary.options.single.defaults;
  expect(rules.rulesVersion, 'interop-v1');
  expect(rules.holdEm.smallBlind, Int64(1));
  expect(rules.holdEm.bigBlind, Int64(2));
}
