import 'package:dekki/features/home/home_shell.dart';
import 'package:dekki/features/home/recent_tables.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../../core/test_helpers.dart';

/// Home golden tests: the Home screen must match the mockup in
/// `docs/ui-design.md` (pinned in-hand table with Rejoin, Resume/View rows,
/// Join table + Create table actions, ⚙ in the header, Home · Table ·
/// History bar) in both Light and Dark.
///
/// The MaterialIcons font is loaded in the test harness (see
/// `loadTestFonts` in `test_helpers.dart`), so the header, buttons, and
/// bottom-nav icons render as real glyphs, as on device.
void main() {
  setUpAll(loadTestFonts);

  final cases = <({String name, Brightness brightness, double scale})>[
    (name: 'light_1x', brightness: Brightness.light, scale: 1.0),
    (name: 'light_2x', brightness: Brightness.light, scale: 2.0),
    (name: 'dark_1x', brightness: Brightness.dark, scale: 1.0),
    (name: 'dark_2x', brightness: Brightness.dark, scale: 2.0),
  ];

  for (final tc in cases) {
    testWidgets('Home golden (${tc.name})', (tester) async {
      final height = tc.scale > 1.5 ? 1100.0 : 844.0;
      tester.view.physicalSize = Size(390, height);
      tester.view.devicePixelRatio = 1.0;
      addTearDown(tester.view.resetPhysicalSize);
      addTearDown(tester.view.resetDevicePixelRatio);

      await tester.pumpWidget(
        buildDekkiTestApp(
          brightness: tc.brightness,
          textScaleFactor: tc.scale,
          disableAnimations: true,
          child: HomeShell(
            appName: 'Dekki Dev',
            recentTablesSource: FakeRecentTablesSource(),
            settingsBuilder: (context) =>
                const Scaffold(body: Center(child: Text('Settings'))),
          ),
        ),
      );
      await tester.pumpAndSettle();

      await expectLater(
        find.byType(MaterialApp),
        matchesGoldenFile('goldens/home_${tc.name}.png'),
      );
    });
  }
}
