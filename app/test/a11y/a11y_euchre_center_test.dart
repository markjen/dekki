/// Euchre table centre semantics (#115): the bidding / discard /
/// declare-alone / trick-play / hand-result centre of the Euchre table
/// as a screen reader meets it, beyond the trick-play card labels and
/// the go-alone switch the adapter already carried. Mirrors the Hearts
/// centre slice (#657).
///
/// Defects this pins, confirmed red first:
/// - The centre's state titles (teams/turned-up line, 'Name trump',
///   the pick-up line, '♦ TRUMP — Trick n', 'Hand complete' /
///   'Hand thrown in') were plain text, so heading navigation could
///   not jump to the centre's state.
/// - State that changes under a waiting player — who has passed, who
///   is winning the trick, the alone/sitting-out lines, the hand
///   result — had no live region, so it was never announced.
/// - Suit symbols and short card labels in centre text ('♦ Diamonds
///   is trump', 'You picked up J♦', 'Trump: A♦ K♦ J♦', the name-trump
///   suit chips) were not spelled out, unlike card accessible names
///   ('Jack of diamonds') everywhere else; a screen reader may skip
///   or misread the glyph. The round-2 'Turned up:' text and its card
///   were also two stops for one fact.
library;

import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../core/test_helpers.dart';
import '../games/euchre/euchre_test_fakes.dart';
import 'a11y_test_helpers.dart';

/// Every semantics node's data, walked from the render view's root
/// (as in `a11y_hearts_center_test.dart`), so duplicate labels can be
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
  EuchreScenario scenario, {
  Brightness brightness = Brightness.light,
  double textScaleFactor = 1.0,
}) async {
  setPhoneSize(tester);
  await showEuchreTable(
    tester,
    EuchreFakeServer(session: scenario.session, euchre: scenario.view),
    brightness: brightness,
    textScaleFactor: textScaleFactor,
  );
}

