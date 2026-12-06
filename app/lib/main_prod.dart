import 'dart:async';

import 'package:material_ui/material_ui.dart';

import 'app.dart';
import 'app_config.dart';
import 'core/crash_reporting.dart';

void main() {
  final reporter = installCrashReporting();
  runZonedGuarded(
    () => runApp(
      DekkiApp(
        config: AppConfig.forFlavor(
          AppFlavor.prod,
          apiBaseUrlOverride: AppConfig.environmentApiBaseUrlOverride(),
          identityApiKey: AppConfig.environmentIdentityApiKey(),
        ),
      ),
    ),
    reporter.report,
  );
}
