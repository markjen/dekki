/// Hearts table centre semantics (#115): the pass / play / score
/// centre of the Hearts table as a screen reader meets it, beyond the
/// trick-play card labels the adapter already carried.
///
/// Defects this pins, confirmed red first:
/// - The bold state titles (pass instruction, 'TRICK n', 'Hand n
///   complete' / match winner) were plain text, so heading navigation
///   could not jump to the centre's state (the gap fixed for the
///   lobby, switch-game sheet and other screens).
/// - State that changes under a waiting player — who has passed, who
///   is winning the trick, hearts broken, the hand/match result —
///   had no live region, so it was never announced.
/// - Suit symbols in centre text ('must follow ♣', '♣ led by Priya',
///   'You played 8♥') were not spelled out, unlike card accessible
///   names ('8 of hearts') everywhere else; a screen reader may skip
///   or misread the glyph.
library;

import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../core/test_helpers.dart';
import '../games/hearts/hearts_test_fakes.dart';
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
  HeartsScenario scenario, {
  Brightness brightness = Brightness.light,
  double textScaleFactor = 1.0,
}) async {
  setPhoneSize(tester);
  await showHeartsTable(
    tester,
    HeartsFakeServer(session: scenario.session, hearts: scenario.view),
    brightness: brightness,
    textScaleFactor: textScaleFactor,
  );
}

void main() {
  setUpAll(loadBundledFonts);

  group('hearts centre', () {
    for (final brightness in Brightness.values) {
      testWidgets('pass centre (${brightness.name})', (tester) async {
        // Priya and Sam have passed; Rowan (the viewer) has not.
        await _show(
          tester,
          heartsPassScenario(passed: const [true, true, false, false]),
          brightness: brightness,
        );
        await checkA11yGuidelines(tester);

        final nodes = await _semantics(tester);
        _expectHeading(nodes, 'Pass 3 cards to Priya (on your left)');
        // Who has passed changes under the viewer and must announce.
        _expectLive(nodes, 'Priya and Sam passed');
        _expectNoSuitGlyphs(nodes);
        expect(tester.takeException(), isNull);
      });

      testWidgets('play centre (${brightness.name})', (tester) async {
        // Trick 8, clubs led by Priya, Sam winning, Rowan to follow.
        await _show(tester, heartsPlayScenario(), brightness: brightness);
        await checkA11yGuidelines(tester);

        final nodes = await _semantics(tester);
        _expectHeading(nodes, 'TRICK 8');
        _expectLive(nodes, 'TRICK 8');
        _expectLive(nodes, 'clubs led by Priya');
        _expectLive(nodes, 'Sam is winning this trick');
        _expectLive(nodes, 'You · must follow clubs');
        _expectNoSuitGlyphs(nodes);
        expect(tester.takeException(), isNull);
      });

      testWidgets('score centre (${brightness.name})', (tester) async {
        await _show(tester, heartsScoreScenario(), brightness: brightness);
        await checkA11yGuidelines(tester);

        final nodes = await _semantics(tester);
        _expectHeading(nodes, 'Hand 5 complete');
        _expectLive(nodes, 'Hand 5 complete');
        // Score rows read as one labelled stop each.
        _byLabel(nodes, 'Priya, 11 this hand, 44 total');
        _byLabel(nodes, 'You, 6 this hand, 31 total');
        _expectNoSuitGlyphs(nodes);
        expect(tester.takeException(), isNull);
      });
    }

    testWidgets('trick centre spells the viewer card and hearts broken', (
      tester,
    ) async {
      // Trick 7, hearts broken, Rowan played 8♥, Priya winning.
      await _show(tester, heartsTrickScenario());

      final nodes = await _semantics(tester);
      _expectHeading(nodes, 'TRICK 7 · hearts broken');
      _expectLive(nodes, 'TRICK 7 · hearts broken');
      _expectLive(nodes, 'hearts led by Jo');
      _expectLive(nodes, 'Priya is winning this trick');
      _byLabel(nodes, 'You played 8 of hearts');
      _expectNoSuitGlyphs(nodes);
      expect(tester.takeException(), isNull);
    });

    testWidgets('match result and moon are announced', (tester) async {
      await _show(tester, heartsMatchScenario());

      final nodes = await _semantics(tester);
      _expectHeading(nodes, 'You win the match!');
      _expectLive(nodes, 'You win the match!');
      expect(tester.takeException(), isNull);
    });

    testWidgets('moon result is a live region', (tester) async {
      await _show(tester, heartsMoonScenario());

      final nodes = await _semantics(tester);
      _expectLive(nodes, 'Jo shot the moon! −26 for Jo, 0 for everyone else.');
      expect(tester.takeException(), isNull);
    });

    testWidgets('play centre at 200% text', (tester) async {
      await _show(tester, heartsPlayScenario(), textScaleFactor: 2.0);

      final nodes = await _semantics(tester);
      _expectHeading(nodes, 'TRICK 8');
      _expectLive(nodes, 'You · must follow clubs');
      expect(tester.takeException(), isNull);
    });
  });
}
