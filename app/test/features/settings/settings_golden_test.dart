import 'package:dekki/app_config.dart';
import 'package:dekki/core/core.dart';
import 'package:dekki/features/settings/settings_controller.dart';
import 'package:dekki/features/settings/settings_page.dart';
import 'package:dekki/features/settings/settings_preferences.dart';
import 'package:dekki/features/settings/settings_store.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../../core/test_helpers.dart';

/// Settings golden tests: the Settings screen must match the mockup in
/// `docs/ui-mockups/index.html` (Appearance Light / Auto / Dark, Hold to
/// peek Nearby / Always / Never, Account row, About links, version) in
/// both Light and Dark, at 1× and 2× text.
///
/// Material icons render as outline boxes here, as in the design-system
/// goldens: only the bundled Roboto and symbol fonts are loaded in tests
/// (no MaterialIcons font).
void main() {
  setUpAll(loadBundledFonts);

  final cases =
      <
        ({
          String name,
          Brightness brightness,
          double scale,
          SettingsPreferences preferences,
        })
      >[
        (
          name: 'light_1x',
          brightness: Brightness.light,
          scale: 1.0,
          preferences: const SettingsPreferences(),
        ),
        (
          name: 'light_2x',
          brightness: Brightness.light,
          scale: 2.0,
          preferences: const SettingsPreferences(),
        ),
        (
          name: 'dark_1x',
          brightness: Brightness.dark,
          scale: 1.0,
          preferences: const SettingsPreferences(),
        ),
        (
          name: 'dark_2x',
          brightness: Brightness.dark,
          scale: 2.0,
          preferences: const SettingsPreferences(),
        ),
        (
          name: 'dark_selected_1x',
          brightness: Brightness.dark,
          scale: 1.0,
          preferences: const SettingsPreferences(
            appearance: DekkiThemeMode.dark,
            holdToPeek: HoldToPeek.always,
          ),
        ),
      ];

  for (final tc in cases) {
    testWidgets('Settings golden (${tc.name})', (tester) async {
      final height = tc.scale > 1.5 ? 1500.0 : 1000.0;
      tester.view.physicalSize = Size(390, height);
      tester.view.devicePixelRatio = 1.0;
      addTearDown(tester.view.resetPhysicalSize);
      addTearDown(tester.view.resetDevicePixelRatio);

      final controller = SettingsController(
        InMemorySettingsStore(),
        initialPreferences: tc.preferences,
      );
      await tester.pumpWidget(
        buildDekkiTestApp(
          brightness: tc.brightness,
          textScaleFactor: tc.scale,
          disableAnimations: true,
          child: SettingsPage(
            controller: controller,
            config: AppConfig.forFlavor(AppFlavor.dev),
            onAccountTap: () {},
            loadAppVersion: () async => '1.0.0+1',
          ),
        ),
      );
      await tester.pumpAndSettle();

      await expectLater(
        find.byType(MaterialApp),
        matchesGoldenFile('goldens/settings_${tc.name}.png'),
      );
    });
  }
}
