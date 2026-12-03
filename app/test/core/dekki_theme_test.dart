import 'package:dekki/core/core.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import 'test_helpers.dart';

void main() {
  test('DekkiThemeMode maps Light, Dark, and Auto to Flutter ThemeMode', () {
    expect(DekkiThemeMode.light.toFlutterThemeMode(), ThemeMode.light);
    expect(DekkiThemeMode.dark.toFlutterThemeMode(), ThemeMode.dark);
    expect(DekkiThemeMode.auto.toFlutterThemeMode(), ThemeMode.system);
  });

  test('DekkiTheme light and dark configure M3, blue primary, and Roboto', () {
    final light = DekkiTheme.light();
    final dark = DekkiTheme.dark();

    expect(light.colorScheme.brightness, Brightness.light);
    expect(light.colorScheme.primary, const Color(0xFF0B57D0));
    expect(light.textTheme.bodyMedium?.fontFamily, 'Roboto');
    expect(light.extension<DekkiColors>()?.felt, const Color(0xFF2E7D46));

    expect(dark.colorScheme.brightness, Brightness.dark);
    expect(dark.colorScheme.primary, const Color(0xFFA8C7FA));
    expect(dark.textTheme.bodyMedium?.fontFamily, 'Roboto');
    expect(dark.extension<DekkiColors>()?.felt, const Color(0xFF256B3C));
  });

  test('DekkiTheme.tabular enables tabular numerals font feature', () {
    final style = DekkiTheme.tabular(const TextStyle(fontSize: 14));
    expect(style.fontFamily, 'Roboto');
    expect(style.fontFeatures, contains(const FontFeature.tabularFigures()));
  });

  test('DekkiTheme falls back to the symbol font for glyphs Roboto lacks', () {
    // Regression guard for #443: every text style the theme defines
    // must carry the Noto Sans Symbols 2 subset as a fallback, or
    // suit glyphs in table labels, seat tags, and snackbars render
    // as tofu boxes in the goldens.
    for (final theme in [DekkiTheme.light(), DekkiTheme.dark()]) {
      final styles = [
        theme.textTheme.displayLarge,
        theme.textTheme.displayMedium,
        theme.textTheme.displaySmall,
        theme.textTheme.headlineLarge,
        theme.textTheme.headlineMedium,
        theme.textTheme.headlineSmall,
        theme.textTheme.titleLarge,
        theme.textTheme.titleMedium,
        theme.textTheme.titleSmall,
        theme.textTheme.bodyLarge,
        theme.textTheme.bodyMedium,
        theme.textTheme.bodySmall,
        theme.textTheme.labelLarge,
        theme.textTheme.labelMedium,
        theme.textTheme.labelSmall,
      ];
      for (final style in styles) {
        expect(style?.fontFamily, 'Roboto');
        expect(
          style?.fontFamilyFallback,
          contains(DekkiTheme.symbolFontFamily),
        );
      }
      expect(
        theme.filledButtonTheme.style?.textStyle
            ?.resolve(const <WidgetState>{})
            ?.fontFamilyFallback,
        contains(DekkiTheme.symbolFontFamily),
      );
      expect(
        theme.outlinedButtonTheme.style?.textStyle
            ?.resolve(const <WidgetState>{})
            ?.fontFamilyFallback,
        contains(DekkiTheme.symbolFontFamily),
      );
    }
  });

  testWidgets('DekkiFeltSurface renders normal and stale felt states', (
    tester,
  ) async {
    await tester.pumpWidget(
      buildDekkiTestApp(child: const DekkiFeltSurface(child: Text('Pot 120'))),
    );
    expect(find.text('Pot 120'), findsOneWidget);
    expect(find.byType(ColorFiltered), findsNothing);

    await tester.pumpWidget(
      buildDekkiTestApp(
        child: const DekkiFeltSurface(stale: true, child: Text('Pot 120')),
      ),
    );
    expect(find.byType(ColorFiltered), findsOneWidget);
  });
}
