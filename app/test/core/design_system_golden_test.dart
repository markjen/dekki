import 'package:dekki/core/core.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import 'test_helpers.dart';

Widget _buildShowcase() {
  return SingleChildScrollView(
    child: Padding(
      padding: const EdgeInsets.all(16),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          const DekkiStatusBanner.sending(),
          const SizedBox(height: 6),
          const DekkiStatusBanner.stale(),
          const SizedBox(height: 6),
          const DekkiStatusBanner.waitingForHost(),
          const SizedBox(height: 12),
          ClipRRect(
            borderRadius: BorderRadius.circular(14),
            child: const DekkiFeltSurface(
              child: Padding(
                padding: EdgeInsets.all(12),
                child: Wrap(
                  spacing: 12,
                  runSpacing: 10,
                  alignment: WrapAlignment.center,
                  children: [
                    DekkiSeat(
                      playerName: 'Priya',
                      initials: 'P',
                      avatarColorIndex: 1,
                      cardCount: 2,
                      status: SeatStatus.toAct,
                      isDealer: true,
                      betAmount: 60,
                    ),
                    DekkiSeat(
                      playerName: 'Sam',
                      initials: 'S',
                      avatarColorIndex: 2,
                      cardCount: 2,
                      status: SeatStatus.folded,
                    ),
                    DekkiSeat(
                      playerName: 'Jo',
                      initials: 'J',
                      avatarColorIndex: 3,
                      cardCount: 2,
                      status: SeatStatus.allIn,
                      betAmount: 420,
                    ),
                    DekkiSeat(
                      playerName: 'Mia',
                      initials: 'M',
                      avatarColorIndex: 4,
                      cardCount: 2,
                      status: SeatStatus.away,
                    ),
                  ],
                ),
              ),
            ),
          ),
          const SizedBox(height: 14),
          const Wrap(
            spacing: 10,
            runSpacing: 10,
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
          const SizedBox(height: 14),
          DekkiHandFan(
            cards: const [
              PlayingCard(CardRank.ace, CardSuit.clubs),
              PlayingCard(CardRank.king, CardSuit.diamonds),
              PlayingCard(CardRank.jack, CardSuit.hearts),
              PlayingCard(CardRank.ten, CardSuit.spades),
              PlayingCard(CardRank.nine, CardSuit.spades),
            ],
            selectedCards: {const PlayingCard(CardRank.jack, CardSuit.hearts)},
            onSelectionChanged: (_) {},
          ),
          const SizedBox(height: 14),
          DekkiActionBar(
            actions: [
              DekkiActionSpec(label: 'Call 60', onPressed: () {}),
              DekkiActionSpec(
                label: 'Fold',
                variant: DekkiActionVariant.outlined,
                onPressed: () {},
              ),
            ],
            help: const DekkiHelpSpec(
              shortText: 'To act · 1,240',
              sheetTitle: 'Your turn',
              sheetBody: 'Call 60 to stay in the hand or fold.',
            ),
          ),
          const SizedBox(height: 14),
          Card(
            margin: EdgeInsets.zero,
            child: DekkiSheetContainer(
              title: 'Priya',
              subtitle: 'to act · 2 cards · dealer',
              onClose: () {},
              body: const Row(
                children: [
                  Expanded(child: Text('Stack')),
                  Text('1,240'),
                ],
              ),
            ),
          ),
        ],
      ),
    ),
  );
}

void main() {
  setUpAll(loadBundledRobotoFonts);

  final cases = <({String name, Brightness brightness, double scale})>[
    (name: 'light_1x', brightness: Brightness.light, scale: 1.0),
    (name: 'light_2x', brightness: Brightness.light, scale: 2.0),
    (name: 'dark_1x', brightness: Brightness.dark, scale: 1.0),
    (name: 'dark_2x', brightness: Brightness.dark, scale: 2.0),
  ];

  for (final tc in cases) {
    testWidgets('Design system golden (${tc.name})', (tester) async {
      final height = tc.scale > 1.5 ? 1120.0 : 880.0;
      tester.view.physicalSize = Size(420, height);
      tester.view.devicePixelRatio = 1.0;
      addTearDown(tester.view.reset);

      await tester.pumpWidget(
        buildDekkiTestApp(
          brightness: tc.brightness,
          textScaleFactor: tc.scale,
          disableAnimations: true,
          child: _buildShowcase(),
        ),
      );
      await tester.pumpAndSettle();

      await expectLater(
        find.byType(MaterialApp),
        matchesGoldenFile('goldens/design_system_${tc.name}.png'),
      );
    });
  }
}
