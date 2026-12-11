/// Hold'em table centre semantics (#115): the waiting / pot / board /
/// street / side-pots / showdown centre of the Hold'em table as a
/// screen reader meets it. Mirrors the Hearts centre slice (#657),
/// the Euchre centre slice (#658) and the Big Two centre slice
/// (#659).
///
/// Defects this pins, confirmed red first:
/// - The centre's state titles ('POT 180', the showdown headline)
///   were plain text, so heading navigation could not jump to the
///   centre's state, and the waiting state was not announced.
/// - State that changes under a waiting player — the pot, the board
///   as streets land, whose turn it is, bets and folds on the felt,
///   the out-of-chips / all-in lines, the showdown result — had no
///   live region, so it was never announced.
/// - The board read as separate card stops trailed by 'Face-down
///   card' placeholders for the undealt streets, with nothing saying
///   the cards were the board; the pot was announced twice (the
///   'POT 180' title and the bets row's 'Pot 180' chip); bet chips
///   were bare numbers ('Priya 30') with no verb.
/// - Showdown pot rows carried '·' / '—' separators and reveal rows
///   fragmented into text / card / text stops ('Priya shows ' /
///   'King of spades' / 'Queen of spades' / ' · Pair of Kings'), so
///   who showed what had to be reassembled by ear. A mucked hand
///   must stay mucked: its cards are never named.
library;

import 'package:dekki/api/gen/dekki/card/v1/holdem.pb.dart';
import 'package:dekki/api/table_command_sync.dart';
import 'package:dekki/api/table_read_sync.dart';
import 'package:dekki/core/core.dart';
import 'package:dekki/features/table/table_screen.dart';
import 'package:dekki/games/holdem/holdem_table_adapter.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:protobuf/protobuf.dart';

import '../core/test_helpers.dart';
import '../games/holdem/holdem_test_fakes.dart';
import 'a11y_test_helpers.dart';

/// Every semantics node's data, walked from the render view's root
/// (as in `a11y_bigtwo_center_test.dart`), so duplicate labels can be
/// counted rather than merged by a finder.
Future<List<SemanticsData>> _semantics(WidgetTester tester) async {
  final nodes = <SemanticsData>[];
  final handle = tester.ensureSemantics();
  try {
    await tester.pump();
    SemanticsNode? root;
    for (final renderView in tester.binding.renderViews) {
      root = renderView.owner?.semanticsOwner?.rootSemanticsNode;
      if (root != null) break;
    }
    void visit(SemanticsNode node) {
      nodes.add(node.getSemanticsData());
      node.visitChildren((child) {
        visit(child);
        return true;
      });
    }

    if (root != null) visit(root);
    return nodes;
  } finally {
    handle.dispose();
  }
}

String _labels(List<SemanticsData> nodes) => nodes
    .map((node) => node.label)
    .where((l) => l.isNotEmpty)
    .toList()
    .join(' | ');

/// The single node labelled exactly [label].
SemanticsData _byLabel(List<SemanticsData> nodes, String label) {
  final matches = nodes.where((node) => node.label == label).toList();
  expect(matches, hasLength(1), reason: '$label; labels: ${_labels(nodes)}');
  return matches.single;
}

/// Asserts [label] is a heading, reachable by heading navigation.
void _expectHeading(List<SemanticsData> nodes, String label) {
  expect(
    _byLabel(nodes, label).flagsCollection.isHeader,
    isTrue,
    reason: '$label must be reachable by heading navigation',
  );
}

/// Asserts [label] is announced exactly once, as a live region.
void _expectLive(List<SemanticsData> nodes, String label) {
  expect(
    _byLabel(nodes, label).flagsCollection.isLiveRegion,
    isTrue,
    reason: label,
  );
}

/// Asserts no semantics label still carries a raw suit glyph.
void _expectNoSuitGlyphs(List<SemanticsData> nodes) {
  for (final node in nodes) {
    expect(
      node.label,
      isNot(matches(RegExp('[♣♦♥♠]'))),
      reason: 'unspelled suit glyph in label: ${node.label}',
    );
  }
}

Future<void> _show(
  WidgetTester tester,
  HoldemScenario scenario, {
  Brightness brightness = Brightness.light,
  double textScaleFactor = 1.0,
}) async {
  setPhoneSize(tester);
  await showHoldemTable(
    tester,
    HoldemFakeServer(session: scenario.session, holdem: scenario.view),
    brightness: brightness,
    textScaleFactor: textScaleFactor,
  );
}

