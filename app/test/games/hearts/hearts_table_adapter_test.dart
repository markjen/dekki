import 'dart:ui' as ui;

import 'package:dekki/api/gen/dekki/card/v1/commands.pb.dart';
import 'package:dekki/api/gen/dekki/card/v1/common.pb.dart' as wire;
import 'package:dekki/api/gen/dekki/card/v1/hearts.pb.dart';
import 'package:dekki/api/table_command_sync.dart';
import 'package:dekki/api/table_read_sync.dart';
import 'package:dekki/core/core.dart';
import 'package:dekki/features/table/table_screen.dart';
import 'package:dekki/games/hearts/hearts_table_adapter.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import 'hearts_test_fakes.dart';

void main() {
  // Fan tiles expose the card name as their semantics label
  // (`…, not playable` for unplayable fan cards), so taps and order
  // assertions go through the semantics tree rather than the private
  // tile widgets.
  Finder fanCard(PlayingCard card) =>
      find.bySemanticsLabel(RegExp('^${RegExp.escape(card.accessibleName)}'));

  HeartsCommand submittedHearts(ApplyCommandRequest request) =>
      request.act.hearts;

  const nineHearts = PlayingCard(CardRank.nine, CardSuit.hearts);
  const aceSpades = PlayingCard(CardRank.ace, CardSuit.spades);
  const queenSpades = PlayingCard(CardRank.queen, CardSuit.spades);
  const sixSpades = PlayingCard(CardRank.six, CardSuit.spades);
  const threeClubs = PlayingCard(CardRank.three, CardSuit.clubs);
  const kingHearts = PlayingCard(CardRank.king, CardSuit.hearts);

  group('pass', () {
    testWidgets('shows the pass direction and enables Pass at exactly 3', (
      tester,
    ) async {
      final scenario = heartsPassScenario();
      final server = HeartsFakeServer(
        session: scenario.session,
        hearts: scenario.view,
      );
      await showHeartsTable(tester, server);

      expect(find.text('Your turn'), findsOneWidget);
      expect(find.text('Pass 3 cards to Priya (on your left)'), findsOneWidget);
      expect(
        find.text(
          'Drag across to select · Pass is enabled once exactly 3 are picked',
        ),
        findsOneWidget,
      );
      final pass = find.widgetWithText(FilledButton, 'Pass 3 cards (0/3)');
      expect(pass, findsOneWidget);
      expect(tester.widget<FilledButton>(pass).onPressed, isNull);
      expect(server.requests, isEmpty);

      await tester.tap(fanCard(nineHearts));
      await tester.pump();
      await tester.tap(fanCard(aceSpades));
      await tester.pump();
      expect(
        find.widgetWithText(FilledButton, 'Pass 3 cards (2/3)'),
        findsOneWidget,
      );

      await tester.tap(fanCard(queenSpades));
      await tester.pump();
      final submit = find.widgetWithText(FilledButton, 'Pass 3 cards');
      expect(submit, findsOneWidget);
      expect(tester.widget<FilledButton>(submit).onPressed, isNotNull);

      await tester.tap(submit);
      await tester.pumpAndSettle();

      expect(server.requests, hasLength(1));
      final command = submittedHearts(server.requests.single);
      expect(command.whichAction(), HeartsCommand_Action.passCards);
      expect(command.passCards.cards, [
        heartsCard(wire.Rank.RANK_NINE, wire.Suit.SUIT_HEARTS),
        heartsCard(wire.Rank.RANK_ACE, wire.Suit.SUIT_SPADES),
        heartsCard(wire.Rank.RANK_QUEEN, wire.Suit.SUIT_SPADES),
      ]);
    });

    testWidgets('the fan caps the pass at three cards', (tester) async {
      final scenario = heartsPassScenario();
      final server = HeartsFakeServer(
        session: scenario.session,
        hearts: scenario.view,
      );
      await showHeartsTable(tester, server);

      for (final card in [nineHearts, aceSpades, queenSpades, sixSpades]) {
        await tester.tap(fanCard(card));
        await tester.pump();
      }
      // The fourth tap is refused: still exactly three selected.
      expect(find.widgetWithText(FilledButton, 'Pass 3 cards'), findsOneWidget);
      expect(
        find.widgetWithText(FilledButton, 'Pass 3 cards (3/3)'),
        findsNothing,
      );
      // Deselecting one drops back below three and disables Pass.
      await tester.tap(fanCard(nineHearts));
      await tester.pump();
      expect(
        find.widgetWithText(FilledButton, 'Pass 3 cards (2/3)'),
        findsOneWidget,
      );
    });

    testWidgets('drag-to-select across the 13-card fan shows the loupe', (
      tester,
    ) async {
      final scenario = heartsPassScenario();
      final server = HeartsFakeServer(
        session: scenario.session,
        hearts: scenario.view,
      );
      await showHeartsTable(tester, server);

      final fanRect = tester.getRect(find.byType(DekkiHandFan));
      final gesture = await tester.startGesture(
        Offset(fanRect.left + 12, fanRect.center.dy),
      );
      await tester.pump();

      // Loupe is visible during drag.
      expect(find.byKey(DekkiHandFan.loupeKey), findsOneWidget);

      // Slide across the fan; the pass limit caps selection at 3.
      for (var dx = 40.0; dx <= 240.0; dx += 30.0) {
        await gesture.moveTo(Offset(fanRect.left + dx, fanRect.center.dy));
        await tester.pump();
      }
      await gesture.up();
      await tester.pump();

      expect(find.byKey(DekkiHandFan.loupeKey), findsNothing);
      final submit = find.widgetWithText(FilledButton, 'Pass 3 cards');
      expect(submit, findsOneWidget);
      expect(tester.widget<FilledButton>(submit).onPressed, isNotNull);
    });

    testWidgets('an already-passed seat has no pass action', (tester) async {
      final scenario = heartsPassScenario(passed: [false, false, false, true]);
      final server = HeartsFakeServer(
        session: scenario.session,
        hearts: scenario.view,
      );
      await showHeartsTable(tester, server);

      expect(
        find.text('You passed — waiting for the other seats.'),
        findsOneWidget,
      );
      expect(find.widgetWithText(FilledButton, 'Pass 3 cards'), findsNothing);
    });

    testWidgets('a computer seat is marked in the pass lines', (tester) async {
      // Seat 1 holds a computer player (#1563): no member sits there,
      // the session lists it in computer_seats, and it has passed.
      final scenario = heartsPassScenario(passed: [true, false, false, false]);
      scenario.session.members.removeWhere((member) => member.seatNumber == 1);
      scenario.session.computerSeats.add(1);
      final server = HeartsFakeServer(
        session: scenario.session,
        hearts: scenario.view,
      );
      await showHeartsTable(tester, server);

      expect(
        find.text('Pass 3 cards to Seat 1 · Computer (on your left)'),
        findsOneWidget,
      );
      expect(find.text('Seat 1 · Computer passed'), findsOneWidget);
    });

    testWidgets('a hold hand shows the hold note and no pass action', (
      tester,
    ) async {
      final scenario = heartsHoldScenario();
      final server = HeartsFakeServer(
        session: scenario.session,
        hearts: scenario.view,
      );
      await showHeartsTable(tester, server);

      expect(find.text('Hold hand — no passing this hand.'), findsOneWidget);
      expect(find.widgetWithText(FilledButton, 'Pass 3 cards'), findsNothing);
    });

    testWidgets('passing advances to play', (tester) async {
      final scenario = heartsPassScenario();
      final server = HeartsFakeServer(
        session: scenario.session,
        hearts: scenario.view,
      );
      server.onApply = (request) {
        expect(
          submittedHearts(request).whichAction(),
          HeartsCommand_Action.passCards,
        );
        final next = heartsPlayScenario();
        server.session = next.session;
        server.hearts = next.view;
      };
      await showHeartsTable(tester, server);

      for (final card in [nineHearts, aceSpades, queenSpades]) {
        await tester.tap(fanCard(card));
        await tester.pump();
      }
      await tester.tap(find.widgetWithText(FilledButton, 'Pass 3 cards'));
      await tester.pumpAndSettle();

      expect(server.requests, hasLength(1));
      expect(find.text('TRICK 8'), findsOneWidget);
    });
  });

  group('play with legality explanations', () {
    testWidgets('shows the trick, the leader and the winner', (tester) async {
      final scenario = heartsPlayScenario();
      final server = HeartsFakeServer(
        session: scenario.session,
        hearts: scenario.view,
      );
      await showHeartsTable(tester, server);

      expect(find.text('Your turn'), findsOneWidget);
      expect(find.text('TRICK 8'), findsOneWidget);
      expect(find.text('♣ led by Priya'), findsOneWidget);
      expect(find.text('Sam is winning this trick'), findsOneWidget);
      expect(find.text('You · must follow ♣'), findsOneWidget);
      expect(find.bySemanticsLabel('Priya played 10 of clubs'), findsOneWidget);
      expect(
        find.bySemanticsLabel('Sam played Queen of clubs'),
        findsOneWidget,
      );
      expect(find.bySemanticsLabel('Jo played 6 of clubs'), findsOneWidget);
    });

    testWidgets(
      'tapping an unplayable card explains why, using the module reason',
      (tester) async {
        final scenario = heartsPlayScenario();
        final server = HeartsFakeServer(
          session: scenario.session,
          hearts: scenario.view,
        );
        await showHeartsTable(tester, server);

        // The unplayable cards are dimmed and struck through; the only
        // playable card is 3♣. Nothing is selected yet.
        final play = find.widgetWithText(FilledButton, 'Play a card');
        expect(play, findsOneWidget);
        expect(tester.widget<FilledButton>(play).onPressed, isNull);

        await tester.tap(fanCard(kingHearts));
        await tester.pump();
        expect(find.text('Can’t play K♥: Must follow ♣'), findsOneWidget);
        // Tapping an illegal card selects nothing.
        expect(
          find.widgetWithText(FilledButton, 'Play a card'),
          findsOneWidget,
        );

        await tester.tap(fanCard(threeClubs));
        await tester.pump();
        final submit = find.widgetWithText(FilledButton, 'Play 3♣');
        expect(submit, findsOneWidget);
        expect(tester.widget<FilledButton>(submit).onPressed, isNotNull);

        await tester.tap(submit);
        await tester.pumpAndSettle();
        expect(server.requests, hasLength(1));
        final command = submittedHearts(server.requests.single);
        expect(command.whichAction(), HeartsCommand_Action.playCard);
        expect(
          command.playCard,
          heartsCard(wire.Rank.RANK_THREE, wire.Suit.SUIT_CLUBS),
        );
      },
    );

    testWidgets('keyboard activation explains an unplayable card', (
      tester,
    ) async {
      final handle = tester.ensureSemantics();
      try {
        final scenario = heartsPlayScenario();
        final server = HeartsFakeServer(
          session: scenario.session,
          hearts: scenario.view,
        );
        await showHeartsTable(tester, server);

        // Tab through the table until the King of hearts tile is
        // focused, then press Enter: the module's reason appears.
        final king = find.bySemanticsLabel('King of hearts, not playable');
        var focused = false;
        for (var i = 0; i < 24 && !focused; i++) {
          await tester.sendKeyEvent(LogicalKeyboardKey.tab);
          await tester.pump();
          focused =
              tester.getSemantics(king).flagsCollection.isFocused ==
              ui.Tristate.isTrue;
        }
        expect(focused, isTrue);

        await tester.sendKeyEvent(LogicalKeyboardKey.enter);
        await tester.pump();
        expect(find.text('Can’t play K♥: Must follow ♣'), findsOneWidget);
      } finally {
        handle.dispose();
      }
    });

    testWidgets('screen readers hear playable and unplayable cards', (
      tester,
    ) async {
      final handle = tester.ensureSemantics();
      try {
        final scenario = heartsPlayScenario();
        final server = HeartsFakeServer(
          session: scenario.session,
          hearts: scenario.view,
        );
        await showHeartsTable(tester, server);

        expect(
          tester.getSemantics(
            find.bySemanticsLabel('King of hearts, not playable'),
          ),
          matchesSemantics(
            label: 'King of hearts, not playable',
            hasCheckedState: true,
            hasEnabledState: true,
            isEnabled: true,
            isFocusable: true,
            hasTapAction: true,
            hasFocusAction: true,
          ),
        );
        expect(
          tester.getSemantics(find.bySemanticsLabel('3 of clubs')),
          matchesSemantics(
            label: '3 of clubs',
            hasCheckedState: true,
            hasEnabledState: true,
            isEnabled: true,
            isFocusable: true,
            hasTapAction: true,
            hasFocusAction: true,
          ),
        );
      } finally {
        handle.dispose();
      }
    });

    testWidgets('keyboard Space toggles a playable card', (tester) async {
      final handle = tester.ensureSemantics();
      try {
        final scenario = heartsPlayScenario();
        final server = HeartsFakeServer(
          session: scenario.session,
          hearts: scenario.view,
        );
        await showHeartsTable(tester, server);

        // Tab to the 3♣ tile and press Space to select it.
        final three = find.bySemanticsLabel('3 of clubs');
        var focused = false;
        for (var i = 0; i < 24 && !focused; i++) {
          await tester.sendKeyEvent(LogicalKeyboardKey.tab);
          await tester.pump();
          focused =
              tester.getSemantics(three).flagsCollection.isFocused ==
              ui.Tristate.isTrue;
        }
        expect(focused, isTrue);

        await tester.sendKeyEvent(LogicalKeyboardKey.space);
        await tester.pump();
        expect(find.widgetWithText(FilledButton, 'Play 3♣'), findsOneWidget);
      } finally {
        handle.dispose();
      }
    });
  });

  group('trick felt', () {
    testWidgets('hearts broken, the leader and your played card', (
      tester,
    ) async {
      final scenario = heartsTrickScenario();
      final server = HeartsFakeServer(
        session: scenario.session,
        hearts: scenario.view,
      );
      await showHeartsTable(tester, server);

      expect(find.text('Sam is to act'), findsOneWidget);
      expect(find.text('TRICK 7 · hearts broken'), findsOneWidget);
      expect(find.text('♥ led by Jo'), findsOneWidget);
      expect(find.text('Priya is winning this trick'), findsOneWidget);
      expect(find.text('You played 8♥'), findsOneWidget);
      expect(find.bySemanticsLabel('Jo played 4 of hearts'), findsOneWidget);
      expect(
        find.bySemanticsLabel('Priya played Jack of hearts'),
        findsOneWidget,
      );
      expect(find.bySemanticsLabel('You played 8 of hearts'), findsOneWidget);
    });
  });

  group('scores', () {
    testWidgets('score shows the hand result and cumulative totals', (
      tester,
    ) async {
      final scenario = heartsScoreScenario();
      final server = HeartsFakeServer(
        session: scenario.session,
        hearts: scenario.view,
      );
      await showHeartsTable(tester, server);

      expect(find.text('Hand 5 complete'), findsOneWidget);
      expect(find.text('Priya — 11 this hand · 44 total'), findsOneWidget);
      expect(find.text('Sam — 5 this hand · 26 total'), findsOneWidget);
      expect(find.text('Jo — 4 this hand · 29 total'), findsOneWidget);
      expect(find.text('You — 6 this hand · 31 total'), findsOneWidget);
      expect(find.text('Lowest score wins · game to 100'), findsOneWidget);
      expect(find.text('You need 69 more · first to 100'), findsOneWidget);

      final ready = find.widgetWithText(FilledButton, 'Ready');
      expect(ready, findsOneWidget);
      expect(tester.widget<FilledButton>(ready).onPressed, isNotNull);
      expect(server.requests, isEmpty);
    });

    testWidgets('shooting the moon is called out', (tester) async {
      final scenario = heartsMoonScenario();
      final server = HeartsFakeServer(
        session: scenario.session,
        hearts: scenario.view,
      );
      await showHeartsTable(tester, server);

      expect(find.text('Hand 5 complete'), findsOneWidget);
      expect(
        find.text('Jo shot the moon! −26 for Jo, 0 for everyone else.'),
        findsOneWidget,
      );
      expect(find.text('Jo — -26 this hand · 25 total'), findsOneWidget);
      expect(find.text('Priya — 0 this hand · 33 total'), findsOneWidget);
    });

    testWidgets('match winner screen names the lowest total', (tester) async {
      final scenario = heartsMatchScenario();
      final server = HeartsFakeServer(
        session: scenario.session,
        hearts: scenario.view,
      );
      await showHeartsTable(tester, server);

      expect(find.text('You win the match!'), findsOneWidget);
      expect(find.text('You — 6 this hand · 87 total'), findsOneWidget);
      expect(find.text('Sam — 5 this hand · 104 total'), findsOneWidget);
      expect(find.text('Lowest score wins · game to 100'), findsOneWidget);
      expect(find.widgetWithText(FilledButton, 'Ready'), findsOneWidget);
    });
  });

  group('player details', () {
    test('seat tags and rows name score, this hand, cards left, played', () {
      final scenario = heartsTrickScenario();
      final server = HeartsFakeServer(
        session: scenario.session,
        hearts: scenario.view,
      );
      final reads = TableReadSync(
        sessionId: 'hearts-table',
        transport: server,
        tokens: _DetailsTokens(),
      );
      final commands = TableCommandSync(
        reads: reads,
        transport: server,
        tokens: _DetailsTokens(),
      );
      addTearDown(reads.dispose);
      final adapter = HeartsTableAdapter(
        commands: commands,
        reads: reads,
        viewOf: (_) => server.hearts,
      );

      TablePlayerDetails detailsFor(int seat) {
        final member = scenario.session.members.singleWhere(
          (member) => member.seatNumber == seat,
        );
        return adapter.playerDetails(scenario.session, member);
      }

      final priya = detailsFor(1);
      expect(priya.tag, 'Played J♥');
      expect(
        priya.rows.map((row) => (row.label, row.value)),
        containsAll([
          ('Score', '44'),
          ('This hand', '0'),
          ('Cards left', '6'),
          ('Played', 'J♥'),
        ]),
      );

      final sam = detailsFor(2);
      expect(sam.tag, '🂠 7');
      expect(
        sam.rows.map((row) => (row.label, row.value)),
        containsAll([('Score', '26'), ('This hand', '0'), ('Cards left', '7')]),
      );

      final jo = detailsFor(3);
      expect(jo.tag, 'Played 4♥');
      expect(
        jo.rows.map((row) => (row.label, row.value)),
        containsAll([
          ('Score', '29'),
          ('This hand', '4'),
          ('Cards left', '6'),
          ('Played', '4♥'),
        ]),
      );

      final rowan = detailsFor(4);
      expect(rowan.tag, 'Played 8♥');
      expect(
        rowan.rows.map((row) => (row.label, row.value)),
        containsAll([
          ('Score', '31'),
          ('This hand', '0'),
          ('Cards left', '6'),
          ('Played', '8♥'),
        ]),
      );
    });
  });
}

class _DetailsTokens implements TableTokenProvider {
  @override
  Future<String?> token({required bool refresh}) async => 'hearts-token';
}
