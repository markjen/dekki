import 'package:dekki/api/gen/dekki/card/v1/common.pb.dart' as wire;
import 'package:dekki/api/gen/dekki/card/v1/history.pb.dart';
import 'package:dekki/api/gen/dekki/card/v1/table.pb.dart';
import 'package:dekki/api/table_read_sync.dart';
import 'package:dekki/core/core.dart';
import 'package:dekki/features/table/table_screen.dart';
import 'package:dekki/features/table/turn_timer.dart';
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

  testWidgets('Nearby cards hide on release, cancel, and disconnect', (
    tester,
  ) async {
    final transport = _Transport()
      ..authority = wire.Authority.AUTHORITY_LOCAL
      ..ownCards = [
        wire.Card(rank: wire.Rank.RANK_ACE, suit: wire.Suit.SUIT_CLUBS),
      ];
    final sync = _sync(transport);
    await _show(tester, sync, _Adapter(), TableSeatCount.four);
    final card = find.byType(DekkiPlayingCard);
    DekkiPlayingCard visibleCard() => tester.widget<DekkiPlayingCard>(card);
    expect(visibleCard().faceDown, isTrue);
    expect(visibleCard().card, isNull);

    var gesture = await tester.startGesture(tester.getCenter(card));
    await tester.pump(const Duration(milliseconds: 600));
    expect(visibleCard().semanticLabel, 'Ace of clubs');
    await gesture.up();
    await tester.pump();
    expect(visibleCard().card, isNull);

    gesture = await tester.startGesture(tester.getCenter(card));
    await tester.pump(const Duration(milliseconds: 600));
    expect(visibleCard().faceDown, isFalse);
    await gesture.cancel();
    await tester.pump();
    expect(visibleCard().card, isNull);

    gesture = await tester.startGesture(tester.getCenter(card));
    await tester.pump(const Duration(milliseconds: 600));
    expect(visibleCard().faceDown, isFalse);
    transport.waitingForHost = true;
    await sync.refresh();
    await tester.pumpAndSettle();
    expect(find.text('Waiting for host'), findsOneWidget);
    expect(visibleCard().card, isNull);
    transport.waitingForHost = false;
    await sync.refresh();
    await tester.pumpAndSettle();
    expect(find.text('Waiting for host'), findsNothing);
    expect(visibleCard().card, isNull);
    await gesture.up();
    await tester.pumpWidget(const SizedBox.shrink());
    await sync.dispose();
  });

  testWidgets('peek preferences override the default by authority', (
    tester,
  ) async {
    final transport = _Transport()
      ..authority = wire.Authority.AUTHORITY_CLOUD
      ..ownCards = [
        wire.Card(rank: wire.Rank.RANK_TWO, suit: wire.Suit.SUIT_SPADES),
        wire.Card(rank: wire.Rank.RANK_ACE, suit: wire.Suit.SUIT_CLUBS),
      ];
    final sync = _sync(transport);
    final adapter = _Adapter();
    final card = find.byType(DekkiPlayingCard);

    await _show(tester, sync, adapter, TableSeatCount.four);
    expect(
      tester
          .widgetList<DekkiPlayingCard>(card)
          .map((card) => card.semanticLabel),
      ['Ace of clubs', '2 of spades'],
    );
    await _show(
      tester,
      sync,
      adapter,
      TableSeatCount.four,
      peekMode: TablePeekMode.always,
    );
    expect(
      tester.widgetList<DekkiPlayingCard>(card).every((card) => card.faceDown),
      isTrue,
    );

    transport.authority = wire.Authority.AUTHORITY_LOCAL;
    await sync.refetchSnapshot();
    await _show(
      tester,
      sync,
      adapter,
      TableSeatCount.four,
      peekMode: TablePeekMode.never,
    );
    expect(
      tester.widgetList<DekkiPlayingCard>(card).every((card) => !card.faceDown),
      isTrue,
    );

    await tester.pumpWidget(const SizedBox.shrink());
    await sync.dispose();
  });

  testWidgets('announces newly completed public actions in a live region', (
    tester,
  ) async {
    final oldPlay = EventView(
      cursor: Int64(1),
      cardsPlayed: wire.PlayedCards(
        memberId: 'viewer',
        cards: [
          wire.Card(rank: wire.Rank.RANK_JACK, suit: wire.Suit.SUIT_SPADES),
        ],
      ),
    );
    final transport = _Transport()..events = [oldPlay];
    final sync = _sync(transport);
    await _show(tester, sync, _Adapter(), TableSeatCount.four);
    expect(find.textContaining('Jordan played'), findsNothing);

    transport.events = [
      oldPlay,
      EventView(
        cursor: Int64(2),
        privateCardMove: PrivateCardMove(
          memberId: 'viewer',
          visibleCards: [
            wire.Card(rank: wire.Rank.RANK_ACE, suit: wire.Suit.SUIT_CLUBS),
          ],
        ),
      ),
      EventView(
        cursor: Int64(3),
        cardsPlayed: wire.PlayedCards(
          memberId: 'other',
          cards: [
            wire.Card(rank: wire.Rank.RANK_QUEEN, suit: wire.Suit.SUIT_HEARTS),
            wire.Card(
              rank: wire.Rank.RANK_QUEEN,
              suit: wire.Suit.SUIT_DIAMONDS,
            ),
          ],
        ),
      ),
      EventView(cursor: Int64(4), handCompleted: HandCompleted()),
    ];
    await sync.refresh();
    await tester.pumpAndSettle();
    const summary =
        'Taylor played Queen of hearts, Queen of diamonds. Hand completed';
    final announcement = find.byWidgetPredicate(
      (widget) =>
          widget is Semantics &&
          widget.properties.liveRegion == true &&
          widget.child is Text &&
          (widget.child! as Text).data == summary,
    );
    expect(announcement, findsOneWidget);
    expect(find.textContaining('Jordan played'), findsNothing);

    transport.waitingForHost = true;
    await sync.refresh();
    await tester.pumpAndSettle();
    expect(announcement, findsNothing);
    transport.waitingForHost = false;
    await sync.refetchSnapshot();
    await tester.pumpAndSettle();
    expect(announcement, findsNothing);
    await tester.pumpWidget(const SizedBox.shrink());
    await sync.dispose();
  });

  testWidgets('shows the turn timer only when the hand carries a deadline', (
    tester,
  ) async {
    final transport = _Transport()
      ..deadline = Int64(
        DateTime.now().add(const Duration(seconds: 90)).millisecondsSinceEpoch,
      );
    final sync = _sync(transport);
    tester.binding.handleAppLifecycleStateChanged(AppLifecycleState.resumed);
    await tester.pumpWidget(
      MaterialApp(
        theme: DekkiTheme.light(),
        home: TableScreen(
          sync: sync,
          seatCount: TableSeatCount.four,
          adapter: _Adapter(),
        ),
      ),
    );
    await tester.pump();
    await tester.pump();
    // The exact countdown text depends on the wall clock, so the screen
    // test asserts presence; the ticking itself is covered by
    // turn_timer_test with a controllable clock.
    expect(find.byType(TurnTimer), findsOneWidget);

    await tester.pump(const Duration(seconds: 5));
    expect(find.byType(TurnTimer), findsOneWidget);

    transport.deadline = null;
    await sync.refetchSnapshot();
    await tester.pump();
    await tester.pump();
    expect(find.byType(TurnTimer), findsNothing);

    transport.deadline = Int64(
      DateTime.now()
          .subtract(const Duration(seconds: 1))
          .millisecondsSinceEpoch,
    );
    await sync.refetchSnapshot();
    await tester.pump();
    await tester.pump();
    expect(find.text("Time's up"), findsOneWidget);

    await tester.pumpWidget(const SizedBox.shrink());
    await sync.dispose();
  });

  testWidgets('Change game opens the switch sheet between hands', (
    tester,
  ) async {
    // Phone-sized viewport: the switch sheet is tall, and the default
    // 800x600 test surface leaves it 12px short.
    tester.view.physicalSize = const Size(390, 844);
    tester.view.devicePixelRatio = 1.0;
    addTearDown(tester.view.reset);
    final transport = _Transport()..phase = wire.Phase.PHASE_BETWEEN_HANDS;
    final sync = _sync(transport);
    await _show(tester, sync, _Adapter(), TableSeatCount.four);

    final entry = find.text('Change game');
    expect(entry, findsOneWidget);
    await tester.tap(entry);
    await tester.pumpAndSettle();
    expect(find.text('Switch game'), findsOneWidget);
    expect(find.text('From Hold’em · 4 seats'), findsOneWidget);
    // Only two members are seated, so the four-seat preview is short.
    expect(find.text('Playing Hearts · 2 of 4'), findsOneWidget);
    // Saved scores come from the projection now (#116): known empty,
    // not unavailable.
    expect(
      find.text('Hearts has no saved scores on this table.'),
      findsOneWidget,
    );
    expect(
      find.text('Hearts needs 4 seated players — 2 seats open.'),
      findsOneWidget,
    );

    await tester.pumpWidget(const SizedBox.shrink());
    await sync.dispose();
  });

  testWidgets('open switch preview refreshes when the table changes', (
    tester,
  ) async {
    // Phone-sized viewport: the switch sheet is tall, and the default
    // 800x600 test surface leaves it 12px short.
    tester.view.physicalSize = const Size(390, 844);
    tester.view.devicePixelRatio = 1.0;
    addTearDown(tester.view.reset);
    final transport = _Transport()..phase = wire.Phase.PHASE_BETWEEN_HANDS;
    final sync = _sync(transport);
    // A real six-seat Hold'em layout, not the artificial four-seat
    // widget: the refresh must derive the four-seat capacity from the
    // new game instead of carrying the six seats over.
    await _show(tester, sync, _Adapter(), TableSeatCount.six);

    await tester.tap(find.text('Change game'));
    await tester.pumpAndSettle();
    expect(find.text('Switch game'), findsOneWidget);
    expect(find.text('From Hold’em · 6 seats'), findsOneWidget);
    expect(find.text('Playing Hearts · 2 of 4'), findsOneWidget);

    // A concurrent switch to Hearts seats a third member: the open
    // preview follows the new snapshot instead of the stale one. The
    // version bump is what makes the sync re-fetch the session.
    transport.game = wire.Game.GAME_HEARTS;
    transport.version = Int64(1);
    transport.members = [
      MemberView(memberId: 'viewer', displayName: 'Jordan', seatNumber: 1),
      MemberView(memberId: 'other', displayName: 'Taylor', seatNumber: 2),
      MemberView(memberId: 'casey', displayName: 'Casey', seatNumber: 3),
    ];
    await sync.refresh();
    await tester.pumpAndSettle();

    expect(find.text('Switch game'), findsOneWidget);
    // Hearts seats four: the preview must not still claim six seats
    // from the Hold'em table it switched away from.
    expect(find.text('From Hearts · 4 seats'), findsOneWidget);
    // Hearts is now the game in play, so it leaves the choices and the
    // sheet falls back to the first available target, Hold'em.
    expect(find.widgetWithText(ChoiceChip, 'Hearts'), findsNothing);
    expect(find.text('Playing Hold’em · 3 of 6'), findsOneWidget);
    expect(find.text('Seat 3 · Casey · 0 chips'), findsOneWidget);

    await tester.pumpWidget(const SizedBox.shrink());
    await sync.dispose();
  });

  testWidgets('Change game opens the browse-only sheet during a hand', (
    tester,
  ) async {
    // Phone-sized viewport: the switch sheet is tall, and the default
    // 800x600 test surface leaves it 12px short.
    tester.view.physicalSize = const Size(390, 844);
    tester.view.devicePixelRatio = 1.0;
    addTearDown(tester.view.reset);
    final transport = _Transport()..phase = wire.Phase.PHASE_PLAYING;
    final sync = _sync(transport);
    await _show(tester, sync, _Adapter(), TableSeatCount.four);

    await tester.tap(find.text('Change game'));
    await tester.pumpAndSettle();
    expect(find.text('Switch game'), findsOneWidget);
    expect(
      find.text('Available when the hand ends — browse the games for now.'),
      findsOneWidget,
    );

    await tester.pumpWidget(const SizedBox.shrink());
    await sync.dispose();
  });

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

  testWidgets('away member shows the Away seat tag', (tester) async {
    // #75: MemberView.away projects to SeatStatus.away (dotted ring +
    // "Away" tag) when the seat has no hand state of its own.
    final transport = _Transport()
      ..members = [
        MemberView(memberId: 'viewer', displayName: 'Jordan', seatNumber: 1),
        MemberView(
          memberId: 'other',
          displayName: 'Taylor',
          seatNumber: 2,
          away: true,
        ),
      ];
    final sync = _sync(transport);
    await _show(tester, sync, _Adapter(), TableSeatCount.four);
    expect(find.text('Away'), findsOneWidget);
    await tester.pumpWidget(const SizedBox.shrink());
    await sync.dispose();
  });

  testWidgets('computer seats are marked in game and named to act', (
    tester,
  ) async {
    // #1564: computer seats hold no member, so the in-game table
    // marks them with a Computer chip instead of the empty-seat dot,
    // and a computer actor (a reserved id no member matches) reads
    // "Computer is to act". The chip has no member details to open.
    final transport = _Transport()
      ..actor = 'reserved-computer-id'
      ..actingSeatNumber = 3
      ..computerSeats = [2, 3]
      ..members = [
        MemberView(memberId: 'viewer', displayName: 'Jordan', seatNumber: 1),
      ];
    final sync = _sync(transport);
    final handle = tester.ensureSemantics();
    try {
      await _show(tester, sync, _Adapter(), TableSeatCount.four);
      expect(find.text('Computer is to act'), findsOneWidget);
      expect(find.text('Computer'), findsNWidgets(2));
      expect(find.text('PC'), findsNWidgets(2));
      expect(
        find.bySemanticsLabel('Computer, seat 2, computer player'),
        findsOneWidget,
      );
      // The acting computer (seat 3) carries the to-act status/ring;
      // the other computer chip does not (#1564).
      expect(
        find.bySemanticsLabel('Computer, to act, seat 3, computer player'),
        findsOneWidget,
      );
      final actingChip = tester.widget<DekkiSeat>(
        find.byKey(const ValueKey('table-seat-3')),
      );
      expect(actingChip.status, SeatStatus.toAct);
      final waitingChip = tester.widget<DekkiSeat>(
        find.byKey(const ValueKey('table-seat-2')),
      );
      expect(waitingChip.status, SeatStatus.normal);
      // Seat 4 has neither a member nor a computer: still empty.
      expect(find.bySemanticsLabel('Seat 4, empty'), findsOneWidget);
      await tester.tap(find.byKey(const ValueKey('table-seat-2')));
      await tester.pumpAndSettle();
      expect(find.text('Score'), findsNothing);
      expect(tester.takeException(), isNull);
    } finally {
      handle.dispose();
    }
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
  TableSeatCount capacity, {
  TablePeekMode peekMode = TablePeekMode.nearby,
}) async {
  tester.binding.handleAppLifecycleStateChanged(AppLifecycleState.resumed);
  await tester.pumpWidget(
    MaterialApp(
      theme: DekkiTheme.light(),
      home: TableScreen(
        sync: sync,
        seatCount: capacity,
        adapter: adapter,
        peekMode: peekMode,
      ),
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
  ) => [DekkiActionSpec(label: 'Play', onPressed: () => plays++)];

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
  var authority = wire.Authority.AUTHORITY_UNSPECIFIED;
  var ownCards = <wire.Card>[];
  var snapshots = 0;
  var events = <EventView>[];
  var waitingForHost = false;
  var phase = wire.Phase.PHASE_UNSPECIFIED;
  var game = wire.Game.GAME_TEXAS_HOLD_EM;
  var members = <MemberView>[
    MemberView(memberId: 'viewer', displayName: 'Jordan', seatNumber: 1),
    MemberView(memberId: 'other', displayName: 'Taylor', seatNumber: 2),
  ];
  var computerSeats = <int>[];
  int? actingSeatNumber;
  // The version `readHead` reports: bump it to simulate the server
  // publishing a new snapshot, which makes the sync re-fetch it.
  var version = Int64.ZERO;
  Int64? deadline;

  @override
  Future<SessionView> getSession(String sessionId, String? token) async {
    snapshots++;
    return SessionView(
      sessionId: sessionId,
      title: 'Scripted table',
      viewerMemberId: 'viewer',
      authority: authority,
      phase: phase,
      selectedRules: GameRules(game: game),
      activeHand: HandView(
        actingMemberId: actor,
        actingSeatNumber: actingSeatNumber,
        ownCards: ownCards,
        turnDeadlineUnixMs: deadline,
      ),
      members: members,
      computerSeats: computerSeats,
    );
  }

  @override
  Future<ReadEventsResponse> readEvents(
    ReadEventsRequest request,
    String? token,
  ) async {
    if (waitingForHost) throw TableReadFailure.hostUnavailable;
    return ReadEventsResponse(events: events);
  }

  @override
  Future<({Int64 cursor, Int64 version})> readHead(
    String sessionId,
    String? token,
  ) async => (cursor: Int64.ZERO, version: version);
}
