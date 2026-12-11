/// Accessibility coverage for the Home loading states and section
/// headings (#115): `home_shell.dart` as a screen reader meets it
/// while requests are in flight.
///
/// Prior Home slices covered the table rows (#640) and guideline
/// checks for the empty, list, and load-failure states, but the
/// loading states were never read as semantics: the Recent tables
/// spinner was bare and unlabelled (the History and chip-ledger
/// loading spinners are named live regions), the on-device
/// "Starting this device's host…" row was not a live region and its
/// spinner a separate stop, and the "Recent tables" / "Tables on
/// this device" section titles were plain text, unreachable by
/// heading navigation (as fixed for Settings and History sections).
library;

import 'dart:async';

import 'package:dekki/api/gen/dekki/card/v1/history.pb.dart';
import 'package:dekki/features/home/home_shell.dart';
import 'package:dekki/features/home/recent_tables.dart';
import 'package:dekki/features/table/live_table.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../core/test_helpers.dart';
import 'a11y_test_helpers.dart';

/// A [RecentTablesSource] whose request never completes.
final class _PendingRecentTablesSource implements RecentTablesSource {
  final _pending = Completer<ListMySessionsResponse>().future;

  @override
  Future<ListMySessionsResponse> listMySessions({int pageSize = 50}) =>
      _pending;
}

/// On-device tables whose host never finishes starting.
final class _PendingLocalTables implements LocalTablesFlow {
  final _pending = Completer<List<RecentTable>>().future;

  @override
  Future<List<RecentTable>> listLocalTables() => _pending;

  @override
  Future<LiveTableHandle> resumeLocalTable(RecentTable table) async =>
      LiveTableHandle(sessionId: table.sessionId, title: table.name);
}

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

/// Asserts [label] is announced exactly once, as a live region.
void _expectLive(List<SemanticsData> nodes, String label) {
  final matches = _labelled(nodes, label);
  expect(
    matches,
    hasLength(1),
    reason:
        '$label; labels: '
        '${nodes.map((node) => node.label).where((l) => l.isNotEmpty).toList()}',
  );
  expect(matches.single.flagsCollection.isLiveRegion, isTrue, reason: label);
}

/// Asserts [label] is announced exactly once, as a heading.
void _expectHeading(List<SemanticsData> nodes, String label) {
  final matches = _labelled(nodes, label);
  expect(matches, hasLength(1), reason: label);
  expect(matches.single.flagsCollection.isHeader, isTrue, reason: label);
}

Future<void> _pumpShell(
  WidgetTester tester, {
  required RecentTablesSource source,
  LocalTablesFlow? localTables,
  Brightness brightness = Brightness.light,
}) async {
  setPhoneSize(tester);
  await tester.pumpWidget(
    buildDekkiTestApp(
      brightness: brightness,
      child: HomeShell(
        appName: 'Dekki',
        recentTablesSource: source,
        localTables: localTables,
        settingsBuilder: (context) =>
            const Scaffold(body: Center(child: Text('Settings'))),
      ),
    ),
  );
  await tester.pump();
}

void main() {
  setUpAll(loadBundledFonts);

  group('home loading states', () {
    for (final brightness in Brightness.values) {
      testWidgets('recent tables loading is a named live region '
          '(${brightness.name})', (tester) async {
        await _pumpShell(
          tester,
          source: _PendingRecentTablesSource(),
          brightness: brightness,
        );

        _expectLive(await _semantics(tester), 'Loading recent tables');
        // Create/Join stay usable while the section loads (#469).
        expect(find.text('Create table'), findsOneWidget);
        expect(find.text('Join table'), findsOneWidget);
        expect(tester.takeException(), isNull);
      });

      testWidgets('recent tables title is a heading (${brightness.name})', (
        tester,
      ) async {
        setPhoneSize(tester);
        await showHome(
          tester,
          FakeRecentTablesSource(),
          brightness: brightness,
        );

        _expectHeading(await _semantics(tester), 'Recent tables');
        expect(tester.takeException(), isNull);
      });

      testWidgets('on-device starting state is one live stop under a '
          'heading (${brightness.name})', (tester) async {
        await _pumpShell(
          tester,
          source: const FailingRecentTablesSource(),
          localTables: _PendingLocalTables(),
          brightness: brightness,
        );
        // No pumpAndSettle: the starting spinner animates for as
        // long as the host is starting.
        await tester.pump();

        final nodes = await _semantics(tester);
        _expectHeading(nodes, 'Tables on this device');
        _expectLive(nodes, "Starting this device's host…");
        expect(tester.takeException(), isNull);
      });
    }
  });
}
