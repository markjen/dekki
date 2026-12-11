/// Accessibility coverage for the Hold'em betting panel (#115):
/// `holdem_betting_panel.dart` as a screen reader meets it.
///
/// The panel had no a11y coverage. The gaps that surfaced: the
/// quick amounts (Min / Pot / All-in) exposed no selected state,
/// and "All-in" alone carried no amount unlike its neighbours, so a
/// screen-reader user could not tell which amount was drafted or
/// what all-in would wager; and the stale-table banner, the
/// refused/unconfirmed wager notice and the invalid-amount error
/// were plain text with no live region, so none of them was
/// announced when it appeared. The cancel (✕) button is named by
/// its tooltip, as on the sheets; that is pinned here too, along
/// with there being no unlabelled button node anywhere.
library;

import 'dart:ui' as ui;

import 'package:dekki/core/models/playing_card.dart';
import 'package:dekki/games/holdem/holdem_betting_panel.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../core/test_helpers.dart';
import 'a11y_test_helpers.dart';

/// Every semantics node's data, walked from the render view's root
/// (as in `a11y_table_history_test.dart`).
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

List<SemanticsData> _labelled(List<SemanticsData> nodes, String label) =>
    nodes.where((node) => node.label == label).toList();

String _allLabels(List<SemanticsData> nodes) => nodes
    .map((node) => node.label)
    .where((l) => l.isNotEmpty)
    .toList()
    .join(' | ');

SemanticsData _one(List<SemanticsData> nodes, String label) {
  final matches = _labelled(nodes, label);
  expect(matches, hasLength(1), reason: 'labels: ${_allLabels(nodes)}');
  return matches.single;
}

