/// Accessibility coverage for the per-table history page (#115):
/// `table_history_page.dart` as a screen reader meets it.
///
/// The only prior a11y coverage was its loading status
/// (`a11y_history_loading_test.dart`); the loaded page was never read
/// as a screen reader meets it. Three gaps surfaced: the hand-group
/// labels (game and date) were plain text with no heading semantics,
/// so heading navigation could not reach them (the gap fixed for
/// Settings sections in #639, History sections in #641 and the
/// hand-replay felt in #643); every hand row carried an identical
/// trailing "Replay" button with no hand context, indistinguishable
/// in a list (the gap fixed for the Home row actions in #640); and a
/// chip row linked to a hand was a button with nothing saying tapping
/// it opens that hand's replay, unlike the unlinked rows beside it.
/// The chips balance card and rows also read as fragments with the
/// delta's direction on its sign alone and no chips unit, where the
/// lobby chip ledger over the same rows reads each as one spoken
/// label; they now match it.
library;

import 'dart:ui' as ui;

import 'package:dekki/features/history/history_source.dart';
import 'package:dekki/features/history/table_history_page.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../core/test_helpers.dart';
import 'a11y_test_helpers.dart';

/// Every semantics node's data, walked from the render view's root
/// (as in `a11y_hand_replay_test.dart`), so duplicate labels can be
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

List<SemanticsData> _labelled(List<SemanticsData> nodes, String label) =>
    nodes.where((node) => node.label == label).toList();

String _allLabels(List<SemanticsData> nodes) => nodes
    .map((node) => node.label)
    .where((l) => l.isNotEmpty)
    .toList()
    .join(' | ');

/// Asserts the two hand-group labels are headings a screen reader can
/// navigate to. The dated group's date is local, so it is matched by
/// prefix rather than pinned to a timezone.
void _expectGroupHeadings(List<SemanticsData> nodes) {
  final groups = nodes
      .where((node) => node.label.startsWith("Texas Hold'em · "))
      .toList();
  expect(groups, hasLength(2), reason: 'labels: ${_allLabels(nodes)}');
  for (final group in groups) {
    expect(group.flagsCollection.isHeader, isTrue, reason: group.label);
  }
  expect(
    groups.map((group) => group.label),
    contains("Texas Hold'em · In progress"),
  );
}

/// Asserts [label] is announced exactly once, as one enabled tappable
/// button.
void _expectButton(List<SemanticsData> nodes, String label) {
  final matches = _labelled(nodes, label);
  expect(matches, hasLength(1), reason: '$label; labels: ${_allLabels(nodes)}');
  final node = matches.single;
  expect(node.flagsCollection.isButton, isTrue, reason: label);
  expect(node.flagsCollection.isEnabled, ui.Tristate.isTrue, reason: label);
  expect(node.hasAction(ui.SemanticsAction.tap), isTrue, reason: label);
}

Future<void> _showTableHistory(
  WidgetTester tester, {
  Brightness brightness = Brightness.light,
  double textScaleFactor = 1.0,
}) async {
  setPhoneSize(tester);
  final source = FakeHistorySource();
  final sessions = await source.listMySessions();
  await tester.pumpWidget(
    buildDekkiTestApp(
      brightness: brightness,
      textScaleFactor: textScaleFactor,
      disableAnimations: true,
      child: TableHistoryPage(source: source, session: sessions.sessions.first),
    ),
  );
  await tester.pumpAndSettle();
}

void main() {
  setUpAll(loadBundledFonts);

  group('table history', () {
    for (final brightness in Brightness.values) {
      testWidgets('hand groups and replay buttons (${brightness.name})', (
        tester,
      ) async {
        await _showTableHistory(tester, brightness: brightness);
        await checkA11yGuidelines(tester);

        final nodes = await _semantics(tester);
        _expectGroupHeadings(nodes);
        // Each row keeps its own label, and its trailing action names
        // the hand it replays; no bare "Replay" is left in the list.
        _expectButton(nodes, 'Hand 12\nrowan +510');
        _expectButton(nodes, 'Replay hand 12');
        _expectButton(nodes, 'Replay hand 11');
        _expectButton(nodes, 'Replay hand 10');
        expect(
          _labelled(nodes, 'Replay'),
          isEmpty,
          reason: 'labels: ${_allLabels(nodes)}',
        );
        expect(tester.takeException(), isNull);
      });
    }

    testWidgets('chip rows say which replay they open', (tester) async {
      await _showTableHistory(tester);
      await tester.tap(find.text('Chips'));
      await tester.pumpAndSettle();
      await checkA11yGuidelines(tester);

      final nodes = await _semantics(tester);
      // The balance card reads as one label naming its unit, as the
      // lobby chip ledger announces its balance.
      expect(_labelled(nodes, 'Balance: 1,150 chips'), hasLength(1));
      // Each chip row reads as one spoken label with the change in
      // words — not fragments with the direction on the delta's sign
      // alone. A row linked to a hand is a button whose hint names
      // the replay it opens; the unlinked top-up is not a button and
      // carries no such hint.
      const linked =
          'Pot award · Hand 12. Added 510 chips. '
          'Balance after: 1,150 chips.';
      _expectButton(nodes, linked);
      expect(_labelled(nodes, linked).single.hint, 'Opens hand 12 replay');
      const unlinked =
          'top-up to 1,000. Host adjustment · by priya. '
          'Added 240 chips. Balance after: 1,000 chips.';
      final unlinkedMatches = _labelled(nodes, unlinked);
      expect(unlinkedMatches, hasLength(1));
      expect(unlinkedMatches.single.flagsCollection.isButton, isFalse);
      expect(unlinkedMatches.single.hint, isEmpty);

      // The hinted row still opens that hand's replay.
      await tester.tap(find.bySemanticsLabel(linked));
      await tester.pumpAndSettle();
      expect(find.text('Step 0 of 16'), findsOneWidget);
      expect(tester.takeException(), isNull);
    });

    testWidgets('hand groups and replay buttons at 200% text', (tester) async {
      await _showTableHistory(tester, textScaleFactor: 2.0);
      await checkA11yGuidelines(tester);

      final nodes = await _semantics(tester);
      _expectGroupHeadings(nodes);
      _expectButton(nodes, 'Replay hand 12');
      expect(tester.takeException(), isNull);
    });
  });
}
