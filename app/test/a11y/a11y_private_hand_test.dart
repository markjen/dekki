/// Screen-reader coverage for the private hand under hold to peek
/// (#115): `features/table/table_private_hand.dart`.
///
/// With hold to peek on (the default for Nearby tables), a sighted
/// player presses and holds the hand to see their cards. A screen
/// reader's long-press action fires the press and the release back to
/// back, so the faces never stay revealed for it, and each card was
/// announced only as "Face-down card". A blind player could not learn
/// their own hand, even on their turn with cards to choose. With a
/// screen reader on, the cards are now announced by name while the
/// faces stay down on screen: speech reaches only the player, so the
/// screen stays private, which is what hold to peek protects.
library;

import 'package:dekki/api/gen/dekki/card/v1/common.pb.dart' as wire;
import 'package:dekki/core/core.dart';
import 'package:dekki/features/table/table_private_hand.dart';
import 'package:flutter/semantics.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../core/test_helpers.dart';
import 'a11y_test_helpers.dart';

final _cards = [
  wire.Card(rank: wire.Rank.RANK_ACE, suit: wire.Suit.SUIT_SPADES),
  wire.Card(rank: wire.Rank.RANK_TEN, suit: wire.Suit.SUIT_HEARTS),
  wire.Card(rank: wire.Rank.RANK_TWO, suit: wire.Suit.SUIT_CLUBS),
];

List<PlayingCard> get _playing =>
    _cards.map(tablePlayingCard).whereType<PlayingCard>().toList();

Future<void> _pumpHand(
  WidgetTester tester, {
  required bool screenReader,
  bool holdToPeek = true,
  bool revealAllowed = true,
  Set<PlayingCard> eligible = const {},
  Brightness brightness = Brightness.light,
}) async {
  setPhoneSize(tester);
  await tester.pumpWidget(
    buildDekkiTestApp(
      brightness: brightness,
      disableAnimations: true,
      child: Builder(
        builder: (context) => MediaQuery(
          data: MediaQuery.of(context)
              .copyWith(accessibleNavigation: screenReader),
          child: Center(
            child: TablePrivateHand(
              cards: _cards,
              sortOrder: HandSortOrder.suitHighToLow,
              holdToPeek: holdToPeek,
              revealAllowed: revealAllowed,
              eligibleCards: eligible,
              selectedCards: const {},
              maxSelection: 1,
              onSelectionChanged: (_) {},
            ),
          ),
        ),
      ),
    ),
  );
  await tester.pumpAndSettle();
}

/// Every announced label under the hand, one entry per line.
List<String> _labels(WidgetTester tester) {
  final labels = <String>[];
  void visit(SemanticsNode node) {
    // Cards without actions merge into the hand's container label, one
    // per line, so split merged labels back into what is announced.
    labels.addAll(node.label.split('\n').where((line) => line.isNotEmpty));
    node.visitChildren((child) {
      visit(child);
      return true;
    });
  }

  visit(tester.getSemantics(find.byType(TablePrivateHand)));
  return labels;
}

/// The semantics node under the hand announced exactly as [label].
SemanticsNode _node(WidgetTester tester, String label) {
  SemanticsNode? found;
  void visit(SemanticsNode node) {
    if (node.label == label) found = node;
    node.visitChildren((child) {
      visit(child);
      return true;
    });
  }

  visit(tester.getSemantics(find.byType(TablePrivateHand)));
  expect(found, isNotNull, reason: label);
  return found!;
}

void main() {
  setUpAll(loadBundledFonts);

  group('private hand under hold to peek', () {
    testWidgets('a screen reader hears the cards; the faces stay down', (
      tester,
    ) async {
      final semantics = tester.ensureSemantics();
      try {
        await _pumpHand(tester, screenReader: true);
        final labels = _labels(tester);
        for (final card in _playing) {
          expect(labels, contains(card.accessibleName));
        }
        expect(labels, isNot(contains('Face-down card')));
        // Press and hold does nothing for a screen reader, so the hand
        // does not offer it.
        expect(labels, contains('Your hand'));
        expect(labels.join(' '), isNot(contains('hold to peek')));
      } finally {
        semantics.dispose();
      }
      // The screen still shows card backs.
      for (final tile in tester.widgetList<DekkiPlayingCard>(
        find.byType(DekkiPlayingCard),
      )) {
        expect(tile.faceDown, isTrue);
      }
      expect(tester.takeException(), isNull);
    });

    testWidgets('on their turn the playable cards are named and selectable', (
      tester,
    ) async {
      final semantics = tester.ensureSemantics();
      try {
        final ace = _playing.first;
        await _pumpHand(tester, screenReader: true, eligible: {ace});
        expect(
          _node(tester, ace.accessibleName),
          isSemantics(
            label: ace.accessibleName,
            hasCheckedState: true,
            isChecked: false,
            hasTapAction: true,
          ),
        );
      } finally {
        semantics.dispose();
      }
      expect(tester.takeException(), isNull);
    });

    testWidgets('without a screen reader the cards stay unnamed', (
      tester,
    ) async {
      final semantics = tester.ensureSemantics();
      try {
        await _pumpHand(tester, screenReader: false);
        final labels = _labels(tester);
        for (final card in _playing) {
          expect(labels, isNot(contains(card.accessibleName)));
        }
        expect(labels, contains('Face-down card'));
        expect(labels, contains('Your hand. Press and hold to peek'));
      } finally {
        semantics.dispose();
      }
    });

    testWidgets('a hand the viewer may not see stays unnamed', (tester) async {
      final semantics = tester.ensureSemantics();
      try {
        await _pumpHand(tester, screenReader: true, revealAllowed: false);
        final labels = _labels(tester);
        for (final card in _playing) {
          expect(labels, isNot(contains(card.accessibleName)));
        }
      } finally {
        semantics.dispose();
      }
    });

    for (final brightness in Brightness.values) {
      testWidgets('meets the guidelines (${brightness.name})', (tester) async {
        await _pumpHand(
          tester,
          screenReader: true,
          eligible: {_playing.first},
          brightness: brightness,
        );
        await checkA11yGuidelines(tester);
        expect(tester.takeException(), isNull);
      });
    }
  });
}
