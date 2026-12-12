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
import 'package:dekki/features/account/post_hand_prompt_scope.dart';
import 'package:dekki/features/account/post_hand_sign_in_banner.dart';
import 'package:dekki/features/lobby/lobby_screen.dart';
import 'package:dekki/features/settings/settings.dart';
import 'package:dekki/features/table/live_game_views.dart';
import 'package:dekki/features/table/live_table.dart';
import 'package:dekki/features/table/table_screen.dart';
import 'package:fixnum/fixnum.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:protobuf/protobuf.dart';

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

  testWidgets('LiveTablePage forwards chipLedgerSource to LobbyScreen', (
    tester,
  ) async {
    const table = LiveTableHandle(
      sessionId: 'chip-ledger-session',
      title: 'Friday Hold’em',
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
    String? requestedSession;
    await tester.pumpWidget(
      MaterialApp(
        theme: DekkiTheme.light(),
        home: LiveTablePage(
          table: table,
          sync: sync,
          commands: commands,
          chipLedgerSource: (sessionId) async {
            requestedSession = sessionId;
            return [
              ChipEntry(
                entryId: 'e-1',
                sessionId: sessionId,
                memberId: 'you',
                delta: Int64(500),
                reason: 'Buy-in top up',
              ),
            ];
          },
        ),
      ),
    );
    await tester.pumpAndSettle();

    final lobby = tester.widget<LobbyScreen>(find.byType(LobbyScreen));
    expect(lobby.chipLedgerSource, isNotNull);
    final entries = await lobby.chipLedgerSource!(table.sessionId);
    expect(requestedSession, table.sessionId);
    expect(entries.single.reason, 'Buy-in top up');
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

  // #116 remainder: the live confirm glue from #620 had no automated
  // test. The leader browses the switch sheet during a Hearts hand;
  // when the hand ends the open preview becomes confirmable, and
  // confirming must submit selectGame for the preview target with the
  // preview seat count — Hold'em from a four-seat table previews six
  // seats, not the ten-seat lobby default.
  testWidgets('leader confirms a switch from the live table (#116)', (
    tester,
  ) async {
    final transport = _SwitchTableTransport();
    await _openSwitchSheetAtHandEnd(tester, transport);

    await tester.tap(find.text('Switch to Hold’em'));
    await tester.pumpAndSettle();

    expect(transport.submitted, hasLength(1));
    final select = transport.submitted.single;
    expect(select.whichCommand(), ApplyCommandRequest_Command.selectGame);
    expect(select.selectGame.game, wire.Game.GAME_TEXAS_HOLD_EM);
    expect(select.selectGame.holdEm.maxSeats, 6);
    // The committed switch returns everyone to the lobby.
    expect(find.byType(LobbyScreen), findsOneWidget);
    expect(find.byType(TableScreen), findsNothing);
  });

  testWidgets('a failed live switch confirmation shows a snackbar (#116)', (
    tester,
  ) async {
    final transport = _SwitchTableTransport()..failSwitch = true;
    await _openSwitchSheetAtHandEnd(tester, transport);

    await tester.tap(find.text('Switch to Hold’em'));
    await tester.pumpAndSettle();

    expect(transport.submitted, hasLength(1));
    expect(find.text('Couldn’t switch games. Try again.'), findsOneWidget);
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

  group('post-hand sign-in prompt (#88)', () {
    // Pumps the live page in the lobby with [offer] publishing the
    // prompt builder (or null, as for a signed-in player), and
    // returns the command/read pair that drives hand transitions.
    Future<({TableCommandSync commands, TableReadSync sync})> openTable(
      WidgetTester tester,
      ValueNotifier<PostHandPromptBuilder?> offer,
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
      await tester.pumpWidget(
        MaterialApp(
          theme: DekkiTheme.light(),
          builder: (context, child) => ValueListenableBuilder(
            valueListenable: offer,
            builder: (context, builder, _) =>
                PostHandSignInScope(promptBuilder: builder, child: child!),
          ),
          home: LiveTablePage(table: table, sync: sync, commands: commands),
        ),
      );
      await tester.pumpAndSettle();
      return (commands: commands, sync: sync);
    }

    Future<void> playHand(
      WidgetTester tester,
      ({TableCommandSync commands, TableReadSync sync}) table,
    ) async {
      await table.commands.submit(
        ApplyCommandRequest(
          selectGame: GameRules(
            game: wire.Game.GAME_HEARTS,
            hearts: HeartsRules(targetScore: 100),
          ),
        ),
      );
      await table.sync.refresh();
      await table.commands.submit(
        ApplyCommandRequest(
          setSeat: SeatChange(memberId: 'you', seatNumber: 1),
        ),
      );
      await table.sync.refresh();
      await table.commands.submit(
        ApplyCommandRequest(setReady: SetReady(ready: true)),
      );
      await table.sync.refresh();
      await table.commands.submit(ApplyCommandRequest(startHand: wire.Empty()));
      await table.sync.refresh();
      await tester.pumpAndSettle();
      expect(find.byType(TableScreen), findsOneWidget);
    }

    Future<void> endHand(
      WidgetTester tester,
      ({TableCommandSync commands, TableReadSync sync}) table,
    ) async {
      await table.commands.submit(ApplyCommandRequest(endHand: wire.Empty()));
      await table.sync.refresh();
      await tester.pumpAndSettle();
      expect(find.byType(LobbyScreen), findsOneWidget);
    }

    testWidgets(
      'offered after a hand ends, dismiss hides it, next hand re-offers',
      (tester) async {
        var signIns = 0;
        final offer = ValueNotifier<PostHandPromptBuilder?>(
          (context, onDismiss) => PostHandSignInPrompt(
            onSignIn: () => signIns++,
            onDismiss: onDismiss,
          ),
        );
        addTearDown(offer.dispose);
        final table = await openTable(tester, offer);

        // Between hands before any hand: no prompt.
        expect(find.byType(PostHandSignInPrompt), findsNothing);

        await playHand(tester, table);
        expect(find.byType(PostHandSignInPrompt), findsNothing);

        await endHand(tester, table);
        expect(find.byType(PostHandSignInPrompt), findsOneWidget);
        expect(
          find.text('Save your tables and history across devices.'),
          findsOneWidget,
        );

        // Sign in is wired and leaves the player at this table.
        await tester.tap(
          find.descendant(
            of: find.byType(PostHandSignInPrompt),
            matching: find.text('Sign in'),
          ),
        );
        await tester.pumpAndSettle();
        expect(signIns, 1);
        expect(find.byType(LobbyScreen), findsOneWidget);

        await tester.tap(find.byTooltip('Dismiss'));
        await tester.pumpAndSettle();
        expect(find.byType(PostHandSignInPrompt), findsNothing);

        // Dismissal is per hand: the next hand ending offers again.
        await playHand(tester, table);
        await endHand(tester, table);
        expect(find.byType(PostHandSignInPrompt), findsOneWidget);
      },
    );

    testWidgets('not offered without a builder, withdrawn on sign-in', (
      tester,
    ) async {
      final offer = ValueNotifier<PostHandPromptBuilder?>(null);
      addTearDown(offer.dispose);
      final table = await openTable(tester, offer);

      await playHand(tester, table);
      await endHand(tester, table);
      expect(find.byType(PostHandSignInPrompt), findsNothing);

      // The offer arriving (guest with a configured provider)
      // shows the still-pending prompt...
      offer.value = (context, onDismiss) =>
          PostHandSignInPrompt(onSignIn: () {}, onDismiss: onDismiss);
      await tester.pumpAndSettle();
      expect(find.byType(PostHandSignInPrompt), findsOneWidget);

      // ...and signing in withdraws it from the open table.
      offer.value = null;
      await tester.pumpAndSettle();
      expect(find.byType(PostHandSignInPrompt), findsNothing);
      expect(find.byType(LobbyScreen), findsOneWidget);
    });
  });

  group('hold to peek follows the saved setting (#775)', () {
    test('maps each setting to the table peek mode', () {
      expect(
        tablePeekMode(HoldToPeek.never, isNearby: true),
        TablePeekMode.never,
      );
      expect(
        tablePeekMode(HoldToPeek.never, isNearby: false),
        TablePeekMode.never,
      );
      expect(
        tablePeekMode(HoldToPeek.always, isNearby: false),
        TablePeekMode.always,
      );
      expect(
        tablePeekMode(HoldToPeek.always, isNearby: true),
        TablePeekMode.always,
      );
      // The default keeps today's behaviour: always on a table marked
      // Nearby, else by the table's authority.
      expect(
        tablePeekMode(HoldToPeek.nearby, isNearby: true),
        TablePeekMode.always,
      );
      expect(
        tablePeekMode(HoldToPeek.nearby, isNearby: false),
        TablePeekMode.nearby,
      );
    });

    testWidgets('an open table follows a change to the setting', (
      tester,
    ) async {
      const table = LiveTableHandle(
        sessionId: 'friday-cards',
        title: 'Friday cards',
        displayName: 'Alice',
        isHost: true,
        isNearby: true,
      );
      final transport = _SwitchTableTransport();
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
      final setting = ValueNotifier(HoldToPeek.nearby);
      addTearDown(setting.dispose);
      await tester.pumpWidget(
        MaterialApp(
          theme: DekkiTheme.light(),
          builder: (context, child) => ValueListenableBuilder(
            valueListenable: setting,
            builder: (context, value, _) =>
                HoldToPeekScope(holdToPeek: value, child: child!),
          ),
          home: LiveTablePage(table: table, sync: sync, commands: commands),
        ),
      );
      await tester.pumpAndSettle();
      TablePeekMode peekMode() =>
          tester.widget<TableScreen>(find.byType(TableScreen)).peekMode;

      // Default at a Nearby table: face down until held.
      expect(peekMode(), TablePeekMode.always);
      expect(
        find.bySemanticsLabel('Your hand. Press and hold to peek'),
        findsOneWidget,
      );

      setting.value = HoldToPeek.never;
      await tester.pumpAndSettle();
      expect(peekMode(), TablePeekMode.never);
      expect(
        find.bySemanticsLabel('Your hand. Press and hold to peek'),
        findsNothing,
      );

      setting.value = HoldToPeek.always;
      await tester.pumpAndSettle();
      expect(peekMode(), TablePeekMode.always);
    });

    testWidgets('without a scope the table keeps the default', (tester) async {
      const table = LiveTableHandle(
        sessionId: 'friday-cards',
        title: 'Friday cards',
        displayName: 'Alice',
        isHost: true,
      );
      final transport = _SwitchTableTransport();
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
      expect(
        tester.widget<TableScreen>(find.byType(TableScreen)).peekMode,
        TablePeekMode.nearby,
      );
    });
  });
}

/// Pumps the live page on a four-seat Hearts table where Alice leads,
/// opens the switch sheet during the hand (browse-only), then ends the
/// hand so the open preview refreshes to the confirmable between-hands
/// state with Hold'em as the preview target.
Future<void> _openSwitchSheetAtHandEnd(
  WidgetTester tester,
  _SwitchTableTransport transport,
) async {
  // Phone-sized viewport: the switch sheet is tall, and the default
  // 800x600 test surface leaves it short.
  tester.view.physicalSize = const Size(390, 844);
  tester.view.devicePixelRatio = 1.0;
  addTearDown(tester.view.reset);
  const table = LiveTableHandle(
    sessionId: 'friday-cards',
    title: 'Friday cards',
    displayName: 'Alice',
    isHost: true,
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
  expect(find.byType(TableScreen), findsOneWidget);
  // The lobby-to-table swap must leave the sync connected, not
  // reconnecting with actions paused (#116).
  expect(find.text('Reconnecting… actions paused'), findsNothing);

  await tester.tap(find.text('Change game'));
  await tester.pumpAndSettle();
  expect(find.text('Switch game'), findsOneWidget);
  expect(find.text('From Hearts · 4 seats'), findsOneWidget);
  // Hold'em is the first available target; from this four-seat table
  // the preview seats six.
  expect(find.text('Playing Hold’em · 4 of 6'), findsOneWidget);
  expect(
    find.text('Available when the hand ends — browse the games for now.'),
    findsOneWidget,
  );

  // The hand ends: the live page swaps the table for the lobby under
  // the open sheet, and the preview refreshes to between hands.
  transport.endHand();
  await sync.refresh();
  await tester.pumpAndSettle();
  // The table-to-lobby swap likewise keeps the sync connected, so the
  // confirm below can actually submit (#116).
  expect(find.text('Reconnecting… actions paused'), findsNothing);

  final confirm = find.text('Switch to Hold’em');
  await tester.scrollUntilVisible(
    confirm,
    100,
    scrollable: find.byType(Scrollable).last,
  );
  await tester.pumpAndSettle();
  expect(confirm, findsOneWidget);
}

/// A four-seat Hearts table Alice leads, recording submitted commands.
/// [endHand] moves it between hands; a submitted `selectGame` commits
/// (or is rejected when [failSwitch] is set).
final class _SwitchTableTransport
    implements TableReadTransport, TableCommandTransport {
  var failSwitch = false;
  final submitted = <ApplyCommandRequest>[];

  SessionView _session = SessionView(
    sessionId: 'friday-cards',
    title: 'Friday cards',
    stateVersion: Int64(4),
    eventCursor: Int64(4),
    authorityEpoch: Int64.ONE,
    authority: wire.Authority.AUTHORITY_CLOUD,
    phase: wire.Phase.PHASE_PLAYING,
    ownerMemberId: 'alice',
    leaderMemberId: 'alice',
    viewerMemberId: 'alice',
    members: [
      MemberView(
        memberId: 'alice',
        displayName: 'Alice',
        seatNumber: 1,
        stack: Int64(1000),
        ready: true,
      ),
      MemberView(
        memberId: 'bob',
        displayName: 'Bob',
        seatNumber: 2,
        stack: Int64(1000),
        ready: true,
      ),
      MemberView(
        memberId: 'carol',
        displayName: 'Carol',
        seatNumber: 3,
        stack: Int64(1000),
        ready: true,
      ),
      MemberView(
        memberId: 'dan',
        displayName: 'Dan',
        seatNumber: 4,
        stack: Int64(1000),
        ready: true,
      ),
    ],
    selectedRules: GameRules(
      game: wire.Game.GAME_HEARTS,
      hearts: HeartsRules(targetScore: 100),
    ),
    activeHand: HandView(
      handId: 'h-1',
      stage: 'passing',
      actingMemberId: 'alice',
      ownCards: [
        wire.Card(rank: wire.Rank.RANK_ACE, suit: wire.Suit.SUIT_SPADES),
        wire.Card(rank: wire.Rank.RANK_KING, suit: wire.Suit.SUIT_SPADES),
      ],
    ),
    defaultStack: Int64(1000),
  );

  void endHand() {
    _session = _session.deepCopy()
      ..phase = wire.Phase.PHASE_BETWEEN_HANDS
      ..clearActiveHand()
      ..stateVersion = _session.stateVersion + Int64.ONE
      ..eventCursor = _session.eventCursor + Int64.ONE;
  }

  @override
  Future<SessionView> getSession(String sessionId, String? token) async =>
      _session.deepCopy();

  @override
  Future<ReadEventsResponse> readEvents(
    ReadEventsRequest request,
    String? token,
  ) async => ReadEventsResponse(headView: _session.deepCopy());

  @override
  Future<({Int64 cursor, Int64 version})> readHead(
    String sessionId,
    String? token,
  ) async => (cursor: _session.eventCursor, version: _session.stateVersion);

  @override
  Future<ApplyCommandResponse> applyCommand(
    List<int> payload,
    String? token,
  ) async {
    final request = ApplyCommandRequest.fromBuffer(payload);
    submitted.add(request);
    if (failSwitch) throw TableCommandFailure.rejected;
    _session = _session.deepCopy()
      ..selectedRules = request.selectGame
      ..phase = wire.Phase.PHASE_BETWEEN_HANDS
      ..clearActiveHand()
      ..stateVersion = _session.stateVersion + Int64.ONE
      ..eventCursor = _session.eventCursor + Int64.ONE;
    return ApplyCommandResponse(
      committedStateVersion: _session.stateVersion,
      committedEventCursor: _session.eventCursor,
      session: _session.deepCopy(),
    );
  }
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
