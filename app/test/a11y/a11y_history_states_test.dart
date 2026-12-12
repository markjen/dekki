/// Accessibility tests for the History list states (#115): empty,
/// error-with-retry, unavailable, and load-more, shared by
/// [HistoryPage], [TableHistoryPage] and the hand replay through
/// `history_views.dart`.
///
/// The loading state already has a named live region pinned by
/// `a11y_history_loading_test.dart`. These states resolve from the
/// same async loads, so each one must announce itself the same way
/// (live region) and pass the guideline checks (48dp tap targets,
/// labelled tap targets, text contrast) in light and dark. The
/// manual TalkBack / VoiceOver pass is recorded on issue #115.
library;

import 'package:dekki/api/gen/dekki/card/v1/history.pb.dart';
import 'package:dekki/features/history/history_page.dart';
import 'package:dekki/features/history/history_source.dart';
import 'package:dekki/features/history/table_history_page.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../core/test_helpers.dart';
import 'a11y_test_helpers.dart';

/// A [HistorySource] whose `listMySessions` answers from a script:
/// each entry is either a [ListMySessionsResponse] to return or an
/// error to throw. Hands and chip entries are always empty.
class _ScriptedHistorySource implements HistorySource {
  _ScriptedHistorySource(this._sessionsScript);

  final List<Object> _sessionsScript;
  var _calls = 0;

  @override
  Future<ListMySessionsResponse> listMySessions({
    String pageToken = '',
    int pageSize = 50,
  }) async {
    final next = _sessionsScript[_calls++];
    if (next is ListMySessionsResponse) return next;
    throw next;
  }

  @override
  Future<ListHandsResponse> listHands({
    required String sessionId,
    String pageToken = '',
    int pageSize = 50,
  }) async => ListHandsResponse();

  @override
  Future<ListChipEntriesResponse> listChipEntries({
    required String sessionId,
    String pageToken = '',
    int pageSize = 50,
  }) async => ListChipEntriesResponse();

  @override
  Future<GetHandResponse> getHand({
    required String sessionId,
    required String handId,
    String pageToken = '',
    int pageSize = 50,
  }) async => GetHandResponse();
}

void _expectLiveRegion(WidgetTester tester, String label) {
  final finder = find.bySemanticsLabel(label);
  expect(finder, findsOneWidget);
  expect(
    tester.getSemantics(finder),
    isSemantics(label: label, isLiveRegion: true),
  );
}

