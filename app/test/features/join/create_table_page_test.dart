import 'dart:async';

import 'package:dekki/core/crash_reporting.dart';
import 'package:dekki/features/home/create_table_page.dart';
import 'package:dekki/features/join/invite_resolution.dart';
import 'package:dekki/features/lobby/report_name_validation.dart';
import 'package:dekki/features/table/live_table.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../../core/test_helpers.dart';

class _TestCreator implements TableCreator {
  _TestCreator({
    this.failure,
    this.exception,
    this.pending,
    this.failFirst = false,
  });

  final InviteFailure? failure;

  /// A full exception to throw, for failures that carry more than a
  /// [failure] (a server name rejection, #579).
  final InviteException? exception;
  final Future<void>? pending;

  /// Fail with `unavailable` on the first call only, then succeed.
  final bool failFirst;
  String? lastTitle;
  TableMode? lastMode;
  String? lastDisplayName;
  final requestIds = <String?>[];
  int calls = 0;

  @override
  Future<CreatedTable> createTable({
    required String title,
    required TableMode mode,
    required String displayName,
    String? requestId,
  }) async {
    calls++;
    lastTitle = title;
    lastMode = mode;
    lastDisplayName = displayName;
    requestIds.add(requestId);
    final pending = this.pending;
    if (pending != null) await pending;
    if (failFirst && calls == 1) {
      throw const InviteException(InviteFailure.unavailable);
    }
    if (exception != null) throw exception!;
    if (failure != null) throw InviteException(failure!);
    return CreatedTable(
      sessionId: 'friday-cards',
      title: title,
      joinCode: 'K7QX-4MND',
      mode: mode,
    );
  }
}

Future<void> _pumpCreatePage(
  WidgetTester tester, {
  TableCreator? creator,
  Uri? linkBase,
  NearbyCreateFlow? nearby,
  CrashReporter? reporter,
}) async {
  await tester.pumpWidget(
    buildDekkiTestApp(
      child: CreateTablePage(
        tableCreator: creator ?? _TestCreator(),
        linkBase: linkBase,
        nearby: nearby,
        reporter: reporter,
      ),
    ),
  );
  await tester.pumpAndSettle();
}

