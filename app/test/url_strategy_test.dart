import 'dart:io';

import 'package:flutter_test/flutter_test.dart';

/// Join links are `/j/<code>` paths (#539). Flutter web ignores the
/// path unless the path URL strategy is set before `runApp`, so every
/// entrypoint must call `configureUrlStrategy()` first. The strategy
/// itself only takes effect in a browser, so this guards the call site;
/// `features/home/navigation_test.dart` covers routing once the path
/// reaches Flutter.
void main() {
  for (final entrypoint in [
    'lib/main.dart',
    'lib/main_dev.dart',
    'lib/main_staging.dart',
    'lib/main_prod.dart',
  ]) {
    test('$entrypoint sets the path URL strategy before runApp', () {
      final source = File(entrypoint).readAsStringSync();
      final configure = source.indexOf('configureUrlStrategy();');
      final run = source.indexOf('runApp(');
      expect(
        configure,
        isNonNegative,
        reason: 'missing configureUrlStrategy()',
      );
      expect(run, greaterThan(configure), reason: 'call it before runApp');
    });
  }
}
