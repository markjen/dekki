import 'package:flutter_test/flutter_test.dart';
import 'package:integration_test/integration_test.dart';

import '../test/connect_catalog_interop_test.dart' show expectCatalogInterop;

void main() {
  IntegrationTestWidgetsFlutterBinding.ensureInitialized();

  testWidgets('matches binary and ProtoJSON responses on the device', (
    _,
  ) async {
    const server = String.fromEnvironment('DEKKI_INTEROP_URL');
    expect(server, isNotEmpty, reason: 'Set DEKKI_INTEROP_URL for the device');
    await expectCatalogInterop(Uri.parse(server));
  });
}
