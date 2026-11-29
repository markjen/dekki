import 'dart:async';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:integration_test/integration_test.dart';

import '../test/connect_catalog_interop_test.dart' show expectCatalogInterop;

const _description = 'matches binary and ProtoJSON responses on the device';

Future<void> _checkCatalog() async {
  const server = String.fromEnvironment('DEKKI_INTEROP_URL');
  expect(server, isNotEmpty, reason: 'Set DEKKI_INTEROP_URL for the device');
  await expectCatalogInterop(Uri.parse(server));
}

void main() {
  final binding = IntegrationTestWidgetsFlutterBinding.ensureInitialized();
  if (const bool.fromEnvironment('DEKKI_SIMULATOR_RESULT')) {
    // The standalone simulator process needs no widget test or debug connection.
    var exercised = false;
    test(_description, () async {
      await _checkCatalog();
      exercised = true;
    });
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
  } else {
    testWidgets(_description, (_) async => _checkCatalog());
  }
}
