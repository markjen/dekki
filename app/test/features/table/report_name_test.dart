import 'package:dekki/api/gen/dekki/card/v1/history.pb.dart';
import 'package:dekki/api/gen/dekki/card/v1/table.pb.dart';
import 'package:dekki/api/table_read_sync.dart';
import 'package:dekki/core/core.dart';
import 'package:dekki/features/table/report_name_dialog.dart';
import 'package:dekki/features/table/table_screen.dart';
import 'package:fixnum/fixnum.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

void main() {
  testWidgets('player details sheet reports another player', (tester) async {
    final transport = _Transport();
    final sync = _sync(transport);
    final submissions = <ReportNameSubmission>[];
    await _show(
      tester,
      sync,
      TableSeatCount.four,
      onReportPlayer: (submission) async {
        submissions.add(submission);
      },
    );

    // Taylor sits in seat 2; the sheet offers a report entry.
    await tester.tap(find.byKey(const ValueKey('table-seat-2')));
    await tester.pumpAndSettle();
    expect(find.text('Taylor'), findsWidgets);
    expect(find.text('Report name'), findsOneWidget);

    await tester.tap(find.text('Report name'));
    await tester.pumpAndSettle();
    expect(find.text('Report Taylor'), findsOneWidget);

    // The dialog defaults to Offensive; pick Spam and add detail.
    await tester.tap(find.text('Spam'));
    await tester.enterText(find.byType(TextField), 'keeps shouting ads');
    await tester.tap(find.widgetWithText(FilledButton, 'Report'));
    await tester.pumpAndSettle();

    expect(submissions, hasLength(1));
    final submission = submissions.single;
    expect(submission.sessionId, 'table');
    expect(submission.reportedMemberId, 'other');
    expect(submission.reportedName, 'Taylor');
    expect(submission.reason, ReportReason.REPORT_REASON_SPAM);
    expect(submission.detail, 'keeps shouting ads');
    expect(find.text('Report sent. Thanks for flagging it.'), findsOneWidget);

    await tester.pumpWidget(const SizedBox.shrink());
    await sync.dispose();
  });

  testWidgets('a failed report stays in the dialog with the error', (
    tester,
  ) async {
    final transport = _Transport();
    final sync = _sync(transport);
    await _show(
      tester,
      sync,
      TableSeatCount.four,
      onReportPlayer: (_) async => throw StateError('offline'),
    );

    await tester.tap(find.byKey(const ValueKey('table-seat-2')));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Report name'));
    await tester.pumpAndSettle();

    final semantics = tester.ensureSemantics();
    try {
      final report = find.widgetWithText(FilledButton, 'Report');
      await tester.tap(report);
      await tester.pumpAndSettle();

      expect(find.text('Report Taylor'), findsOneWidget);
      const message = 'Couldn’t send the report. Bad state: offline';
      expect(
        tester.getSemantics(find.bySemanticsLabel(message)),
        isSemantics(label: message, isLiveRegion: true),
      );
      expect(tester.widget<FilledButton>(report).onPressed, isNotNull);
      expect(find.text('Report sent. Thanks for flagging it.'), findsNothing);
    } finally {
      semantics.dispose();
    }

    await tester.pumpWidget(const SizedBox.shrink());
    await sync.dispose();
  });

  testWidgets(
    'retrying a failed report in the same dialog reuses its request id',
    (tester) async {
      final transport = _Transport();
      final sync = _sync(transport);
      final submissions = <ReportNameSubmission>[];
      var attempts = 0;
      await _show(
        tester,
        sync,
        TableSeatCount.four,
        onReportPlayer: (submission) async {
          submissions.add(submission);
          if (attempts++ == 0) throw StateError('offline');
        },
      );

      await _openReportDialog(tester);
      await _submitReport(tester, detail: 'keeps shouting ads');
      expect(
        find.textContaining('Couldn\u2019t send the report'),
        findsOneWidget,
      );

      // Retry unchanged in the same dialog: the same attempt replays
      // under the same idempotency key.
      await tester.tap(find.widgetWithText(FilledButton, 'Report'));
      await tester.pumpAndSettle();

      expect(submissions, hasLength(2));
      expect(submissions[1].requestId, submissions[0].requestId);
      expect(submissions[1].requestId, matches(RegExp(r'^[0-9a-f]{32}$')));
      expect(submissions[1].reason, submissions[0].reason);
      expect(submissions[1].detail, submissions[0].detail);
      expect(find.text('Report sent. Thanks for flagging it.'), findsOneWidget);

      await tester.pumpWidget(const SizedBox.shrink());
      await sync.dispose();
    },
  );

  testWidgets('editing the reason after a failure mints a fresh request id', (
    tester,
  ) async {
    final transport = _Transport();
    final sync = _sync(transport);
    final submissions = <ReportNameSubmission>[];
    var attempts = 0;
    await _show(
      tester,
      sync,
      TableSeatCount.four,
      onReportPlayer: (submission) async {
        submissions.add(submission);
        if (attempts++ == 0) throw StateError('offline');
      },
    );

    await _openReportDialog(tester);
    await _submitReport(tester, detail: 'keeps shouting ads');
    expect(
      find.textContaining('Couldn\u2019t send the report'),
      findsOneWidget,
    );

    await tester.tap(find.text('Offensive name'));
    await tester.tap(find.widgetWithText(FilledButton, 'Report'));
    await tester.pumpAndSettle();

    expect(submissions, hasLength(2));
    expect(submissions[1].requestId, isNot(submissions[0].requestId));
    expect(submissions[1].reason, ReportReason.REPORT_REASON_OFFENSIVE_NAME);

    await tester.pumpWidget(const SizedBox.shrink());
    await sync.dispose();
  });

  testWidgets('editing the detail after a failure mints a fresh request id', (
    tester,
  ) async {
    final transport = _Transport();
    final sync = _sync(transport);
    final submissions = <ReportNameSubmission>[];
    var attempts = 0;
    await _show(
      tester,
      sync,
      TableSeatCount.four,
      onReportPlayer: (submission) async {
        submissions.add(submission);
        if (attempts++ == 0) throw StateError('offline');
      },
    );

    await _openReportDialog(tester);
    await _submitReport(tester, detail: 'first note');
    expect(
      find.textContaining('Couldn\u2019t send the report'),
      findsOneWidget,
    );

    await tester.enterText(find.byType(TextField), 'edited note');
    await tester.tap(find.widgetWithText(FilledButton, 'Report'));
    await tester.pumpAndSettle();

    expect(submissions, hasLength(2));
    expect(submissions[1].requestId, isNot(submissions[0].requestId));
    expect(submissions[1].detail, 'edited note');

    await tester.pumpWidget(const SizedBox.shrink());
    await sync.dispose();
  });

  testWidgets(
    'dismissing a failed report and reopening with identical content mints a fresh request id',
    (tester) async {
      final transport = _Transport();
      final sync = _sync(transport);
      final submissions = <ReportNameSubmission>[];
      var attempts = 0;
      await _show(
        tester,
        sync,
        TableSeatCount.four,
        onReportPlayer: (submission) async {
          submissions.add(submission);
          if (attempts++ == 0) throw StateError('offline');
        },
      );

      await _openReportDialog(tester);
      await _submitReport(tester, detail: 'keeps shouting ads');
      expect(
        find.textContaining('Couldn\u2019t send the report'),
        findsOneWidget,
      );

      // Dismiss the failed dialog: its attempt — and its request ID —
      // is abandoned with it.
      await tester.tap(find.widgetWithText(TextButton, 'Cancel'));
      await tester.pumpAndSettle();

      // A new dialog filing the identical report is a new attempt,
      // even though the old report may have reached the server.
      await _openReportDialog(tester);
      await _submitReport(tester, detail: 'keeps shouting ads');

      expect(submissions, hasLength(2));
      expect(submissions[1].requestId, isNot(submissions[0].requestId));
      expect(submissions[1].reason, submissions[0].reason);
      expect(submissions[1].detail, submissions[0].detail);
      expect(find.text('Report sent. Thanks for flagging it.'), findsOneWidget);

      await tester.pumpWidget(const SizedBox.shrink());
      await sync.dispose();
    },
  );

  testWidgets(
    'a new dialog after a completed report mints a fresh request id',
    (tester) async {
      final transport = _Transport();
      final sync = _sync(transport);
      final submissions = <ReportNameSubmission>[];
      await _show(
        tester,
        sync,
        TableSeatCount.four,
        onReportPlayer: (submission) async {
          submissions.add(submission);
        },
      );

      await _openReportDialog(tester);
      await _submitReport(tester, detail: 'keeps shouting ads');
      expect(find.text('Report sent. Thanks for flagging it.'), findsOneWidget);

      await _openReportDialog(tester);
      await _submitReport(tester, detail: 'keeps shouting ads');

      expect(submissions, hasLength(2));
      expect(submissions[1].requestId, isNot(submissions[0].requestId));
      expect(submissions[1].reason, submissions[0].reason);
      expect(submissions[1].detail, submissions[0].detail);

      await tester.pumpWidget(const SizedBox.shrink());
      await sync.dispose();
    },
  );

  testWidgets('own seat and unwired screens show no report entry', (
    tester,
  ) async {
    final transport = _Transport(actingMemberId: 'other');
    final sync = _sync(transport);
    await _show(
      tester,
      sync,
      TableSeatCount.four,
      onReportPlayer: (_) async {},
    );

    // Jordan is the viewer in seat 1: no report entry for yourself,
    // even when it is someone else's turn (acting != viewer).
    await tester.tap(find.byKey(const ValueKey('table-seat-1')));
    await tester.pumpAndSettle();
    expect(find.text('Report name'), findsNothing);
    await tester.tap(find.byTooltip('Close'));
    await tester.pumpAndSettle();

    // Taylor is the actor in seat 2: the player to act still gets a
    // report entry — the guard is about the viewer, not the actor.
    await tester.tap(find.byKey(const ValueKey('table-seat-2')));
    await tester.pumpAndSettle();
    expect(find.text('Report name'), findsOneWidget);
    await tester.tap(find.byTooltip('Close'));
    await tester.pumpAndSettle();

    await tester.pumpWidget(const SizedBox.shrink());
    await sync.dispose();

    // Without a report handler, nobody gets a report entry.
    final unwiredSync = _sync(_Transport());
    await _show(tester, unwiredSync, TableSeatCount.four);
    await tester.tap(find.byKey(const ValueKey('table-seat-2')));
    await tester.pumpAndSettle();
    expect(find.text('Report name'), findsNothing);

    await tester.pumpWidget(const SizedBox.shrink());
    await unwiredSync.dispose();
  });
}