class _Tokens implements TableTokenProvider {
  @override
  Future<String?> token({required bool refresh}) async => 'holdem-token';
}

/// The waiting centre: no Hold'em view yet, so the adapter has no
/// hand state to show. `showHoldemTable` always supplies a view, so
/// this pumps the table with a null view directly.
Future<void> _showWaiting(WidgetTester tester) async {
  final scenario = holdemTableScenario();
  final server = HoldemFakeServer(
    session: scenario.session,
    holdem: scenario.view,
  );
  final reads = TableReadSync(
    sessionId: 'holdem-table',
    transport: server,
    tokens: _Tokens(),
  );
  final commands = TableCommandSync(
    reads: reads,
    transport: server,
    tokens: _Tokens(),
  );
  final adapter = HoldemTableAdapter(
    commands: commands,
    reads: reads,
    viewOf: (_) => null,
  );
  setPhoneSize(tester);
  tester.view.physicalSize = const Size(390, 844);
  tester.view.devicePixelRatio = 1.0;
  addTearDown(tester.view.reset);
  tester.binding.handleAppLifecycleStateChanged(AppLifecycleState.resumed);
  await tester.pumpWidget(
    MaterialApp(
      debugShowCheckedModeBanner: false,
      theme: DekkiTheme.light(),
      home: TableScreen(
        sync: reads,
        seatCount: TableSeatCount.six,
        adapter: adapter,
      ),
    ),
  );
  await tester.pumpAndSettle();
  addTearDown(() async {
    await tester.pumpWidget(const SizedBox.shrink());
    await reads.dispose();
  });
}