void main() {
  late HoldemBettingController controller;
  late List<int> submitted;
  var closes = 0;
  var outcome = HoldemSubmitOutcome.committed;

  Future<void> showPanel(
    WidgetTester tester, {
    bool stale = false,
    bool sending = false,
  }) async {
    setPhoneSize(tester);
    controller = HoldemBettingController()..openPanel();
    if (stale) {
      controller.noteStale(detail: 'Mia raised to 60', draft: 40);
    }
    if (sending) controller.setSending(true);
    submitted = [];
    closes = 0;
    outcome = HoldemSubmitOutcome.committed;
    await tester.pumpWidget(
      buildDekkiTestApp(
        child: Padding(
          padding: const EdgeInsets.all(16),
          child: HoldemBettingPanel(
            controller: controller,
            range: (min: 40, max: 760, allIn: 760),
            callAmount: 20,
            ownCommitment: 0,
            stack: 760,
            potTotal: 100,
            currentBet: 20,
            ownCards: const [
              PlayingCard(CardRank.ace, CardSuit.spades),
              PlayingCard(CardRank.king, CardSuit.hearts),
            ],
            onSubmit: (target) async {
              submitted.add(target);
              return outcome;
            },
            onRetry: () async => outcome,
            onClose: () => closes++,
          ),
        ),
      ),
    );
    await tester.pumpAndSettle();
  }

  testWidgets('cancel is a labelled button and still closes', (tester) async {
    await showPanel(tester);
    final nodes = await _semantics(tester);
    // The tooltip is the icon button's semantics name, as on the
    // sheets (see a11y_choose_game_sheet_test.dart).
    final cancel = nodes.singleWhere((node) => node.tooltip == 'Cancel raise');
    expect(cancel.flagsCollection.isButton, isTrue);
    expect(cancel.flagsCollection.isEnabled, ui.Tristate.isTrue);
    // No unlabelled tap target anywhere on the panel: every button
    // node carries a label or a tooltip name. (MergeSemantics
    // around a button leaves a duplicate unlabelled button node;
    // this pins that out.)
    expect(
      nodes.where(
        (node) =>
            node.flagsCollection.isButton &&
            node.label.isEmpty &&
            node.tooltip.isEmpty,
      ),
      isEmpty,
      reason: 'labels: ${_allLabels(nodes)}',
    );
    await tester.tap(find.byTooltip('Cancel raise'));
    await tester.pumpAndSettle();
    expect(closes, 1);
  });

  testWidgets('quick amounts name their amount and the drafted one is '
      'selected', (tester) async {
    await showPanel(tester);
    var nodes = await _semantics(tester);
    // The draft starts at the minimum.
    expect(
      _one(nodes, 'Min 40').flagsCollection.isSelected,
      ui.Tristate.isTrue,
    );
    expect(
      _one(nodes, 'Pot 140').flagsCollection.isSelected,
      ui.Tristate.isFalse,
    );
    final allIn = _one(nodes, 'All-in 760');
    expect(allIn.flagsCollection.isButton, isTrue);
    expect(allIn.flagsCollection.isSelected, ui.Tristate.isFalse);
    // Visible text is unchanged: still plain "All-in".
    expect(find.text('All-in'), findsOneWidget);

    await tester.tap(find.text('Pot 140'));
    await tester.pumpAndSettle();
    nodes = await _semantics(tester);
    expect(
      _one(nodes, 'Pot 140').flagsCollection.isSelected,
      ui.Tristate.isTrue,
    );
    expect(
      _one(nodes, 'Min 40').flagsCollection.isSelected,
      ui.Tristate.isFalse,
    );
    _one(nodes, 'Raise to 140');

    await tester.tap(find.text('All-in'));
    await tester.pumpAndSettle();
    nodes = await _semantics(tester);
    // The quick amount and the submit button now share the label
    // "All-in 760"; the quick amount is the selected one.
    final allIns = _labelled(nodes, 'All-in 760');
    expect(allIns, hasLength(2), reason: 'labels: ${_allLabels(nodes)}');
    expect(
      allIns.where(
        (node) => node.flagsCollection.isSelected == ui.Tristate.isTrue,
      ),
      hasLength(1),
    );
  });

  testWidgets('all-in still takes two taps, named at each step', (
    tester,
  ) async {
    await showPanel(tester);
    await tester.tap(find.text('All-in'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('All-in 760'));
    await tester.pumpAndSettle();
    expect(submitted, isEmpty);
    _one(await _semantics(tester), 'Confirm all-in 760');
    await tester.tap(find.text('Confirm all-in 760'));
    await tester.pumpAndSettle();
    expect(submitted, [760]);
  });

  testWidgets('the stale-table banner is announced', (tester) async {
    await showPanel(tester, stale: true);
    final banner = _one(
      await _semantics(tester),
      'The table changed · Mia raised to 60. Your draft 40 was kept — '
      'still legal, tap again to send it.',
    );
    expect(banner.flagsCollection.isLiveRegion, isTrue);
  });

  testWidgets('an unconfirmed wager notice is announced, with Retry', (
    tester,
  ) async {
    await showPanel(tester);
    outcome = HoldemSubmitOutcome.retryable;
    await tester.tap(find.text('Raise to 40'));
    await tester.pumpAndSettle();
    final nodes = await _semantics(tester);
    final notice = _one(
      nodes,
      'Couldn’t confirm your wager — tap Retry to send it again.',
    );
    expect(notice.flagsCollection.isLiveRegion, isTrue);
    expect(_one(nodes, 'Retry').flagsCollection.isButton, isTrue);
  });

  testWidgets('a refused wager notice is announced', (tester) async {
    await showPanel(tester);
    outcome = HoldemSubmitOutcome.rejected;
    await tester.tap(find.text('Raise to 40'));
    await tester.pumpAndSettle();
    final notice = _one(
      await _semantics(tester),
      'The table refused that wager.',
    );
    expect(notice.flagsCollection.isLiveRegion, isTrue);
  });

  testWidgets('an invalid amount error is announced; the legal summary '
      'is not a live region', (tester) async {
    await showPanel(tester);
    var nodes = await _semantics(tester);
    expect(
      _one(nodes, 'Adds 40 · Stack after 720').flagsCollection.isLiveRegion,
      isFalse,
    );
    await tester.enterText(find.byType(TextField), '9999');
    await tester.pumpAndSettle();
    nodes = await _semantics(tester);
    final error = _one(nodes, 'Enter 40 to 760');
    expect(error.flagsCollection.isLiveRegion, isTrue);
    // Submit is disabled while the amount is illegal.
    expect(
      _one(nodes, 'Raise to 9999').flagsCollection.isEnabled,
      ui.Tristate.isFalse,
    );
  });

  testWidgets('amount field and slider keep their labels and values', (
    tester,
  ) async {
    await showPanel(tester);
    final nodes = await _semantics(tester);
    final field = _one(nodes, 'Raise amount in chips');
    expect(field.value, '40');
    final slider = nodes.where(
      (node) => node.label.startsWith('Adjust raise amount'),
    );
    expect(slider, isNotEmpty, reason: 'labels: ${_allLabels(nodes)}');
    expect(slider.first.value, '40 chips');
    _one(nodes, 'Ace of spades');
    _one(nodes, 'King of hearts');
  });

  testWidgets('while sending, submit is disabled and says so', (tester) async {
    await showPanel(tester, sending: true);
    final nodes = await _semantics(tester);
    final submit = _one(nodes, 'Sending raise to 40…');
    expect(submit.flagsCollection.isEnabled, ui.Tristate.isFalse);
    // The quick amounts are disabled too, and say so.
    expect(
      _one(nodes, 'Min 40').flagsCollection.isEnabled,
      ui.Tristate.isFalse,
    );
  });

  testWidgets('panel meets the a11y guidelines', (tester) async {
    await showPanel(tester);
    await checkA11yGuidelines(tester);
  });
}