void main() {
  testWidgets('creates with the entered name and lands on the invite', (
    tester,
  ) async {
    final creator = _TestCreator();
    await _pumpCreatePage(tester, creator: creator);

    await tester.enterText(find.byType(TextField).first, 'Friday cards');
    await tester.tap(find.widgetWithText(FilledButton, 'Create table'));
    await tester.pumpAndSettle();

    expect(creator.lastTitle, 'Friday cards');
    expect(creator.lastMode, TableMode.online);
    // The share invite shows the code and the QR for the link.
    expect(find.text('K7QX-4MND'), findsOneWidget);
    expect(find.text('Share link'), findsOneWidget);
    expect(find.text('Copy code'), findsOneWidget);
    expect(
      find.text('Scan to join · works for Nearby tables too'),
      findsOneWidget,
    );
  });

  testWidgets('blank name uses the default title', (tester) async {
    final creator = _TestCreator();
    await _pumpCreatePage(tester, creator: creator);

    await tester.tap(find.widgetWithText(FilledButton, 'Create table'));
    await tester.pumpAndSettle();

    expect(creator.lastTitle, defaultTableTitle);
    // The default itself must pass the server's name rules (#579):
    // 'Dekki table' contains the reserved word 'dekki', so a blank
    // title could never create.
    expect(
      validateName(NameKind.tableTitle, defaultTableTitle).isValid,
      isTrue,
    );
    expect(find.text(defaultTableTitle), findsOneWidget);
  });

  testWidgets('a server name rejection shows on the title field', (
    tester,
  ) async {
    final creator = _TestCreator(
      exception: const InviteException(
        InviteFailure.invalidName,
        nameKind: NameKind.tableTitle,
        nameRejection: NameRejection.reservedWord,
      ),
    );
    await _pumpCreatePage(tester, creator: creator);

    await tester.enterText(find.byType(TextField).first, 'Friday cards');
    await tester.tap(find.widgetWithText(FilledButton, 'Create table'));
    await tester.pumpAndSettle();

    // The rejection lands on the field that was refused — not the
    // connectivity note (#579).
    expect(
      find.text('That name looks like Dekki or support \u2014 pick another.'),
      findsOneWidget,
    );
    expect(find.textContaining('Couldn\u2019t reach Dekki'), findsNothing);
    expect(find.text('Try again'), findsNothing);
    expect(creator.calls, 1);

    // A known rejection starts a fresh attempt: creating again mints
    // a fresh request_id instead of replaying the rejected one.
    await tester.tap(find.widgetWithText(FilledButton, 'Create table'));
    await tester.pumpAndSettle();
    expect(creator.calls, 2);
    expect(creator.requestIds[0], isNotNull);
    expect(creator.requestIds[1], isNot(creator.requestIds[0]));
  });

  testWidgets('staging link base flows through to the invite QR (#540)', (
    tester,
  ) async {
    await _pumpCreatePage(
      tester,
      linkBase: Uri.parse('https://play.staging.dekki.games'),
    );

    await tester.tap(find.widgetWithText(FilledButton, 'Create table'));
    await tester.pumpAndSettle();

    // The QR encodes the staging join link (#540), carried as the
    // semantics identifier; its label names the image instead of
    // reading the URL out (#115).
    final semantics = tester.ensureSemantics();
    expect(
      find.bySemanticsIdentifier(
        'https://play.staging.dekki.games/j/K7QX-4MND',
      ),
      findsOneWidget,
    );
    semantics.dispose();
  });

  testWidgets('Nearby explains #31 and does not create', (tester) async {
    final creator = _TestCreator();
    await _pumpCreatePage(tester, creator: creator);

    await tester.tap(find.text('Nearby'));
    await tester.pumpAndSettle();
    await tester.tap(find.widgetWithText(FilledButton, 'Create table'));
    await tester.pumpAndSettle();

    expect(creator.calls, 0);
    expect(
      find.textContaining('Nearby tables aren\u2019t available yet'),
      findsOneWidget,
    );
    // Still on the create page, values intact.
    expect(find.text('Online'), findsOneWidget);
    expect(find.text('Nearby'), findsOneWidget);
  });

  testWidgets('Nearby with a host creates there and lands on its share', (
    tester,
  ) async {
    final online = _TestCreator();
    final nearby = _TestCreator();
    String? sharedHost;
    await _pumpCreatePage(
      tester,
      creator: online,
      nearby: NearbyCreateFlow(
        creator: nearby,
        shareBuilder: (context, table, hostName) {
          sharedHost = hostName;
          return Scaffold(body: Text('Nearby share ${table.joinCode}'));
        },
      ),
    );
    await tester.enterText(find.byType(TextField).first, 'Friday cards');
    await tester.enterText(find.byType(TextField).at(1), 'Ada');
    await tester.tap(find.text('Nearby'));
    await tester.pump();
    await tester.tap(find.widgetWithText(FilledButton, 'Create table'));
    await tester.pumpAndSettle();

    expect(online.calls, 0);
    expect(nearby.calls, 1);
    expect(nearby.lastMode, TableMode.nearby);
    expect(nearby.lastTitle, 'Friday cards');
    expect(nearby.requestIds.single, isNotNull);
    expect(find.text('Nearby share K7QX-4MND'), findsOneWidget);
    expect(sharedHost, 'Ada');
  });

  testWidgets('Nearby with a lobby wired lands in it, marked Nearby', (
    tester,
  ) async {
    final nearby = _TestCreator();
    LiveTableHandle? opened;
    await _pumpCreatePage(
      tester,
      nearby: NearbyCreateFlow(
        creator: nearby,
        shareBuilder: (context, table, hostName) =>
            Scaffold(body: Text('Nearby share ${table.joinCode}')),
        liveTableBuilder: (table, hostName) => (context, handle, {onClosed}) {
          opened = handle;
          return Scaffold(body: Text('Local lobby ${handle.title}'));
        },
      ),
    );
    await tester.enterText(find.byType(TextField).first, 'Friday cards');
    await tester.enterText(find.byType(TextField).at(1), 'Ada');
    await tester.tap(find.text('Nearby'));
    await tester.pump();
    await tester.tap(find.widgetWithText(FilledButton, 'Create table'));
    await tester.pumpAndSettle();

    // The lobby over the local host, not the share screen (#575).
    expect(find.text('Local lobby Friday cards'), findsOneWidget);
    expect(find.textContaining('Nearby share'), findsNothing);
    expect(opened?.isNearby, isTrue);
    expect(opened?.isHost, isTrue);
    expect(opened?.builder, isNotNull);
  });

  testWidgets('a failed Nearby create keeps the values for retry', (
    tester,
  ) async {
    final nearby = _TestCreator(failFirst: true);
    await _pumpCreatePage(
      tester,
      nearby: NearbyCreateFlow(
        creator: nearby,
        shareBuilder: (context, table, hostName) =>
            const Scaffold(body: Text('Nearby share')),
      ),
    );
    await tester.tap(find.text('Nearby'));
    await tester.pump();
    await tester.tap(find.widgetWithText(FilledButton, 'Create table'));
    await tester.pumpAndSettle();
    expect(find.text('Nearby share'), findsNothing);
    await tester.tap(find.text('Try again'));
    await tester.pumpAndSettle();
    expect(find.text('Nearby share'), findsOneWidget);
    // The retry after an unknown outcome replays the same request_id.
    expect(nearby.requestIds, hasLength(2));
    expect(nearby.requestIds[0], nearby.requestIds[1]);
  });

  testWidgets('over-long table name is rejected before creating', (
    tester,
  ) async {
    final creator = _TestCreator();
    await _pumpCreatePage(tester, creator: creator);

    await tester.enterText(find.byType(TextField).first, 'x' * 65);
    await tester.tap(find.widgetWithText(FilledButton, 'Create table'));
    await tester.pumpAndSettle();

    expect(creator.calls, 0);
    expect(find.text('Keep it under 64 characters.'), findsOneWidget);
  });

  testWidgets('locks the create form until the pending request fails', (
    tester,
  ) async {
    final request = Completer<void>();
    final creator = _TestCreator(
      pending: request.future,
      failure: InviteFailure.unavailable,
    );
    await _pumpCreatePage(tester, creator: creator);

    final createButton = find.widgetWithText(FilledButton, 'Create table');
    await tester.tap(createButton);
    await tester.tap(createButton);
    await tester.pump();

    final modeSelector = find.byType(SegmentedButton<TableMode>);
    final pendingMode = tester.widget<SegmentedButton<TableMode>>(modeSelector);
    expect(pendingMode.onSelectionChanged, isNull);
    expect(pendingMode.selected, {TableMode.online});
    expect(creator.calls, 1);
    expect(creator.lastMode, TableMode.online);

    request.complete();
    await tester.pumpAndSettle();
    expect(find.text('Try again'), findsOneWidget);
    await tester.tap(find.text('Nearby'));
    await tester.pumpAndSettle();
    expect(tester.widget<SegmentedButton<TableMode>>(modeSelector).selected, {
      TableMode.nearby,
    });
  });

  testWidgets('reserved host name is rejected before creating', (tester) async {
    final creator = _TestCreator();
    await _pumpCreatePage(tester, creator: creator);

    await tester.enterText(find.byType(TextField).first, 'Friday cards');
    await tester.enterText(find.byType(TextField).last, 'admin');
    await tester.tap(find.widgetWithText(FilledButton, 'Create table'));
    await tester.pumpAndSettle();

    expect(creator.calls, 0);
    expect(
      find.text('That name looks like Dekki or support \u2014 pick another.'),
      findsOneWidget,
    );
  });

  testWidgets('online failure keeps the values for retry', (tester) async {
    final creator = _TestCreator(failure: InviteFailure.unavailable);
    await _pumpCreatePage(tester, creator: creator);

    await tester.enterText(find.byType(TextField).first, 'Friday cards');
    await tester.tap(find.widgetWithText(FilledButton, 'Create table'));
    await tester.pumpAndSettle();

    expect(
      find.textContaining('Your table name and choices are saved'),
      findsOneWidget,
    );
    expect(find.text('Try again'), findsOneWidget);
    final field = tester.widget<TextField>(find.byType(TextField).first);
    expect(field.controller?.text, 'Friday cards');

    // Retry still calls create with the same values.
    await tester.tap(find.text('Try again'));
    await tester.pumpAndSettle();
    expect(creator.calls, 2);
    expect(creator.lastTitle, 'Friday cards');
  });

  testWidgets('retry after a lost create response reuses the request_id', (
    tester,
  ) async {
    final creator = _TestCreator(failFirst: true);
    await _pumpCreatePage(tester, creator: creator);

    await tester.enterText(find.byType(TextField).first, 'Friday cards');
    await tester.tap(find.widgetWithText(FilledButton, 'Create table'));
    await tester.pumpAndSettle();
    expect(find.text('Try again'), findsOneWidget);

    await tester.tap(find.text('Try again'));
    await tester.pumpAndSettle();

    // The lost first response is replayed, not re-created: the retry
    // carries the same request_id, so the server returns the original
    // receipt — one table, same code — instead of a second table.
    expect(creator.calls, 2);
    expect(creator.requestIds[0], isNotNull);
    expect(creator.requestIds[1], creator.requestIds[0]);
    expect(find.text('K7QX-4MND'), findsOneWidget);
  });

  testWidgets('a create failure is reported with scrubbed context (#587)', (
    tester,
  ) async {
    final recorded = <Map<String, Object?>>[];
    final reporter = CrashReporter(sink: _RecordingSink(recorded.add));
    final creator = _TestCreator(failure: InviteFailure.unavailable);
    await _pumpCreatePage(tester, creator: creator, reporter: reporter);

    await tester.enterText(find.byType(TextField).first, 'Friday cards');
    await tester.tap(find.widgetWithText(FilledButton, 'Create table'));
    await tester.pumpAndSettle();

    expect(find.text('Try again'), findsOneWidget);
    expect(recorded, hasLength(1));
    final context = recorded.single['context'] as Map<String, Object?>;
    expect(context['flow'], 'create_session');
    expect(context['failure'], 'unavailable');
    expect(context['mode'], 'online');
    // The attempt's request_id joins the report to the service's `rpc`
    // line when the call did reach the service.
    expect(context['request_id'], creator.requestIds.single);
    // No title or display name ever reaches a report.
    expect(recorded.single.values.join(' '), isNot(contains('Friday cards')));
  });

  testWidgets('an unavailable failure shows its diagnostic code (#1750)', (
    tester,
  ) async {
    final recorded = <Map<String, Object?>>[];
    final reporter = CrashReporter(sink: _RecordingSink(recorded.add));
    final creator = _TestCreator(
      exception: const InviteException(
        InviteFailure.unavailable,
        diagnosticCode: 'token-refresh',
      ),
    );
    await _pumpCreatePage(tester, creator: creator, reporter: reporter);

    await tester.enterText(find.byType(TextField).first, 'Friday cards');
    await tester.tap(find.widgetWithText(FilledButton, 'Create table'));
    await tester.pumpAndSettle();

    // The failing step is in the note, so a screenshot identifies
    // it, and in the crash report context.
    expect(
      find.textContaining(
        'Couldn\u2019t reach Dekki (token-refresh). '
        'Your table name and choices are saved',
      ),
      findsOneWidget,
    );
    expect(find.text('Try again'), findsOneWidget);
    final context = recorded.single['context'] as Map<String, Object?>;
    expect(context['diagnostic'], 'token-refresh');
  });

  testWidgets('a successful create reports nothing (#587)', (tester) async {
    final recorded = <Map<String, Object?>>[];
    final reporter = CrashReporter(sink: _RecordingSink(recorded.add));
    await _pumpCreatePage(tester, reporter: reporter);

    await tester.enterText(find.byType(TextField).first, 'Friday cards');
    await tester.tap(find.widgetWithText(FilledButton, 'Create table'));
    await tester.pumpAndSettle();

    expect(find.text('K7QX-4MND'), findsOneWidget);
    expect(recorded, isEmpty);
  });

  testWidgets('editing the title after a failure mints a fresh request_id', (
    tester,
  ) async {
    final creator = _TestCreator(failure: InviteFailure.unavailable);
    await _pumpCreatePage(tester, creator: creator);

    await tester.enterText(find.byType(TextField).first, 'Friday cards');
    await tester.tap(find.widgetWithText(FilledButton, 'Create table'));
    await tester.pumpAndSettle();
    expect(find.text('Try again'), findsOneWidget);

    // A retry with different inputs is a new attempt, not a replay.
    await tester.enterText(find.byType(TextField).first, 'Saturday cards');
    await tester.tap(find.text('Try again'));
    await tester.pumpAndSettle();

    expect(creator.calls, 2);
    expect(creator.requestIds[0], isNotNull);
    expect(creator.requestIds[1], isNotNull);
    expect(creator.requestIds[1], isNot(creator.requestIds[0]));
    expect(creator.lastTitle, 'Saturday cards');
  });
}

class _RecordingSink implements CrashSink {
  _RecordingSink(this.onRecord);

  final void Function(Map<String, Object?> record) onRecord;

  @override
  void record({
    required String error,
    required String stackTrace,
    required Map<String, Object?> context,
  }) {
    onRecord({'error': error, 'stackTrace': stackTrace, 'context': context});
  }
}