void main() {
  setUpAll(loadBundledFonts);

  group('euchre centre', () {
    for (final brightness in Brightness.values) {
      testWidgets('bid round 1 centre (${brightness.name})', (tester) async {
        // Priya, Sam and Jo passed; Rowan (the viewer) deals and acts.
        await _show(tester, euchreRoundOneScenario(), brightness: brightness);
        await checkA11yGuidelines(tester);

        final nodes = await _semantics(tester);
        _expectHeading(nodes, 'You and Sam versus Priya and Jo, turned up:');
        _expectLive(nodes, 'You and Sam versus Priya and Jo, turned up:');
        // The upcard is one stop, spelled out.
        _byLabel(nodes, 'Jack of diamonds');
        // Who has passed changes under the viewer and must announce.
        _expectLive(nodes, 'Priya, Sam and Jo passed');
        _expectLive(nodes, "Order up: make diamonds (the upcard's suit) trump");
        _expectNoSuitGlyphs(nodes);
        expect(tester.takeException(), isNull);
      });

      testWidgets('trick centre (${brightness.name})', (tester) async {
        // Trick 3, diamonds trump, Sam led 9♥, Jo trumped with the
        // left bower and is winning, Rowan to follow.
        await _show(tester, euchreTrickScenario(), brightness: brightness);
        await checkA11yGuidelines(tester);

        final nodes = await _semantics(tester);
        _expectHeading(nodes, 'Diamonds trump, trick 3');
        _expectLive(nodes, 'Diamonds trump, trick 3');
        _expectLive(nodes, 'You and Sam 2, Priya and Jo 0 tricks');
        _expectLive(nodes, 'Jo is winning this trick');
        _byLabel(nodes, 'Sam played 9 of hearts');
        _byLabel(nodes, 'Jo played Jack of hearts, the left bower, trump');
        _expectNoSuitGlyphs(nodes);
        expect(tester.takeException(), isNull);
      });

      testWidgets('score centre (${brightness.name})', (tester) async {
        await _show(tester, euchreScoreScenario(), brightness: brightness);
        await checkA11yGuidelines(tester);

        final nodes = await _semantics(tester);
        _expectHeading(nodes, 'Hand complete');
        _expectLive(nodes, 'Hand complete');
        _expectLive(nodes, 'You called Diamonds and took 4 of 5 — that’s +1.');
        // Score rows read as one labelled stop each.
        _byLabel(nodes, 'Priya and Jo, +0, 1 tricks, 5 total');
        _byLabel(nodes, 'You and Sam, +1, 4 tricks, 7 total');
        _expectLive(nodes, 'You and Sam need 3 more, first to 10');
        _expectNoSuitGlyphs(nodes);
        expect(tester.takeException(), isNull);
      });
    }

    testWidgets('bid round 2 centre names trump without glyphs', (
      tester,
    ) async {
      await _show(tester, euchreRoundTwoScenario());

      final nodes = await _semantics(tester);
      _byLabel(nodes, 'You and Sam versus Priya and Jo');
      // 'Turned up:' and its card are one stop, not two.
      _byLabel(nodes, 'Turned up: Jack of diamonds');
      _expectHeading(nodes, 'Name trump — not Diamonds');
      _expectLive(nodes, 'Name trump — not Diamonds');
      _expectLive(nodes, 'Sam and Jo passed');
      for (final suit in ['Clubs', 'Hearts', 'Spades']) {
        final chip = _byLabel(nodes, 'Name trump: $suit');
        expect(chip.flagsCollection.isButton, isTrue, reason: suit);
        expect(chip.hasAction(SemanticsAction.tap), isTrue, reason: suit);
      }
      _expectNoSuitGlyphs(nodes);
      expect(tester.takeException(), isNull);
    });

    testWidgets('discard centre spells the pick-up and trump cards', (
      tester,
    ) async {
      // The adapter remembers the upcard it saw in round 1; script
      // the pick-up by swapping in the discard view.
      final roundOne = euchreRoundOneScenario();
      final server = EuchreFakeServer(
        session: roundOne.session,
        euchre: roundOne.view,
      );
      setPhoneSize(tester);
      final harness = await showEuchreTable(tester, server);
      final discard = euchreDiscardScenario();
      server.session = discard.session;
      server.euchre = discard.view;
      await harness.reads.refresh();
      await tester.pumpAndSettle();
      await checkA11yGuidelines(tester);

      final nodes = await _semantics(tester);
      _expectHeading(
        nodes,
        'You picked up Jack of diamonds. Diamonds is trump.',
      );
      _expectLive(nodes, 'You picked up Jack of diamonds. Diamonds is trump.');
      _expectLive(
        nodes,
        'Trump: Ace of diamonds, King of diamonds, Jack of diamonds, '
        'tap one card to discard',
      );
      _expectNoSuitGlyphs(nodes);
      expect(tester.takeException(), isNull);
    });

    testWidgets('declare-alone centre is announced', (tester) async {
      await _show(tester, euchreDeclareAloneScenario());

      final nodes = await _semantics(tester);
      _expectHeading(
        nodes,
        'You called Diamonds — go alone, or play with your partner?',
      );
      _expectLive(
        nodes,
        'You called Diamonds — go alone, or play with your partner?',
      );
      _expectNoSuitGlyphs(nodes);
      expect(tester.takeException(), isNull);
    });

    testWidgets('defend-alone centre is announced', (tester) async {
      await _show(tester, euchreDefendAloneScenario());

      final nodes = await _semantics(tester);
      _expectHeading(
        nodes,
        'Rowan is going alone — defend alone, or play with your partner?',
      );
      _expectLive(
        nodes,
        'Rowan is going alone — defend alone, or play with your partner?',
      );
      _expectNoSuitGlyphs(nodes);
      expect(tester.takeException(), isNull);
    });

    testWidgets('left bower in hand is spelled out', (tester) async {
      await _show(tester, euchreLeftBowerFanScenario());

      final nodes = await _semantics(tester);
      _expectHeading(nodes, 'Diamonds trump, trick 1');
      _expectLive(nodes, 'Priya leads');
      _byLabel(nodes, 'Left bower: Jack of hearts counts as diamonds trump');
      _expectNoSuitGlyphs(nodes);
      expect(tester.takeException(), isNull);
    });

    testWidgets('alone lines are announced', (tester) async {
      await _show(tester, euchreAlonePlayScenario());

      final nodes = await _semantics(tester);
      _expectLive(nodes, 'You play alone — Sam sits out');
      _expectNoSuitGlyphs(nodes);
      expect(tester.takeException(), isNull);
    });

    testWidgets('thrown-in hand is announced', (tester) async {
      await _show(tester, euchreThrownInScenario());

      final nodes = await _semantics(tester);
      _expectHeading(nodes, 'Hand thrown in');
      _expectLive(nodes, 'Hand thrown in');
      _expectLive(nodes, 'Everyone passed — the hand is redealt.');
      _expectNoSuitGlyphs(nodes);
      expect(tester.takeException(), isNull);
    });

    testWidgets('trick centre at 200% text', (tester) async {
      await _show(tester, euchreTrickScenario(), textScaleFactor: 2.0);

      final nodes = await _semantics(tester);
      _expectHeading(nodes, 'Diamonds trump, trick 3');
      _expectLive(nodes, 'Jo is winning this trick');
      expect(tester.takeException(), isNull);
    });
  });
}
