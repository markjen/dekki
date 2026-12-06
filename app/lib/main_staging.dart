import 'package:material_ui/material_ui.dart';

import 'app.dart';
import 'app_config.dart';

void main() {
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
