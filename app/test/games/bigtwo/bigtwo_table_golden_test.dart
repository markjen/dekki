import 'package:dekki/core/core.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../../core/test_helpers.dart';
import 'bigtwo_test_fakes.dart';

void main() {
  setUpAll(loadBundledRobotoFonts);

  // Fan tiles expose the card name as their semantics label, so taps
  // and drags go through the semantics tree rather than the private
  // tile widgets.
  Finder fanCard(PlayingCard card) =>
      find.bySemanticsLabel(RegExp('^${RegExp.escape(card.accessibleName)}'));

  // Drag-to-select across the fan from [first]'s exposed strip to
  // [last]'s: the 13-card hand uses drag selection, and a press must
  // start on a card's exposed strip (the left few dp of its tile)
  // because the tiles overlap.
  Future<void> dragSelect(
    WidgetTester tester,
    PlayingCard first,
    PlayingCard last,
  ) async {
    final start = tester.getTopLeft(fanCard(first)) + const Offset(8, 40);
    final end = tester.getTopLeft(fanCard(last)) + const Offset(8, 40);
    await tester.dragFrom(start, end - start);
    await tester.pumpAndSettle();
  }

  Finder groupChip(String groupName) {
    final row = find.ancestor(
      of: find.text(groupName),
      matching: find.byType(Row),
    );
    return find.descendant(
      of: row,
      matching: find.byWidgetPredicate(
        (widget) => widget is FilledButton || widget is OutlinedButton,
      ),
    );
  }

  final cases = <({String name, Brightness brightness})>[
    for (final name in ['hand', 'groups', 'play', 'lead', 'finish'])
      for (final brightness in Brightness.values)
        (name: name, brightness: brightness),
  ];

  for (final tc in cases) {
    testWidgets('bigtwo golden (${tc.name}, ${tc.brightness.name})', (
      tester,
    ) async {
      tester.view.physicalSize = const Size(390, 844);
      tester.view.devicePixelRatio = 1.0;
      addTearDown(tester.view.reset);

      final scenario = switch (tc.name) {
        // The lead screen needs the adapter to have seen the 2♣ on the
        // table first, so it starts from the played-two state.
        'lead' => bigtwoPlayedTwoScenario(),
        'play' => bigtwoPlayScenario(),
        'finish' => bigtwoFinishScenario(),
        _ => bigtwoHandScenario(),
      };
      final server = BigTwoFakeServer(
        session: scenario.session,
        bigtwo: scenario.view,
      );
      final harness = await showBigTwoTable(
        tester,
        server,
        brightness: tc.brightness,
      );
      if (tc.name == 'hand') {
        await dragSelect(
          tester,
          const PlayingCard(CardRank.three, CardSuit.diamonds),
          const PlayingCard(CardRank.three, CardSuit.clubs),
        );
      }
      if (tc.name == 'groups') {
        await tester.tap(
          find.widgetWithText(FilledButton, 'Group by pattern · 5 groups'),
        );
        await tester.pumpAndSettle();
        await tester.tap(groupChip('Pair of 3s'));
        await tester.pumpAndSettle();
        await tester.tap(groupChip('Straight · 10–A'));
        await tester.pumpAndSettle();
      }
      if (tc.name == 'play') {
        await tester.tap(
          fanCard(const PlayingCard(CardRank.ace, CardSuit.hearts)),
        );
        await tester.pumpAndSettle();
      }
      if (tc.name == 'lead') {
        final lead = bigtwoLeadScenario();
        server.session = lead.session;
        server.bigtwo = lead.view;
        await harness.reads.refresh();
        await tester.pumpAndSettle();
        await tester.tap(
          fanCard(const PlayingCard(CardRank.five, CardSuit.spades)),
        );
        await tester.pumpAndSettle();
      }

      await expectLater(
        find.byType(MaterialApp),
        matchesGoldenFile(
          'goldens/bigtwo_${tc.name}_${tc.brightness.name}_1x.png',
        ),
      );
    });
  }
}
