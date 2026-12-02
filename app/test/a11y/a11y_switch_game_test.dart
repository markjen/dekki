import 'dart:async';

import 'package:dekki/api/gen/dekki/card/v1/common.pb.dart' as wire;
import 'package:dekki/api/gen/dekki/card/v1/table.pb.dart';
import 'package:dekki/features/table/switch/switch_game_sheet.dart';
import 'package:dekki/features/table/switch/switch_preview.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../core/test_helpers.dart';
import 'a11y_test_helpers.dart';

void main() {
  setUpAll(loadBundledRobotoFonts);

  for (final brightness in Brightness.values) {
    testWidgets('switch game leader preview (${brightness.name})', (
      tester,
    ) async {
      SwitchPreview? confirmed;
      await _openSwitchSheet(
        tester,
        brightness: brightness,
        viewerId: 'priya',
        onConfirm: (preview) => confirmed = preview,
      );
      expect(find.text('Playing Hearts · 4 of 4'), findsOneWidget);
      await checkA11yGuidelines(tester);

      await tester.tap(find.widgetWithText(ChoiceChip, 'Big Two'));
      await tester.pumpAndSettle();
      final confirm = find.widgetWithText(FilledButton, 'Switch to Big Two');
      await tester.ensureVisible(confirm);
      await tester.pumpAndSettle();
      expect(find.text('Ana'), findsOneWidget);
      await checkA11yGuidelines(tester);

      await tester.tap(confirm);
      expect(confirmed?.game, wire.Game.GAME_BIG_TWO);
    });

    testWidgets('switch game read-only preview (${brightness.name})', (
      tester,
    ) async {
      await _openSwitchSheet(tester, brightness: brightness, viewerId: 'sam');
      expect(find.text('Playing Hearts · 4 of 4'), findsOneWidget);
      await checkA11yGuidelines(tester);

      final status = find.text(
        'Only Priya can confirm this switch. This preview is read-only.',
      );
      await tester.ensureVisible(status);
      await tester.pumpAndSettle();
      expect(status.hitTestable(), findsOneWidget);
      expect(
        find.widgetWithText(FilledButton, 'Switch to Hearts'),
        findsNothing,
      );
      await checkA11yGuidelines(tester);
    });
  }
}

Future<void> _openSwitchSheet(
  WidgetTester tester, {
  required Brightness brightness,
  required String viewerId,
  ValueChanged<SwitchPreview>? onConfirm,
}) async {
  const names = ['Priya', 'Sam', 'Jo', 'Mia', 'Ana', 'Ben'];
  const ids = ['priya', 'sam', 'jo', 'mia', 'ana', 'ben'];
  final model = SwitchGameModel.fromSession(
    SessionView(
      sessionId: 'table',
      phase: wire.Phase.PHASE_BETWEEN_HANDS,
      ownerMemberId: 'priya',
      viewerMemberId: viewerId,
      selectedRules: GameRules(game: wire.Game.GAME_TEXAS_HOLD_EM),
      members: [
        for (var i = 0; i < ids.length; i++)
          MemberView(
            memberId: ids[i],
            displayName: names[i],
            seatNumber: i + 1,
          ),
      ],
    ),
    seatCount: 6,
  );

  setPhoneSize(tester);
  await tester.pumpWidget(
    buildDekkiTestApp(
      brightness: brightness,
      child: Builder(
        builder: (context) => Center(
          child: TextButton(
            onPressed: () => unawaited(
              showSwitchGameSheet(
                context,
                model: model,
                initialTarget: wire.Game.GAME_HEARTS,
                onConfirm: onConfirm,
              ),
            ),
            child: const Text('Preview game switch'),
          ),
        ),
      ),
    ),
  );
  await tester.tap(find.text('Preview game switch'));
  await tester.pumpAndSettle();
}
