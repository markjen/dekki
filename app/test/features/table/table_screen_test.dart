import 'package:dekki/api/gen/dekki/card/v1/history.pb.dart';
import 'package:dekki/api/gen/dekki/card/v1/table.pb.dart';
import 'package:dekki/api/table_read_sync.dart';
import 'package:dekki/core/core.dart';
import 'package:dekki/features/table/table_screen.dart';
import 'package:fixnum/fixnum.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

void main() {
  for (final capacity in TableSeatCount.values) {
    testWidgets('lays out ${capacity.value} seats after resizing', (
      tester,
    ) async {
      final transport = _Transport();
      final sync = _sync(transport);
      final adapter = _Adapter();
      await tester.binding.setSurfaceSize(const Size(320, 650));
      addTearDown(() => tester.binding.setSurfaceSize(null));

      await _show(tester, sync, adapter, capacity);
      final center = find.text('Game center');
      final turn = find.text('Your turn');
      final occupied = find.byKey(const ValueKey('table-seat-1'));
      for (var number = 1; number <= capacity.value; number++) {
        expect(find.byKey(ValueKey('table-seat-$number')), findsOneWidget);
      }
      expect(
        find.byKey(ValueKey('table-seat-${capacity.value + 1}')),
        findsNothing,
      );
      expect(
        tester.getCenter(turn).dy,
        greaterThan(tester.getCenter(center).dy),
      );
      expect(tester.getSize(occupied).width, greaterThanOrEqualTo(48));

      await tester.binding.setSurfaceSize(const Size(970, 540));
      await tester.pumpAndSettle();
      expect(
        tester.getCenter(turn).dx,
        greaterThan(tester.getCenter(center).dx),
      );
      expect(transport.snapshots, 1);
      expect(tester.takeException(), isNull);

      await tester.tap(occupied);
      await tester.pumpAndSettle();
      expect(find.text('Score'), findsOneWidget);
      expect(find.text('12'), findsOneWidget);
      await tester.tap(find.byTooltip('Close'));
      await tester.pumpAndSettle();
      await tester.pumpWidget(const SizedBox.shrink());
      await sync.dispose();
    });
  }

  testWidgets('gates actions on actor and connection state', (tester) async {
    final transport = _Transport();
    final sync = _sync(transport);
    final adapter = _Adapter();
    await _show(tester, sync, adapter, TableSeatCount.six);

    final button = find.widgetWithText(FilledButton, 'Play');
    await tester.tap(button);
    expect(adapter.plays, 1);
    expect(tester.widget<FilledButton>(button).onPressed, isNotNull);

    transport.actor = 'other';
    await sync.refetchSnapshot();
    await tester.pumpAndSettle();
    expect(find.text('Taylor is to act'), findsOneWidget);
    expect(tester.widget<FilledButton>(button).onPressed, isNull);

    transport.actor = 'viewer';
    await sync.refetchSnapshot();
    await tester.pumpAndSettle();
    expect(tester.widget<FilledButton>(button).onPressed, isNotNull);

    transport.waitingForHost = true;
    await sync.refresh();
    await tester.pumpAndSettle();
    expect(find.text('Waiting for host'), findsOneWidget);
    expect(tester.widget<FilledButton>(button).onPressed, isNull);
    expect(
      tester.widget<DekkiFeltSurface>(find.byType(DekkiFeltSurface)).stale,
      isTrue,
    );
    await tester.pumpWidget(const SizedBox.shrink());
    await sync.dispose();
  });
}

TableReadSync _sync(_Transport transport) =>
    TableReadSync(sessionId: 'table', transport: transport, tokens: _Tokens());

Future<void> _show(
  WidgetTester tester,
  TableReadSync sync,
  _Adapter adapter,
  TableSeatCount capacity,
) async {
  tester.binding.handleAppLifecycleStateChanged(AppLifecycleState.resumed);
  await tester.pumpWidget(
    MaterialApp(
      theme: DekkiTheme.light(),
      home: TableScreen(sync: sync, seatCount: capacity, adapter: adapter),
    ),
  );
  await tester.pumpAndSettle();
}

class _Adapter implements GameTableAdapter {
  var plays = 0;

  @override
  Widget buildCenter(BuildContext context, SessionView session) =>
      const Text('Game center');

  @override
  List<DekkiActionSpec> actions(SessionView session) => [
    DekkiActionSpec(label: 'Play', onPressed: () => plays++),
  ];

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
  var actor = 'viewer';
  var snapshots = 0;
  var waitingForHost = false;

  @override
  Future<SessionView> getSession(String sessionId, String? token) async {
    snapshots++;
    return SessionView(
      sessionId: sessionId,
      title: 'Scripted table',
      viewerMemberId: 'viewer',
      activeHand: HandView(actingMemberId: actor),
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
  ) async {
    if (waitingForHost) throw TableReadFailure.hostUnavailable;
    return ReadEventsResponse();
  }

  @override
  Future<({Int64 cursor, Int64 version})> readHead(
    String sessionId,
    String? token,
  ) async => (cursor: Int64.ZERO, version: Int64.ZERO);
}