TableReadSync _sync(_Transport transport) =>
    TableReadSync(sessionId: 'table', transport: transport, tokens: _Tokens());

Future<void> _show(
  WidgetTester tester,
  TableReadSync sync,
  TableSeatCount capacity, {
  Future<void> Function(ReportNameSubmission submission)? onReportPlayer,
}) async {
  tester.binding.handleAppLifecycleStateChanged(AppLifecycleState.resumed);
  await tester.pumpWidget(
    MaterialApp(
      theme: DekkiTheme.light(),
      home: TableScreen(
        sync: sync,
        seatCount: capacity,
        adapter: _Adapter(),
        onReportPlayer: onReportPlayer,
      ),
    ),
  );
  await tester.pumpAndSettle();
}

Future<void> _openReportDialog(WidgetTester tester) async {
  await tester.tap(find.byKey(const ValueKey('table-seat-2')));
  await tester.pumpAndSettle();
  await tester.tap(find.text('Report name'));
  await tester.pumpAndSettle();
  expect(find.text('Report Taylor'), findsOneWidget);
}

Future<void> _submitReport(
  WidgetTester tester, {
  required String detail,
}) async {
  await tester.tap(find.text('Spam'));
  await tester.enterText(find.byType(TextField), detail);
  await tester.tap(find.widgetWithText(FilledButton, 'Report'));
  await tester.pumpAndSettle();
}

