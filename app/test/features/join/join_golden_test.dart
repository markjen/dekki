import 'package:dekki/features/home/create_table_page.dart';
import 'package:dekki/features/join/invite_resolution.dart';
import 'package:dekki/features/join/join_page.dart';
import 'package:dekki/features/join/share_invite_page.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../../core/test_helpers.dart';

/// Create/share/join golden tests: the screens must match the mockups in
/// `docs/ui-design.md` (Create table with name + Online/Nearby, Share
/// invite with code + Share/Copy + QR, Join with code, Code not active)
/// in both Light and Dark, at 1x and 2x text scale.
///
/// Material icons render as outline boxes here, as in the design-system
/// goldens: only the bundled Roboto and symbol fonts are loaded in tests
/// (no MaterialIcons font).
void main() {
  setUpAll(loadBundledFonts);

  final cases = <({String name, Brightness brightness, double scale})>[
    (name: 'light_1x', brightness: Brightness.light, scale: 1.0),
    (name: 'light_2x', brightness: Brightness.light, scale: 2.0),
    (name: 'dark_1x', brightness: Brightness.dark, scale: 1.0),
    (name: 'dark_2x', brightness: Brightness.dark, scale: 2.0),
  ];

  Future<void> capture(
    WidgetTester tester,
    String file,
    Widget child,
    ({String name, Brightness brightness, double scale}) tc,
  ) async {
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
        child: child,
      ),
    );
    await tester.pumpAndSettle();

    await expectLater(
      find.byType(MaterialApp),
      matchesGoldenFile('goldens/${file}_${tc.name}.png'),
    );
  }

  for (final tc in cases) {
    testWidgets('Create table golden (${tc.name})', (tester) async {
      await capture(tester, 'create', const CreateTablePage(), tc);
    });

    testWidgets('Join with code golden (${tc.name})', (tester) async {
      await capture(tester, 'join', const JoinPage(), tc);
    });

    testWidgets('Share invite golden (${tc.name})', (tester) async {
      await capture(
        tester,
        'share',
        const ShareInvitePage(
          tableTitle: 'Friday cards',
          canonicalCode: 'K7QX-4MND',
          hostName: 'Priya',
        ),
        tc,
      );
    });

    testWidgets('Code not active golden (${tc.name})', (tester) async {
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
          child: JoinPage(inviteResolver: _InactiveResolver()),
        ),
      );
      await tester.pumpAndSettle();
      await tester.enterText(find.byType(TextField), 'K7QX-4MNB');
      await tester.tap(find.text('Preview invite'));
      await tester.pumpAndSettle();

      await expectLater(
        find.byType(MaterialApp),
        matchesGoldenFile('goldens/join_inactive_${tc.name}.png'),
      );
    });
  }
}

class _InactiveResolver implements InviteResolver {
  @override
  Future<InviteResolution> resolveInvite(String canonicalCode) async {
    return const InviteNotResolved(InviteFailure.inactive);
  }
}
