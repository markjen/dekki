import 'package:dekki/core/core.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import 'test_helpers.dart';

void main() {
  testWidgets('SuitPip draws every suit without a font glyph', (tester) async {
    await tester.pumpWidget(
      buildDekkiTestApp(
        child: const Row(
          children: [
            SuitPip(suit: CardSuit.clubs, size: 16, color: Colors.black),
            SuitPip(suit: CardSuit.diamonds, size: 16, color: Colors.red),
            SuitPip(suit: CardSuit.hearts, size: 16, color: Colors.red),
            SuitPip(suit: CardSuit.spades, size: 16, color: Colors.black),
          ],
        ),
      ),
    );

    expect(find.byType(SuitPip), findsNWidgets(4));
    expect(find.byType(CustomPaint), findsWidgets);
    // No text glyph is involved: the pip must not render as a Text widget.
    expect(find.text('♣'), findsNothing);
    expect(find.text('♦'), findsNothing);
    expect(find.text('♥'), findsNothing);
    expect(find.text('♠'), findsNothing);
  });

  testWidgets('drawn status marks render without font glyphs', (tester) async {
    await tester.pumpWidget(
      buildDekkiTestApp(
        child: const Row(
          children: [
            DrawnCheck(size: 10, color: Colors.black),
            DrawnTriangle(size: 10, color: Colors.black),
            DrawnCross(size: 10, color: Colors.black),
            DrawnCardBack(width: 8, height: 11, color: Colors.black),
          ],
        ),
      ),
    );

    expect(find.byType(DrawnCheck), findsOneWidget);
    expect(find.byType(DrawnTriangle), findsOneWidget);
    expect(find.byType(DrawnCross), findsOneWidget);
    expect(find.byType(DrawnCardBack), findsOneWidget);
    expect(find.text('✓'), findsNothing);
    expect(find.text('▶'), findsNothing);
    expect(find.text('✕'), findsNothing);
    expect(find.text('🂠'), findsNothing);
  });

  testWidgets('DekkiPlayingCard shows a drawn pip, not a text glyph', (
    tester,
  ) async {
    await tester.pumpWidget(
      buildDekkiTestApp(
        child: const DekkiPlayingCard(
          card: PlayingCard(CardRank.ace, CardSuit.spades),
        ),
      ),
    );

    expect(find.byType(SuitPip), findsOneWidget);
    expect(find.text('♠'), findsNothing);
    expect(find.text('A'), findsOneWidget);
  });
}
