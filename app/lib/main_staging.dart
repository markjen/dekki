import 'package:material_ui/material_ui.dart';

import 'app.dart';
import 'app/url_strategy.dart';
import 'app_config.dart';

void main() {
  configureUrlStrategy();
  runApp(
    DekkiApp(
      config: AppConfig.forFlavor(
        AppFlavor.staging,
        apiBaseUrlOverride: AppConfig.environmentApiBaseUrlOverride(),
        identityApiKey: AppConfig.environmentIdentityApiKey(),
      ),
    ),
  );
}
