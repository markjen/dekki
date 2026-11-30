import 'package:dekki/core/core.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import 'test_helpers.dart';

void main() {
  test('PlayingCard.sortHand follows Hearts/Euchre and Big Two rules', () {
    const cards = <PlayingCard>[
      PlayingCard(CardRank.two, CardSuit.spades),
      PlayingCard(CardRank.three, CardSuit.diamonds),
      PlayingCard(CardRank.ace, CardSuit.clubs),
      PlayingCard(CardRank.three, CardSuit.spades),
      PlayingCard(CardRank.king, CardSuit.clubs),
      PlayingCard(CardRank.two, CardSuit.diamonds),
    ];

    final suitSorted = PlayingCard.sortHand(cards, HandSortOrder.suitHighToLow);
    expect(
      suitSorted.map((c) => c.shortLabel).toList(),
      equals(['A♣', 'K♣', '3♦', '2♦', '3♠', '2♠']),
    );

    final bigTwoSorted = PlayingCard.sortHand(cards, HandSortOrder.bigTwoRank);
    expect(
      bigTwoSorted.map((c) => c.shortLabel).toList(),
      equals(['3♦', '3♠', 'K♣', 'A♣', '2♦', '2♠']),
    );
  });

  testWidgets('DekkiPlayingCard renders states and mockup semantics', (
    tester,
  ) async {
    final handle = tester.ensureSemantics();
    try {
      await tester.pumpWidget(
        buildDekkiTestApp(
          child: const Row(
            children: [
              DekkiPlayingCard(
                card: PlayingCard(CardRank.ace, CardSuit.clubs),
                state: PlayingCardVisualState.playable,
              ),
              DekkiPlayingCard(
                card: PlayingCard(CardRank.king, CardSuit.hearts),
                state: PlayingCardVisualState.unplayable,
              ),
              DekkiPlayingCard(
                card: PlayingCard(CardRank.queen, CardSuit.spades),
                state: PlayingCardVisualState.selected,
                showSelectedCheck: true,
              ),
              DekkiPlayingCard(faceDown: true),
            ],
          ),
        ),
      );

      expect(find.bySemanticsLabel('Ace of clubs, playable'), findsOneWidget);
      expect(
        find.bySemanticsLabel('King of hearts, not playable'),
        findsOneWidget,
      );
      expect(
        find.bySemanticsLabel('Queen of spades, selected'),
        findsOneWidget,
      );
      expect(find.bySemanticsLabel('Face-down card'), findsOneWidget);
      expect(find.byType(DrawnCheck), findsOneWidget);
      expect(find.byType(SuitPip), findsNWidgets(3));
    } finally {
      handle.dispose();
    }
  });

  testWidgets('DekkiPlayingCard respects reduced motion', (tester) async {
    await tester.pumpWidget(
      buildDekkiTestApp(
        disableAnimations: true,
        child: const DekkiPlayingCard(
          card: PlayingCard(CardRank.ace, CardSuit.spades),
          state: PlayingCardVisualState.selected,
        ),
      ),
    );

    final container = tester.widget<AnimatedContainer>(
      find.byType(AnimatedContainer),
    );
    expect(container.duration, Duration.zero);
  });
}
