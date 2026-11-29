import 'package:dekki/api/transport/catalog_client.dart';
import 'package:fixnum/fixnum.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;

const _server = String.fromEnvironment('DEKKI_INTEROP_URL');

void main() {
  test(
    'matches binary and ProtoJSON catalog responses from the Rust server',
    () async {
      final client = http.Client();
      addTearDown(client.close);
      final base = Uri.parse(_server);
      final binary = await getRuleCatalog(client, base, binary: true);
      final json = await getRuleCatalog(client, base, binary: false);
      expect(json, binary);
      final rules = binary.options.single.defaults;
      expect(rules.rulesVersion, 'interop-v1');
      expect(rules.holdEm.smallBlind, Int64(1));
      expect(rules.holdEm.bigBlind, Int64(2));
    },
    skip: _server.isEmpty ? 'Run with DEKKI_INTEROP_URL set' : false,
  );
}
