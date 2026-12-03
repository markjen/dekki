import 'package:dekki/api/gen/dekki/card/v1/big_two.pb.dart';
import 'package:dekki/api/gen/dekki/card/v1/commands.pb.dart';
import 'package:dekki/api/table_command_sync.dart';
import 'package:dekki/api/table_read_sync.dart';
import 'package:dekki/core/core.dart';
import 'package:dekki/features/table/table_screen.dart';
import 'package:dekki/games/bigtwo/bigtwo_table_adapter.dart';
import 'package:dekki/games/bigtwo/bigtwo_view_model.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import 'bigtwo_test_fakes.dart';

void main() {
  // Fan tiles and private-hand cards expose the card name as their
  // semantics label (`…, not playable` for unplayable fan cards), so
  // taps and order assertions go through the semantics tree rather than
  // the private tile widgets.
  Finder fanCard(PlayingCard card) =>
      find.bySemanticsLabel(RegExp('^${RegExp.escape(card.accessibleName)}'));

  // The hand cards in on-screen order, by their left edge.
  List<String> fanOrder(WidgetTester tester, List<PlayingCard> cards) {
    final positioned = [
      for (final card in cards)
        (label: card.shortLabel, x: tester.getTopLeft(fanCard(card)).dx),
    ]..sort((a, b) => a.x.compareTo(b.x));
    return positioned.map((entry) => entry.label).toList();
  }

  BigTwoCommand submittedBigTwo(ApplyCommandRequest request) =>
      request.act.bigTwo;

  List<PlayingCard> submittedCards(ApplyCommandRequest request) {
    return submittedBigTwo(request).playCards.cards
        .map(bigtwoWireCard)
        .whereType<PlayingCard>()
        .toList();
  }

  BigTwoTableAdapter adapterFor(
    BigTwoFakeServer server, {
    required TableReadSync reads,
    required TableCommandSync commands,
  }) => BigTwoTableAdapter(
    commands: commands,
    reads: reads,
    viewOf: (_) => server.bigtwo,
  );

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

  // The Group / Grouped ✓ chip in the row for [groupName] in the open
  // grouping sheet.
  Finder groupChip(WidgetTester tester, String groupName) {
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

  Future<void> toggleGroup(WidgetTester tester, String groupName) async {
    await tester.tap(groupChip(tester, groupName));
    await tester.pumpAndSettle();
  }

  Future<void> openGroupSheet(WidgetTester tester) async {
    await tester.tap(
      find.widgetWithText(FilledButton, 'Group by pattern · 5 groups'),
    );
    await tester.pumpAndSettle();
    expect(find.text('Group by pattern'), findsOneWidget);
    expect(
      find.text('Groups by rank pattern in your 13 · 5 groups'),
      findsOneWidget,
    );
  }

  group('hand: your 13', () {
    testWidgets('shows the hand sorted by Big Two order', (tester) async {
      final scenario = bigtwoHandScenario();
      final server = BigTwoFakeServer(
        session: scenario.session,
        bigtwo: scenario.view,
      );
      await showBigTwoTable(tester, server);

      expect(find.text('Your turn'), findsOneWidget);
      expect(find.text('Your lead'), findsOneWidget);
      expect(find.text('The opening play must include 3♦'), findsOneWidget);
      expect(
        fanOrder(tester, const [
          PlayingCard(CardRank.three, CardSuit.diamonds),
          PlayingCard(CardRank.three, CardSuit.clubs),
          PlayingCard(CardRank.five, CardSuit.spades),
          PlayingCard(CardRank.six, CardSuit.spades),
          PlayingCard(CardRank.eight, CardSuit.hearts),
          PlayingCard(CardRank.eight, CardSuit.spades),
          PlayingCard(CardRank.nine, CardSuit.diamonds),
          PlayingCard(CardRank.ten, CardSuit.hearts),
          PlayingCard(CardRank.jack, CardSuit.diamonds),
          PlayingCard(CardRank.queen, CardSuit.clubs),
          PlayingCard(CardRank.king, CardSuit.spades),
          PlayingCard(CardRank.ace, CardSuit.hearts),
          PlayingCard(CardRank.two, CardSuit.clubs),
        ]),
        [
          '3♦',
          '3♣',
          '5♠',
          '6♠',
          '8♥',
          '8♠',
          '9♦',
          '10♥',
          'J♦',
          'Q♣',
          'K♠',
          'A♥',
          '2♣',
        ],
      );
      expect(
        find.widgetWithText(FilledButton, 'Group by pattern · 5 groups'),
        findsOneWidget,
      );
      expect(find.widgetWithText(FilledButton, 'Play'), findsOneWidget);
      expect(
        tester
            .widget<FilledButton>(find.widgetWithText(FilledButton, 'Play'))
            .onPressed,
        isNull,
      );
      expect(find.widgetWithText(OutlinedButton, 'Pass'), findsNothing);
      expect(server.requests, isEmpty);
    });

    testWidgets('out of turn the play actions are absent', (tester) async {
      final scenario = bigtwoHandScenario(turnSeat: 0);
      final server = BigTwoFakeServer(
        session: scenario.session,
        bigtwo: scenario.view,
      );
      await showBigTwoTable(tester, server);

      expect(find.text('Priya is to act'), findsOneWidget);
      expect(find.widgetWithText(FilledButton, 'Play'), findsNothing);
      expect(find.widgetWithText(OutlinedButton, 'Pass'), findsNothing);
      final group = find.widgetWithText(
        FilledButton,
        'Group by pattern · 5 groups',
      );
      expect(group, findsOneWidget);
      expect(tester.widget<FilledButton>(group).onPressed, isNull);
    });

    testWidgets('selecting the pair of 3s names it and plays it', (
      tester,
    ) async {
      final scenario = bigtwoHandScenario();
      final server = BigTwoFakeServer(
        session: scenario.session,
        bigtwo: scenario.view,
      );
      await showBigTwoTable(tester, server);

      await dragSelect(
        tester,
        const PlayingCard(CardRank.three, CardSuit.diamonds),
        const PlayingCard(CardRank.three, CardSuit.clubs),
      );
      expect(
        find.widgetWithText(FilledButton, 'Play pair of 3s'),
        findsOneWidget,
      );
      await tester.tap(find.widgetWithText(FilledButton, 'Play pair of 3s'));
      await tester.pumpAndSettle();

      expect(server.requests, hasLength(1));
      expect(
        submittedBigTwo(server.requests.single).whichAction(),
        BigTwoCommand_Action.playCards,
      );
      expect(submittedCards(server.requests.single), [
        const PlayingCard(CardRank.three, CardSuit.diamonds),
        const PlayingCard(CardRank.three, CardSuit.clubs),
      ]);
    });

    testWidgets('a selection that is not a combination cannot play', (
      tester,
    ) async {
      final scenario = bigtwoHandScenario();
      final server = BigTwoFakeServer(
        session: scenario.session,
        bigtwo: scenario.view,
      );
      await showBigTwoTable(tester, server);

      await dragSelect(
        tester,
        const PlayingCard(CardRank.three, CardSuit.diamonds),
        const PlayingCard(CardRank.five, CardSuit.spades),
      );
      final play = find.widgetWithText(FilledButton, 'Not a combination');
      expect(play, findsOneWidget);
      expect(tester.widget<FilledButton>(play).onPressed, isNull);
      expect(server.requests, isEmpty);
    });

    testWidgets('a pair without the 3 of diamonds cannot open', (tester) async {
      final scenario = bigtwoHandScenario();
      final server = BigTwoFakeServer(
        session: scenario.session,
        bigtwo: scenario.view,
      );
      await showBigTwoTable(tester, server);

      await dragSelect(
        tester,
        const PlayingCard(CardRank.eight, CardSuit.hearts),
        const PlayingCard(CardRank.eight, CardSuit.spades),
      );
      final play = find.widgetWithText(FilledButton, 'Must include 3♦');
      expect(play, findsOneWidget);
      expect(tester.widget<FilledButton>(play).onPressed, isNull);
      expect(server.requests, isEmpty);
    });
  });

  group('group by pattern', () {
    testWidgets('grouping is exclusive per card', (tester) async {
      final scenario = bigtwoHandScenario();
      final server = BigTwoFakeServer(
        session: scenario.session,
        bigtwo: scenario.view,
      );
      await showBigTwoTable(tester, server);
      await openGroupSheet(tester);

      expect(find.text('Pair of 3s'), findsOneWidget);
      expect(find.text('Pair of 8s'), findsOneWidget);
      expect(find.text('Straight · 8–Q'), findsOneWidget);
      expect(find.text('8♥ or 8♠ · 9♦ 10♥ J♦ Q♣'), findsOneWidget);
      expect(find.text('Straight · 9–K'), findsOneWidget);
      expect(find.text('Straight · 10–A'), findsOneWidget);
      expect(
        find.text(
          'Grouping is only a view — nothing is played until you tap Play.',
        ),
        findsOneWidget,
      );

      await toggleGroup(tester, 'Pair of 3s');
      await toggleGroup(tester, 'Straight · 10–A');
      expect(find.text('Grouped ✓'), findsNWidgets(2));
      expect(
        find.text('2 groups set: Pair of 3s, Straight · 10–A'),
        findsOneWidget,
      );

      // Straight 9–K shares 10♥ J♦ Q♣ K♠ with straight 10–A: grouping
      // it drops 10–A, never splits it.
      await toggleGroup(tester, 'Straight · 9–K');
      expect(find.text('Grouped ✓'), findsNWidgets(2));
      expect(
        find.text('2 groups set: Pair of 3s, Straight · 9–K'),
        findsOneWidget,
      );
    });

    testWidgets('grouping a straight drops the pair sharing its 8s', (
      tester,
    ) async {
      final scenario = bigtwoHandScenario();
      final server = BigTwoFakeServer(
        session: scenario.session,
        bigtwo: scenario.view,
      );
      await showBigTwoTable(tester, server);
      await openGroupSheet(tester);

      await toggleGroup(tester, 'Pair of 8s');
      expect(find.text('Grouped ✓'), findsOneWidget);
      await toggleGroup(tester, 'Straight · 8–Q');
      expect(find.text('Grouped ✓'), findsOneWidget);
      expect(find.text('1 group set: Straight · 8–Q'), findsOneWidget);
    });

    testWidgets('the grouped combination becomes the pending play', (
      tester,
    ) async {
      final scenario = bigtwoHandScenario();
      final server = BigTwoFakeServer(
        session: scenario.session,
        bigtwo: scenario.view,
      );
      await showBigTwoTable(tester, server);
      await openGroupSheet(tester);

      await toggleGroup(tester, 'Pair of 3s');
      await tester.tap(find.byTooltip('Close'));
      await tester.pumpAndSettle();

      expect(
        find.widgetWithText(FilledButton, 'Play pair of 3s'),
        findsOneWidget,
      );
      await tester.tap(find.widgetWithText(FilledButton, 'Play pair of 3s'));
      await tester.pumpAndSettle();

      expect(server.requests, hasLength(1));
      expect(submittedCards(server.requests.single), [
        const PlayingCard(CardRank.three, CardSuit.diamonds),
        const PlayingCard(CardRank.three, CardSuit.clubs),
      ]);
    });
  });

  group('play: felt', () {
    testWidgets('shows the last play, its owner and who passed', (
      tester,
    ) async {
      final scenario = bigtwoPlayScenario();
      final server = BigTwoFakeServer(
        session: scenario.session,
        bigtwo: scenario.view,
      );
      await showBigTwoTable(tester, server);

      expect(find.text('Your turn'), findsOneWidget);
      expect(find.text('LAST PLAY · PRIYA'), findsOneWidget);
      expect(find.bySemanticsLabel('King of clubs'), findsOneWidget);
      expect(find.text('Single K♣ to beat'), findsOneWidget);
      expect(find.text('Sam and Jo passed'), findsOneWidget);
      expect(find.widgetWithText(OutlinedButton, 'Pass'), findsOneWidget);
      expect(find.widgetWithText(FilledButton, 'Play'), findsOneWidget);
      expect(server.requests, isEmpty);
    });

    testWidgets('selecting the ace beats the king and plays it', (
      tester,
    ) async {
      final scenario = bigtwoPlayScenario();
      final server = BigTwoFakeServer(
        session: scenario.session,
        bigtwo: scenario.view,
      );
      await showBigTwoTable(tester, server);

      await tester.tap(
        fanCard(const PlayingCard(CardRank.ace, CardSuit.hearts)),
      );
      await tester.pumpAndSettle();
      expect(find.widgetWithText(FilledButton, 'Play A♥'), findsOneWidget);
      await tester.tap(find.widgetWithText(FilledButton, 'Play A♥'));
      await tester.pumpAndSettle();

      expect(server.requests, hasLength(1));
      expect(submittedCards(server.requests.single), [
        const PlayingCard(CardRank.ace, CardSuit.hearts),
      ]);
    });

    testWidgets('passing submits a pass', (tester) async {
      final scenario = bigtwoPlayScenario();
      final server = BigTwoFakeServer(
        session: scenario.session,
        bigtwo: scenario.view,
      );
      await showBigTwoTable(tester, server);

      await tester.tap(find.widgetWithText(OutlinedButton, 'Pass'));
      await tester.pumpAndSettle();

      expect(server.requests, hasLength(1));
      expect(
        submittedBigTwo(server.requests.single).whichAction(),
        BigTwoCommand_Action.passTurn,
      );
    });

    testWidgets('player details show cards left and the last play', (
      tester,
    ) async {
      final scenario = bigtwoPlayScenario();
      final server = BigTwoFakeServer(
        session: scenario.session,
        bigtwo: scenario.view,
      );
      final harness = await showBigTwoTable(tester, server);
      final adapter = adapterFor(
        server,
        reads: harness.reads,
        commands: harness.commands,
      );

      TablePlayerDetails detailsFor(int sessionSeat) {
        final player = scenario.session.members.firstWhere(
          (member) => member.seatNumber == sessionSeat,
        );
        return adapter.playerDetails(scenario.session, player);
      }

      final priya = detailsFor(1);
      expect(priya.tag, '🂠 9');
      expect(priya.rows.map((row) => (row.label, row.value)), [
        ('Cards left', '9'),
        ('Last play', 'K♣'),
      ]);
      final sam = detailsFor(2);
      expect(sam.tag, 'Passed');
      expect(sam.rows.map((row) => (row.label, row.value)), [
        ('Cards left', '11'),
        ('Last play', 'Passed'),
      ]);
      final jo = detailsFor(3);
      expect(jo.tag, 'Passed');
      final rowan = detailsFor(4);
      expect(rowan.tag, '🂠 5');
      expect(rowan.rows.map((row) => (row.label, row.value)), [
        ('Cards left', '5'),
      ]);
    });
  });

  group('lead reset', () {
    testWidgets('announces the reset and offers no pass', (tester) async {
      final played = bigtwoPlayedTwoScenario();
      final server = BigTwoFakeServer(
        session: played.session,
        bigtwo: played.view,
      );
      final harness = await showBigTwoTable(tester, server);
      expect(find.text('LAST PLAY · YOU'), findsOneWidget);
      expect(find.text('Single 2♣ to beat'), findsOneWidget);

      final lead = bigtwoLeadScenario();
      server.session = lead.session;
      server.bigtwo = lead.view;
      await harness.reads.refresh();
      await tester.pumpAndSettle();

      expect(find.text('LAST PLAY · YOU'), findsNothing);
      expect(find.text('YOUR LEAD'), findsOneWidget);
      expect(
        find.text('All passed on your 2♣ · centre cleared'),
        findsOneWidget,
      );
      expect(find.widgetWithText(OutlinedButton, 'Pass'), findsNothing);

      await tester.tap(
        fanCard(const PlayingCard(CardRank.five, CardSuit.spades)),
      );
      await tester.pumpAndSettle();
      expect(find.widgetWithText(FilledButton, 'Play 5♠'), findsOneWidget);
    });

    testWidgets('a fresh lead at the start of the hand is not a reset', (
      tester,
    ) async {
      final scenario = bigtwoHandScenario();
      final server = BigTwoFakeServer(
        session: scenario.session,
        bigtwo: scenario.view,
      );
      await showBigTwoTable(tester, server);

      expect(find.text('YOUR LEAD'), findsNothing);
      expect(find.text('Your lead'), findsOneWidget);
      expect(find.text('The opening play must include 3♦'), findsOneWidget);
    });
  });

  group('finish', () {
    testWidgets('shows the finishing order and ready', (tester) async {
      final scenario = bigtwoFinishScenario();
      final server = BigTwoFakeServer(
        session: scenario.session,
        bigtwo: scenario.view,
      );
      await showBigTwoTable(tester, server);

      expect(find.text('Hand complete'), findsOneWidget);
      expect(find.text('Finish'), findsOneWidget);
      expect(find.text('Player'), findsOneWidget);
      expect(find.text('Cards left'), findsOneWidget);
      expect(find.text('1st'), findsOneWidget);
      expect(find.text('Jo'), findsWidgets);
      expect(find.text('2nd'), findsOneWidget);
      expect(find.text('You'), findsWidgets);
      expect(find.text('3rd'), findsOneWidget);
      expect(find.text('Priya'), findsWidgets);
      expect(find.text('4th'), findsOneWidget);
      expect(find.text('Sam'), findsWidgets);
      final ready = find.widgetWithText(FilledButton, 'Ready');
      expect(ready, findsOneWidget);
      expect(tester.widget<FilledButton>(ready).onPressed, isNotNull);
    });
  });

  group('following a pair', () {
    testWidgets('a lower pair does not beat the pair on the table', (
      tester,
    ) async {
      final scenario = bigtwoPairScenario();
      final server = BigTwoFakeServer(
        session: scenario.session,
        bigtwo: scenario.view,
      );
      await showBigTwoTable(tester, server);

      await tester.tap(
        fanCard(const PlayingCard(CardRank.five, CardSuit.diamonds)),
      );
      await tester.tap(
        fanCard(const PlayingCard(CardRank.five, CardSuit.clubs)),
      );
      await tester.pumpAndSettle();
      final play = find.widgetWithText(FilledButton, 'Doesn’t beat Pair of 9s');
      expect(play, findsOneWidget);
      expect(tester.widget<FilledButton>(play).onPressed, isNull);
      expect(server.requests, isEmpty);
    });

    testWidgets('grouping the lower pair still cannot beat the table', (
      tester,
    ) async {
      final scenario = bigtwoPairScenario();
      final server = BigTwoFakeServer(
        session: scenario.session,
        bigtwo: scenario.view,
      );
      await showBigTwoTable(tester, server);

      await tester.tap(
        find.widgetWithText(FilledButton, 'Group by pattern · 1 group'),
      );
      await tester.pumpAndSettle();
      await toggleGroup(tester, 'Pair of 5s');
      await tester.tap(find.byTooltip('Close'));
      await tester.pumpAndSettle();

      expect(
        find.widgetWithText(FilledButton, 'Doesn’t beat Pair of 9s'),
        findsOneWidget,
      );
      expect(server.requests, isEmpty);
    });
  });
}
