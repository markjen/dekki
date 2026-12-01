import 'package:dekki/api/gen/dekki/card/v1/common.pb.dart';
import 'package:dekki/api/gen/dekki/card/v1/history.pb.dart';
import 'package:dekki/features/history/hand_replay_page.dart';
import 'package:dekki/features/history/history_page.dart';
import 'package:dekki/features/history/history_source.dart';
import 'package:dekki/features/history/table_history_page.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../../core/test_helpers.dart';

/// History golden tests: the History tab, the per-table Hands and Chips
/// views, and the replay viewer must match the "History & chips" mockup
/// in `docs/ui-mockups/index.html` (ledger rows with reasons and signed
/// amounts, running balance, replay with the same visibility as live
/// play) in both Light and Dark.
void main() {
  setUpAll(loadTestFonts);

  final cases = <({String name, Brightness brightness, double scale})>[
    (name: 'light_1x', brightness: Brightness.light, scale: 1.0),
    (name: 'light_2x', brightness: Brightness.light, scale: 2.0),
    (name: 'dark_1x', brightness: Brightness.dark, scale: 1.0),
    (name: 'dark_2x', brightness: Brightness.dark, scale: 2.0),
  ];

  for (final tc in cases) {
    testWidgets('History tables golden (${tc.name})', (tester) async {
      tester.view.physicalSize = const Size(390, 844);
      tester.view.devicePixelRatio = 1.0;
      addTearDown(tester.view.resetPhysicalSize);
      addTearDown(tester.view.resetDevicePixelRatio);

      await tester.pumpWidget(
        buildDekkiTestApp(
          brightness: tc.brightness,
          textScaleFactor: tc.scale,
          disableAnimations: true,
          child: HistoryPage(source: FakeHistorySource()),
        ),
      );
      await tester.pumpAndSettle();

      await expectLater(
        find.byType(MaterialApp),
        matchesGoldenFile('goldens/history_tables_${tc.name}.png'),
      );
    });

    testWidgets('Table hands golden (${tc.name})', (tester) async {
      tester.view.physicalSize = const Size(390, 844);
      tester.view.devicePixelRatio = 1.0;
      addTearDown(tester.view.resetPhysicalSize);
      addTearDown(tester.view.resetDevicePixelRatio);

      await tester.pumpWidget(
        buildDekkiTestApp(
          brightness: tc.brightness,
          textScaleFactor: tc.scale,
          disableAnimations: true,
          child: TableHistoryPage(
            source: FakeHistorySource(),
            session: SessionSummary(
              sessionId: 'friday-cards',
              title: 'Friday cards',
              phase: Phase.PHASE_PLAYING,
            ),
          ),
        ),
      );
      await tester.pumpAndSettle();

      await expectLater(
        find.byType(MaterialApp),
        matchesGoldenFile('goldens/table_hands_${tc.name}.png'),
      );
    });

    testWidgets('Table chips golden (${tc.name})', (tester) async {
      tester.view.physicalSize = const Size(390, 844);
      tester.view.devicePixelRatio = 1.0;
      addTearDown(tester.view.resetPhysicalSize);
      addTearDown(tester.view.resetDevicePixelRatio);

      await tester.pumpWidget(
        buildDekkiTestApp(
          brightness: tc.brightness,
          textScaleFactor: tc.scale,
          disableAnimations: true,
          child: TableHistoryPage(
            source: FakeHistorySource(),
            session: SessionSummary(
              sessionId: 'friday-cards',
              title: 'Friday cards',
              phase: Phase.PHASE_PLAYING,
            ),
          ),
        ),
      );
      await tester.pumpAndSettle();
      await tester.tap(find.text('Chips'));
      await tester.pumpAndSettle();

      await expectLater(
        find.byType(MaterialApp),
        matchesGoldenFile('goldens/table_chips_${tc.name}.png'),
      );
    });

    testWidgets('Hand replay golden (${tc.name})', (tester) async {
      tester.view.physicalSize = const Size(390, 844);
      tester.view.devicePixelRatio = 1.0;
      addTearDown(tester.view.resetPhysicalSize);
      addTearDown(tester.view.resetDevicePixelRatio);

      final source = FakeHistorySource();
      final hands = await source.listHands(sessionId: 'friday-cards');
      await tester.pumpWidget(
        buildDekkiTestApp(
          brightness: tc.brightness,
          textScaleFactor: tc.scale,
          disableAnimations: true,
          child: HandReplayPage(
            source: source,
            sessionId: 'friday-cards',
            handId: 'hand-12',
            hand: hands.hands.first,
          ),
        ),
      );
      await tester.pumpAndSettle();
      // Step to the flop: board and own cards visible, others face-down.
      for (var i = 0; i < 8; i++) {
        await tester.tap(find.widgetWithText(FilledButton, 'Next'));
        await tester.pump();
      }
      await tester.pumpAndSettle();

      await expectLater(
        find.byType(MaterialApp),
        matchesGoldenFile('goldens/hand_replay_${tc.name}.png'),
      );
    });
  }
}
