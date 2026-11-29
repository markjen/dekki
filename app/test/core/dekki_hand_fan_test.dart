import 'package:dekki/core/core.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import 'test_helpers.dart';

const List<PlayingCard> _thirteenCards = <PlayingCard>[
  PlayingCard(CardRank.two, CardSuit.spades),
  PlayingCard(CardRank.ace, CardSuit.clubs),
  PlayingCard(CardRank.queen, CardSuit.spades),
  PlayingCard(CardRank.nine, CardSuit.clubs),
  PlayingCard(CardRank.four, CardSuit.clubs),
  PlayingCard(CardRank.king, CardSuit.diamonds),
  PlayingCard(CardRank.ten, CardSuit.diamonds),
  PlayingCard(CardRank.six, CardSuit.diamonds),
  PlayingCard(CardRank.ace, CardSuit.hearts),
  PlayingCard(CardRank.jack, CardSuit.hearts),
  PlayingCard(CardRank.seven, CardSuit.hearts),
  PlayingCard(CardRank.three, CardSuit.hearts),
  PlayingCard(CardRank.eight, CardSuit.spades),
];

const List<PlayingCard> _fiveCards = <PlayingCard>[
  PlayingCard(CardRank.nine, CardSuit.spades),
  PlayingCard(CardRank.ace, CardSuit.clubs),
  PlayingCard(CardRank.king, CardSuit.diamonds),
  PlayingCard(CardRank.jack, CardSuit.hearts),
  PlayingCard(CardRank.ten, CardSuit.spades),
];

void main() {
  test('DekkiHandFan drag threshold matches 48dp strip rule', () {
    // 328dp fan with 56dp cards: 5–6 cards >= 48dp (tap-only), 7+ < 48dp (drag).
    expect(DekkiHandFan.usesDragToSelect(cardCount: 5, fanWidth: 328), isFalse);
    expect(DekkiHandFan.usesDragToSelect(cardCount: 6, fanWidth: 328), isFalse);
    expect(DekkiHandFan.usesDragToSelect(cardCount: 7, fanWidth: 328), isTrue);
    expect(DekkiHandFan.usesDragToSelect(cardCount: 13, fanWidth: 328), isTrue);
  });

  testWidgets('DekkiHandFan sorts cards and supports tap toggling + limit', (
    tester,
  ) async {
    var selected = <PlayingCard>{};
    await tester.pumpWidget(
      buildDekkiTestApp(
        child: StatefulBuilder(
          builder: (context, setState) {
            return SizedBox(
              width: 328,
              child: DekkiHandFan(
                cards: _fiveCards,
                selectedCards: selected,
                maxSelection: 2,
                onSelectionChanged: (next) => setState(() => selected = next),
              ),
            );
          },
        ),
      ),
    );

    final aceClubs = find.bySemanticsLabel('Ace of clubs');
    final kingDiamonds = find.bySemanticsLabel('King of diamonds');
    final jackHearts = find.bySemanticsLabel('Jack of hearts');

    // Sorted left-to-right: A♣ before K♦ before J♥.
    expect(
      tester.getTopLeft(aceClubs).dx,
      lessThan(tester.getTopLeft(kingDiamonds).dx),
    );
    expect(
      tester.getTopLeft(kingDiamonds).dx,
      lessThan(tester.getTopLeft(jackHearts).dx),
    );

    await tester.tap(aceClubs);
    await tester.pump();
    expect(selected, {const PlayingCard(CardRank.ace, CardSuit.clubs)});

    await tester.tap(kingDiamonds);
    await tester.pump();
    expect(selected.length, 2);

    // Selection limit of 2 blocks a third card.
    await tester.tap(jackHearts);
    await tester.pump();
    expect(selected.length, 2);

    // Tapping a selected card toggles it off.
    await tester.tap(aceClubs);
    await tester.pump();
    expect(selected, {const PlayingCard(CardRank.king, CardSuit.diamonds)});
  });

  testWidgets(
    'DekkiHandFan drag-to-select shows loupe and respects selection limit',
    (tester) async {
      var selected = <PlayingCard>{};
      await tester.pumpWidget(
        buildDekkiTestApp(
          child: StatefulBuilder(
            builder: (context, setState) {
              return Padding(
                padding: const EdgeInsets.only(top: 80),
                child: SizedBox(
                  width: 328,
                  child: DekkiHandFan(
                    cards: _thirteenCards,
                    selectedCards: selected,
                    maxSelection: 3,
                    onSelectionChanged: (next) =>
                        setState(() => selected = next),
                  ),
                ),
              );
            },
          ),
        ),
      );

      final fanRect = tester.getRect(find.byType(DekkiHandFan));
      final gesture = await tester.startGesture(
        Offset(fanRect.left + 12, fanRect.center.dy),
      );
      await tester.pump();

      // Loupe is visible during drag.
      expect(find.byKey(DekkiHandFan.loupeKey), findsOneWidget);
      expect(selected.length, 1);

      // Slide across multiple cards; maxSelection caps at 3.
      for (var dx = 24.0; dx <= 200.0; dx += 22.0) {
        await gesture.moveTo(Offset(fanRect.left + dx, fanRect.center.dy));
        await tester.pump();
      }
      expect(selected.length, 3);

      await gesture.up();
      await tester.pump();

      // Loupe hides on release.
      expect(find.byKey(DekkiHandFan.loupeKey), findsNothing);
    },
  );

  testWidgets('DekkiHandFan supports keyboard checkbox selection', (
    tester,
  ) async {
    final handle = tester.ensureSemantics();
    try {
      var selected = <PlayingCard>{};
      await tester.pumpWidget(
        buildDekkiTestApp(
          child: StatefulBuilder(
            builder: (context, setState) {
              return SizedBox(
                width: 328,
                child: DekkiHandFan(
                  cards: _fiveCards,
                  selectedCards: selected,
                  onSelectionChanged: (next) => setState(() => selected = next),
                ),
              );
            },
          ),
        ),
      );

      // Tab to the first card (Ace of clubs) and press Space to toggle it on.
      await tester.sendKeyEvent(LogicalKeyboardKey.tab);
      await tester.pump();
      await tester.sendKeyEvent(LogicalKeyboardKey.space);
      await tester.pump();

      expect(selected, {const PlayingCard(CardRank.ace, CardSuit.clubs)});
      expect(
        tester.getSemantics(find.bySemanticsLabel('Ace of clubs')),
        matchesSemantics(
          label: 'Ace of clubs',
          hasCheckedState: true,
          isChecked: true,
          hasEnabledState: true,
          isEnabled: true,
          isFocusable: true,
          isFocused: true,
          hasTapAction: true,
          hasFocusAction: true,
        ),
      );

      // Press Enter to toggle it back off.
      await tester.sendKeyEvent(LogicalKeyboardKey.enter);
      await tester.pump();
      expect(selected, isEmpty);
    } finally {
      handle.dispose();
    }
  });
}