void main() {
  setUpAll(loadBundledFonts);

  group('history tables list states', () {
    for (final brightness in Brightness.values) {
      testWidgets('empty state announces itself (${brightness.name})', (
        tester,
      ) async {
        setPhoneSize(tester);
        final semantics = tester.ensureSemantics();
        try {
          await tester.pumpWidget(
            buildDekkiTestApp(
              brightness: brightness,
              child: HistoryPage(source: FakeHistorySource.empty()),
            ),
          );
          await tester.pumpAndSettle();
          _expectLiveRegion(
            tester,
            'No tables yet.\nTables you join will appear here.',
          );
          await checkA11yGuidelines(tester);
          expect(tester.takeException(), isNull);
        } finally {
          semantics.dispose();
        }
      });

      testWidgets('load failure announces itself with a labelled retry '
          '(${brightness.name})', (tester) async {
        setPhoneSize(tester);
        final semantics = tester.ensureSemantics();
        try {
          await tester.pumpWidget(
            buildDekkiTestApp(
              brightness: brightness,
              child: HistoryPage(
                source: _ScriptedHistorySource([
                  StateError('ListMySessions unavailable'),
                  ListMySessionsResponse(),
                ]),
              ),
            ),
          );
          await tester.pumpAndSettle();
          _expectLiveRegion(tester, "Couldn't load your tables.");
          final retry = find.widgetWithText(FilledButton, 'Retry');
          expect(
            tester.getSemantics(retry),
            isSemantics(label: 'Retry', isButton: true, hasTapAction: true),
          );
          await checkA11yGuidelines(tester);

          // Retrying recovers into the empty state, which announces
          // itself in turn rather than leaving the error on record.
          await tester.tap(retry);
          await tester.pumpAndSettle();
          expect(find.text("Couldn't load your tables."), findsNothing);
          _expectLiveRegion(
            tester,
            'No tables yet.\nTables you join will appear here.',
          );
          await checkA11yGuidelines(tester);
          expect(tester.takeException(), isNull);
        } finally {
          semantics.dispose();
        }
      });

      testWidgets('unavailable state announces itself with no retry '
          '(${brightness.name})', (tester) async {
        setPhoneSize(tester);
        final semantics = tester.ensureSemantics();
        try {
          await tester.pumpWidget(
            buildDekkiTestApp(
              brightness: brightness,
              child: HistoryPage(
                source: _ScriptedHistorySource([
                  const HistoryUnavailable('History is not available yet.'),
                ]),
              ),
            ),
          );
          await tester.pumpAndSettle();
          _expectLiveRegion(tester, 'History is not available yet.');
          expect(find.widgetWithText(FilledButton, 'Retry'), findsNothing);
          await checkA11yGuidelines(tester);
          expect(tester.takeException(), isNull);
        } finally {
          semantics.dispose();
        }
      });

      testWidgets('load more is a labelled button (${brightness.name})', (
        tester,
      ) async {
        setPhoneSize(tester);
        final semantics = tester.ensureSemantics();
        try {
          await tester.pumpWidget(
            buildDekkiTestApp(
              brightness: brightness,
              child: HistoryPage(
                source: _ScriptedHistorySource([
                  ListMySessionsResponse(
                    sessions: [
                      SessionSummary(
                        sessionId: 'friday-cards',
                        title: 'Friday cards',
                      ),
                    ],
                    nextPageToken: 'page-2',
                  ),
                  ListMySessionsResponse(
                    sessions: [
                      SessionSummary(
                        sessionId: 'sunday-hearts',
                        title: 'Sunday Hearts',
                      ),
                    ],
                  ),
                ]),
              ),
            ),
          );
          await tester.pumpAndSettle();
          final loadMore = find.widgetWithText(OutlinedButton, 'Load more');
          expect(loadMore, findsOneWidget);
          expect(
            tester.getSemantics(loadMore),
            isSemantics(label: 'Load more', isButton: true, hasTapAction: true),
          );
          await checkA11yGuidelines(tester);

          await tester.tap(loadMore);
          await tester.pumpAndSettle();
          expect(find.text('Sunday Hearts'), findsOneWidget);
          expect(find.text('Load more'), findsNothing);
          await checkA11yGuidelines(tester);
          expect(tester.takeException(), isNull);
        } finally {
          semantics.dispose();
        }
      });
    }
  });

  group('table history empty states', () {
    for (final brightness in Brightness.values) {
      testWidgets('empty hands and chips announce themselves '
          '(${brightness.name})', (tester) async {
        setPhoneSize(tester);
        final semantics = tester.ensureSemantics();
        try {
          await tester.pumpWidget(
            buildDekkiTestApp(
              brightness: brightness,
              child: TableHistoryPage(
                source: FakeHistorySource.empty(),
                session: SessionSummary(
                  sessionId: 'test-table',
                  title: 'Test table',
                ),
              ),
            ),
          );
          await tester.pumpAndSettle();
          _expectLiveRegion(tester, 'No hands yet.');
          await checkA11yGuidelines(tester);

          await tester.tap(find.text('Chips'));
          await tester.pumpAndSettle();
          _expectLiveRegion(
            tester,
            'No chip activity yet.\nGrants, contributions and awards '
            'will appear here.',
          );
          await checkA11yGuidelines(tester);
          expect(tester.takeException(), isNull);
        } finally {
          semantics.dispose();
        }
      });
    }
  });
}
