/// Accessibility coverage for the Home table rows (#115): the Recent
/// tables list and the on-device (local) tables section shown when
/// the cloud list is unavailable.
///
/// The guidelines file pumps Home only for tap-target, labelled
/// target and contrast checks, so the rows were never read as a
/// screen reader meets them. Two gaps surfaced, in both row
/// implementations in `home_shell.dart`: the leading avatar initial
/// merged into the row label as a gibberish prefix ("F\nFriday
/// cards\nIn progress", the defect fixed for lobby rows in #631),
/// and each row action announced as a bare "Rejoin" / "Resume" /
/// "View" with no table named, so a list of tables produced a list
/// of identical buttons.
library;

import 'dart:ui' as ui;

import 'package:dekki/features/home/home_shell.dart';
import 'package:dekki/features/home/recent_tables.dart';
import 'package:dekki/features/table/live_table.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../core/test_helpers.dart';
import 'a11y_test_helpers.dart';

/// On-device tables for the local section: one in hand, one waiting.
final class _FakeLocalTables implements LocalTablesFlow {
  @override
  Future<List<RecentTable>> listLocalTables() async => const [
    RecentTable(
      sessionId: 'local-friday',
      name: 'Friday cards',
      summary: 'In progress',
      status: RecentTableStatus.inHand,
    ),
    RecentTable(
      sessionId: 'local-sunday',
      name: 'Sunday Hearts',
      summary: 'Waiting for host',
      status: RecentTableStatus.waiting,
    ),
  ];

  @override
  Future<LiveTableHandle> resumeLocalTable(RecentTable table) async =>
      LiveTableHandle(sessionId: table.sessionId, title: table.name);
}

/// Every semantics node's data, walked from the render view's root
/// (as in `a11y_settings_controls_test.dart`), so duplicate labels
/// can be counted rather than merged by a finder.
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

/// Asserts [label] is announced exactly once, as one enabled button
/// with a tap action.
void _expectAction(List<SemanticsData> nodes, String label) {
  final matches = _labelled(nodes, label);
  expect(matches, hasLength(1), reason: label);
  final node = matches.single;
  expect(node.flagsCollection.isButton, isTrue, reason: label);
  expect(node.flagsCollection.isEnabled, ui.Tristate.isTrue, reason: label);
  expect(node.hasAction(ui.SemanticsAction.tap), isTrue, reason: label);
}

/// Asserts a row announces as name + summary exactly once, with no
/// avatar-initial prefix, and that no bare action label remains.
void _expectRow(
  List<SemanticsData> nodes, {
  required String name,
  required String summary,
  required String action,
}) {
  expect(
    _labelled(nodes, '$name\n$summary'),
    hasLength(1),
    reason:
        '$name; labels: '
        '${nodes.map((node) => node.label).where((l) => l.isNotEmpty).toList()}',
  );
  _expectAction(nodes, '$action $name');
  expect(_labelled(nodes, action), isEmpty, reason: 'bare "$action"');
}

void main() {
  setUpAll(loadBundledFonts);

  group('home table rows', () {
    for (final brightness in Brightness.values) {
      testWidgets('recent tables rows (${brightness.name})', (tester) async {
        setPhoneSize(tester);
        await showHome(
          tester,
          FakeRecentTablesSource(),
          brightness: brightness,
        );
        await checkA11yGuidelines(tester);

        final nodes = await _semantics(tester);
        _expectRow(
          nodes,
          name: 'Friday cards',
          summary: 'In progress',
          action: 'Rejoin',
        );
        _expectRow(
          nodes,
          name: 'Sunday Hearts',
          summary: 'Waiting for host',
          action: 'Resume',
        );
        _expectRow(
          nodes,
          name: 'Family Big Two',
          summary: 'Finished',
          action: 'View',
        );
        expect(tester.takeException(), isNull);
      });

      testWidgets('on-device tables rows (${brightness.name})', (tester) async {
        setPhoneSize(tester);
        await tester.pumpWidget(
          buildDekkiTestApp(
            brightness: brightness,
            child: HomeShell(
              appName: 'Dekki',
              recentTablesSource: const FailingRecentTablesSource(),
              localTables: _FakeLocalTables(),
              settingsBuilder: (context) =>
                  const Scaffold(body: Center(child: Text('Settings'))),
            ),
          ),
        );
        await tester.pumpAndSettle();
        expect(find.text('Tables on this device'), findsOneWidget);
        await checkA11yGuidelines(tester);

        final nodes = await _semantics(tester);
        _expectRow(
          nodes,
          name: 'Friday cards',
          summary: 'In progress',
          action: 'Rejoin',
        );
        _expectRow(
          nodes,
          name: 'Sunday Hearts',
          summary: 'Waiting for host',
          action: 'Resume',
        );
        expect(tester.takeException(), isNull);
      });
    }

    testWidgets('recent tables rows at 200% text', (tester) async {
      setPhoneSize(tester);
      await showHome(tester, FakeRecentTablesSource(), textScaleFactor: 2.0);
      await checkA11yGuidelines(tester);
      final nodes = await _semantics(tester);
      _expectRow(
        nodes,
        name: 'Friday cards',
        summary: 'In progress',
        action: 'Rejoin',
      );
      expect(tester.takeException(), isNull);
    });
  });
}
