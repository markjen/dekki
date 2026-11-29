import 'dart:async';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:integration_test/integration_test.dart';

import '../test/connect_catalog_interop_test.dart' show expectCatalogInterop;

void main() {
  final binding = IntegrationTestWidgetsFlutterBinding.ensureInitialized();
  var exercised = false;
  if (const bool.fromEnvironment('DEKKI_SIMULATOR_RESULT')) {
    unawaited(
      binding.allTestsPassed.future.then((passed) async {
        stdout.writeln(
          passed && exercised
              ? 'DEKKI_CONNECT_TEST_PASSED'
              : 'DEKKI_CONNECT_TEST_FAILED',
        );
        await stdout.flush();
      }),
    );
  }

  testWidgets('matches binary and ProtoJSON responses on the device', (
    _,
  ) async {
    const server = String.fromEnvironment('DEKKI_INTEROP_URL');
    expect(server, isNotEmpty, reason: 'Set DEKKI_INTEROP_URL for the device');
    await expectCatalogInterop(Uri.parse(server));
    exercised = true;
  });
}
