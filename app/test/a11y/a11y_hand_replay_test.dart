/// Accessibility coverage for the hand replay page (#115):
/// `hand_replay_page.dart` as a screen reader meets it.
///
/// The only prior a11y coverage was its loading status
/// (`a11y_history_loading_test.dart`); the loaded replay was never read
/// as a screen reader meets it. Two gaps surfaced: each step-list row
/// merged its bare step-number avatar into the row label ("1\nHand
/// started") with no "Step N of M" context, so a row announced as a
/// number and an event with nothing saying tapping it jumps the replay
/// to that step, and the felt section labels (Before the hand / Board,
/// Your cards, Dealt, Shown at showdown) were plain text with no
/// heading semantics, so heading navigation could not reach them (the
/// gap fixed for Settings sections in #639 and History sections in
/// #641). The current step is also pinned as the selected row, since
/// visually it is carried only by bold text and the selected tile
/// colour. The step slider likewise carried only a value label, so a
/// screen reader met an unnamed slider announcing a percentage — the
/// defect fixed for the Hold'em wager slider in #428; it is now named
/// and its value is spoken as a step.
library;

import 'dart:ui' as ui;

import 'package:dekki/features/history/hand_replay_page.dart';
import 'package:dekki/features/history/history_source.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../core/test_helpers.dart';
import 'a11y_test_helpers.dart';

/// Every semantics node's data, walked from the render view's root
/// (as in `a11y_history_table_rows_test.dart`), so duplicate labels can
/// be counted rather than merged by a finder.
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

/// Asserts [label] is a section heading a screen reader can navigate
/// to, announced exactly once.
void _expectHeading(List<SemanticsData> nodes, String label) {
  final matches = _labelled(nodes, label);
  expect(matches, hasLength(1), reason: '$label; labels: ${_allLabels(nodes)}');
  expect(matches.single.flagsCollection.isHeader, isTrue, reason: label);
}

/// Asserts the step row for [step] of [total] announces its position
/// and event exactly once, as one enabled tappable button, selected
/// only when it is the current step.
void _expectStepRow(
  List<SemanticsData> nodes, {
  required int step,
  required int total,
  required String event,
  required bool current,
}) {
  final label = 'Step $step of $total: $event';
  final matches = _labelled(nodes, label);
  expect(matches, hasLength(1), reason: '$label; labels: ${_allLabels(nodes)}');
  final node = matches.single;
  expect(node.flagsCollection.isButton, isTrue, reason: label);
  expect(node.flagsCollection.isEnabled, ui.Tristate.isTrue, reason: label);
  expect(node.hasAction(ui.SemanticsAction.tap), isTrue, reason: label);
  expect(
    node.flagsCollection.isSelected,
    current ? ui.Tristate.isTrue : isNot(ui.Tristate.isTrue),
    reason: label,
  );
}

/// Asserts the step slider is one named slider node whose value is
/// spoken as a step, adjustable in both directions (#115).
void _expectStepSlider(
  List<SemanticsData> nodes, {
  required int step,
  required int total,
}) {
  // MergeSemantics joins the control name with the slider's own
  // label, as on the Hold'em wager slider.
  final matches = nodes
      .where((node) => node.label.startsWith('Replay step'))
      .toList();
  expect(
    matches,
    hasLength(1),
    reason: 'Replay step; labels: ${_allLabels(nodes)}',
  );
  final node = matches.single;
  expect(node.flagsCollection.isSlider, isTrue, reason: 'Replay step');
  expect(node.value, 'Step $step of $total', reason: 'Replay step value');
  expect(
    node.hasAction(ui.SemanticsAction.increase),
    isTrue,
    reason: 'Replay step increase',
  );
  expect(
    node.hasAction(ui.SemanticsAction.decrease),
    isTrue,
    reason: 'Replay step decrease',
  );
}

Future<void> _showReplay(
  WidgetTester tester, {
  Brightness brightness = Brightness.light,
  double textScaleFactor = 1.0,
}) async {
  setPhoneSize(tester);
  final source = FakeHistorySource();
  final hands = await source.listHands(sessionId: 'friday-cards');
  await tester.pumpWidget(
    buildDekkiTestApp(
      brightness: brightness,
      textScaleFactor: textScaleFactor,
      disableAnimations: true,
      child: HandReplayPage(
        source: source,
        sessionId: 'friday-cards',
        handId: 'hand-12',
        hand: hands.hands.first,
      ),
    ),
  );
  await tester.pumpAndSettle();
}

void main() {
  setUpAll(loadBundledFonts);

  group('hand replay', () {
    for (final brightness in Brightness.values) {
      testWidgets('step rows and felt heading (${brightness.name})', (
        tester,
      ) async {
        await _showReplay(tester, brightness: brightness);
        await checkA11yGuidelines(tester);

        var nodes = await _semantics(tester);
        _expectHeading(nodes, 'Before the hand');
        // Before any step, no row is the current one.
        _expectStepRow(
          nodes,
          step: 1,
          total: 16,
          event: 'Hand started',
          current: false,
        );
        // The viewer is only known once their deal is folded in, so
        // before stepping there the row names the deal without the
        // "your cards" faces.
        _expectStepRow(
          nodes,
          step: 2,
          total: 16,
          event: 'rowan dealt 2 cards',
          current: false,
        );

        // Tapping a row jumps the replay there and marks it current.
        await tester.tap(
          find.bySemanticsLabel('Step 2 of 16: rowan dealt 2 cards'),
        );
        await tester.pumpAndSettle();
        nodes = await _semantics(tester);
        _expectStepRow(
          nodes,
          step: 1,
          total: 16,
          event: 'Hand started',
          current: false,
        );
        _expectStepRow(
          nodes,
          step: 2,
          total: 16,
          event:
              'rowan dealt 2 cards · your cards: Ace of spades, '
              'King of spades',
          current: true,
        );
        expect(tester.takeException(), isNull);
      });
    }

    testWidgets('felt section headings at the flop', (tester) async {
      await _showReplay(tester);
      // Step to the flop: board and own cards visible, others dealt.
      for (var i = 0; i < 8; i++) {
        await tester.tap(find.widgetWithText(FilledButton, 'Next'));
        await tester.pump();
      }
      await tester.pumpAndSettle();
      await checkA11yGuidelines(tester);

      final nodes = await _semantics(tester);
      _expectHeading(nodes, 'Board');
      _expectHeading(nodes, 'Your cards');
      _expectHeading(nodes, 'Dealt');
      expect(tester.takeException(), isNull);
    });

    for (final brightness in Brightness.values) {
      testWidgets('step slider is named with a spoken step value '
          '(${brightness.name})', (tester) async {
        await _showReplay(tester, brightness: brightness);
        await checkA11yGuidelines(tester);

        _expectStepSlider(await _semantics(tester), step: 0, total: 16);

        // Stepping forward moves the spoken value with the replay.
        await tester.tap(find.widgetWithText(FilledButton, 'Next'));
        await tester.pumpAndSettle();
        _expectStepSlider(await _semantics(tester), step: 1, total: 16);
        expect(tester.takeException(), isNull);
      });
    }

    testWidgets('step rows and felt heading at 200% text', (tester) async {
      await _showReplay(tester, textScaleFactor: 2.0);
      await checkA11yGuidelines(tester);

      final nodes = await _semantics(tester);
      _expectHeading(nodes, 'Before the hand');
      _expectStepRow(
        nodes,
        step: 1,
        total: 16,
        event: 'Hand started',
        current: false,
      );
      expect(tester.takeException(), isNull);
    });
  });
}
