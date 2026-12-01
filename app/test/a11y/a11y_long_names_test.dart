/// Long names: rows, seats and sheets keep long display and table names
/// readable without overflow (#115, docs/user-flows.md: "Test the layout
/// with long names").
library;

import 'package:dekki/api/gen/dekki/card/v1/common.pb.dart';
import 'package:dekki/api/gen/dekki/card/v1/history.pb.dart';
import 'package:dekki/api/gen/dekki/card/v1/table.pb.dart';
import 'package:dekki/app_config.dart';
import 'package:dekki/core/core.dart';
import 'package:dekki/features/home/recent_tables.dart';
import 'package:dekki/features/settings/settings_controller.dart';
import 'package:dekki/features/settings/settings_page.dart';
import 'package:dekki/features/settings/settings_store.dart';
import 'package:dekki/features/table/table_screen.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../core/test_helpers.dart';
import 'a11y_test_helpers.dart';

const _longTableName =
    'Friday Night Cards at the Johnson Family Lake House Tournament';
const _longPlayerName = 'Alexander Bartholomew Constantine Worthington III';

void main() {
  setUpAll(loadBundledRobotoFonts);

  group('long names', () {
    testWidgets('home rows keep a long table name without overflow', (
      tester,
    ) async {
      setPhoneSize(tester);
      await showHome(
        tester,
        FakeRecentTablesSource([
          SessionSummary(
            sessionId: 'long-table',
            title: _longTableName,
            phase: Phase.PHASE_PLAYING,
          ),
        ]),
      );
      expect(find.text(_longTableName), findsOneWidget);
      expect(find.text('Rejoin'), findsOneWidget);
      await checkA11yGuidelines(tester);
      expect(tester.takeException(), isNull);
    });

    testWidgets('table seats carry a long player name in their label', (
      tester,
    ) async {
      setPhoneSize(tester);
      final transport = TableTestTransport(
        members: [
          MemberView(
            memberId: 'viewer',
            displayName: _longPlayerName,
            seatNumber: 1,
          ),
          MemberView(memberId: 'other', displayName: 'Taylor', seatNumber: 2),
        ],
      );
      final sync = tableSync(transport);
      await showTableScreen(
        tester,
        sync,
        TableTestAdapter(),
        TableSeatCount.four,
      );
      // DekkiSeat exposes the same label it hands to the screen reader.
      final seat = tester.widget<DekkiSeat>(
        find.byKey(const ValueKey('table-seat-1')),
      );
      expect(seat.semanticLabel, startsWith(_longPlayerName));
      await checkA11yGuidelines(tester);
      expect(tester.takeException(), isNull);
      await tester.pumpWidget(const SizedBox.shrink());
      await sync.dispose();
    });

    testWidgets('details sheet shows a long player name without overflow', (
      tester,
    ) async {
      setPhoneSize(tester);
      final transport = TableTestTransport(
        members: [
          MemberView(
            memberId: 'viewer',
            displayName: _longPlayerName,
            seatNumber: 1,
          ),
          MemberView(memberId: 'other', displayName: 'Taylor', seatNumber: 2),
        ],
      );
      final sync = tableSync(transport);
      await showTableScreen(
        tester,
        sync,
        TableTestAdapter(),
        TableSeatCount.four,
      );
      await tester.tap(find.byKey(const ValueKey('table-seat-1')));
      await tester.pumpAndSettle();
      expect(find.text(_longPlayerName), findsOneWidget);
      await checkA11yGuidelines(tester);
      expect(tester.takeException(), isNull);
      await tester.pumpWidget(const SizedBox.shrink());
      await sync.dispose();
    });

    testWidgets('settings account row keeps a long status without overflow', (
      tester,
    ) async {
      setPhoneSize(tester);
      final controller = SettingsController(InMemorySettingsStore());
      await tester.pumpWidget(
        buildDekkiTestApp(
          disableAnimations: true,
          child: SettingsPage(
            controller: controller,
            config: AppConfig.forFlavor(AppFlavor.dev),
            onAccountTap: () {},
            accountStatus:
                'Signed in as $_longPlayerName (alexander.worthington@example.com)',
            loadAppVersion: () async => '1.0.0+1',
          ),
        ),
      );
      await tester.pumpAndSettle();
      expect(find.textContaining(_longPlayerName), findsOneWidget);
      await checkA11yGuidelines(tester);
      expect(tester.takeException(), isNull);
    });
  });
}
