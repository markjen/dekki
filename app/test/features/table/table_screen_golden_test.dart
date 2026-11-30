import 'package:dekki/api/gen/dekki/card/v1/common.pb.dart' as wire;
import 'package:dekki/api/gen/dekki/card/v1/history.pb.dart';
import 'package:dekki/api/gen/dekki/card/v1/table.pb.dart';
import 'package:dekki/api/table_read_sync.dart';
import 'package:dekki/core/core.dart';
import 'package:dekki/features/table/table_screen.dart';
import 'package:fixnum/fixnum.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../../core/test_helpers.dart';

void main() {
  setUpAll(loadBundledRobotoFonts);

  final cases = <({TableSeatCount seats, Brightness brightness, double scale})>[
    for (final seats in TableSeatCount.values)
      for (final brightness in Brightness.values)
        for (final scale in [1.0, 2.0])
          (seats: seats, brightness: brightness, scale: scale),
  ];

  for (final tc in cases) {
    testWidgets('table golden (${tc.seats.value} seats, '
        '${tc.brightness.name}, ${tc.scale}x text)', (tester) async {
      tester.view.physicalSize = const Size(390, 844);
      tester.view.devicePixelRatio = 1.0;
      addTearDown(tester.view.reset);

      final transport = _GoldenTransport(tc.seats);
      final sync = TableReadSync(
        sessionId: 'golden-table',
        transport: transport,
        tokens: _Tokens(),
      );
      addTearDown(sync.dispose);
      await _show(
        tester,
        sync,
        _Adapter(),
        tc.seats,
        brightness: tc.brightness,
        textScaleFactor: tc.scale,
      );

      await expectLater(
        find.byType(MaterialApp),
        matchesGoldenFile(
          'goldens/table_${tc.seats.value}seats_'
          '${tc.brightness.name}_${tc.scale == 1.0 ? '1x' : '2x'}.png',
        ),
      );
    });
  }

  testWidgets('rotation keeps selection and turn state', (tester) async {
    final transport = _GoldenTransport(TableSeatCount.four);
    final sync = TableReadSync(
      sessionId: 'golden-table',
      transport: transport,
      tokens: _Tokens(),
    );
    final adapter = _Adapter();
    await tester.binding.setSurfaceSize(const Size(390, 844));
    addTearDown(() => tester.binding.setSurfaceSize(null));

    await _show(tester, sync, adapter, TableSeatCount.four);
    final play = find.widgetWithText(FilledButton, 'Play');
    expect(tester.widget<FilledButton>(play).onPressed, isNull);
    await tester.tap(find.byType(DekkiHandFan));
    await tester.pumpAndSettle();
    expect(tester.widget<FilledButton>(play).onPressed, isNotNull);
    expect(find.text('Your turn'), findsOneWidget);

    // Rotate to landscape: same session, no refetch, selection survives.
    await tester.binding.setSurfaceSize(const Size(844, 390));
    await tester.pumpAndSettle();
    expect(find.text('Your turn'), findsOneWidget);
    expect(tester.widget<FilledButton>(play).onPressed, isNotNull);
    expect(transport.snapshots, 1);

    await tester.binding.setSurfaceSize(const Size(390, 844));
    await tester.pumpAndSettle();
    expect(find.text('Your turn'), findsOneWidget);
    expect(tester.widget<FilledButton>(play).onPressed, isNotNull);
    expect(transport.snapshots, 1);
    expect(tester.takeException(), isNull);

    await tester.pumpWidget(const SizedBox.shrink());
    await sync.dispose();
  });
}

Future<void> _show(
  WidgetTester tester,
  TableReadSync sync,
  _Adapter adapter,
  TableSeatCount capacity, {
  Brightness brightness = Brightness.light,
  double textScaleFactor = 1.0,
}) async {
  tester.binding.handleAppLifecycleStateChanged(AppLifecycleState.resumed);
  await tester.pumpWidget(
    MaterialApp(
      debugShowCheckedModeBanner: false,
      theme: brightness == Brightness.dark
          ? DekkiTheme.dark()
          : DekkiTheme.light(),
      builder: (context, inner) {
        final media = MediaQuery.of(context);
        return MediaQuery(
          data: media.copyWith(
            textScaler: TextScaler.linear(textScaleFactor),
            disableAnimations: true,
          ),
          child: inner!,
        );
      },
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
  List<DekkiActionSpec> actions(
    SessionView session,
    Set<PlayingCard> selection,
  ) => [
    DekkiActionSpec(
      label: 'Play',
      onPressed: selection.isEmpty ? null : () => plays++,
    ),
  ];

  @override
  TablePlayerDetails playerDetails(SessionView session, MemberView player) {
    if (player.seatNumber == 2) {
      return const TablePlayerDetails(
        tag: 'Dealer',
        rows: [DekkiDetailRow(label: 'Score', value: '12')],
      );
    }
    return const TablePlayerDetails(
      rows: [DekkiDetailRow(label: 'Score', value: '12')],
    );
  }
}

class _Tokens implements TableTokenProvider {
  @override
  Future<String?> token({required bool refresh}) async => 'token';
}

const _names = [
  'Jordan',
  'Taylor',
  'Priya',
  'Sam',
  'Jo',
  'Mia',
  'Alex',
  'Riley',
  'Noor',
  'Kai',
];

class _GoldenTransport implements TableReadTransport {
  _GoldenTransport(this.seats);

  final TableSeatCount seats;
  var snapshots = 0;

  static final _ownCards = [
    wire.Card(rank: wire.Rank.RANK_ACE, suit: wire.Suit.SUIT_CLUBS),
    wire.Card(rank: wire.Rank.RANK_KING, suit: wire.Suit.SUIT_DIAMONDS),
    wire.Card(rank: wire.Rank.RANK_QUEEN, suit: wire.Suit.SUIT_HEARTS),
  ];

  @override
  Future<SessionView> getSession(String sessionId, String? token) async {
    snapshots++;
    return SessionView(
      sessionId: sessionId,
      title: 'Golden table',
      viewerMemberId: 'viewer',
      authority: wire.Authority.AUTHORITY_CLOUD,
      activeHand: HandView(
        handId: 'hand-1',
        actingMemberId: 'viewer',
        ownCards: _ownCards,
        legalActions: [
          LegalAction(
            playCards: wire.CardSelection(
              eligibleCards: _ownCards,
              minCards: 1,
              maxCards: 1,
            ),
          ),
        ],
      ),
      members: [
        for (var number = 1; number <= seats.value; number++)
          MemberView(
            memberId: number == 1 ? 'viewer' : 'player-$number',
            displayName: _names[number - 1],
            seatNumber: number,
          ),
      ],
    );
  }

  @override
  Future<ReadEventsResponse> readEvents(
    ReadEventsRequest request,
    String? token,
  ) async => ReadEventsResponse();

  @override
  Future<({Int64 cursor, Int64 version})> readHead(
    String sessionId,
    String? token,
  ) async => (cursor: Int64.ZERO, version: Int64.ZERO);
}
