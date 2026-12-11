/// Big Two table centre semantics (#115): the waiting / last-play /
/// lead-reset / fresh-lead / hand-complete centre of the Big Two table
/// as a screen reader meets it. Mirrors the Hearts centre slice (#657)
/// and the Euchre centre slice (#658).
///
/// Defects this pins, confirmed red first:
/// - The centre's state titles ('LAST PLAY · PRIYA', 'YOUR LEAD',
///   'Your lead' / 'Priya leads', 'Hand complete') were plain text, so
///   heading navigation could not jump to the centre's state.
/// - State that changes under a waiting player — the last play and its
///   owner, who has passed, the lead reset, who leads, the finish
///   order — had no live region, so it was never announced.
/// - Suit glyphs and short card labels in centre text ('Single K♣ to
///   beat', 'All passed on your 2♣', 'must include 3♦', a straight's
///   '8–Q' range) were not spelled out, unlike card accessible names
///   ('King of clubs') everywhere else; a screen reader may skip or
///   misread the glyph.
/// - The finish table read as three disconnected stops per row
///   ('1st' / 'Jo' / '0') under a separate header row, so the cards
///   left had no label attached.
library;

import 'package:dekki/api/gen/dekki/card/v1/big_two.pb.dart';
import 'package:dekki/api/gen/dekki/card/v1/common.pb.dart' as wire;
import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../core/test_helpers.dart';
import '../games/bigtwo/bigtwo_test_fakes.dart';
import 'a11y_test_helpers.dart';

/// Every semantics node's data, walked from the render view's root
/// (as in `a11y_euchre_center_test.dart`), so duplicate labels can be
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
  BigTwoScenario scenario, {
  Brightness brightness = Brightness.light,
  double textScaleFactor = 1.0,
}) async {
  setPhoneSize(tester);
  await showBigTwoTable(
    tester,
    BigTwoFakeServer(session: scenario.session, bigtwo: scenario.view),
    brightness: brightness,
    textScaleFactor: textScaleFactor,
  );
}

