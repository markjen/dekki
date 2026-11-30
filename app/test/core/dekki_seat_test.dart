import 'package:dekki/core/core.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import 'test_helpers.dart';

void main() {
  testWidgets('DekkiSeat renders status tags, dealer disc, and bet chip', (
    tester,
  ) async {
    var tapped = false;
    await tester.pumpWidget(
      buildDekkiTestApp(
        child: DekkiFeltSurface(
          child: Wrap(
            children: [
              DekkiSeat(
                playerName: 'Priya',
                initials: 'P',
                cardCount: 2,
                status: SeatStatus.toAct,
                isDealer: true,
                betAmount: 60,
                onTap: () => tapped = true,
              ),
              const DekkiSeat(
                playerName: 'Sam',
                initials: 'S',
                cardCount: 2,
                status: SeatStatus.folded,
              ),
              const DekkiSeat(
                playerName: 'Jo',
                initials: 'J',
                cardCount: 2,
                status: SeatStatus.allIn,
                betAmount: 420,
              ),
              const DekkiSeat(
                playerName: 'Mia',
                initials: 'M',
                cardCount: 2,
                status: SeatStatus.away,
              ),
            ],
          ),
        ),
      ),
    );

    expect(find.text('To act'), findsOneWidget);
    expect(find.byType(DrawnTriangle), findsOneWidget);
    expect(find.text('Folded'), findsOneWidget);
    expect(find.byType(DrawnCross), findsOneWidget);
    expect(find.text('All-in'), findsOneWidget);
    expect(find.text('Away'), findsOneWidget);
    expect(find.text('D'), findsOneWidget);
    expect(find.text('60'), findsOneWidget);
    expect(find.text('420'), findsOneWidget);

    await tester.tap(find.text('P'));
    expect(tapped, isTrue);
  });

  testWidgets('DekkiSeat guarantees 48dp tap target even in compact mode', (
    tester,
  ) async {
    await tester.pumpWidget(
      buildDekkiTestApp(
        child: const Center(
          child: DekkiSeat(
            playerName: 'Leo',
            initials: 'L',
            cardCount: 2,
            compact: true,
          ),
        ),
      ),
    );

    final size = tester.getSize(find.byType(DekkiSeat));
    expect(size.width, greaterThanOrEqualTo(48));
    expect(size.height, greaterThanOrEqualTo(48));
    expect(find.byType(DrawnCardBack), findsOneWidget);
    expect(find.text('2'), findsOneWidget);
  });

  testWidgets('DekkiSeat screen-reader labels match the mockups', (
    tester,
  ) async {
    final handle = tester.ensureSemantics();
    try {
      await tester.pumpWidget(
        buildDekkiTestApp(
          child: const Column(
            children: [
              DekkiSeat(
                playerName: 'Priya',
                initials: 'P',
                cardCount: 2,
                status: SeatStatus.toAct,
                betAmount: 60,
                isDealer: true,
              ),
              DekkiSeat(
                playerName: 'Sam',
                initials: 'S',
                cardCount: 2,
                status: SeatStatus.folded,
              ),
            ],
          ),
        ),
      );

      expect(
        find.bySemanticsLabel('Priya, to act, 2 cards, bet 60, dealer'),
        findsOneWidget,
      );
      expect(find.bySemanticsLabel('Sam, folded'), findsOneWidget);
    } finally {
      handle.dispose();
    }
  });
}
