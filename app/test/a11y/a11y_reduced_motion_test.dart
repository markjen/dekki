/// Reduced motion: with animations disabled, screens render without
/// motion and without errors (#115, docs/user-flows.md: "Respect
/// reduced motion").
library;

import 'package:dekki/core/core.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../core/test_helpers.dart';
import '../games/hearts/hearts_test_fakes.dart';
import 'a11y_test_helpers.dart';

void main() {
  setUpAll(loadBundledRobotoFonts);

  group('reduced motion', () {
    testWidgets('sending banner shows a static icon, not a spinner', (
      tester,
    ) async {
      await tester.pumpWidget(
        buildDekkiTestApp(
          disableAnimations: true,
          child: const DekkiStatusBanner.sending(),
        ),
      );
      await tester.pumpAndSettle();
      expect(find.byType(CircularProgressIndicator), findsNothing);
      expect(find.byIcon(Icons.sync), findsOneWidget);
      expect(tester.takeException(), isNull);
    });

    testWidgets('sending banner shows a spinner without reduced motion', (
      tester,
    ) async {
      await tester.pumpWidget(
        buildDekkiTestApp(child: const DekkiStatusBanner.sending()),
      );
      // No pumpAndSettle: the spinner animates forever, so the test
      // would time out waiting for it to settle.
      await tester.pump();
      expect(find.byType(CircularProgressIndicator), findsOneWidget);
      expect(tester.takeException(), isNull);
    });

    testWidgets('stale banner is a live region with text, not colour alone', (
      tester,
    ) async {
      final handle = tester.ensureSemantics();
      try {
        await tester.pumpWidget(
          buildDekkiTestApp(
            disableAnimations: true,
            child: const DekkiStatusBanner.stale(),
          ),
        );
        await tester.pumpAndSettle();
        expect(
          find.bySemanticsLabel('Reconnecting… actions paused, Stale'),
          findsOneWidget,
        );
        expect(find.text('Stale'), findsOneWidget);
        expect(tester.takeException(), isNull);
      } finally {
        handle.dispose();
      }
    });

    testWidgets('hand fan selection has no animation with reduced motion', (
      tester,
    ) async {
      var selected = <PlayingCard>{};
      const card = PlayingCard(CardRank.ace, CardSuit.spades);
      final handle = tester.ensureSemantics();
      try {
        await tester.pumpWidget(
          buildDekkiTestApp(
            disableAnimations: true,
            child: Center(
              child: SizedBox(
                width: 360,
                child: DekkiHandFan(
                  cards: const [card],
                  selectedCards: selected,
                  onSelectionChanged: (next) => selected = next.toSet(),
                ),
              ),
            ),
          ),
        );
        await tester.pumpAndSettle();
        // The card label carries legality too ("Ace of spades, playable"),
        // so match by pattern rather than by exact label.
        await tester.tap(find.bySemanticsLabel(RegExp('Ace of spades')));
        await tester.pump();
        expect(selected, {card});
        expect(tester.takeException(), isNull);
      } finally {
        handle.dispose();
      }
    });

    testWidgets('hearts table renders with animations disabled', (
      tester,
    ) async {
      setPhoneSize(tester);
      final scenario = heartsPlayScenario();
      await showHeartsTable(
        tester,
        HeartsFakeServer(session: scenario.session, hearts: scenario.view),
      );
      // The show* helpers already pump with disableAnimations: true.
      expect(tester.takeException(), isNull);
    });
  });
}