void main() {
  setUpAll(loadBundledFonts);

  group('big two centre', () {
    for (final brightness in Brightness.values) {
      testWidgets('last-play centre (${brightness.name})', (tester) async {
        // Priya played K♣, Sam and Jo passed, Rowan to beat it.
        await _show(tester, bigtwoPlayScenario(), brightness: brightness);
        await checkA11yGuidelines(tester);

        final nodes = await _semantics(tester);
        _expectHeading(nodes, 'Last play, Priya');
        _expectLive(nodes, 'Last play, Priya');
        // The centre card keeps its accessible name, once.
        _byLabel(nodes, 'King of clubs');
        _expectLive(nodes, 'Single King of clubs to beat');
        // Who has passed changes under the viewer and must announce.
        _expectLive(nodes, 'Sam and Jo passed');
        _expectNoSuitGlyphs(nodes);
        expect(tester.takeException(), isNull);
      });

      testWidgets('finish centre (${brightness.name})', (tester) async {
        // Jo 1st, Rowan 2nd, Priya 3rd, Sam last with 6 cards left.
        await _show(tester, bigtwoFinishScenario(), brightness: brightness);
        await checkA11yGuidelines(tester);

        final nodes = await _semantics(tester);
        _expectHeading(nodes, 'Hand complete, Jo finished first');
        _expectLive(nodes, 'Hand complete, Jo finished first');
        // Finish rows read as one labelled stop each, with the cards
        // left attached; the header row is not separate stops.
        _byLabel(nodes, '1st, Jo, 0 cards left');
        _byLabel(nodes, '2nd, You, 0 cards left');
        _byLabel(nodes, '3rd, Priya, 0 cards left');
        _byLabel(nodes, '4th, Sam, 6 cards left');
        for (final header in ['Finish', 'Player', 'Cards left']) {
          expect(
            nodes.where((node) => node.label == header),
            isEmpty,
            reason: '$header header must not be its own stop',
          );
        }
        _expectNoSuitGlyphs(nodes);
        expect(tester.takeException(), isNull);
      });
    }

    testWidgets('pair centre names the combination to beat', (tester) async {
      await _show(tester, bigtwoPairScenario());

      final nodes = await _semantics(tester);
      _expectHeading(nodes, 'Last play, Priya');
      _byLabel(nodes, '9 of diamonds');
      _byLabel(nodes, '9 of clubs');
      _expectLive(nodes, 'Pair of 9s to beat');
      _expectNoSuitGlyphs(nodes);
      expect(tester.takeException(), isNull);
    });

    testWidgets('straight centre spells the range out', (tester) async {
      final play = bigtwoPlayScenario();
      await _show(tester, (
        session: play.session,
        view: BigTwoView(
          currentPlay: wire.CardList(
            cards: [
              bigtwoCard(wire.Rank.RANK_EIGHT, wire.Suit.SUIT_HEARTS),
              bigtwoCard(wire.Rank.RANK_NINE, wire.Suit.SUIT_DIAMONDS),
              bigtwoCard(wire.Rank.RANK_TEN, wire.Suit.SUIT_HEARTS),
              bigtwoCard(wire.Rank.RANK_JACK, wire.Suit.SUIT_DIAMONDS),
              bigtwoCard(wire.Rank.RANK_QUEEN, wire.Suit.SUIT_CLUBS),
            ],
          ),
          currentOwnerSeat: 0,
          turnSeat: 3,
          cardsLeft: [8, 11, 4, 5],
        ),
      ));

      final nodes = await _semantics(tester);
      _expectHeading(nodes, 'Last play, Priya');
      _expectLive(nodes, 'Straight 8 to Queen to beat');
      _expectNoSuitGlyphs(nodes);
      expect(tester.takeException(), isNull);
    });

    testWidgets('lead-reset centre is announced', (tester) async {
      // The adapter remembers the last play; script the reset by
      // swapping in the cleared-centre view.
      final played = bigtwoPlayedTwoScenario();
      final server = BigTwoFakeServer(
        session: played.session,
        bigtwo: played.view,
      );
      setPhoneSize(tester);
      final harness = await showBigTwoTable(tester, server);

      var nodes = await _semantics(tester);
      _expectHeading(nodes, 'Last play, you');
      _expectLive(nodes, 'Single 2 of clubs to beat');

      final lead = bigtwoLeadScenario();
      server.session = lead.session;
      server.bigtwo = lead.view;
      await harness.reads.refresh();
      await tester.pumpAndSettle();
      await checkA11yGuidelines(tester);

      nodes = await _semantics(tester);
      _expectHeading(nodes, 'Your lead');
      _expectLive(nodes, 'Your lead');
      _expectLive(nodes, 'All passed on your 2 of clubs, centre cleared');
      _expectNoSuitGlyphs(nodes);
      expect(tester.takeException(), isNull);
    });

    testWidgets('opening lead spells the required card', (tester) async {
      // Hand 1: Rowan holds 3♦ and opens.
      await _show(tester, bigtwoHandScenario());

      final nodes = await _semantics(tester);
      _expectHeading(nodes, 'Your lead');
      _expectLive(nodes, 'Your lead');
      _expectLive(nodes, 'The opening play must include 3 of diamonds');
      _expectNoSuitGlyphs(nodes);
      expect(tester.takeException(), isNull);
    });

    testWidgets('fresh lead for the viewer is announced', (tester) async {
      await _show(tester, bigtwoLeadScenario());

      final nodes = await _semantics(tester);
      _expectHeading(nodes, 'Your lead');
      _expectLive(nodes, 'Your lead');
      _expectLive(nodes, 'Play any single, pair, triple or five-card hand');
      _expectNoSuitGlyphs(nodes);
      expect(tester.takeException(), isNull);
    });

    testWidgets('fresh lead for another player is announced', (tester) async {
      final hand = bigtwoHandScenario(turnSeat: 0);
      await _show(tester, (
        session: hand.session,
        view: BigTwoView(turnSeat: 0, cardsLeft: [13, 13, 13, 13]),
      ));

      final nodes = await _semantics(tester);
      _expectHeading(nodes, 'Priya leads');
      _expectLive(nodes, 'Priya leads');
      _expectLive(nodes, 'Any combination may start the round');
      _expectNoSuitGlyphs(nodes);
      expect(tester.takeException(), isNull);
    });

    testWidgets('last-play centre at 200% text', (tester) async {
      await _show(tester, bigtwoPlayScenario(), textScaleFactor: 2.0);

      final nodes = await _semantics(tester);
      _expectHeading(nodes, 'Last play, Priya');
      _expectLive(nodes, 'Sam and Jo passed');
      expect(tester.takeException(), isNull);
    });
  });
}
