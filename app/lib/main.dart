import 'dart:async';

import 'package:material_ui/material_ui.dart';

import 'app.dart';
import 'app/url_strategy.dart';
import 'app_config.dart';
import 'core/crash_reporting.dart';

void main() {
  configureUrlStrategy();
  // Crash reporting (#101): scrubbed before anything leaves the device.
  // Framework errors go through FlutterError.onError and async errors
  // through PlatformDispatcher.onError; the guarded zone below catches
  // the rest. The default sink only logs locally; the Crashlytics
  // backend lands once the Firebase app configuration exists.
  final reporter = installCrashReporting();
  runZonedGuarded(
    () => runApp(DekkiApp(config: AppConfig.fromEnvironment())),
    reporter.report,
  );
}