void main() {
  setUpAll(loadBundledFonts);

  group('holdem centre', () {
    for (final brightness in Brightness.values) {
      testWidgets('flop centre (${brightness.name})', (tester) async {
        // Flop 7♣ K♦ 2♠, Sam to act. Priya and Sam bet 30, Jo
        // folded. Pot 180.
        await _show(tester, holdemTableScenario(), brightness: brightness);
        await checkA11yGuidelines(tester);

        final nodes = await _semantics(tester);
        _expectHeading(nodes, 'Pot 180');
        _expectLive(nodes, 'Pot 180');
        // The board is one announced stop naming every board card;
        // the undealt turn/river placeholders are not 'Face-down
        // card' stops, and the board cards are not repeated as
        // separate stops.
        _expectLive(nodes, 'Board: 7 of clubs, King of diamonds, 2 of spades');
        for (final card in ['7 of clubs', 'King of diamonds', '2 of spades']) {
          expect(
            nodes.where((node) => node.label == card),
            isEmpty,
            reason: '$card must ride in the board label, not its own stop',
          );
        }
        _expectLive(nodes, 'Flop, Sam to act');
        // Bets and folds on the felt announce with a verb; the pot
        // is not repeated as a bets-row chip.
        _expectLive(nodes, 'Priya bet 30');
        _expectLive(nodes, 'Sam bet 30');
        _expectLive(nodes, 'Jo folded');
        _expectNoSuitGlyphs(nodes);
        expect(tester.takeException(), isNull);
      });

      testWidgets('showdown centre (${brightness.name})', (tester) async {
        // Board 7♣ K♦ 2♠ A♥ 9♦. Priya shows K♠ Q♠, Sam 9♥ 9♣, the
        // viewer A♣ A♦ and wins the 510 pot.
        await _show(tester, holdemShowdownScenario(), brightness: brightness);
        await checkA11yGuidelines(tester);

        final nodes = await _semantics(tester);
        _expectHeading(nodes, 'You win 510 with Three Aces');
        _expectLive(nodes, 'You win 510 with Three Aces');
        _byLabel(
          nodes,
          'Board: 7 of clubs, King of diamonds, 2 of spades, '
          'Ace of hearts, 9 of diamonds',
        );
        _byLabel(
          nodes,
          'Main pot 510, eligible: Priya, Sam, you. '
          'You win 510',
        );
        // Each reveal is one stop: who, their shown cards in words,
        // the hand, and any winnings.
        _byLabel(
          nodes,
          'Priya shows King of spades, Queen of spades, Pair of Kings',
        );
        _byLabel(nodes, 'Sam shows 9 of hearts, 9 of clubs, Three 9s');
        _byLabel(
          nodes,
          'You show Ace of clubs, Ace of diamonds, Three Aces, won 510',
        );
        _expectNoSuitGlyphs(nodes);
        expect(tester.takeException(), isNull);
      });
    }

    testWidgets('waiting centre is announced', (tester) async {
      await _showWaiting(tester);
      await checkA11yGuidelines(tester);

      final nodes = await _semantics(tester);
      _expectLive(nodes, 'Waiting for the Hold’em hand…');
      expect(tester.takeException(), isNull);
    });

    testWidgets('your turn is announced', (tester) async {
      await _show(tester, holdemYourTurnScenario());

      final nodes = await _semantics(tester);
      _expectHeading(nodes, 'Pot 180');
      _expectLive(nodes, 'Flop, your turn');
      expect(tester.takeException(), isNull);
    });

    testWidgets('preflop centre has no board stop', (tester) async {
      final table = holdemTableScenario();
      final view = table.view.deepCopy()
        ..phase = HoldEmPhase.HOLD_EM_PHASE_PREFLOP
        ..board.clear();
      await _show(tester, (session: table.session, view: view));

      final nodes = await _semantics(tester);
      _expectLive(nodes, 'Preflop, Sam to act');
      expect(
        nodes.where((node) => node.label.startsWith('Board:')),
        isEmpty,
        reason: 'no board is dealt preflop; labels: ${_labels(nodes)}',
      );
      expect(tester.takeException(), isNull);
    });

    testWidgets('side pots centre names each pot and who can win it', (
      tester,
    ) async {
      // Turn, all-in runout: main 1,455 (Priya, Mia, you), side 240
      // (Priya, you), no one to act.
      await _show(tester, holdemSidePotsScenario());
      await checkA11yGuidelines(tester);

      var nodes = await _semantics(tester);
      _expectHeading(nodes, 'Turn, dealing the river');
      _expectLive(nodes, 'Turn, dealing the river');
      _expectLive(
        nodes,
        'Board: Queen of hearts, 8 of clubs, 3 of diamonds, '
        'Queen of spades',
      );
      // The expandable pots title reads in words, not caps.
      expect(
        nodes.where((node) => node.label.contains('Pots 1695')),
        hasLength(1),
        reason: 'labels: ${_labels(nodes)}',
      );
      expect(
        nodes.where((node) => node.label.contains('POTS')),
        isEmpty,
        reason: 'labels: ${_labels(nodes)}',
      );

      await tester.tap(find.text('POTS 1695'));
      await tester.pumpAndSettle();
      nodes = await _semantics(tester);
      _byLabel(nodes, 'Main pot 1455, eligible: Priya, Mia, you');
      _byLabel(nodes, 'Side pot 240, eligible: Priya, you');
      _expectNoSuitGlyphs(nodes);
      expect(tester.takeException(), isNull);
    });

    testWidgets('fold win is announced', (tester) async {
      await _show(tester, holdemFoldWinScenario());

      final nodes = await _semantics(tester);
      _expectHeading(nodes, 'You take the pot — everyone else folded');
      _expectLive(nodes, 'You take the pot — everyone else folded');
      expect(tester.takeException(), isNull);
    });

    testWidgets('mucked reveal never names the mucked cards', (tester) async {
      final showdown = holdemShowdownScenario();
      final view = showdown.view.deepCopy()..reveals[0].shown = false;
      await _show(tester, (session: showdown.session, view: view));

      final nodes = await _semantics(tester);
      _byLabel(nodes, 'Priya mucked');
      for (final card in ['King of spades', 'Queen of spades']) {
        expect(
          nodes.where((node) => node.label.contains(card)),
          isEmpty,
          reason:
              'mucked card $card must not be named; '
              'labels: ${_labels(nodes)}',
        );
      }
      expect(tester.takeException(), isNull);
    });

    testWidgets('out of chips is announced', (tester) async {
      await _show(tester, holdemZeroStackScenario());

      final nodes = await _semantics(tester);
      _expectLive(nodes, 'You’re out of chips. Ask the host for chips.');
      expect(tester.takeException(), isNull);
    });

    testWidgets('flop centre at 200% text', (tester) async {
      await _show(tester, holdemTableScenario(), textScaleFactor: 2.0);

      final nodes = await _semantics(tester);
      _expectHeading(nodes, 'Pot 180');
      _expectLive(nodes, 'Flop, Sam to act');
      expect(tester.takeException(), isNull);
    });
  });
}