class _Adapter implements GameTableAdapter {
  @override
  Widget buildCenter(BuildContext context, SessionView session) =>
      const Text('Game center');

  @override
  List<DekkiActionSpec> actions(
    SessionView session,
    Set<PlayingCard> selection,
  ) => const [];

  @override
  TablePlayerDetails playerDetails(SessionView session, MemberView player) =>
      const TablePlayerDetails(
        rows: [DekkiDetailRow(label: 'Score', value: '12')],
      );
}

class _Tokens implements TableTokenProvider {
  @override
  Future<String?> token({required bool refresh}) async => 'token';
}

class _Transport implements TableReadTransport {
  _Transport({this.actingMemberId = 'viewer'});

  final String actingMemberId;
  var snapshots = 0;

  @override
  Future<SessionView> getSession(String sessionId, String? token) async {
    snapshots++;
    return SessionView(
      sessionId: sessionId,
      title: 'Scripted table',
      viewerMemberId: 'viewer',
      activeHand: HandView(actingMemberId: actingMemberId),
      members: [
        MemberView(memberId: 'viewer', displayName: 'Jordan', seatNumber: 1),
        MemberView(memberId: 'other', displayName: 'Taylor', seatNumber: 2),
      ],
    );
  }

  @override
  Future<ReadEventsResponse> readEvents(
    ReadEventsRequest request,
    String? token,
  ) async => ReadEventsResponse(events: const []);

  @override
  Future<({Int64 cursor, Int64 version})> readHead(
    String sessionId,
    String? token,
  ) async => (cursor: Int64.ZERO, version: Int64.ZERO);
}
