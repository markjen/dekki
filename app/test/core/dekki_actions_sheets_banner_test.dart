import 'package:dekki/core/core.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import 'test_helpers.dart';

void main() {
  testWidgets('DekkiActionBar opens help sheet and matches mockup semantics', (
    tester,
  ) async {
    final handle = tester.ensureSemantics();
    try {
      var primaryPressed = false;
      await tester.pumpWidget(
        buildDekkiTestApp(
          child: Padding(
            padding: const EdgeInsets.all(16),
            child: DekkiActionBar(
              actions: [
                DekkiActionSpec(
                  label: 'Pass 3 cards',
                  onPressed: () => primaryPressed = true,
                ),
              ],
              help: const DekkiHelpSpec(
                shortText: 'Pass left · 3 cards',
                sheetTitle: 'Passing in Hearts',
                sheetBody:
                    'Pick three cards to pass to the player on your left.',
              ),
            ),
          ),
        ),
      );

      await tester.tap(find.text('Pass 3 cards'));
      expect(primaryPressed, isTrue);

      final helpFinder = find.bySemanticsLabel(
        'Pass left · 3 cards. Passing in Hearts',
      );
      expect(helpFinder, findsOneWidget);

      await tester.tap(helpFinder);
      await tester.pumpAndSettle();

      expect(find.text('Passing in Hearts'), findsOneWidget);
      expect(
        find.text('Pick three cards to pass to the player on your left.'),
        findsOneWidget,
      );

      // Close via Escape key.
      await tester.sendKeyEvent(LogicalKeyboardKey.escape);
      await tester.pumpAndSettle();
      expect(find.text('Passing in Hearts'), findsNothing);
    } finally {
      handle.dispose();
    }
  });

  testWidgets(
    'showDekkiDetailsSheet focuses Close, closes on Escape, and returns focus',
    (tester) async {
      final openerFocus = FocusNode(debugLabel: 'OpenerSeat');
      addTearDown(openerFocus.dispose);

      await tester.pumpWidget(
        buildDekkiTestApp(
          child: Builder(
            builder: (context) {
              return Center(
                child: DekkiSeat(
                  playerName: 'Priya',
                  initials: 'P',
                  cardCount: 2,
                  focusNode: openerFocus,
                  onTap: () => showDekkiDetailsSheet(
                    context: context,
                    playerName: 'Priya',
                    initials: 'P',
                    statusSummary: 'to act · 2 cards',
                    openerFocusNode: openerFocus,
                    rows: const [
                      DekkiDetailRow(label: 'Stack', value: '1,240'),
                      DekkiDetailRow(label: 'Bet this street', value: '60'),
                    ],
                  ),
                ),
              );
            },
          ),
        ),
      );

      await tester.tap(find.byType(DekkiSeat));
      await tester.pumpAndSettle();

      expect(find.text('Priya'), findsOneWidget);
      expect(find.text('1,240'), findsOneWidget);

      // Focus moved to the Close button inside the sheet.
      final closeButton = find.byTooltip('Close');
      expect(closeButton, findsOneWidget);
      expect(FocusManager.instance.primaryFocus, isNot(equals(openerFocus)));

      // Escape dismisses the sheet and returns focus to the opener.
      await tester.sendKeyEvent(LogicalKeyboardKey.escape);
      await tester.pumpAndSettle();

      expect(find.text('1,240'), findsNothing);
      expect(openerFocus.hasFocus, isTrue);
    },
  );

  testWidgets('DekkiStatusBanner renders Sending, Stale, Waiting for host', (
    tester,
  ) async {
    await tester.pumpWidget(
      buildDekkiTestApp(
        child: const Column(
          children: [
            DekkiStatusBanner.sending(),
            DekkiStatusBanner.stale(),
            DekkiStatusBanner.waitingForHost(),
          ],
        ),
      ),
    );

    expect(find.text('Sending…'), findsOneWidget);
    expect(find.byType(CircularProgressIndicator), findsOneWidget);
    expect(find.text('Reconnecting… actions paused'), findsOneWidget);
    expect(find.text('Stale'), findsOneWidget);
    expect(find.text('Waiting for host'), findsOneWidget);
  });

  testWidgets('DekkiStatusBanner.sending respects reduced motion', (
    tester,
  ) async {
    await tester.pumpWidget(
      buildDekkiTestApp(
        disableAnimations: true,
        child: const DekkiStatusBanner.sending(),
      ),
    );

    expect(find.byType(CircularProgressIndicator), findsNothing);
    expect(find.byIcon(Icons.sync), findsOneWidget);
  });
}
