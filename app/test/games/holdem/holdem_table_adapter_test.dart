import 'dart:async';

import 'package:dekki/api/gen/dekki/card/v1/common.pb.dart'
    show MemberAmount, Phase;
import 'package:dekki/api/gen/dekki/card/v1/holdem.pb.dart';
import 'package:dekki/api/gen/dekki/card/v1/table.pb.dart'
    show HandView, MemberView;
import 'package:dekki/api/table_command_sync.dart';
import 'package:fixnum/fixnum.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:protobuf/protobuf.dart';

import 'holdem_test_fakes.dart';

void main() {
  HoldemFakeServer serverFor(HoldemScenario scenario) =>
      HoldemFakeServer(session: scenario.session, holdem: scenario.view);

  String panelFieldText(WidgetTester tester) {
    final field = tester.widget<TextField>(find.byType(TextField));
    return field.controller?.text ?? '';
  }

  Future<void> openPanel(WidgetTester tester) async {
    await tester.tap(find.widgetWithText(FilledButton, 'Raise'));
    await tester.pumpAndSettle();
    expect(find.byType(TextField), findsOneWidget);
  }

  /// Taps a widget inside the scrollable felt, scrolling it into view
  /// first. Leaves the test to pump afterwards.
  Future<void> tapPanelButton(WidgetTester tester, Finder finder) async {
    await tester.ensureVisible(finder);
    await tester.pumpAndSettle();
    await tester.tap(finder);
  }

  group('table and actions', () {
    testWidgets('out of turn the buttons are disabled and Sam is to act', (
      tester,
    ) async {
      final server = serverFor(holdemTableScenario());
      await showHoldemTable(tester, server);

      expect(find.text('Sam is to act'), findsOneWidget);
      expect(find.text('POT 180'), findsOneWidget);
      expect(find.text('Priya 30'), findsOneWidget);
      expect(find.text('Sam 30'), findsOneWidget);
      expect(find.text('Jo folded'), findsOneWidget);
      final fold = tester.widget<OutlinedButton>(
        find.widgetWithText(OutlinedButton, 'Fold'),
      );
      expect(fold.onPressed, isNull);
      final call = tester.widget<FilledButton>(
        find.widgetWithText(FilledButton, 'Call 30'),
      );
      expect(call.onPressed, isNull);
      expect(find.widgetWithText(FilledButton, 'Raise'), findsNothing);
      expect(server.requests, isEmpty);
    });

    testWidgets('on your turn Fold, Call and Raise are live', (tester) async {
      final server = serverFor(holdemYourTurnScenario());
      await showHoldemTable(tester, server);

      expect(find.text('Your turn'), findsOneWidget);
      expect(find.text('Flop · your turn'), findsOneWidget);
      expect(find.widgetWithText(FilledButton, 'Call 30'), findsOneWidget);
      expect(find.widgetWithText(FilledButton, 'Raise'), findsOneWidget);
    });

    testWidgets('calling submits a call for the additional chips', (
      tester,
    ) async {
      final server = serverFor(holdemYourTurnScenario());
      await showHoldemTable(tester, server);

      await tester.tap(find.widgetWithText(FilledButton, 'Call 30'));
      await tester.pumpAndSettle();

      expect(server.requests, hasLength(1));
      expect(
        submittedHoldem(server.requests.single).whichAction(),
        HoldEmCommand_Action.call,
      );
    });

    testWidgets('folding submits a fold', (tester) async {
      final server = serverFor(holdemYourTurnScenario());
      await showHoldemTable(tester, server);

      await tester.tap(find.widgetWithText(OutlinedButton, 'Fold'));
      await tester.pumpAndSettle();

      expect(server.requests, hasLength(1));
      expect(
        submittedHoldem(server.requests.single).whichAction(),
        HoldEmCommand_Action.fold,
      );
    });

    testWidgets('with nothing due the action is Check, not Call', (
      tester,
    ) async {
      final server = serverFor(holdemCheckScenario());
      await showHoldemTable(tester, server);

      expect(find.widgetWithText(FilledButton, 'Check'), findsOneWidget);
      expect(find.widgetWithText(FilledButton, 'Call'), findsNothing);
      expect(find.widgetWithText(FilledButton, 'Bet'), findsOneWidget);

      await tester.tap(find.widgetWithText(FilledButton, 'Check'));
      await tester.pumpAndSettle();

      expect(server.requests, hasLength(1));
      expect(
        submittedHoldem(server.requests.single).whichAction(),
        HoldEmCommand_Action.check_1,
      );
    });
  });

  group('folded seats', () {
    testWidgets('a first view uses the recorded fold and hand contribution', (
      tester,
    ) async {
      final scenario = holdemTableScenario();
      final session = scenario.session.deepCopy();
      session.activeHand
        ..foldedMemberIds.add('jo')
        ..handContributions.add(
          MemberAmount(memberId: 'jo', amount: Int64(75)),
        );
      final view = scenario.view.deepCopy()
        ..streetCommitments.removeWhere((amount) => amount.memberId == 'jo');
      await showHoldemTable(
        tester,
        HoldemFakeServer(session: session, holdem: view),
      );

      expect(find.text('Jo folded'), findsOneWidget);
      await tapPanelButton(tester, find.byKey(const ValueKey('table-seat-3')));
      await tester.pumpAndSettle();
      expect(find.text('Bet this street'), findsOneWidget);
      expect(find.text('In this hand'), findsOneWidget);
      expect(find.text('75'), findsOneWidget);
    });

    testWidgets('a fold with no street commitment shows once the seat '
        'was seen eligible', (tester) async {
      final first = holdemTableScenario();
      final earlyView = first.view.deepCopy()
        ..pots[0].eligibleMemberIds.add('jo')
        ..streetCommitments.removeWhere(
          (commitment) => commitment.memberId == 'jo',
        );
      final server = HoldemFakeServer(
        session: first.session,
        holdem: earlyView,
      );
      final syncs = await showHoldemTable(tester, server);

      // Jo committed nothing this street and is still eligible: no
      // folded marker yet.
      expect(find.text('Jo folded'), findsNothing);

      // Later view: Jo is eligible for no pot and committed nothing.
      // The adapter saw Jo eligible earlier in this hand, so the
      // lost eligibility is a fold.
      server.holdem = first.view.deepCopy()
        ..streetCommitments.removeWhere(
          (commitment) => commitment.memberId == 'jo',
        );
      await syncs.reads.refresh();
      await tester.pumpAndSettle();

      expect(find.text('Jo folded'), findsOneWidget);
    });
  });

  group('betting panel', () {
    testWidgets('Raise opens the panel with the mockup defaults', (
      tester,
    ) async {
      final server = serverFor(holdemYourTurnScenario());
      await showHoldemTable(tester, server);

      expect(find.byType(TextField), findsNothing);
      await openPanel(tester);

      expect(panelFieldText(tester), '60');
      expect(find.text('Adds 60 · Stack after 700'), findsOneWidget);
      expect(find.text('Min 60'), findsOneWidget);
      expect(find.text('Pot 240'), findsOneWidget);
      expect(find.text('All-in'), findsOneWidget);
      expect(find.text('Call 30 · min 60 · max 760'), findsOneWidget);
      expect(find.widgetWithText(FilledButton, 'Raise to 60'), findsOneWidget);
    });

    testWidgets('wager controls expose their names and editing actions', (
      tester,
    ) async {
      final semantics = tester.ensureSemantics();
      try {
        final server = serverFor(holdemYourTurnScenario());
        await showHoldemTable(tester, server);
        await openPanel(tester);
        await tester.enterText(find.byType(TextField), '120');
        await tester.pumpAndSettle();

        expect(
          tester.getSemantics(find.bySemanticsLabel('Raise amount in chips')),
          isSemantics(
            label: 'Raise amount in chips',
            value: '120',
            isTextField: true,
            hasSetTextAction: true,
          ),
        );
        final slider = tester.getSemantics(find.byType(Slider));
        expect(slider.label, contains('Adjust raise amount'));
        expect(
          slider,
          isSemantics(
            value: '120 chips',
            isSlider: true,
            hasIncreaseAction: true,
            hasDecreaseAction: true,
          ),
        );
      } finally {
        semantics.dispose();
      }
    });

    testWidgets('field, slider and quick amounts edit one value', (
      tester,
    ) async {
      final server = serverFor(holdemYourTurnScenario());
      await showHoldemTable(tester, server);
      await openPanel(tester);

      await tapPanelButton(
        tester,
        find.widgetWithText(OutlinedButton, 'Pot 240'),
      );
      await tester.pumpAndSettle();
      expect(panelFieldText(tester), '240');
      expect(find.text('Adds 240 · Stack after 520'), findsOneWidget);
      expect(find.widgetWithText(FilledButton, 'Raise to 240'), findsOneWidget);

      await tapPanelButton(
        tester,
        find.widgetWithText(OutlinedButton, 'Min 60'),
      );
      await tester.pumpAndSettle();
      expect(panelFieldText(tester), '60');

      await tester.enterText(find.byType(TextField), '120');
      await tester.pumpAndSettle();
      expect(find.text('Adds 120 · Stack after 640'), findsOneWidget);
      expect(find.widgetWithText(FilledButton, 'Raise to 120'), findsOneWidget);
    });

    testWidgets('only legal amounts submit', (tester) async {
      final server = serverFor(holdemYourTurnScenario());
      await showHoldemTable(tester, server);
      await openPanel(tester);

      await tester.enterText(find.byType(TextField), '59');
      await tester.pumpAndSettle();
      expect(find.text('Enter 60 to 760'), findsOneWidget);
      final low = tester.widget<FilledButton>(
        find.widgetWithText(FilledButton, 'Raise to 59'),
      );
      expect(low.onPressed, isNull);

      await tester.enterText(find.byType(TextField), '761');
      await tester.pumpAndSettle();
      final high = tester.widget<FilledButton>(
        find.widgetWithText(FilledButton, 'Raise to 761'),
      );
      expect(high.onPressed, isNull);

      await tester.enterText(find.byType(TextField), '');
      await tester.pumpAndSettle();
      expect(find.text('Enter an amount from 60 to 760'), findsOneWidget);

      await tester.enterText(find.byType(TextField), '120');
      await tester.pumpAndSettle();
      await tapPanelButton(
        tester,
        find.widgetWithText(FilledButton, 'Raise to 120'),
      );
      await tester.pumpAndSettle();

      expect(server.requests, hasLength(1));
      final command = submittedHoldem(server.requests.single);
      expect(command.whichAction(), HoldEmCommand_Action.wagerTo);
      expect(command.wagerTo.toInt(), 120);
    });

    testWidgets('submitting closes the panel once committed', (tester) async {
      final server = serverFor(holdemYourTurnScenario());
      await showHoldemTable(tester, server);
      await openPanel(tester);

      await tester.enterText(find.byType(TextField), '120');
      await tester.pumpAndSettle();
      await tapPanelButton(
        tester,
        find.widgetWithText(FilledButton, 'Raise to 120'),
      );
      await tester.pumpAndSettle();

      expect(find.byType(TextField), findsNothing);
    });
  });

  group('two-tap all-in', () {
    testWidgets('All-in quick amount only sets the amount', (tester) async {
      final server = serverFor(holdemYourTurnScenario());
      await showHoldemTable(tester, server);
      await openPanel(tester);

      await tapPanelButton(
        tester,
        find.widgetWithText(OutlinedButton, 'All-in'),
      );
      await tester.pumpAndSettle();

      expect(panelFieldText(tester), '760');
      expect(server.requests, isEmpty);
      expect(find.widgetWithText(FilledButton, 'All-in 760'), findsOneWidget);
    });

    testWidgets('all-in takes two taps on the main button', (tester) async {
      final server = serverFor(holdemYourTurnScenario());
      await showHoldemTable(tester, server);
      await openPanel(tester);

      await tapPanelButton(
        tester,
        find.widgetWithText(OutlinedButton, 'All-in'),
      );
      await tester.pumpAndSettle();
      await tapPanelButton(
        tester,
        find.widgetWithText(FilledButton, 'All-in 760'),
      );
      await tester.pumpAndSettle();

      expect(server.requests, isEmpty);
      expect(
        find.widgetWithText(FilledButton, 'Confirm all-in 760'),
        findsOneWidget,
      );

      await tapPanelButton(
        tester,
        find.widgetWithText(FilledButton, 'Confirm all-in 760'),
      );
      await tester.pumpAndSettle();

      expect(server.requests, hasLength(1));
      expect(
        submittedHoldem(server.requests.single).whichAction(),
        HoldEmCommand_Action.allIn,
      );
    });

    testWidgets('changing the amount after arming disarms the confirm', (
      tester,
    ) async {
      final server = serverFor(holdemYourTurnScenario());
      await showHoldemTable(tester, server);
      await openPanel(tester);

      await tapPanelButton(
        tester,
        find.widgetWithText(OutlinedButton, 'All-in'),
      );
      await tester.pumpAndSettle();
      await tapPanelButton(
        tester,
        find.widgetWithText(FilledButton, 'All-in 760'),
      );
      await tester.pumpAndSettle();
      await tester.enterText(find.byType(TextField), '120');
      await tester.pumpAndSettle();

      expect(
        find.widgetWithText(FilledButton, 'Confirm all-in 760'),
        findsNothing,
      );
      expect(find.widgetWithText(FilledButton, 'Raise to 120'), findsOneWidget);
      expect(server.requests, isEmpty);
    });
  });

  group('sending and stale', () {
    testWidgets('a wager in flight shows Sending… and cannot double-send', (
      tester,
    ) async {
      final server = serverFor(holdemYourTurnScenario());
      server.applyGate = Completer<void>();
      await showHoldemTable(tester, server);
      await openPanel(tester);

      await tester.enterText(find.byType(TextField), '120');
      await tester.pumpAndSettle();
      await tapPanelButton(
        tester,
        find.widgetWithText(FilledButton, 'Raise to 120'),
      );
      await tester.pump();

      final sending = tester.widget<FilledButton>(
        find.widgetWithText(FilledButton, 'Sending raise to 120…'),
      );
      expect(sending.onPressed, isNull);
      expect(find.byType(TextField), findsOneWidget);
      final field = tester.widget<TextField>(find.byType(TextField));
      expect(field.enabled, isFalse);

      // A second tap on the disabled button sends nothing more.
      await tester.tap(
        find.widgetWithText(FilledButton, 'Sending raise to 120…'),
        warnIfMissed: false,
      );
      await tester.pump();
      expect(server.requests, hasLength(1));

      server.applyGate!.complete();
      await tester.pumpAndSettle();
      expect(find.byType(TextField), findsNothing);
    });

    testWidgets('a fold in flight disables the action bar until it lands', (
      tester,
    ) async {
      final server = serverFor(holdemYourTurnScenario());
      server.applyGate = Completer<void>();
      await showHoldemTable(tester, server);

      await tester.tap(find.widgetWithText(OutlinedButton, 'Fold'));
      await tester.pump();
      await tester.pump();

      // The submit nudges a sync refresh, so the bar rebuilds with
      // the command pending and Fold renders disabled mid-flight.
      final fold = tester.widget<OutlinedButton>(
        find.widgetWithText(OutlinedButton, 'Fold'),
      );
      expect(fold.onPressed, isNull);

      // A second tap on the disabled button sends nothing more.
      await tester.tap(
        find.widgetWithText(OutlinedButton, 'Fold'),
        warnIfMissed: false,
      );
      await tester.pump();
      expect(server.requests, hasLength(1));

      server.applyGate!.complete();
      await tester.pumpAndSettle();
      expect(server.requests, hasLength(1));
    });

    testWidgets('a refused wager shows the table changed and keeps a '
        'legal draft', (tester) async {
      final server = serverFor(holdemYourTurnScenario());
      server.commandFailure = TableCommandFailure.aborted;
      server.onApply = (request) {
        expect(submittedHoldem(request).wagerTo.toInt(), 120);
        final next = holdemStaleScenario();
        server.session = next.session;
        server.holdem = next.view;
      };
      await showHoldemTable(tester, server);
      await openPanel(tester);

      await tester.enterText(find.byType(TextField), '120');
      await tester.pumpAndSettle();
      await tapPanelButton(
        tester,
        find.widgetWithText(FilledButton, 'Raise to 120'),
      );
      await tester.pumpAndSettle();

      expect(find.textContaining('The table changed'), findsOneWidget);
      expect(find.textContaining('Mia raised to 60'), findsOneWidget);
      expect(find.textContaining('kept — still legal'), findsOneWidget);
      expect(panelFieldText(tester), '120');
      expect(find.text('Call 60 · min 90 · max 760'), findsOneWidget);
      expect(find.text('POT 270'), findsOneWidget);

      // The draft was not sent for the player: a fresh tap sends it.
      server.commandFailure = null;
      await tapPanelButton(
        tester,
        find.widgetWithText(FilledButton, 'Raise to 120'),
      );
      await tester.pumpAndSettle();
      expect(server.requests, hasLength(2));
      expect(submittedHoldem(server.requests.last).wagerTo.toInt(), 120);
    });

    testWidgets('a refused wager with an illegal draft resets to the '
        'minimum', (tester) async {
      final server = serverFor(holdemYourTurnScenario());
      server.commandFailure = TableCommandFailure.aborted;
      server.onApply = (request) {
        expect(submittedHoldem(request).wagerTo.toInt(), 65);
        final next = holdemStaleScenario();
        server.session = next.session;
        server.holdem = next.view;
      };
      await showHoldemTable(tester, server);
      await openPanel(tester);

      await tester.enterText(find.byType(TextField), '65');
      await tester.pumpAndSettle();
      await tapPanelButton(
        tester,
        find.widgetWithText(FilledButton, 'Raise to 65'),
      );
      await tester.pumpAndSettle();

      expect(find.textContaining('The table changed'), findsOneWidget);
      expect(find.textContaining('no longer legal'), findsOneWidget);
      expect(panelFieldText(tester), '90');
    });

    testWidgets('a lost response offers a retry that resends once', (
      tester,
    ) async {
      final server = serverFor(holdemYourTurnScenario());
      server.commandFailure = TableCommandFailure.responseLost;
      await showHoldemTable(tester, server);
      await openPanel(tester);

      await tester.enterText(find.byType(TextField), '120');
      await tester.pumpAndSettle();
      await tapPanelButton(
        tester,
        find.widgetWithText(FilledButton, 'Raise to 120'),
      );
      await tester.pumpAndSettle();

      expect(
        find.textContaining('Couldn’t confirm your wager'),
        findsOneWidget,
      );
      expect(server.requests, hasLength(1));

      server.commandFailure = null;
      await tapPanelButton(tester, find.widgetWithText(FilledButton, 'Retry'));
      await tester.pumpAndSettle();

      // Retry resends the same payload: two recorded requests with
      // identical bytes (the request id makes the retry safe).
      expect(server.requests, hasLength(2));
      expect(
        server.requests[0].writeToBuffer(),
        server.requests[1].writeToBuffer(),
      );
      expect(find.byType(TextField), findsNothing);
    });
  });

  group('side pots and showdown', () {
    testWidgets('side pots expand with eligibility', (tester) async {
      final server = serverFor(holdemSidePotsScenario());
      await showHoldemTable(tester, server);

      expect(find.text('POTS 1695'), findsOneWidget);
      expect(find.text('Main 1455 · Mia, Priya, you'), findsNothing);

      await tapPanelButton(tester, find.byKey(const ValueKey('holdem-pots')));
      await tester.pumpAndSettle();

      expect(find.text('Main 1455 · Priya, Mia, you'), findsOneWidget);
      expect(find.text('Side 240 · Priya, you'), findsOneWidget);
      expect(find.text('You are all-in.'), findsNothing);
      expect(find.text('Mia folded'), findsNothing);
    });

    testWidgets('showdown shows reveals, the winner and Ready', (tester) async {
      final server = serverFor(holdemShowdownScenario());
      await showHoldemTable(tester, server);

      expect(find.text('You win 510 with Three Aces'), findsOneWidget);
      expect(
        find.text('Main pot 510 · Priya, Sam, you — You win 510'),
        findsOneWidget,
      );
      expect(find.textContaining('Pair of Kings'), findsOneWidget);
      expect(find.textContaining('Three 9s'), findsOneWidget);
      expect(find.textContaining('Three Aces'), findsNWidgets(2));
      // Folded hands stay hidden.
      expect(find.textContaining('Mia shows'), findsNothing);
      expect(find.textContaining('Leo shows'), findsNothing);

      final ready = find.widgetWithText(FilledButton, 'Ready');
      expect(ready, findsOneWidget);
      expect(tester.widget<FilledButton>(ready).onPressed, isNotNull);
      await tapPanelButton(tester, ready);
      await tester.pumpAndSettle();
      expect(server.requests.single.setReady.ready, isTrue);
    });

    testWidgets('amounts force a multi-pot showdown attribution', (
      tester,
    ) async {
      final server = serverFor(holdemForcedShowdownScenario());
      await showHoldemTable(tester, server);

      expect(find.text('Priya wins 250 with Pair of Kings'), findsOneWidget);
      expect(
        find.text('Main pot 200 · Priya, Mia — Priya wins 150, Mia wins 50'),
        findsOneWidget,
      );
      expect(
        find.text('Side pot 100 · Priya — Priya wins 100'),
        findsOneWidget,
      );
    });

    testWidgets('settled pots use recorded winners in odd-chip order', (
      tester,
    ) async {
      final scenario = holdemShowdownScenario();
      final session = scenario.session.deepCopy()
        ..activeHand = HandView(
          handId: 'settled',
          stage: 'complete',
          pots: [
            Pot(
              amount: Int64(201),
              eligibleMemberIds: ['priya', 'mia'],
              winnerMemberIds: ['mia', 'priya'],
            ),
            Pot(amount: Int64(50), winnerMemberIds: ['jo']),
          ],
        );
      final view = scenario.view.deepCopy()..awards.clear();
      await showHoldemTable(
        tester,
        HoldemFakeServer(session: session, holdem: view),
      );

      expect(
        find.text('Main pot 201 · Priya, Mia — Mia wins 101, Priya wins 100'),
        findsOneWidget,
      );
      expect(find.text('Side pot 50 · returned to Jo'), findsOneWidget);
    });

    testWidgets('Ready is disabled on an archived table', (tester) async {
      final server = serverFor(holdemShowdownScenario());
      server.session = server.session.deepCopy()..phase = Phase.PHASE_ARCHIVED;
      await showHoldemTable(tester, server);

      final ready = find.widgetWithText(FilledButton, 'Ready');
      expect(tester.widget<FilledButton>(ready).onPressed, isNull);
      expect(server.requests, isEmpty);
    });

    testWidgets('Ready is disabled for a spectator at a completed hand', (
      tester,
    ) async {
      final server = serverFor(holdemShowdownScenario());
      // The viewer joins the session but takes no seat, so they are a
      // spectator, not a seated player.
      server.session = server.session.deepCopy()
        ..viewerMemberId = 'spectator'
        ..members.add(
          MemberView(memberId: 'spectator', displayName: 'Spectator'),
        );
      await showHoldemTable(tester, server);

      final ready = find.widgetWithText(FilledButton, 'Ready');
      expect(tester.widget<FilledButton>(ready).onPressed, isNull);
      expect(server.requests, isEmpty);
    });

    testWidgets('a fold win names the winner without revealing cards', (
      tester,
    ) async {
      final server = serverFor(holdemFoldWinScenario());
      await showHoldemTable(tester, server);

      expect(
        find.text('You take the pot — everyone else folded'),
        findsOneWidget,
      );
      expect(find.textContaining('shows'), findsNothing);
      final ready = find.widgetWithText(FilledButton, 'Ready');
      expect(ready, findsOneWidget);
      expect(tester.widget<FilledButton>(ready).onPressed, isNotNull);
    });
  });

  group('live settled showdown', () {
    testWidgets('headline, rows and reveals come from the live settled pots', (
      tester,
    ) async {
      final scenario = holdemLiveSettled(holdemShowdownScenario(), [
        Pot(
          amount: Int64(510),
          eligibleMemberIds: ['priya', 'sam', 'rowan'],
          winnerMemberIds: ['rowan'],
        ),
      ]);
      await showHoldemTable(
        tester,
        HoldemFakeServer(session: scenario.session, holdem: scenario.view),
      );

      // The Hold'em view's awards are cleared: the winner comes from
      // the live settled pots alone.
      expect(find.text('You win 510 with Three Aces'), findsOneWidget);
      expect(
        find.text('Main pot 510 · Priya, Sam, you — You win 510'),
        findsOneWidget,
      );
      expect(find.textContaining('+510'), findsOneWidget);
    });

    testWidgets('a multi-pot showdown splits from the live settled pots', (
      tester,
    ) async {
      final scenario = holdemLiveSettled(holdemForcedShowdownScenario(), [
        Pot(
          amount: Int64(200),
          eligibleMemberIds: ['priya', 'mia'],
          winnerMemberIds: ['priya', 'mia'],
        ),
        Pot(
          amount: Int64(100),
          eligibleMemberIds: ['priya'],
          winnerMemberIds: ['priya'],
        ),
      ]);
      await showHoldemTable(
        tester,
        HoldemFakeServer(session: scenario.session, holdem: scenario.view),
      );

      expect(find.text('Priya wins 200 with Pair of Kings'), findsOneWidget);
      expect(
        find.text('Main pot 200 · Priya, Mia — Priya wins 100, Mia wins 100'),
        findsOneWidget,
      );
      expect(
        find.text('Side pot 100 · Priya — Priya wins 100'),
        findsOneWidget,
      );
      expect(find.textContaining('+200'), findsOneWidget);
      expect(find.textContaining('+100'), findsOneWidget);
    });

    testWidgets('a live refund to the viewer reads as a return', (
      tester,
    ) async {
      final scenario = holdemLiveSettled(holdemShowdownScenario(), [
        Pot(
          amount: Int64(300),
          eligibleMemberIds: ['priya', 'sam', 'rowan'],
          winnerMemberIds: ['rowan'],
        ),
        Pot(amount: Int64(50), winnerMemberIds: ['rowan']),
      ]);
      await showHoldemTable(
        tester,
        HoldemFakeServer(session: scenario.session, holdem: scenario.view),
      );

      expect(
        find.text('Main pot 300 · Priya, Sam, you — You win 300'),
        findsOneWidget,
      );
      expect(find.text('Side pot 50 · returned to you'), findsOneWidget);
      // The refund is included in the settlement total, as it is in
      // the awards.
      expect(find.text('You win 350 with Three Aces'), findsOneWidget);
    });

    testWidgets(
      'a live refund to a sole eligible recipient reads as a return',
      (tester) async {
        final scenario = holdemLiveSettled(holdemShowdownScenario(), [
          Pot(
            amount: Int64(300),
            eligibleMemberIds: ['priya', 'sam', 'rowan'],
            winnerMemberIds: ['rowan'],
          ),
          Pot(
            amount: Int64(50),
            eligibleMemberIds: ['rowan'],
            winnerMemberIds: ['rowan'],
            isRefund: true,
          ),
        ]);
        await showHoldemTable(
          tester,
          HoldemFakeServer(session: scenario.session, holdem: scenario.view),
        );

        expect(
          find.text('Main pot 300 · Priya, Sam, you — You win 300'),
          findsOneWidget,
        );
        // Without the flag this pot would read as a win: the recipient
        // is its sole eligible member, so only `isRefund` tells the
        // refund apart from a sole eligible winner.
        expect(find.text('Side pot 50 · returned to you'), findsOneWidget);
        // The refund is included in the settlement total, as it is in
        // the awards.
        expect(find.text('You win 350 with Three Aces'), findsOneWidget);
      },
    );

    testWidgets('player details show winnings from the live settled pots', (
      tester,
    ) async {
      final scenario = holdemLiveSettled(holdemForcedShowdownScenario(), [
        Pot(
          amount: Int64(200),
          eligibleMemberIds: ['priya', 'mia'],
          winnerMemberIds: ['priya', 'mia'],
        ),
        Pot(
          amount: Int64(100),
          eligibleMemberIds: ['priya'],
          winnerMemberIds: ['priya'],
        ),
      ]);
      await showHoldemTable(
        tester,
        HoldemFakeServer(session: scenario.session, holdem: scenario.view),
      );

      await tapPanelButton(tester, find.byKey(const ValueKey('table-seat-1')));
      await tester.pumpAndSettle();

      expect(find.text('Priya'), findsOneWidget);
      expect(find.text('Won'), findsOneWidget);
      expect(find.text('200'), findsOneWidget);
    });
  });

  group('player details', () {
    testWidgets('details omit a hand total from an older view', (tester) async {
      final server = serverFor(holdemTableScenario());
      await showHoldemTable(tester, server);

      // Jo's seat (seat 3) opens the details sheet.
      await tapPanelButton(tester, find.byKey(const ValueKey('table-seat-3')));
      await tester.pumpAndSettle();

      expect(find.text('Jo'), findsOneWidget);
      expect(find.text('Bet this street'), findsOneWidget);
      expect(find.text('30'), findsWidgets);
      // An older view omits the hand total and refund information.
      expect(find.text('In this hand'), findsNothing);
      expect(find.textContaining('refund'), findsNothing);
    });
  });

  group('zero stack', () {
    testWidgets('a zero stack asks the host for chips', (tester) async {
      final server = serverFor(holdemZeroStackScenario());
      await showHoldemTable(tester, server);

      expect(
        find.text('You’re out of chips. Ask the host for chips.'),
        findsOneWidget,
      );
      expect(
        find.text('Only the host can add chips, between hands.'),
        findsOneWidget,
      );
      expect(find.widgetWithText(FilledButton, 'Fold'), findsNothing);
      expect(find.widgetWithText(FilledButton, 'Call 30'), findsNothing);
    });
  });
}
