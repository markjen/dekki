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
        // Provider sign-in (#69): defines stay unset (buttons
        // hidden, guest play only) until the deploy workflow sets
        // them after the provider exists for this environment.
        googleSignInEnabled: AppConfig.environmentGoogleSignInEnabled(),
        appleSignInEnabled: AppConfig.environmentAppleSignInEnabled(),
        googleWebClientId: AppConfig.environmentGoogleWebClientId(),
        googleIosClientId: AppConfig.environmentGoogleIosClientId(),
        appleServicesId: AppConfig.environmentAppleServicesId(),
      ),
    ),
  );
}
