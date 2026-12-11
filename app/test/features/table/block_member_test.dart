import 'package:dekki/api/gen/dekki/card/v1/history.pb.dart';
import 'package:dekki/api/gen/dekki/card/v1/table.pb.dart';
import 'package:dekki/api/table_read_sync.dart';
import 'package:dekki/core/core.dart';
import 'package:dekki/features/table/table_screen.dart';
import 'package:fixnum/fixnum.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

void main() {
  testWidgets('player details sheet blocks another player', (tester) async {
    final sync = _sync(_Transport());
    final calls = <({String sessionId, String memberId, bool blocked})>[];
    await _show(
      tester,
      sync,
      onBlockPlayer:
          ({required sessionId, required memberId, required blocked}) async {
            calls.add((
              sessionId: sessionId,
              memberId: memberId,
              blocked: blocked,
            ));
          },
    );

    // Taylor sits in seat 2; the sheet offers a block entry.
    await tester.tap(find.byKey(const ValueKey('table-seat-2')));
    await tester.pumpAndSettle();
    expect(find.text('Block player'), findsOneWidget);

    await tester.tap(find.text('Block player'));
    await tester.pumpAndSettle();
    expect(find.text('Block Taylor?'), findsOneWidget);
    expect(find.textContaining('hidden from your'), findsOneWidget);

    await tester.tap(find.widgetWithText(FilledButton, 'Block'));
    await tester.pumpAndSettle();

    expect(calls, [(sessionId: 'table', memberId: 'other', blocked: true)]);
    expect(find.text('Taylor blocked.'), findsOneWidget);

    await tester.pumpWidget(const SizedBox.shrink());
    await sync.dispose();
  });

  testWidgets('a blocked player offers unblock instead', (tester) async {
    final sync = _sync(_Transport(otherBlockedByViewer: true));
    final calls = <bool>[];
    await _show(
      tester,
      sync,
      onBlockPlayer:
          ({required sessionId, required memberId, required blocked}) async {
            calls.add(blocked);
          },
    );

    await tester.tap(find.byKey(const ValueKey('table-seat-2')));
    await tester.pumpAndSettle();
    expect(find.text('Unblock player'), findsOneWidget);
    expect(find.text('Block player'), findsNothing);

    await tester.tap(find.text('Unblock player'));
    await tester.pumpAndSettle();
    expect(find.text('Unblock Taylor?'), findsOneWidget);

    await tester.tap(find.widgetWithText(FilledButton, 'Unblock'));
    await tester.pumpAndSettle();

    expect(calls, [false]);
    expect(find.text('Taylor unblocked.'), findsOneWidget);

    await tester.pumpWidget(const SizedBox.shrink());
    await sync.dispose();
  });

  testWidgets('cancelling and failures file nothing', (tester) async {
    final sync = _sync(_Transport());
    var calls = 0;
    await _show(
      tester,
      sync,
      onBlockPlayer:
          ({required sessionId, required memberId, required blocked}) async {
            calls++;
            throw StateError('offline');
          },
    );

    // Cancel: no call.
    await tester.tap(find.byKey(const ValueKey('table-seat-2')));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Block player'));
    await tester.pumpAndSettle();
    await tester.tap(find.widgetWithText(TextButton, 'Cancel'));
    await tester.pumpAndSettle();
    expect(calls, 0);

    // Confirm with a failing handler: the failure is shown.
    await tester.tap(find.byKey(const ValueKey('table-seat-2')));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Block player'));
    await tester.pumpAndSettle();
    await tester.tap(find.widgetWithText(FilledButton, 'Block'));
    await tester.pumpAndSettle();
    expect(calls, 1);
    expect(find.text('Couldn’t block Taylor. Try again.'), findsOneWidget);

    await tester.pumpWidget(const SizedBox.shrink());
    await sync.dispose();
  });

  testWidgets('own seat and unwired screens show no block entry', (
    tester,
  ) async {
    final sync = _sync(_Transport());
    await _show(
      tester,
      sync,
      onBlockPlayer: ({
        required sessionId,
        required memberId,
        required blocked,
      }) async {},
    );

    // Jordan is the viewer in seat 1: no block entry for yourself.
    await tester.tap(find.byKey(const ValueKey('table-seat-1')));
    await tester.pumpAndSettle();
    expect(find.text('Block player'), findsNothing);
    await tester.tap(find.byTooltip('Close'));
    await tester.pumpAndSettle();

    await tester.pumpWidget(const SizedBox.shrink());
    await sync.dispose();

    // Without a block handler, nobody gets a block entry.
    final unwiredSync = _sync(_Transport());
    await _show(tester, unwiredSync);
    await tester.tap(find.byKey(const ValueKey('table-seat-2')));
    await tester.pumpAndSettle();
    expect(find.text('Block player'), findsNothing);

    await tester.pumpWidget(const SizedBox.shrink());
    await unwiredSync.dispose();
  });
}

TableReadSync _sync(_Transport transport) =>
    TableReadSync(sessionId: 'table', transport: transport, tokens: _Tokens());

Future<void> _show(
  WidgetTester tester,
  TableReadSync sync, {
  Future<void> Function({
    required String sessionId,
    required String memberId,
    required bool blocked,
  })?
  onBlockPlayer,
}) async {
  tester.binding.handleAppLifecycleStateChanged(AppLifecycleState.resumed);
  await tester.pumpWidget(
    MaterialApp(
      theme: DekkiTheme.light(),
      home: TableScreen(
        sync: sync,
        seatCount: TableSeatCount.four,
        adapter: _Adapter(),
        onBlockPlayer: onBlockPlayer,
      ),
    ),
  );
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
  _Transport({this.otherBlockedByViewer = false});

  final bool otherBlockedByViewer;

  @override
  Future<SessionView> getSession(String sessionId, String? token) async {
    return SessionView(
      sessionId: sessionId,
      title: 'Scripted table',
      viewerMemberId: 'viewer',
      activeHand: HandView(actingMemberId: 'viewer'),
      members: [
        MemberView(memberId: 'viewer', displayName: 'Jordan', seatNumber: 1),
        MemberView(
          memberId: 'other',
          displayName: 'Taylor',
          seatNumber: 2,
          blockedByViewer: otherBlockedByViewer,
        ),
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
