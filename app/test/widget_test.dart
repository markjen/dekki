import 'package:dekki/app.dart';
import 'package:dekki/app_config.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

void main() {
  for (final flavor in AppFlavor.values) {
    testWidgets('DekkiApp renders ${flavor.name} flavor configuration', (
      tester,
    ) async {
      final config = AppConfig.forFlavor(flavor);
      await tester.pumpWidget(DekkiApp(config: config));

      expect(
        find.descendant(
          of: find.byType(AppBar),
          matching: find.text(config.appName),
        ),
        findsOneWidget,
      );
      expect(find.text('Flavor: ${flavor.name}'), findsOneWidget);
      expect(find.text('API: ${config.apiBaseUrl}'), findsOneWidget);
    });
  }
}
