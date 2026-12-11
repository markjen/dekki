import 'dart:io';

import 'package:dekki/features/local/platform/embedded_host_runner.dart';
import 'package:flutter_test/flutter_test.dart';

void main() {
  test(
    'the platform host reports unavailable off Android/iOS instead '
    'of hanging (#576)',
    () async {
      // Widget tests run on a desktop host while the target platform
      // defaults to Android, so offline Home's auto-start reached the
      // FFI runner there and never answered. Off Android/iOS the
      // runner must fail at once, like the web stub.
      await expectLater(
        EmbeddedHostRunner().ensureStarted(),
        throwsA(isA<UnsupportedError>()),
      );
    },
    skip: Platform.isAndroid || Platform.isIOS
        ? 'the FFI host exists on this platform'
        : false,
  );
}
