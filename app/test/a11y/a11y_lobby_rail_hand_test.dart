/// Lobby rail hand semantics (#115): the public hand card a rail
/// spectator watches while a hand runs, as a screen reader meets it.
///
/// The game centres (#657-#660) announce the pot, board and actor as
/// headings/live regions, but the rail card in the lobby was plain
/// text and separate card stops: the pot was not a heading, the
/// public cards read as one stop per card with no "public cards"
/// context, and none of pot/board/actor was a live region, so a
/// spectator was never told the hand had moved. The empty-board and
/// waiting lines were plain text too.
library;

import 'package:dekki/api/table_command_sync.dart';
import 'package:dekki/api/table_read_sync.dart';
import 'package:dekki/core/core.dart';
import 'package:dekki/features/lobby/lobby_screen.dart';
import 'package:dekki/features/lobby/lobby_view_model.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../core/test_helpers.dart';
import 'a11y_test_helpers.dart';

/// Every semantics node's data, walked from the render view's root
/// (as in `a11y_lobby_status_test.dart`), so duplicate labels can be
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
    reason: '$label must announce changes to a waiting spectator',
  );
}

/// Pumps the rail lobby with [railHand] as the public hand snapshot,
/// as `showLobby` does for its canned hand.
Future<void> _showRailHand(
  WidgetTester tester,
  LobbyRailHand railHand, {
  Brightness brightness = Brightness.light,
  double textScaleFactor = 1.0,
}) async {
  tester.view.physicalSize = const Size(390, 1200);
  tester.view.devicePixelRatio = 1.0;
  addTearDown(tester.view.reset);
  tester.binding.handleAppLifecycleStateChanged(AppLifecycleState.resumed);
  final sync = TableReadSync(
    sessionId: 'a11y-lobby-rail-hand',
    transport: LobbyTestTransport(LobbyViewpoint.rail),
    tokens: LobbyTestTokens(),
  );
  addTearDown(sync.dispose);
  await tester.pumpWidget(
    MaterialApp(
      debugShowCheckedModeBanner: false,
      theme: brightness == Brightness.dark
          ? DekkiTheme.dark()
          : DekkiTheme.light(),
      builder: (context, inner) {
        final media = MediaQuery.of(context);
        return MediaQuery(
          data: media.copyWith(
            textScaler: TextScaler.linear(textScaleFactor),
            disableAnimations: true,
          ),
          child: inner!,
        );
      },
      home: LobbyScreen(
        sync: sync,
        commands: TableCommandSync(
          reads: sync,
          transport: LobbyTestCommandTransport(),
          tokens: LobbyTestTokens(),
        ),
        inviteCode: 'FRIDAY-42',
        onShareInvite: () {},
        railHandOf: (_) => railHand,
      ),
    ),
  );
  await tester.pumpAndSettle();
}

void main() {
  setUpAll(loadBundledFonts);

  group('lobby rail hand', () {
    for (final brightness in Brightness.values) {
      testWidgets('pot, public cards and actor (${brightness.name})', (
        tester,
      ) async {
        // Ana on the rail, Sam to act, three public cards, pot 180.
        await showLobby(tester, LobbyViewpoint.rail, brightness: brightness);
        await checkA11yGuidelines(tester);

        final nodes = await _semantics(tester);
        _expectHeading(nodes, 'Pot 180');
        _expectLive(nodes, 'Pot 180');
        // One announced stop for the public cards, in words, live so
        // a new card is announced as it lands; the visible cards are
        // not separate stops beside it.
        _expectLive(
          nodes,
          'Public cards: 7 of clubs, King of diamonds, 2 of spades',
        );
        for (final card in ['7 of clubs', 'King of diamonds', '2 of spades']) {
          expect(
            nodes.where((node) => node.label == card),
            isEmpty,
            reason: '$card must not be a separate stop; ${_labels(nodes)}',
          );
        }
        _expectLive(nodes, 'Sam to act');
        expect(tester.takeException(), isNull);
      });
    }

    testWidgets('empty board and waiting actor announce themselves', (
      tester,
    ) async {
      await _showRailHand(
        tester,
        const LobbyRailHand(board: [], pot: 0, actingMemberId: ''),
      );
      await checkA11yGuidelines(tester);

      final nodes = await _semantics(tester);
      _expectHeading(nodes, 'Pot 0');
      _expectLive(nodes, 'Pot 0');
      _expectLive(nodes, 'No public cards yet.');
      _expectLive(nodes, 'Waiting for the next play');
      expect(tester.takeException(), isNull);
    });

    testWidgets('rail hand at 200% text', (tester) async {
      await showLobby(tester, LobbyViewpoint.rail, textScaleFactor: 2.0);

      final nodes = await _semantics(tester);
      _expectHeading(nodes, 'Pot 180');
      _expectLive(
        nodes,
        'Public cards: 7 of clubs, King of diamonds, 2 of spades',
      );
      _expectLive(nodes, 'Sam to act');
      expect(tester.takeException(), isNull);
    });
  });
}
