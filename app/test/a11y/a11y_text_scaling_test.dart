/// 200% text: every flow still lays out without overflow and keeps its
/// controls reachable (#115, docs/user-flows.md).
library;

import 'package:dekki/app_config.dart';
import 'package:dekki/features/home/create_table_page.dart';
import 'package:dekki/features/home/recent_tables.dart';
import 'package:dekki/features/join/invite_resolution.dart';
import 'package:dekki/features/join/join_page.dart';
import 'package:dekki/features/join/share_invite_page.dart';
import 'package:dekki/features/settings/settings_controller.dart';
import 'package:dekki/features/settings/settings_page.dart';
import 'package:dekki/features/settings/settings_store.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';

import '../core/test_helpers.dart';
import '../games/hearts/hearts_test_fakes.dart';
import '../games/holdem/holdem_test_fakes.dart';
import 'a11y_test_helpers.dart';

void main() {
  setUpAll(loadBundledRobotoFonts);

  group('200% text', () {
    testWidgets('home shell with recent tables', (tester) async {
      setPhoneSize(tester);
      await showHome(tester, FakeRecentTablesSource(), textScaleFactor: 2.0);
      expect(find.text('Friday cards'), findsOneWidget);
      expect(find.text('Rejoin'), findsOneWidget);
      expect(find.text('Create table'), findsOneWidget);
      expect(tester.takeException(), isNull);
    });

    testWidgets('create table', (tester) async {
      setPhoneSize(tester);
      await tester.pumpWidget(
        buildDekkiTestApp(
          textScaleFactor: 2.0,
          child: const CreateTablePage(tableCreator: FakeInviteServices()),
        ),
      );
      await tester.pumpAndSettle();
      expect(find.text('Create table'), findsWidgets);
      expect(tester.takeException(), isNull);
    });

    testWidgets('join preview', (tester) async {
      setPhoneSize(tester);
      await tester.pumpWidget(
        buildDekkiTestApp(
          textScaleFactor: 2.0,
          child: const JoinPage(
            initialCode: FakeInviteServices.mockupCode,
            inviteResolver: FakeInviteServices(),
            tableJoiner: FakeInviteServices(),
          ),
        ),
      );
      await tester.pumpAndSettle();
      expect(find.text('Friday cards'), findsOneWidget);
      expect(find.text('Join table'), findsOneWidget);
      expect(tester.takeException(), isNull);
    });

    testWidgets('share invite', (tester) async {
      setPhoneSize(tester);
      await tester.pumpWidget(
        buildDekkiTestApp(
          textScaleFactor: 2.0,
          child: const ShareInvitePage(
            tableTitle: 'Friday cards',
            canonicalCode: FakeInviteServices.mockupCode,
            hostName: 'Priya',
          ),
        ),
      );
      await tester.pumpAndSettle();
      expect(find.text('Share link'), findsOneWidget);
      expect(tester.takeException(), isNull);
    });

    testWidgets('settings', (tester) async {
      setPhoneSize(tester);
      final controller = SettingsController(InMemorySettingsStore());
      await tester.pumpWidget(
        buildDekkiTestApp(
          textScaleFactor: 2.0,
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
      expect(find.text('Appearance'), findsOneWidget);
      // At 200% the About section is below the fold — and the ListView
      // only builds rows as they scroll into view, so scroll until the
      // Version row exists and is visible.
      await tester.scrollUntilVisible(find.text('Version'), 300);
      await tester.pumpAndSettle();
      expect(find.text('Version'), findsOneWidget);
      expect(tester.takeException(), isNull);
    });

    testWidgets('hearts play table', (tester) async {
      setPhoneSize(tester);
      final scenario = heartsPlayScenario();
      await showHeartsTable(
        tester,
        HeartsFakeServer(session: scenario.session, hearts: scenario.view),
        textScaleFactor: 2.0,
      );
      expect(tester.takeException(), isNull);
    });

    testWidgets('holdem your-turn table', (tester) async {
      setPhoneSize(tester);
      final scenario = holdemYourTurnScenario();
      await showHoldemTable(
        tester,
        HoldemFakeServer(session: scenario.session, holdem: scenario.view),
        textScaleFactor: 2.0,
      );
      expect(tester.takeException(), isNull);
    });

    testWidgets('lobby owner', (tester) async {
      await showLobby(
        tester,
        LobbyViewpoint.owner,
        textScaleFactor: 2.0,
        size: const Size(390, 844),
      );
      expect(find.text('Friday cards'), findsOneWidget);
      expect(tester.takeException(), isNull);
    });

    testWidgets('home shell still meets guidelines at 200%', (tester) async {
      setPhoneSize(tester);
      await showHome(tester, FakeRecentTablesSource(), textScaleFactor: 2.0);
      await checkA11yGuidelines(tester);
      expect(tester.takeException(), isNull);
    });

    testWidgets('create table still meets guidelines at 200%', (tester) async {
      setPhoneSize(tester);
      await tester.pumpWidget(
        buildDekkiTestApp(
          textScaleFactor: 2.0,
          child: const CreateTablePage(tableCreator: FakeInviteServices()),
        ),
      );
      await tester.pumpAndSettle();
      await checkA11yGuidelines(tester);
      expect(tester.takeException(), isNull);
    });
  });
}
