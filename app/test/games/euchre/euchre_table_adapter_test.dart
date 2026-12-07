import 'package:dekki/api/gen/dekki/card/v1/commands.pb.dart';
import 'package:dekki/api/gen/dekki/card/v1/common.pb.dart' as wire;
import 'package:dekki/api/gen/dekki/card/v1/euchre.pb.dart';
import 'package:dekki/api/table_command_sync.dart';
import 'package:dekki/api/table_read_sync.dart';
import 'package:dekki/core/core.dart';
import 'package:dekki/features/table/table_screen.dart';
import 'package:dekki/games/euchre/euchre_table_adapter.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import 'euchre_test_fakes.dart';

void main() {
  // Fan tiles and private-hand cards expose the card name as their
  // semantics label (`…, not playable` for unplayable fan cards), so
  // taps and order assertions go through the semantics tree rather than
  // the private tile widgets.
  Finder fanCard(PlayingCard card) =>
      find.bySemanticsLabel(RegExp('^${RegExp.escape(card.accessibleName)}'));

  // The hand cards in on-screen order, by their left edge. The
  // scenarios used here put no cards in the centre, so every matching
  // semantics node is a hand card.
  List<String> fanOrder(WidgetTester tester, List<PlayingCard> cards) {
    final positioned = [
      for (final card in cards)
        (label: card.shortLabel, x: tester.getTopLeft(fanCard(card)).dx),
    ]..sort((a, b) => a.x.compareTo(b.x));
    return positioned.map((entry) => entry.label).toList();
  }

  EuchreCommand submittedEuchre(ApplyCommandRequest request) =>
      request.act.euchre;

  group('round 1: call trump', () {
    testWidgets('shows the upcard, passed players and the call actions', (
      tester,
    ) async {
      final server = EuchreFakeServer(
        session: euchreRoundOneScenario().session,
        euchre: euchreRoundOneScenario().view,
      );
      await showEuchreTable(tester, server);

      expect(find.text('Your turn'), findsOneWidget);
      expect(find.text('You + Sam vs Priya + Jo · turned up:'), findsOneWidget);
      expect(find.bySemanticsLabel('Jack of diamonds'), findsOneWidget);
      expect(find.text('Priya, Sam and Jo passed'), findsOneWidget);
      expect(
        find.text("Order up: make diamonds (the upcard's suit) trump"),
        findsOneWidget,
      );
      expect(find.byType(Switch), findsOneWidget);
      expect(find.widgetWithText(FilledButton, 'Pick it up'), findsOneWidget);
      expect(find.widgetWithText(OutlinedButton, 'Pass'), findsOneWidget);
      expect(server.requests, isEmpty);
    });

    testWidgets('out of turn the call actions are absent', (tester) async {
      final scenario = euchreRoundOneScenario(turnSeat: 1);
      final server = EuchreFakeServer(
        session: scenario.session,
        euchre: scenario.view,
      );
      await showEuchreTable(tester, server);

      expect(find.text('Priya is to act'), findsOneWidget);
      expect(find.widgetWithText(FilledButton, 'Pick it up'), findsNothing);
      expect(find.widgetWithText(OutlinedButton, 'Pass'), findsNothing);
      expect(find.byType(Switch), findsNothing);
    });

    testWidgets('ordering up advances to the dealer discard', (tester) async {
      final scenario = euchreRoundOneScenario();
      final server = EuchreFakeServer(
        session: scenario.session,
        euchre: scenario.view,
      );
      server.onApply = (request) {
        expect(
          submittedEuchre(request).whichAction(),
          EuchreCommand_Action.orderUp,
        );
        final next = euchreDiscardScenario();
        server.session = next.session;
        server.euchre = next.view;
      };
      await showEuchreTable(tester, server);

      await tester.tap(find.widgetWithText(FilledButton, 'Pick it up'));
      await tester.pumpAndSettle();

      expect(server.requests, hasLength(1));
      expect(
        find.text('You picked up J♦. ♦ Diamonds is trump.'),
        findsOneWidget,
      );
      expect(
        find.text('Trump: A♦ K♦ J♦ · tap one card to discard'),
        findsOneWidget,
      );
    });

    testWidgets('passing submits a pass', (tester) async {
      final scenario = euchreRoundOneScenario();
      final server = EuchreFakeServer(
        session: scenario.session,
        euchre: scenario.view,
      );
      await showEuchreTable(tester, server);

      await tester.tap(find.widgetWithText(OutlinedButton, 'Pass'));
      await tester.pumpAndSettle();

      expect(server.requests, hasLength(1));
      expect(
        submittedEuchre(server.requests.single).whichAction(),
        EuchreCommand_Action.pass,
      );
    });
  });

  group('going alone', () {
    testWidgets('switch asks for confirmation before arming', (tester) async {
      final scenario = euchreRoundOneScenario();
      final server = EuchreFakeServer(
        session: scenario.session,
        euchre: scenario.view,
      );
      await showEuchreTable(tester, server);

      await tester.tap(find.byType(Switch));
      await tester.pumpAndSettle();
      expect(find.text('Go alone this hand?'), findsOneWidget);
      expect(
        find.text(
          'Sam sits out. Take all 5 tricks alone for 4 points; '
          '3 or 4 tricks still score 1; fewer than 3 and '
          'Priya + Jo score 2.',
        ),
        findsOneWidget,
      );

      await tester.tap(find.widgetWithText(OutlinedButton, 'Play with Sam'));
      await tester.pumpAndSettle();
      expect(find.text('Go alone this hand?'), findsNothing);
      expect(tester.widget<Switch>(find.byType(Switch)).value, isFalse);
      expect(server.requests, isEmpty);

      await tester.tap(find.byType(Switch));
      await tester.pumpAndSettle();
      await tester.tap(find.text('Go alone').last);
      await tester.pumpAndSettle();
      expect(find.text('Go alone this hand?'), findsNothing);
      expect(tester.widget<Switch>(find.byType(Switch)).value, isTrue);
      expect(server.requests, isEmpty);
    });

    testWidgets('armed choice submits directly at the declare-alone step', (
      tester,
    ) async {
      final scenario = euchreRoundOneScenario();
      final server = EuchreFakeServer(
        session: scenario.session,
        euchre: scenario.view,
      );
      server.onApply = (request) {
        final command = submittedEuchre(request);
        if (command.whichAction() == EuchreCommand_Action.orderUp) {
          final next = euchreDiscardScenario();
          server.session = next.session;
          server.euchre = next.view;
        } else if (command.whichAction() == EuchreCommand_Action.discard) {
          final next = euchreDeclareAloneScenario();
          server.session = next.session;
          server.euchre = next.view;
        }
      };
      await showEuchreTable(tester, server);

      await tester.tap(find.byType(Switch));
      await tester.pumpAndSettle();
      await tester.tap(find.text('Go alone').last);
      await tester.pumpAndSettle();

      await tester.tap(find.widgetWithText(FilledButton, 'Pick it up'));
      await tester.pumpAndSettle();

      await tester.tap(
        fanCard(const PlayingCard(CardRank.nine, CardSuit.clubs)),
      );
      await tester.pumpAndSettle();
      expect(find.widgetWithText(FilledButton, 'Discard 9♣'), findsOneWidget);
      await tester.tap(find.widgetWithText(FilledButton, 'Discard 9♣'));
      await tester.pumpAndSettle();

      expect(
        find.text(
          'You called ♦ Diamonds — go alone, or play with your partner?',
        ),
        findsOneWidget,
      );
      await tester.tap(find.widgetWithText(FilledButton, 'Go alone'));
      await tester.pumpAndSettle();

      expect(server.requests, hasLength(3));
      expect(
        submittedEuchre(server.requests[1]).discard,
        euchreCard(wire.Rank.RANK_NINE, wire.Suit.SUIT_CLUBS),
      );
      expect(
        submittedEuchre(server.requests[2]).whichAction(),
        EuchreCommand_Action.goAlone,
      );
      expect(find.text('Go alone this hand?'), findsNothing);
    });

    testWidgets('un-armed go alone asks for confirmation first', (
      tester,
    ) async {
      final scenario = euchreDeclareAloneScenario();
      final server = EuchreFakeServer(
        session: scenario.session,
        euchre: scenario.view,
      );
      await showEuchreTable(tester, server);

      await tester.tap(find.widgetWithText(FilledButton, 'Go alone'));
      await tester.pumpAndSettle();
      expect(find.text('Go alone this hand?'), findsOneWidget);
      await tester.tap(find.text('Go alone').last);
      await tester.pumpAndSettle();

      expect(server.requests, hasLength(1));
      expect(
        submittedEuchre(server.requests.single).whichAction(),
        EuchreCommand_Action.goAlone,
      );
    });

    testWidgets('playing with the partner submits a pass', (tester) async {
      final scenario = euchreDeclareAloneScenario();
      final server = EuchreFakeServer(
        session: scenario.session,
        euchre: scenario.view,
      );
      await showEuchreTable(tester, server);

      await tester.tap(
        find.widgetWithText(OutlinedButton, 'Play with partner'),
      );
      await tester.pumpAndSettle();

      expect(server.requests, hasLength(1));
      expect(
        submittedEuchre(server.requests.single).whichAction(),
        EuchreCommand_Action.pass,
      );
    });
  });

  group('round 2: name trump', () {
    testWidgets('names trump from the suit chips, never the upcard suit', (
      tester,
    ) async {
      final scenario = euchreRoundTwoScenario();
      final server = EuchreFakeServer(
        session: scenario.session,
        euchre: scenario.view,
      );
      await showEuchreTable(tester, server);

      expect(find.text('Name trump — not ♦ Diamonds'), findsOneWidget);
      expect(find.widgetWithText(FilledButton, '♣ Clubs'), findsOneWidget);
      expect(find.widgetWithText(FilledButton, '♥ Hearts'), findsOneWidget);
      expect(find.widgetWithText(FilledButton, '♠ Spades'), findsOneWidget);
      expect(find.widgetWithText(FilledButton, '♦ Diamonds'), findsNothing);
      expect(find.widgetWithText(OutlinedButton, 'Pass'), findsOneWidget);

      await tester.tap(find.widgetWithText(FilledButton, '♥ Hearts'));
      await tester.pumpAndSettle();

      expect(server.requests, hasLength(1));
      final command = submittedEuchre(server.requests.single);
      expect(command.whichAction(), EuchreCommand_Action.nameTrump);
      expect(command.nameTrump.suit, wire.Suit.SUIT_HEARTS);
    });

    testWidgets('stick-the-dealer has no pass', (tester) async {
      final scenario = euchreRoundTwoScenario(
        dealerSeat: 4,
        includePass: false,
      );
      final server = EuchreFakeServer(
        session: scenario.session,
        euchre: scenario.view,
      );
      await showEuchreTable(tester, server);

      expect(find.widgetWithText(OutlinedButton, 'Pass'), findsNothing);
      expect(
        find.text('You must name trump — the dealer is stuck.'),
        findsOneWidget,
      );
    });

    testWidgets('out of turn the suit chips are absent', (tester) async {
      final scenario = euchreRoundTwoScenario(turnSeat: 2);
      final server = EuchreFakeServer(
        session: scenario.session,
        euchre: scenario.view,
      );
      await showEuchreTable(tester, server);

      expect(find.text('Sam is to act'), findsOneWidget);
      expect(find.widgetWithText(FilledButton, '♥ Hearts'), findsNothing);
    });
  });

  group('dealer discard', () {
    testWidgets('discards the selected card', (tester) async {
      final roundOne = euchreRoundOneScenario();
      final server = EuchreFakeServer(
        session: roundOne.session,
        euchre: roundOne.view,
      );
      final harness = await showEuchreTable(tester, server);
      // The adapter remembers the upcard it saw on the table; script the
      // pick-up by swapping in the discard view.
      final discard = euchreDiscardScenario();
      server.session = discard.session;
      server.euchre = discard.view;
      await harness.reads.refresh();
      await tester.pumpAndSettle();

      expect(
        find.text('You picked up J♦. ♦ Diamonds is trump.'),
        findsOneWidget,
      );
      expect(
        fanOrder(tester, [
          const PlayingCard(CardRank.nine, CardSuit.clubs),
          const PlayingCard(CardRank.ace, CardSuit.diamonds),
          const PlayingCard(CardRank.king, CardSuit.diamonds),
          const PlayingCard(CardRank.jack, CardSuit.diamonds),
          const PlayingCard(CardRank.ten, CardSuit.hearts),
          const PlayingCard(CardRank.queen, CardSuit.spades),
        ]),
        ['9♣', 'A♦', 'K♦', 'J♦', '10♥', 'Q♠'],
      );
      final discardButton = find.widgetWithText(FilledButton, 'Discard a card');
      expect(discardButton, findsOneWidget);
      expect(tester.widget<FilledButton>(discardButton).onPressed, isNull);

      await tester.tap(
        fanCard(const PlayingCard(CardRank.nine, CardSuit.clubs)),
      );
      await tester.pumpAndSettle();
      final submit = find.widgetWithText(FilledButton, 'Discard 9♣');
      expect(submit, findsOneWidget);
      expect(tester.widget<FilledButton>(submit).onPressed, isNotNull);

      await tester.tap(submit);
      await tester.pumpAndSettle();
      expect(server.requests, hasLength(1));
      final command = submittedEuchre(server.requests.single);
      expect(command.whichAction(), EuchreCommand_Action.discard);
      expect(
        command.discard,
        euchreCard(wire.Rank.RANK_NINE, wire.Suit.SUIT_CLUBS),
      );
    });
  });

  group('tricks and team score', () {
    testWidgets('left bower stays in its printed-suit position in the fan', (
      tester,
    ) async {
      final scenario = euchreLeftBowerFanScenario();
      final server = EuchreFakeServer(
        session: scenario.session,
        euchre: scenario.view,
      );
      await showEuchreTable(tester, server);

      expect(
        fanOrder(tester, [
          const PlayingCard(CardRank.ace, CardSuit.diamonds),
          const PlayingCard(CardRank.jack, CardSuit.hearts),
          const PlayingCard(CardRank.ten, CardSuit.hearts),
          const PlayingCard(CardRank.queen, CardSuit.spades),
        ]),
        ['A♦', 'J♥', '10♥', 'Q♠'],
      );
      expect(
        find.text('J♥ is the left bower — it counts as ♦ trump'),
        findsOneWidget,
      );
    });

    testWidgets('trick display calls out the left bower and the winner', (
      tester,
    ) async {
      final scenario = euchreTrickScenario();
      final server = EuchreFakeServer(
        session: scenario.session,
        euchre: scenario.view,
      );
      await showEuchreTable(tester, server);

      expect(find.text('♦ TRUMP — Trick 3'), findsOneWidget);
      expect(find.text('You + Sam 2 · Priya + Jo 0 tricks'), findsOneWidget);
      expect(
        find.bySemanticsLabel(
          'Jo played Jack of hearts, the left bower, trump',
        ),
        findsOneWidget,
      );
      expect(find.text('Jo is winning this trick'), findsOneWidget);
      // The callout shows both in the trick row and on Jo's seat tag.
      expect(find.text('Left bower'), findsNWidgets(2));

      final play = find.widgetWithText(FilledButton, 'Play a card');
      expect(play, findsOneWidget);
      expect(tester.widget<FilledButton>(play).onPressed, isNull);

      await tester.tap(
        fanCard(const PlayingCard(CardRank.ace, CardSuit.diamonds)),
      );
      await tester.pumpAndSettle();
      expect(find.widgetWithText(FilledButton, 'Play a card'), findsOneWidget);

      await tester.tap(
        fanCard(const PlayingCard(CardRank.ten, CardSuit.hearts)),
      );
      await tester.pumpAndSettle();
      final submit = find.widgetWithText(FilledButton, 'Play 10♥');
      expect(submit, findsOneWidget);
      expect(tester.widget<FilledButton>(submit).onPressed, isNotNull);

      await tester.tap(submit);
      await tester.pumpAndSettle();
      expect(server.requests, hasLength(1));
      final command = submittedEuchre(server.requests.single);
      expect(command.whichAction(), EuchreCommand_Action.playCard);
      expect(
        command.playCard,
        euchreCard(wire.Rank.RANK_TEN, wire.Suit.SUIT_HEARTS),
      );
    });

    testWidgets('going alone benches the partner', (tester) async {
      final scenario = euchreAlonePlayScenario();
      final server = EuchreFakeServer(
        session: scenario.session,
        euchre: scenario.view,
      );
      await showEuchreTable(tester, server);

      expect(find.text('You play alone — Sam sits out'), findsOneWidget);
      expect(find.text('Sitting out'), findsOneWidget);
    });

    testWidgets('sitting-out partner has no play action', (tester) async {
      final scenario = euchreAlonePlayScenario(viewerMemberId: 'sam');
      final server = EuchreFakeServer(
        session: scenario.session,
        euchre: scenario.view,
      );
      await showEuchreTable(tester, server);

      expect(find.text('You sit out — Rowan plays alone'), findsOneWidget);
      expect(find.widgetWithText(FilledButton, 'Play a card'), findsNothing);
      expect(find.byType(DekkiPlayingCard), findsNWidgets(5));
    });

    testWidgets('defender on turn can defend alone', (tester) async {
      final scenario = euchreDefendAloneScenario();
      final server = EuchreFakeServer(
        session: scenario.session,
        euchre: scenario.view,
      );
      await showEuchreTable(tester, server);

      expect(
        find.text(
          'Rowan is going alone — defend alone, or play with your partner?',
        ),
        findsOneWidget,
      );
      expect(
        find.widgetWithText(OutlinedButton, 'Play with partner'),
        findsOneWidget,
      );
      await tester.tap(find.widgetWithText(FilledButton, 'Defend alone'));
      await tester.pumpAndSettle();
      expect(server.requests, hasLength(1));
      expect(
        submittedEuchre(server.requests.single).whichAction(),
        EuchreCommand_Action.goAlone,
      );
    });

    testWidgets('lone maker waits while a defender decides', (tester) async {
      final scenario = euchreDefendAloneScenario(viewerMemberId: 'rowan');
      final server = EuchreFakeServer(
        session: scenario.session,
        euchre: scenario.view,
      );
      await showEuchreTable(tester, server);

      expect(
        find.text(
          'You are going alone. Priya is deciding whether to defend alone.',
        ),
        findsOneWidget,
      );
      expect(find.text('Defend alone'), findsNothing);
    });

    testWidgets('a lone defender benches their partner too', (tester) async {
      final scenario = euchreLoneDefenderPlayScenario();
      final server = EuchreFakeServer(
        session: scenario.session,
        euchre: scenario.view,
      );
      await showEuchreTable(tester, server);

      expect(find.text('You play alone — Sam sits out'), findsOneWidget);
      expect(find.text('Priya plays alone — Jo sits out'), findsOneWidget);
      expect(find.text('Priya leads'), findsOneWidget);
      expect(find.text('Sitting out'), findsNWidgets(2));
    });

    testWidgets('score shows the hand result and team totals', (tester) async {
      final scenario = euchreScoreScenario();
      final server = EuchreFakeServer(
        session: scenario.session,
        euchre: scenario.view,
      );
      await showEuchreTable(tester, server);

      expect(find.text('Hand complete'), findsOneWidget);
      expect(
        find.text('You called ♦ Diamonds and took 4 of 5 — that’s +1.'),
        findsOneWidget,
      );
      expect(find.text('You + Sam — +1 · 4 tricks — 7 total'), findsOneWidget);
      expect(find.text('Priya + Jo — +0 · 1 tricks — 5 total'), findsOneWidget);
      expect(find.text('You + Sam need 3 more · first to 10'), findsOneWidget);

      final ready = find.widgetWithText(FilledButton, 'Ready');
      expect(ready, findsOneWidget);
      expect(tester.widget<FilledButton>(ready).onPressed, isNotNull);
      expect(server.requests, isEmpty);
    });

    testWidgets('thrown-in hand shows the redeal note', (tester) async {
      final scenario = euchreThrownInScenario();
      final server = EuchreFakeServer(
        session: scenario.session,
        euchre: scenario.view,
      );
      await showEuchreTable(tester, server);

      expect(find.text('Hand thrown in'), findsOneWidget);
      expect(
        find.text('Everyone passed — the hand is redealt.'),
        findsOneWidget,
      );
      expect(find.widgetWithText(FilledButton, 'Ready'), findsOneWidget);
    });
  });

  group('player details', () {
    test('seat tags and rows name team, cards left and the left bower', () {
      final scenario = euchreTrickScenario();
      final server = EuchreFakeServer(
        session: scenario.session,
        euchre: scenario.view,
      );
      final reads = TableReadSync(
        sessionId: 'euchre-table',
        transport: server,
        tokens: _DetailsTokens(),
      );
      final commands = TableCommandSync(
        reads: reads,
        transport: server,
        tokens: _DetailsTokens(),
      );
      addTearDown(reads.dispose);
      final adapter = EuchreTableAdapter(
        commands: commands,
        reads: reads,
        viewOf: (_) => server.euchre,
      );

      TablePlayerDetails detailsFor(int seat) {
        final member = scenario.session.members.singleWhere(
          (member) => member.seatNumber == seat,
        );
        return adapter.playerDetails(scenario.session, member);
      }

      final jo = detailsFor(3);
      expect(jo.tag, 'Left bower');
      expect(
        jo.rows.map((row) => (row.label, row.value)),
        containsAll([
          ('Team', 'Priya + Jo'),
          ('Cards left', '2'),
          ('Played', 'J♥ — left bower, counts as ♦ trump'),
        ]),
      );

      final sam = detailsFor(2);
      expect(sam.tag, 'Partner · 🂠 2');
      expect(
        sam.rows.map((row) => (row.label, row.value)),
        containsAll([('Team', 'You + Sam'), ('Cards left', '2')]),
      );

      final priya = detailsFor(1);
      expect(priya.tag, '🂠 3');
      expect(
        priya.rows.map((row) => (row.label, row.value)),
        containsAll([('Team', 'Priya + Jo'), ('Cards left', '3')]),
      );

      final rowan = detailsFor(4);
      expect(rowan.tag, 'Dealer');
      expect(
        rowan.rows.map((row) => (row.label, row.value)),
        containsAll([('Team', 'You + Sam'), ('Cards left', '3')]),
      );
    });

    test('sitting-out partner is tagged and keeps five cards', () {
      final scenario = euchreAlonePlayScenario();
      final server = EuchreFakeServer(
        session: scenario.session,
        euchre: scenario.view,
      );
      final reads = TableReadSync(
        sessionId: 'euchre-table',
        transport: server,
        tokens: _DetailsTokens(),
      );
      final commands = TableCommandSync(
        reads: reads,
        transport: server,
        tokens: _DetailsTokens(),
      );
      addTearDown(reads.dispose);
      final adapter = EuchreTableAdapter(
        commands: commands,
        reads: reads,
        viewOf: (_) => server.euchre,
      );
      final sam = scenario.session.members.singleWhere(
        (member) => member.seatNumber == 2,
      );
      final details = adapter.playerDetails(scenario.session, sam);
      expect(details.tag, 'Sitting out');
      expect(
        details.rows.map((row) => (row.label, row.value)),
        containsAll([('Team', 'You + Sam'), ('Cards left', '5')]),
      );
    });
  });
}

class _DetailsTokens implements TableTokenProvider {
  @override
  Future<String?> token({required bool refresh}) async => 'euchre-token';
}
