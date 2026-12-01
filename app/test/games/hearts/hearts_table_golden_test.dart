import 'package:dekki/core/core.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../../core/test_helpers.dart';
import 'hearts_test_fakes.dart';

void main() {
  setUpAll(loadBundledRobotoFonts);

  final cases = <({String name, Brightness brightness})>[
    for (final name in ['pass', 'play', 'trick', 'score', 'match'])
      for (final brightness in Brightness.values)
        (name: name, brightness: brightness),
  ];

  for (final tc in cases) {
    testWidgets('hearts golden (${tc.name}, ${tc.brightness.name})', (
      tester,
    ) async {
      tester.view.physicalSize = const Size(390, 844);
      tester.view.devicePixelRatio = 1.0;
      addTearDown(tester.view.reset);

      final scenario = switch (tc.name) {
        'pass' => heartsPassScenario(),
        'play' => heartsPlayScenario(),
        'trick' => heartsTrickScenario(),
        'score' => heartsScoreScenario(),
        'match' => heartsMatchScenario(),
        _ => throw StateError('unknown golden ${tc.name}'),
      };
      final server = HeartsFakeServer(
        session: scenario.session,
        hearts: scenario.view,
      );
      await showHeartsTable(tester, server, brightness: tc.brightness);
      if (tc.name == 'pass') {
        // The mockup shows three cards picked: 9♥ A♠ Q♠. Tap the
        // middle of each card's exposed strip: at phone width the
        // strip is ~26dp, so a tap at the semantics rect's centre
        // would land on the next card.
        final fanRect = tester.getRect(find.byType(DekkiHandFan));
        const cardCount = 13;
        final stepX =
            (fanRect.width - DekkiHandFan.defaultCardWidth) / (cardCount - 1);
        // Sorted fan order: J♣ 10♣ 7♣ 4♣ K♦ 8♦ 3♦ 9♥ 5♥ 2♥ A♠ Q♠ 6♠.
        for (final index in [7, 10, 11]) {
          await tester.tapAt(
            Offset(fanRect.left + index * stepX + stepX / 2, fanRect.center.dy),
          );
          await tester.pump();
        }
      }
      if (tc.name == 'play') {
        // The mockup shows the snackbar after tapping the unplayable K♥.
        await tester.tap(
          find.bySemanticsLabel(
            RegExp(
              '^${RegExp.escape(const PlayingCard(CardRank.king, CardSuit.hearts).accessibleName)}',
            ),
          ),
        );
        // Let the snackbar slide fully in before capturing.
        await tester.pumpAndSettle();
      }

      await expectLater(
        find.byType(MaterialApp),
        matchesGoldenFile(
          'goldens/hearts_${tc.name}_${tc.brightness.name}_1x.png',
        ),
      );
    });
  }
}
