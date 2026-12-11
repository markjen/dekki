/// Accessibility coverage for the History tab table rows (#115): the
/// Resumable and Archived sections in `history_page.dart`.
///
/// The guidelines file pumps History only for tap-target, labelled
/// target and contrast checks, so the rows were never read as a
/// screen reader meets them. Two gaps surfaced: the leading avatar
/// initial merged into the row label as a gibberish prefix
/// ("F\nFriday cards\nIn progress", the defect fixed for lobby rows
/// in #631 and Home rows in #640, disclosed as a leftover there),
/// and the Resumable / Archived section labels were plain text with
/// no heading semantics, so heading navigation could not reach them
/// (the gap fixed for Settings sections in #639).
library;

import 'dart:ui' as ui;

import 'package:dekki/api/gen/dekki/card/v1/common.pb.dart';
import 'package:dekki/api/gen/dekki/card/v1/history.pb.dart';
import 'package:dekki/features/history/history_page.dart';
import 'package:dekki/features/history/history_source.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../core/test_helpers.dart';
import 'a11y_test_helpers.dart';

/// One resumable table in progress, one waiting, one archived; no
/// update timestamps, so each subtitle is the phase label alone and
/// the expected row labels do not depend on the test timezone.
FakeHistorySource _source() => FakeHistorySource(
  sessions: [
    SessionSummary(
      sessionId: 'friday-cards',
      title: 'Friday cards',
      phase: Phase.PHASE_PLAYING,
    ),
    SessionSummary(
      sessionId: 'sunday-hearts',
      title: 'Sunday Hearts',
      phase: Phase.PHASE_BETWEEN_HANDS,
    ),
    SessionSummary(
      sessionId: 'family-big-two',
      title: 'Family Big Two',
      phase: Phase.PHASE_ARCHIVED,
    ),
  ],
);

/// Every semantics node's data, walked from the render view's root
/// (as in `a11y_home_table_rows_test.dart`), so duplicate labels can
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

/// Asserts a row announces as name + phase exactly once, with no
/// avatar-initial prefix, as one enabled tappable button.
void _expectRow(
  List<SemanticsData> nodes, {
  required String name,
  required String phase,
}) {
  final matches = _labelled(nodes, '$name\n$phase');
  expect(matches, hasLength(1), reason: '$name; labels: ${_allLabels(nodes)}');
  final node = matches.single;
  expect(node.flagsCollection.isButton, isTrue, reason: name);
  expect(node.flagsCollection.isEnabled, ui.Tristate.isTrue, reason: name);
  expect(node.hasAction(ui.SemanticsAction.tap), isTrue, reason: name);
}

Future<void> _showHistory(
  WidgetTester tester, {
  Brightness brightness = Brightness.light,
  double textScaleFactor = 1.0,
}) async {
  setPhoneSize(tester);
  await tester.pumpWidget(
    buildDekkiTestApp(
      brightness: brightness,
      textScaleFactor: textScaleFactor,
      child: HistoryPage(source: _source()),
    ),
  );
  await tester.pumpAndSettle();
}

void _expectHistoryRows(List<SemanticsData> nodes) {
  _expectRow(nodes, name: 'Friday cards', phase: 'In progress');
  _expectRow(nodes, name: 'Sunday Hearts', phase: 'Waiting for host');
  _expectRow(nodes, name: 'Family Big Two', phase: 'Finished');
  _expectHeading(nodes, 'Resumable');
  _expectHeading(nodes, 'Archived');
}

void main() {
  setUpAll(loadBundledFonts);

  group('history table rows', () {
    for (final brightness in Brightness.values) {
      testWidgets('resumable and archived rows (${brightness.name})', (
        tester,
      ) async {
        await _showHistory(tester, brightness: brightness);
        await checkA11yGuidelines(tester);
        _expectHistoryRows(await _semantics(tester));
        expect(tester.takeException(), isNull);
      });
    }

    testWidgets('resumable and archived rows at 200% text', (tester) async {
      await _showHistory(tester, textScaleFactor: 2.0);
      await checkA11yGuidelines(tester);
      _expectHistoryRows(await _semantics(tester));
      expect(tester.takeException(), isNull);
    });
  });
}
