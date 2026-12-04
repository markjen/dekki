import 'dart:async';

import 'package:dekki/api/gen/dekki/card/v1/history.pb.dart';
import 'package:dekki/features/history/hand_replay_page.dart';
import 'package:dekki/features/history/history_page.dart';
import 'package:dekki/features/history/history_source.dart';
import 'package:dekki/features/history/history_views.dart';
import 'package:dekki/features/history/table_history_page.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../core/test_helpers.dart';

class _PendingHistorySource implements HistorySource {
  final _pending = Completer<Never>().future;

  @override
  Future<ListMySessionsResponse> listMySessions({
    String pageToken = '',
    int pageSize = 50,
  }) => _pending;

  @override
  Future<ListHandsResponse> listHands({
    required String sessionId,
    String pageToken = '',
    int pageSize = 50,
  }) => _pending;

  @override
  Future<ListChipEntriesResponse> listChipEntries({
    required String sessionId,
    String pageToken = '',
    int pageSize = 50,
  }) => _pending;

  @override
  Future<GetHandResponse> getHand({
    required String sessionId,
    required String handId,
    String pageToken = '',
    int pageSize = 50,
  }) => _pending;
}

void _expectLoading(WidgetTester tester, String label) {
  final finder = find.bySemanticsLabel(label);
  expect(finder, findsOneWidget);
  expect(
    tester.getSemantics(finder),
    isSemantics(label: label, isLiveRegion: true),
  );
}

void main() {
  testWidgets('the tables request has a named live loading status', (
    tester,
  ) async {
    final semantics = tester.ensureSemantics();
    addTearDown(semantics.dispose);
    await tester.pumpWidget(
      buildDekkiTestApp(child: HistoryPage(source: _PendingHistorySource())),
    );
    _expectLoading(tester, 'Loading tables');
  });

  testWidgets('Hands and Chips announce their own loading status', (
    tester,
  ) async {
    final semantics = tester.ensureSemantics();
    addTearDown(semantics.dispose);
    await tester.pumpWidget(
      buildDekkiTestApp(
        child: TableHistoryPage(
          source: _PendingHistorySource(),
          session: SessionSummary(sessionId: 'test-table', title: 'Test table'),
        ),
      ),
    );
    _expectLoading(tester, 'Loading hands');

    await tester.tap(find.text('Chips'));
    await tester.pump();
    _expectLoading(tester, 'Loading chip entries');
    expect(find.bySemanticsLabel('Loading hands'), findsNothing);
  });

  testWidgets('the replay request has a named live loading status', (
    tester,
  ) async {
    final semantics = tester.ensureSemantics();
    addTearDown(semantics.dispose);
    await tester.pumpWidget(
      buildDekkiTestApp(
        child: HandReplayPage(
          source: _PendingHistorySource(),
          sessionId: 'test-table',
          handId: 'test-hand',
        ),
      ),
    );
    _expectLoading(tester, 'Loading hand replay');
  });

  testWidgets('pagination replaces Load more with a named live status', (
    tester,
  ) async {
    final semantics = tester.ensureSemantics();
    addTearDown(semantics.dispose);
    await tester.pumpWidget(
      buildDekkiTestApp(
        child: Scaffold(
          body: HistoryLoadMoreButton(loading: true, onPressed: () {}),
        ),
      ),
    );
    _expectLoading(tester, 'Loading more history');
    expect(find.text('Load more'), findsNothing);
  });
}
