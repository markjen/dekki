import 'package:dekki/api/gen/dekki/card/v1/commands.pb.dart';
import 'package:dekki/api/gen/dekki/card/v1/common.pb.dart' as wire;
import 'package:dekki/api/gen/dekki/card/v1/euchre.pb.dart';
import 'package:dekki/api/gen/dekki/card/v1/hearts.pb.dart';
import 'package:dekki/api/gen/dekki/card/v1/history.pb.dart';
import 'package:dekki/api/gen/dekki/card/v1/holdem.pb.dart';
import 'package:dekki/api/gen/dekki/card/v1/table.pb.dart';
import 'package:dekki/api/table_command_sync.dart';
import 'package:dekki/api/table_read_sync.dart';
import 'package:dekki/app.dart';
import 'package:dekki/app_config.dart';
import 'package:dekki/core/core.dart';
import 'package:dekki/features/lobby/lobby_screen.dart';
import 'package:dekki/features/table/live_game_views.dart';
import 'package:dekki/features/table/live_table.dart';
import 'package:dekki/features/table/table_screen.dart';
import 'package:fixnum/fixnum.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

void main() {
  const narrow = Size(390, 844);

  Future<void> openDevApp(WidgetTester tester) async {
    tester.view.devicePixelRatio = 1;
    tester.view.physicalSize = narrow;
    addTearDown(tester.view.resetPhysicalSize);
    addTearDown(tester.view.resetDevicePixelRatio);
    await tester.pumpWidget(
      DekkiApp(config: AppConfig.forFlavor(AppFlavor.dev)),
    );
    await tester.pumpAndSettle();
  }

  testWidgets('create lands in the lobby as host, Table tab keeps it', (
    tester,
  ) async {
    await openDevApp(tester);

    await tester.tap(find.text('Create table'));
    await tester.pumpAndSettle();
    await tester.enterText(find.byType(TextField).first, 'Game night');
    await tester.enterText(find.byType(TextField).last, 'Alice');
    await tester.tap(find.widgetWithText(FilledButton, 'Create table'));
    await tester.pumpAndSettle();

    // The lobby, not the old share-invite dead end: share/copy live
    // here, the host can pick a game, and Alice is a member.
    expect(find.byType(LobbyScreen), findsOneWidget);
    expect(find.text('Game night'), findsOneWidget);
    expect(find.text('Share invite'), findsOneWidget);
    expect(find.text('Copy code'), findsOneWidget);
    expect(find.text('Choose game'), findsOneWidget);
    expect(find.textContaining('Alice (you)'), findsWidgets);

    await tester.pageBack();
    await tester.pumpAndSettle();
    await tester.tap(find.text('Table'));
    await tester.pumpAndSettle();

    // The Table tab shows the active table's lobby.
    expect(find.byType(LobbyScreen), findsOneWidget);
    expect(find.text('No active table'), findsNothing);
  });

  testWidgets(
    'Table tab stays live after switching away and back (#601 review)',
    (tester) async {
      await openDevApp(tester);

      await tester.tap(find.text('Create table'));
      await tester.pumpAndSettle();
      await tester.enterText(find.byType(TextField).first, 'Game night');
      await tester.enterText(find.byType(TextField).last, 'Alice');
      await tester.tap(find.widgetWithText(FilledButton, 'Create table'));
      await tester.pumpAndSettle();
      expect(find.byType(LobbyScreen), findsOneWidget);

      await tester.pageBack();
      await tester.pumpAndSettle();

      Finder navLabel(String label) => find.descendant(
        of: find.byType(NavigationBar),
        matching: find.text(label),
      );

      // First Table-tab visit: the active table's lobby, live.
      await tester.tap(navLabel('Table'));
      await tester.pumpAndSettle();
      expect(find.byType(LobbyScreen), findsOneWidget);
      expect(find.textContaining('Alice (you)'), findsWidgets);
      expect(find.text('Reconnecting… actions paused'), findsNothing);

      // Leaving the tab unmounts the page and disposes its read sync;
      // returning must build a fresh page/sync, not remount the cached
      // page on the disposed sync (permanent reconnecting banner).
      await tester.tap(navLabel('Home'));
      await tester.pumpAndSettle();
      expect(find.byType(LobbyScreen), findsNothing);

      await tester.tap(navLabel('Table'));
      await tester.pumpAndSettle();
      expect(find.byType(LobbyScreen), findsOneWidget);
      expect(find.text('Game night'), findsOneWidget);
      expect(find.textContaining('Alice (you)'), findsWidgets);
      expect(find.text('Choose game'), findsOneWidget);
      expect(find.text('Reconnecting… actions paused'), findsNothing);
      expect(find.text('No active table'), findsNothing);
    },
  );

  testWidgets('join lands in the same lobby instead of a placeholder', (
    tester,
  ) async {
    await openDevApp(tester);

    await tester.tap(find.text('Join table'));
    await tester.pumpAndSettle();
    await tester.enterText(find.byType(TextField), 'k7qx 4mnd');
    await tester.tap(find.text('Preview invite'));
    await tester.pumpAndSettle();
    await tester.enterText(find.byType(TextField), 'Bob');
    await tester.tap(find.widgetWithText(FilledButton, 'Join table'));
    await tester.pumpAndSettle();

    expect(find.byType(LobbyScreen), findsOneWidget);
    expect(find.textContaining('Priya'), findsWidgets);
    expect(find.textContaining('Bob (you)'), findsWidgets);
    expect(find.textContaining('isn’t ready yet'), findsNothing);
    // A guest readies up; only the leader starts.
    expect(find.text('Ready'), findsWidgets);
    expect(find.text('Start hand'), findsNothing);
  });

  testWidgets('starting a hand swaps the lobby for the table', (tester) async {
    const table = LiveTableHandle(
      sessionId: 'friday-cards',
      title: 'Friday cards',
      inviteCode: 'K7QX-4MND',
      displayName: 'Alice',
      isHost: true,
    );
    final transport = FakeLiveTableTransport(table);
    final sync = TableReadSync(
      sessionId: table.sessionId,
      transport: transport,
      tokens: _Tokens(),
    );
    final commands = TableCommandSync(
      reads: sync,
      transport: transport,
      tokens: _Tokens(),
    );
    await tester.pumpWidget(
      MaterialApp(
        theme: DekkiTheme.light(),
        home: LiveTablePage(table: table, sync: sync, commands: commands),
      ),
    );
    await tester.pumpAndSettle();
    expect(find.byType(LobbyScreen), findsOneWidget);

    await commands.submit(
      ApplyCommandRequest(
        selectGame: GameRules(
          game: wire.Game.GAME_HEARTS,
          hearts: HeartsRules(targetScore: 100),
        ),
      ),
    );
    await sync.refresh();
    await commands.submit(
      ApplyCommandRequest(setSeat: SeatChange(memberId: 'you', seatNumber: 1)),
    );
    await sync.refresh();
    await commands.submit(ApplyCommandRequest(setReady: SetReady(ready: true)));
    await sync.refresh();
    await commands.submit(ApplyCommandRequest(startHand: wire.Empty()));
    await sync.refresh();
    await tester.pumpAndSettle();

    expect(find.byType(TableScreen), findsOneWidget);
    expect(find.byType(LobbyScreen), findsNothing);
  });

  testWidgets('live page forwards the block handler to lobby and table (#71)', (
    tester,
  ) async {
    const table = LiveTableHandle(
      sessionId: 'friday-cards',
      title: 'Friday cards',
      inviteCode: 'K7QX-4MND',
      displayName: 'Alice',
      isHost: true,
    );
    final transport = FakeLiveTableTransport(table);
    final sync = TableReadSync(
      sessionId: table.sessionId,
      transport: transport,
      tokens: _Tokens(),
    );
    final commands = TableCommandSync(
      reads: sync,
      transport: transport,
      tokens: _Tokens(),
    );
    final calls = <({String sessionId, String memberId, bool blocked})>[];
    Future<void> onBlockPlayer({
      required String sessionId,
      required String memberId,
      required bool blocked,
    }) async {
      calls.add((sessionId: sessionId, memberId: memberId, blocked: blocked));
    }

    await tester.pumpWidget(
      MaterialApp(
        theme: DekkiTheme.light(),
        home: LiveTablePage(
          table: table,
          sync: sync,
          commands: commands,
          onBlockPlayer: onBlockPlayer,
        ),
      ),
    );
    await tester.pumpAndSettle();

    // Between hands the lobby member sheet is the block entry, so the
    // lobby must receive the exact handler the live page was given.
    final lobby = tester.widget<LobbyScreen>(find.byType(LobbyScreen));
    expect(lobby.onBlockPlayer, same(onBlockPlayer));

    await commands.submit(
      ApplyCommandRequest(
        selectGame: GameRules(
          game: wire.Game.GAME_HEARTS,
          hearts: HeartsRules(targetScore: 100),
        ),
      ),
    );
    await sync.refresh();
    await commands.submit(
      ApplyCommandRequest(setSeat: SeatChange(memberId: 'you', seatNumber: 1)),
    );
    await sync.refresh();
    await commands.submit(ApplyCommandRequest(setReady: SetReady(ready: true)));
    await sync.refresh();
    await commands.submit(ApplyCommandRequest(startHand: wire.Empty()));
    await sync.refresh();
    await tester.pumpAndSettle();

    // The sheet entry renders only with a handler, so the table must
    // receive the exact handler the live page was given.
    final screen = tester.widget<TableScreen>(find.byType(TableScreen));
    expect(screen.onBlockPlayer, same(onBlockPlayer));
    await screen.onBlockPlayer!(
      sessionId: table.sessionId,
      memberId: 'priya',
      blocked: true,
    );
    expect(calls, [
      (sessionId: 'friday-cards', memberId: 'priya', blocked: true),
    ]);
  });

  group('live game views', () {
    SessionView sessionWith(HandView hand, wire.Game game) {
      return SessionView(
        sessionId: 's-1',
        title: 'Friday cards',
        phase: wire.Phase.PHASE_PLAYING,
        ownerMemberId: 'alice',
        viewerMemberId: 'alice',
        members: [
          MemberView(memberId: 'alice', displayName: 'Alice', seatNumber: 1),
          MemberView(memberId: 'bob', displayName: 'Bob', seatNumber: 2),
          MemberView(memberId: 'carol', displayName: 'Carol', seatNumber: 3),
          MemberView(memberId: 'dan', displayName: 'Dan', seatNumber: 4),
        ],
        selectedRules: GameRules(game: game),
        activeHand: hand,
      );
    }

    final aceSpades = wire.Card(
      rank: wire.Rank.RANK_ACE,
      suit: wire.Suit.SUIT_SPADES,
    );
    final twoClubs = wire.Card(
      rank: wire.Rank.RANK_TWO,
      suit: wire.Suit.SUIT_CLUBS,
    );

    test('hearts view carries phase, trick and legal cards', () {
      final view = liveHeartsView(
        sessionWith(
          HandView(
            handId: 'h-1',
            stage: 'playing',
            actingMemberId: 'alice',
            ownCards: [twoClubs, aceSpades],
            currentPlay: [
              wire.PlayedCards(memberId: 'bob', cards: [aceSpades]),
            ],
            legalActions: [
              LegalAction(
                playCards: wire.CardSelection(
                  eligibleCards: [aceSpades],
                  minCards: 1,
                  maxCards: 1,
                ),
              ),
            ],
          ),
          wire.Game.GAME_HEARTS,
        ),
      )!;

      expect(view.phase, HeartsPhase.HEARTS_PHASE_PLAYING);
      expect(view.turnSeat, 1);
      expect(view.trick.single.seat, 2);
      expect(view.cardLegality.map((legality) => legality.legal), [
        false,
        true,
      ]);
    });

    test('holdem view maps legal actions and the current bet', () {
      final view = liveHoldemView(
        sessionWith(
          HandView(
            handId: 'h-1',
            stage: 'flop',
            actingMemberId: 'alice',
            ownCards: [aceSpades, twoClubs],
            streetCommitments: [
              wire.MemberAmount(memberId: 'alice', amount: Int64(10)),
              wire.MemberAmount(memberId: 'bob', amount: Int64(30)),
            ],
            legalActions: [
              LegalAction(call: CallOption(additionalChips: Int64(20))),
              LegalAction(
                wager: WagerOption(
                  minStreetTotal: Int64(60),
                  maxStreetTotal: Int64(1000),
                ),
              ),
              LegalAction(fold: wire.Empty()),
            ],
          ),
          wire.Game.GAME_TEXAS_HOLD_EM,
        ),
      )!;

      expect(view.phase, HoldEmPhase.HOLD_EM_PHASE_FLOP);
      expect(view.currentBet.toInt(), 30);
      expect(view.legalActions.map((action) => action.whichAction()), [
        HoldEmLegalAction_Action.call,
        HoldEmLegalAction_Action.wager,
        HoldEmLegalAction_Action.fold,
      ]);
    });

    test('euchre view offers order-up and pass in round one', () {
      final view = liveEuchreView(
        sessionWith(
          HandView(
            handId: 'h-1',
            stage: 'bid-round-one',
            actingMemberId: 'alice',
            ownCards: [aceSpades],
            board: [twoClubs],
            legalActions: [
              LegalAction(
                chooseTrump: TrumpOptions(
                  eligibleSuits: [wire.Suit.SUIT_CLUBS],
                ),
              ),
              LegalAction(passTurn: wire.Empty()),
            ],
          ),
          wire.Game.GAME_EUCHRE,
        ),
      )!;

      expect(view.phase, EuchrePhase.EUCHRE_PHASE_BID_ROUND_ONE);
      expect(view.upcard, twoClubs);
      expect(view.legalMoves.map((move) => move.command.whichAction()), [
        EuchreCommand_Action.orderUp,
        EuchreCommand_Action.pass,
      ]);
    });

    test('big two view maps the current play owner to a 0-based seat', () {
      final view = liveBigTwoView(
        sessionWith(
          HandView(
            handId: 'h-1',
            stage: 'playing',
            actingMemberId: 'alice',
            ownCards: [aceSpades],
            currentPlay: [
              wire.PlayedCards(memberId: 'bob', cards: [twoClubs]),
            ],
          ),
          wire.Game.GAME_BIG_TWO,
        ),
      )!;

      expect(view.currentOwnerSeat, 1);
      expect(view.turnSeat, 0);
      expect(view.cardsLeft.first, 1);
    });
  });

  testWidgets(
    'rail viewer stays on LobbyScreen and sees public rail hand during play',
    (tester) async {
      const table = LiveTableHandle(
        sessionId: 'rail-watch',
        title: 'Friday Hold’em',
        displayName: 'Devon',
      );
      final transport = _StaticTableTransport(
        SessionView(
          sessionId: table.sessionId,
          title: table.title,
          stateVersion: Int64(4),
          eventCursor: Int64(4),
          phase: wire.Phase.PHASE_PLAYING,
          ownerMemberId: 'alice',
          viewerMemberId: 'devon',
          members: [
            MemberView(memberId: 'alice', displayName: 'Alice', seatNumber: 1),
            MemberView(memberId: 'bob', displayName: 'Bob', seatNumber: 2),
            MemberView(memberId: 'devon', displayName: 'Devon'),
          ],
          selectedRules: GameRules(
            game: wire.Game.GAME_TEXAS_HOLD_EM,
            holdEm: HoldEmRules(
              smallBlind: Int64(10),
              bigBlind: Int64(20),
              startingStack: Int64(1000),
              maxSeats: 6,
            ),
          ),
          activeHand: HandView(
            handId: 'h-7',
            stage: 'flop',
            actingMemberId: 'bob',
            board: [
              wire.Card(rank: wire.Rank.RANK_ACE, suit: wire.Suit.SUIT_SPADES),
              wire.Card(rank: wire.Rank.RANK_KING, suit: wire.Suit.SUIT_HEARTS),
              wire.Card(
                rank: wire.Rank.RANK_TEN,
                suit: wire.Suit.SUIT_DIAMONDS,
              ),
            ],
            pots: [
              Pot(amount: Int64(120)),
              Pot(amount: Int64(40)),
            ],
          ),
        ),
      );
      final sync = TableReadSync(
        sessionId: table.sessionId,
        transport: transport,
        tokens: _Tokens(),
      );
      final commands = TableCommandSync(
        reads: sync,
        transport: transport,
        tokens: _Tokens(),
      );
      await tester.pumpWidget(
        MaterialApp(
          theme: DekkiTheme.light(),
          home: LiveTablePage(table: table, sync: sync, commands: commands),
        ),
      );
      await tester.pumpAndSettle();

      expect(find.byType(LobbyScreen), findsOneWidget);
      expect(find.byType(TableScreen), findsNothing);
      expect(find.text('You’re on the rail'), findsOneWidget);
      expect(find.text('Pot 160'), findsOneWidget);
      expect(find.text('Bob to act'), findsOneWidget);
      expect(find.byType(DekkiPlayingCard), findsNWidgets(3));
    },
  );
}

final class _StaticTableTransport
    implements TableReadTransport, TableCommandTransport {
  _StaticTableTransport(this.session);

  final SessionView session;

  @override
  Future<SessionView> getSession(String sessionId, String? token) async =>
      session;

  @override
  Future<ReadEventsResponse> readEvents(
    ReadEventsRequest request,
    String? token,
  ) async =>
      ReadEventsResponse(nextCursor: session.eventCursor, headView: session);

  @override
  Future<({Int64 cursor, Int64 version})> readHead(
    String sessionId,
    String? token,
  ) async => (cursor: session.eventCursor, version: session.stateVersion);

  @override
  Future<ApplyCommandResponse> applyCommand(List<int> payload, String? token) {
    throw UnimplementedError('read-only rail transport');
  }
}

final class _Tokens implements TableTokenProvider {
  @override
  Future<String?> token({required bool refresh}) async => 'fake';
}
