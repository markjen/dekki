import 'dart:async';

import 'package:dekki/api/table_command_sync.dart';
import 'package:dekki/features/table/table_screen.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../../core/test_helpers.dart';
import 'holdem_test_fakes.dart';

void main() {
  setUpAll(loadTestFonts);

  final cases = <({String name, Brightness brightness})>[
    for (final name in [
      'table',
      'full',
      'nine',
      'your_turn',
      'betting',
      'sending',
      'stale',
      'side_pots',
      'showdown',
      'zero',
    ])
      for (final brightness in Brightness.values)
        (name: name, brightness: brightness),
  ];

  for (final tc in cases) {
    testWidgets('holdem golden (${tc.name}, ${tc.brightness.name})', (
      tester,
    ) async {
      tester.view.physicalSize = const Size(390, 844);
      tester.view.devicePixelRatio = 1.0;
      addTearDown(tester.view.reset);

      final scenario = switch (tc.name) {
        'table' => holdemTableScenario(),
        'full' => holdemFullTableScenario(),
        'nine' => holdemNineTableScenario(),
        'your_turn' => holdemYourTurnScenario(),
        'betting' => holdemYourTurnScenario(),
        'sending' => holdemYourTurnScenario(),
        'stale' => holdemYourTurnScenario(),
        'side_pots' => holdemSidePotsScenario(),
        'showdown' => holdemShowdownScenario(),
        'zero' => holdemZeroStackScenario(),
        _ => throw StateError('unknown golden ${tc.name}'),
      };
      final server = HoldemFakeServer(
        session: scenario.session,
        holdem: scenario.view,
      );
      final seatCount = switch (tc.name) {
        'full' => TableSeatCount.ten,
        'nine' => TableSeatCount.nine,
        _ => TableSeatCount.six,
      };
      await showHoldemTable(
        tester,
        server,
        brightness: tc.brightness,
        seatCount: seatCount,
      );

      switch (tc.name) {
        case 'betting':
          await tester.tap(find.widgetWithText(FilledButton, 'Raise'));
          await tester.pumpAndSettle();
          await tester.enterText(find.byType(TextField), '120');
          await tester.pumpAndSettle();
        case 'sending':
          server.applyGate = Completer<void>();
          await tester.tap(find.widgetWithText(FilledButton, 'Raise'));
          await tester.pumpAndSettle();
          await tester.enterText(find.byType(TextField), '120');
          await tester.pumpAndSettle();
          await tester.tap(find.widgetWithText(FilledButton, 'Raise to 120'));
          await tester.pump();
        case 'stale':
          server.commandFailure = TableCommandFailure.aborted;
          server.onApply = (_) {
            final next = holdemStaleScenario();
            server.session = next.session;
            server.holdem = next.view;
          };
          await tester.tap(find.widgetWithText(FilledButton, 'Raise'));
          await tester.pumpAndSettle();
          await tester.enterText(find.byType(TextField), '120');
          await tester.pumpAndSettle();
          await tester.tap(find.widgetWithText(FilledButton, 'Raise to 120'));
          await tester.pumpAndSettle();
        case 'side_pots':
          await tester.tap(find.byKey(const ValueKey('holdem-pots')));
          await tester.pumpAndSettle();
        default:
          break;
      }

      await expectLater(
        find.byType(MaterialApp),
        matchesGoldenFile(
          'goldens/holdem_${tc.name}_${tc.brightness.name}_1x.png',
        ),
      );

      if (tc.name == 'sending') {
        server.applyGate!.complete();
        await tester.pumpAndSettle();
      }
    });
  }
}
