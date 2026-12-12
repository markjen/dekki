import 'dart:async';

import 'package:dekki/api/gen/dekki/card/v1/common.pb.dart';
import 'package:dekki/api/gen/dekki/card/v1/history.pb.dart';
import 'package:dekki/core/widgets/dekki_action_bar.dart';
import 'package:dekki/core/widgets/playing_card_widget.dart';
import 'package:dekki/features/history/hand_replay_page.dart';
import 'package:dekki/features/history/history_page.dart';
import 'package:dekki/features/history/history_source.dart';
import 'package:dekki/features/history/table_history_page.dart';
import 'package:fixnum/fixnum.dart';
import 'package:flutter_test/flutter_test.dart';
// `Card` is the wire card from common.pb.dart in this file, not the
// material widget.
import 'package:material_ui/material_ui.dart' hide Card;

import '../../core/test_helpers.dart';

void main() {
  setUpAll(loadTestFonts);

  group('HistoryPage', () {
    testWidgets('lists resumable and archived tables', (tester) async {
      await tester.pumpWidget(
        buildDekkiTestApp(child: HistoryPage(source: FakeHistorySource())),
      );
      await tester.pumpAndSettle();

      expect(find.text('Resumable'), findsOneWidget);
      expect(find.text('Friday cards'), findsOneWidget);
      expect(find.text('Sunday Hearts'), findsOneWidget);
      expect(find.text('Archived'), findsOneWidget);
      expect(find.text('Family Big Two'), findsOneWidget);
    });

    testWidgets('lists tables newest activity first in each section', (
      tester,
    ) async {
      // The API returns session-ID order; display order is the
      // client's job (history.proto), so an older table must not sit
      // above a newer one just because its ID sorts first.
      SessionSummary session(String title, Phase phase, int updated) =>
          SessionSummary(
            sessionId: title,
            title: title,
            phase: phase,
            updatedAtUnixMs: Int64(updated),
          );
      await tester.pumpWidget(
        buildDekkiTestApp(
          child: HistoryPage(
            source: FakeHistorySource(
              sessions: [
                session('Older resumable', Phase.PHASE_PLAYING, 1000),
                session('Newer resumable', Phase.PHASE_PLAYING, 3000),
                session('Older archived', Phase.PHASE_ARCHIVED, 2000),
                session('Newer archived', Phase.PHASE_ARCHIVED, 4000),
              ],
            ),
          ),
        ),
      );
      await tester.pumpAndSettle();

      double top(String title) => tester.getTopLeft(find.text(title)).dy;
      expect(top('Newer resumable'), lessThan(top('Older resumable')));
      expect(top('Older resumable'), lessThan(top('Newer archived')));
      expect(top('Newer archived'), lessThan(top('Older archived')));
    });

    testWidgets('loads more tables across pages', (tester) async {
      final sessions = [
        for (var i = 0; i < 25; i++)
          SessionSummary(
            sessionId: 'table-$i',
            title: 'Table $i',
            phase: Phase.PHASE_ARCHIVED,
          ),
      ];
      await tester.pumpWidget(
        buildDekkiTestApp(
          child: HistoryPage(source: FakeHistorySource(sessions: sessions)),
        ),
      );
      await tester.pumpAndSettle();

      await tester.scrollUntilVisible(find.text('Table 19'), 100);
      expect(find.text('Table 19'), findsOneWidget);
      expect(find.text('Table 20'), findsNothing);
      await tester.scrollUntilVisible(find.text('Load more'), 100);
      await tester.tap(find.text('Load more'));
      await tester.pumpAndSettle();
      await tester.scrollUntilVisible(find.text('Table 24'), 100);
      expect(find.text('Table 20'), findsOneWidget);
      expect(find.text('Table 24'), findsOneWidget);
      expect(find.text('Load more'), findsNothing);
    });

    testWidgets('shows an empty state with no tables', (tester) async {
      await tester.pumpWidget(
        buildDekkiTestApp(
          child: HistoryPage(source: FakeHistorySource.empty()),
        ),
      );
      await tester.pumpAndSettle();

      expect(find.textContaining('No tables yet'), findsOneWidget);
    });

    testWidgets('continues through empty table, hand and chip pages', (
      tester,
    ) async {
      final source = _EmptyFirstHistoryPages();
      await tester.pumpWidget(
        buildDekkiTestApp(child: HistoryPage(source: source)),
      );
      await tester.pumpAndSettle();
      final loadMore = find.text('Load more');
      expect(find.textContaining('No tables yet'), findsNothing);
      await tester.tap(loadMore);
      await tester.pumpAndSettle();
      await tester.tap(find.text('Retry'));
      await tester.pumpAndSettle();
      expect(source.tableTokens, ['', 'tables-next', 'tables-next']);

      await tester.tap(find.text('Friday cards'));
      await tester.pumpAndSettle();
      expect(find.text('No hands yet.'), findsNothing);
      await tester.tap(loadMore);
      await tester.pumpAndSettle();
      expect(find.text('Hand 12'), findsOneWidget);

      await tester.tap(find.text('Chips'));
      await tester.pumpAndSettle();
      expect(find.text('Balance'), findsNothing);
      await tester.tap(loadMore);
      await tester.pumpAndSettle();
      expect(find.text('1,150'), findsOneWidget);
      expect(loadMore, findsNothing);
    });

    testWidgets('stops paging when a list repeats its page token', (
      tester,
    ) async {
      // A repeated nextPageToken would refetch the same page on every
      // Load more tap, appending duplicate rows forever. Each list
      // keeps the rows it loaded and drops Load more instead.
      await tester.pumpWidget(
        buildDekkiTestApp(
          child: HistoryPage(source: _RepeatedTokenHistoryPages()),
        ),
      );
      await tester.pumpAndSettle();
      final loadMore = find.text('Load more');
      await tester.tap(loadMore);
      await tester.pumpAndSettle();
      expect(find.text('Family Big Two'), findsOneWidget);
      expect(loadMore, findsNothing);

      await tester.tap(find.text('Friday cards'));
      await tester.pumpAndSettle();
      await tester.tap(loadMore);
      await tester.pumpAndSettle();
      expect(find.text('Hand 10'), findsOneWidget);
      expect(loadMore, findsNothing);

      await tester.tap(find.text('Chips'));
      await tester.pumpAndSettle();
      await tester.scrollUntilVisible(loadMore, 100);
      await tester.tap(loadMore);
      await tester.pumpAndSettle();
      expect(find.text('Pot award · Hand 12'), findsOneWidget);
      expect(loadMore, findsNothing);
    });

    testWidgets('exposes the load error as a live region and retries', (
      tester,
    ) async {
      final semantics = tester.ensureSemantics();
      try {
        final source = _FlakyHistorySource();
        await tester.pumpWidget(
          buildDekkiTestApp(child: HistoryPage(source: source)),
        );
        await tester.pumpAndSettle();

        const message = "Couldn't load your tables.";
        final error = find.bySemanticsLabel(message);
        expect(error, findsOneWidget);
        expect(
          tester.getSemantics(error),
          isSemantics(label: message, isLiveRegion: true),
        );
        final retry = find.widgetWithText(FilledButton, 'Retry');
        expect(
          tester.getSemantics(retry),
          isSemantics(label: 'Retry', isButton: true, hasTapAction: true),
        );
        await tester.tap(retry);
        await tester.pumpAndSettle();
        expect(error, findsNothing);
        expect(find.text('Friday cards'), findsOneWidget);
      } finally {
        semantics.dispose();
      }
    });

    testWidgets('two Retry taps before a rebuild issue one read', (
      tester,
    ) async {
      final source = _PendingRecentTablesRetry();
      await tester.pumpWidget(
        buildDekkiTestApp(child: HistoryPage(source: source)),
      );
      await tester.pumpAndSettle();
      final retry = find.widgetWithText(FilledButton, 'Retry');

      await tester.tap(retry);
      await tester.tap(retry);
      expect(source.reads, 2); // The initial failure and one retry.

      source.retry.complete(await FakeHistorySource().listMySessions());
      await tester.pumpAndSettle();
      expect(find.text('Friday cards'), findsOneWidget);
    });

    testWidgets('explains the unavailable build without offering Retry', (
      tester,
    ) async {
      await tester.pumpWidget(
        buildDekkiTestApp(
          child: const HistoryPage(source: UnavailableHistorySource()),
        ),
      );
      await tester.pumpAndSettle();

      expect(
        find.text('Table history is unavailable in this version of Dekki.'),
        findsOneWidget,
      );
      expect(find.text('Retry'), findsNothing);
    });

    testWidgets('opening a table shows its hands', (tester) async {
      await tester.pumpWidget(
        buildDekkiTestApp(child: HistoryPage(source: FakeHistorySource())),
      );
      await tester.pumpAndSettle();

      await tester.tap(find.text('Friday cards'));
      await tester.pumpAndSettle();

      expect(find.text('Hands'), findsOneWidget);
      expect(find.text('Hand 12'), findsOneWidget);
    });
  });

  group('TableHistoryPage', () {
    Future<void> pumpTable(WidgetTester tester) async {
      final source = FakeHistorySource();
      final sessions = await source.listMySessions();
      await tester.pumpWidget(
        buildDekkiTestApp(
          child: TableHistoryPage(
            source: source,
            session: sessions.sessions.first,
          ),
        ),
      );
      await tester.pumpAndSettle();
    }

    testWidgets('groups hands by game and date', (tester) async {
      await pumpTable(tester);

      expect(find.textContaining("Texas Hold'em · "), findsNWidgets(2));
      expect(find.text('Hand 12'), findsOneWidget);
      expect(find.text('Hand 11'), findsOneWidget);
      expect(find.text('Hand 10'), findsOneWidget);
      expect(find.text('rowan +510'), findsOneWidget);
      expect(find.text('In progress'), findsOneWidget);
    });

    testWidgets('chips show the running balance and reasons', (tester) async {
      await pumpTable(tester);

      await tester.tap(find.text('Chips'));
      await tester.pumpAndSettle();

      expect(find.text('Balance'), findsOneWidget);
      expect(find.text('1,150'), findsOneWidget);
      expect(find.text('Pot award · Hand 12'), findsOneWidget);
      expect(find.text('Pot award · Balance 1,150'), findsOneWidget);
      expect(find.text('top-up to 1,000'), findsOneWidget);
      // The host who made the top-up is named on its row.
      expect(
        find.text('Host adjustment · by priya · Balance 1,000'),
        findsOneWidget,
      );
      expect(find.text('+510'), findsOneWidget);
      expect(find.text('−140'), findsOneWidget);
    });

    testWidgets('tapping a linked chip row opens the replay', (tester) async {
      await pumpTable(tester);

      await tester.tap(find.text('Chips'));
      await tester.pumpAndSettle();
      await tester.tap(find.text('Pot award · Hand 12'));
      await tester.pumpAndSettle();

      expect(find.text('Hand 12'), findsWidgets);
      expect(find.text('Step 0 of 16'), findsOneWidget);
    });

    testWidgets('shows an empty state with no hands', (tester) async {
      final source = FakeHistorySource(
        sessions: [
          SessionSummary(
            sessionId: 'empty-table',
            title: 'Empty table',
            phase: Phase.PHASE_ARCHIVED,
          ),
        ],
        handsBySession: const {},
      );
      await tester.pumpWidget(
        buildDekkiTestApp(
          child: TableHistoryPage(
            source: source,
            session: SessionSummary(
              sessionId: 'empty-table',
              title: 'Empty table',
              phase: Phase.PHASE_ARCHIVED,
            ),
          ),
        ),
      );
      await tester.pumpAndSettle();

      expect(find.text('No hands yet.'), findsOneWidget);
    });

    testWidgets('shows an error state and retries', (tester) async {
      final source = _FlakyHistorySource();
      final sessions = await FakeHistorySource().listMySessions();
      await tester.pumpWidget(
        buildDekkiTestApp(
          child: TableHistoryPage(
            source: source,
            session: sessions.sessions.first,
          ),
        ),
      );
      await tester.pumpAndSettle();

      expect(find.text("Couldn't load this table's history."), findsOneWidget);
      await tester.tap(find.text('Retry'));
      await tester.pumpAndSettle();
      expect(find.text('Hand 12'), findsOneWidget);
    });

    testWidgets('shows an empty state with no chip entries', (tester) async {
      final source = FakeHistorySource(entriesBySession: const {});
      final sessions = await source.listMySessions();
      await tester.pumpWidget(
        buildDekkiTestApp(
          child: TableHistoryPage(
            source: source,
            session: sessions.sessions.first,
          ),
        ),
      );
      await tester.pumpAndSettle();

      await tester.tap(find.text('Chips'));
      await tester.pumpAndSettle();

      expect(find.textContaining('No chip activity yet'), findsOneWidget);
      expect(find.text('Balance'), findsNothing);
      expect(find.text('Load more'), findsNothing);
    });

    testWidgets('shows a chips error state and retries', (tester) async {
      final source = _FlakyChipEntriesSource();
      final sessions = await FakeHistorySource().listMySessions();
      await tester.pumpWidget(
        buildDekkiTestApp(
          child: TableHistoryPage(
            source: source,
            session: sessions.sessions.first,
          ),
        ),
      );
      await tester.pumpAndSettle();
      expect(find.text('Hand 12'), findsOneWidget);

      await tester.tap(find.text('Chips'));
      await tester.pumpAndSettle();

      expect(find.text("Couldn't load this table's history."), findsOneWidget);
      await tester.tap(find.text('Retry'));
      await tester.pumpAndSettle();
      expect(find.text('Balance'), findsOneWidget);
      expect(find.text('1,150'), findsOneWidget);
    });
  });

  group('HandReplayPage', () {
    Future<void> pumpReplay(WidgetTester tester) async {
      final source = FakeHistorySource();
      final hands = await source.listHands(sessionId: 'friday-cards');
      await tester.pumpWidget(
        buildDekkiTestApp(
          child: HandReplayPage(
            source: source,
            sessionId: 'friday-cards',
            handId: 'hand-12',
            hand: hands.hands.first,
          ),
        ),
      );
      await tester.pumpAndSettle();
    }

    testWidgets('leaving during a replay read skips the continuation', (
      tester,
    ) async {
      final source = _PendingReplaySource();
      await tester.pumpWidget(
        buildDekkiTestApp(
          child: HandReplayPage(
            source: source,
            sessionId: 'friday-cards',
            handId: 'hand-12',
          ),
        ),
      );
      expect(source.pageTokens, ['']);

      await tester.pumpWidget(const SizedBox.shrink());
      source.firstPage.complete(GetHandResponse(nextPageToken: 'next'));
      await tester.pump();

      expect(source.pageTokens, ['']);
    });

    testWidgets(
      'rejects a replay page token cycle and retries from the start',
      (tester) async {
        final source = _CyclicReplaySource();
        await tester.pumpWidget(
          buildDekkiTestApp(
            child: HandReplayPage(
              source: source,
              sessionId: 'friday-cards',
              handId: 'hand-12',
            ),
          ),
        );
        await tester.pumpAndSettle();

        expect(source.pageTokens, ['', '6', '12']);
        expect(find.text("Couldn't load this hand's replay."), findsOneWidget);
        expect(find.text('Step 0 of 16'), findsNothing);

        await tester.tap(find.text('Retry'));
        await tester.pumpAndSettle();
        expect(source.pageTokens, ['', '6', '12', '', '6', '12']);
        expect(find.text('Step 0 of 16'), findsOneWidget);
      },
    );

    testWidgets('steps through events with prev/next', (tester) async {
      await pumpReplay(tester);

      expect(find.text('Step 0 of 16'), findsOneWidget);
      expect(find.text('Before the hand'), findsOneWidget);

      await tester.tap(find.widgetWithText(FilledButton, 'Next'));
      await tester.pumpAndSettle();
      expect(find.text('Step 1 of 16'), findsOneWidget);
      expect(find.text('Hand started'), findsOneWidget);

      // Step to the flop (event 8): the board shows three cards.
      for (var i = 0; i < 7; i++) {
        await tester.tap(find.widgetWithText(FilledButton, 'Next'));
        await tester.pump();
      }
      await tester.pumpAndSettle();
      expect(find.text('Step 8 of 16'), findsOneWidget);
      // scrollUntilVisible (not ensureVisible: the tile is not built yet —
      // ListView.builder only builds visible rows — and not the default
      // scrollable: the replay page has two Scrollables, the felt's and
      // the step list's, so the list's own Scrollable is named here).
      await tester.scrollUntilVisible(
        find.text('Board: Ace of clubs, King of diamonds, 5 of hearts'),
        200,
        scrollable: find.descendant(
          of: find.byType(ListView),
          matching: find.byType(Scrollable),
        ),
      );
      expect(
        find.text('Board: Ace of clubs, King of diamonds, 5 of hearts'),
        findsOneWidget,
      );

      await tester.tap(find.widgetWithText(OutlinedButton, 'Previous'));
      await tester.pumpAndSettle();
      expect(find.text('Step 7 of 16'), findsOneWidget);
    });

    testWidgets('shows only the faces the API returned', (tester) async {
      await pumpReplay(tester);

      // Step to the end: every event applied.
      for (var i = 0; i < 16; i++) {
        await tester.tap(find.widgetWithText(FilledButton, 'Next'));
        await tester.pump();
      }
      await tester.pumpAndSettle();
      expect(find.text('Step 16 of 16'), findsOneWidget);
      expect(find.text('Result: rowan +510'), findsOneWidget);

      // Face-up cards: 5 board + 2 own + 4 shown at showdown.
      // Face-down cards: 2 per member dealt other than the viewer
      // (priya, sam). The viewer's own 2 render face-up under
      // "Your cards", not again as backs under "Dealt".
      final cards = tester.widgetList<DekkiPlayingCard>(
        find.byType(DekkiPlayingCard),
      );
      expect(cards.where((card) => !card.faceDown), hasLength(11));
      expect(cards.where((card) => card.faceDown), hasLength(4));

      // The viewer's own cards render face-up; nobody else's faces do.
      expect(find.text('Your cards'), findsOneWidget);
      expect(find.text('Shown at showdown'), findsOneWidget);
    });

    testWidgets('wraps a 13-card hidden deal on a narrow screen', (
      tester,
    ) async {
      tester.view.devicePixelRatio = 1;
      tester.view.physicalSize = const Size(320, 720);
      addTearDown(tester.view.resetPhysicalSize);
      addTearDown(tester.view.resetDevicePixelRatio);

      final source = FakeHistorySource(
        eventsByHand: {
          'hearts-hand-3': [
            EventView(cardsDealt: CardsDealt(memberId: 'priya', count: 13)),
          ],
        },
      );
      await tester.pumpWidget(
        buildDekkiTestApp(
          child: HandReplayPage(
            source: source,
            sessionId: 'sunday-hearts',
            handId: 'hearts-hand-3',
          ),
        ),
      );
      await tester.pumpAndSettle();
      await tester.tap(find.widgetWithText(FilledButton, 'Next'));
      await tester.pumpAndSettle();

      final cards = find.byType(DekkiPlayingCard);
      expect(cards, findsNWidgets(13));
      final dealtCards = tester.widgetList<DekkiPlayingCard>(cards);
      expect(dealtCards.every((card) => card.faceDown), isTrue);
      expect(
        tester.getTopLeft(cards.last).dy,
        greaterThan(tester.getTopLeft(cards.first).dy),
      );
      expect(tester.takeException(), isNull);
    });

    testWidgets('shows played cards on the felt for a trick game', (
      tester,
    ) async {
      tester.view.devicePixelRatio = 1;
      tester.view.physicalSize = const Size(320, 720);
      addTearDown(tester.view.resetPhysicalSize);
      addTearDown(tester.view.resetDevicePixelRatio);

      // A full Hearts hand of plays by one member: the felt must show
      // the faces the API returned (wrapping on a narrow screen), not
      // an empty board — a trick-taking hand has no board.
      final source = FakeHistorySource(
        eventsByHand: {
          'hearts-hand-3': [
            for (final rank in [
              Rank.RANK_TWO,
              Rank.RANK_THREE,
              Rank.RANK_FOUR,
              Rank.RANK_FIVE,
              Rank.RANK_SIX,
              Rank.RANK_SEVEN,
              Rank.RANK_EIGHT,
              Rank.RANK_NINE,
              Rank.RANK_TEN,
              Rank.RANK_JACK,
              Rank.RANK_QUEEN,
              Rank.RANK_KING,
              Rank.RANK_ACE,
            ])
              EventView(
                cardsPlayed: PlayedCards(
                  memberId: 'priya',
                  cards: [Card(rank: rank, suit: Suit.SUIT_HEARTS)],
                ),
              ),
          ],
        },
      );
      await tester.pumpWidget(
        buildDekkiTestApp(
          child: HandReplayPage(
            source: source,
            sessionId: 'sunday-hearts',
            handId: 'hearts-hand-3',
          ),
        ),
      );
      await tester.pumpAndSettle();
      expect(find.text('Played'), findsNothing);

      for (var i = 0; i < 13; i++) {
        await tester.tap(find.widgetWithText(FilledButton, 'Next'));
        await tester.pump();
      }
      await tester.pumpAndSettle();

      expect(find.text('Step 13 of 13'), findsOneWidget);
      expect(find.text('Played'), findsOneWidget);
      expect(find.text('priya'), findsOneWidget);
      expect(find.text('Board'), findsNothing);
      expect(find.text('No board cards yet'), findsNothing);
      final cards = find.byType(DekkiPlayingCard);
      expect(cards, findsNWidgets(13));
      final playedCards = tester.widgetList<DekkiPlayingCard>(cards);
      expect(playedCards.every((card) => !card.faceDown), isTrue);
      expect(
        tester.getTopLeft(cards.last).dy,
        greaterThan(tester.getTopLeft(cards.first).dy),
      );
      expect(tester.takeException(), isNull);
    });

    testWidgets('is read-only: no table actions', (tester) async {
      await pumpReplay(tester);

      expect(find.byType(DekkiActionBar), findsNothing);
      expect(find.text('Play'), findsNothing);
      expect(find.text('Bet'), findsNothing);
      expect(find.text('Raise'), findsNothing);
      expect(find.textContaining('Replay · read-only'), findsOneWidget);
    });

    testWidgets('tapping a step jumps to it', (tester) async {
      await pumpReplay(tester);

      await tester.scrollUntilVisible(
        find.text('Board: Ace of clubs, King of diamonds, 5 of hearts'),
        200,
        scrollable: find.descendant(
          of: find.byType(ListView),
          matching: find.byType(Scrollable),
        ),
      );
      await tester.tap(
        find.text('Board: Ace of clubs, King of diamonds, 5 of hearts'),
      );
      await tester.pumpAndSettle();
      expect(find.text('Step 8 of 16'), findsOneWidget);
    });

    testWidgets('shows an error state and retries', (tester) async {
      final source = _FlakyHistorySource();
      await tester.pumpWidget(
        buildDekkiTestApp(
          child: HandReplayPage(
            source: source,
            sessionId: 'friday-cards',
            handId: 'hand-12',
          ),
        ),
      );
      await tester.pumpAndSettle();

      expect(
        find.textContaining("Couldn't load this hand's replay."),
        findsOneWidget,
      );
      await tester.tap(find.text('Retry'));
      await tester.pumpAndSettle();
      expect(find.text('Step 0 of 16'), findsOneWidget);
    });
  });
}

final class _EmptyFirstHistoryPages implements HistorySource {
  final _fake = FakeHistorySource();
  final tableTokens = <String>[];

  @override
  Future<ListMySessionsResponse> listMySessions({
    String pageToken = '',
    int pageSize = 50,
  }) async {
    tableTokens.add(pageToken);
    if (pageToken.isEmpty) {
      return ListMySessionsResponse(nextPageToken: 'tables-next');
    }
    if (tableTokens.length == 2) throw StateError('Continuation failed');
    return _fake.listMySessions();
  }

  @override
  Future<ListHandsResponse> listHands({
    required String sessionId,
    String pageToken = '',
    int pageSize = 50,
  }) async => pageToken.isEmpty
      ? ListHandsResponse(nextPageToken: 'hands-next')
      : _fake.listHands(sessionId: sessionId);

  @override
  Future<ListChipEntriesResponse> listChipEntries({
    required String sessionId,
    String pageToken = '',
    int pageSize = 50,
  }) async => pageToken.isEmpty
      ? ListChipEntriesResponse(nextPageToken: 'chips-next')
      : _fake.listChipEntries(sessionId: sessionId);

  @override
  Never noSuchMethod(Invocation invocation) => throw UnsupportedError(
    'Unexpected history request: ${invocation.memberName}',
  );
}

final class _CyclicReplaySource implements HistorySource {
  final _fake = FakeHistorySource();
  final pageTokens = <String>[];

  @override
  Future<GetHandResponse> getHand({
    required String sessionId,
    required String handId,
    String pageToken = '',
    int pageSize = 50,
  }) async {
    pageTokens.add(pageToken);
    final response = await _fake.getHand(
      sessionId: sessionId,
      handId: handId,
      pageToken: pageToken,
      pageSize: 6,
    );
    if (pageTokens.length == 3) {
      response.nextPageToken = pageTokens[1];
    }
    return response;
  }

  @override
  Never noSuchMethod(Invocation invocation) => throw UnsupportedError(
    'Unexpected history request: ${invocation.memberName}',
  );
}

final class _PendingRecentTablesRetry implements HistorySource {
  final retry = Completer<ListMySessionsResponse>();
  var reads = 0;

  @override
  Future<ListMySessionsResponse> listMySessions({
    String pageToken = '',
    int pageSize = 50,
  }) {
    reads++;
    if (reads == 1) return Future.error(StateError('Initial load failed'));
    return retry.future;
  }

  @override
  Never noSuchMethod(Invocation invocation) => throw UnsupportedError(
    'Unexpected history request: ${invocation.memberName}',
  );
}

final class _PendingReplaySource implements HistorySource {
  final firstPage = Completer<GetHandResponse>();
  final pageTokens = <String>[];

  @override
  Future<GetHandResponse> getHand({
    required String sessionId,
    required String handId,
    String pageToken = '',
    int pageSize = 50,
  }) {
    pageTokens.add(pageToken);
    return pageToken.isEmpty
        ? firstPage.future
        : Future.value(GetHandResponse());
  }

  @override
  Never noSuchMethod(Invocation invocation) => throw UnsupportedError(
    'Unexpected history request: ${invocation.memberName}',
  );
}

/// A [HistorySource] that fails its first call of each method, then
/// delegates to the fake. Used to exercise error states and retry.
final class _FlakyHistorySource implements HistorySource {
  _FlakyHistorySource() : _fake = FakeHistorySource();

  final FakeHistorySource _fake;
  var _failuresLeft = 1;

  Future<T> _maybeFail<T>(Future<T> Function() run) {
    if (_failuresLeft > 0) {
      _failuresLeft--;
      return Future<T>.error(StateError('boom'));
    }
    return run();
  }

  @override
  Future<ListMySessionsResponse> listMySessions({
    String pageToken = '',
    int pageSize = 50,
  }) {
    return _maybeFail(
      () => _fake.listMySessions(pageToken: pageToken, pageSize: pageSize),
    );
  }

  @override
  Future<ListHandsResponse> listHands({
    required String sessionId,
    String pageToken = '',
    int pageSize = 50,
  }) {
    return _maybeFail(
      () => _fake.listHands(
        sessionId: sessionId,
        pageToken: pageToken,
        pageSize: pageSize,
      ),
    );
  }

  @override
  Future<GetHandResponse> getHand({
    required String sessionId,
    required String handId,
    String pageToken = '',
    int pageSize = 50,
  }) {
    return _maybeFail(
      () => _fake.getHand(
        sessionId: sessionId,
        handId: handId,
        pageToken: pageToken,
        pageSize: pageSize,
      ),
    );
  }

  @override
  Future<ListChipEntriesResponse> listChipEntries({
    required String sessionId,
    String pageToken = '',
    int pageSize = 50,
  }) {
    return _maybeFail(
      () => _fake.listChipEntries(
        sessionId: sessionId,
        pageToken: pageToken,
        pageSize: pageSize,
      ),
    );
  }
}

/// A [HistorySource] whose first chip-entries read fails, then
/// delegates to the fake. Hands load normally, so the Chips section's
/// own error state and retry are what the test exercises.
final class _FlakyChipEntriesSource implements HistorySource {
  final _fake = FakeHistorySource();
  var _failuresLeft = 1;

  @override
  Future<ListChipEntriesResponse> listChipEntries({
    required String sessionId,
    String pageToken = '',
    int pageSize = 50,
  }) {
    if (_failuresLeft > 0) {
      _failuresLeft--;
      return Future.error(StateError('boom'));
    }
    return _fake.listChipEntries(
      sessionId: sessionId,
      pageToken: pageToken,
      pageSize: pageSize,
    );
  }

  @override
  Future<ListMySessionsResponse> listMySessions({
    String pageToken = '',
    int pageSize = 50,
  }) => _fake.listMySessions(pageToken: pageToken, pageSize: pageSize);

  @override
  Future<ListHandsResponse> listHands({
    required String sessionId,
    String pageToken = '',
    int pageSize = 50,
  }) => _fake.listHands(
    sessionId: sessionId,
    pageToken: pageToken,
    pageSize: pageSize,
  );

  @override
  Future<GetHandResponse> getHand({
    required String sessionId,
    required String handId,
    String pageToken = '',
    int pageSize = 50,
  }) => _fake.getHand(
    sessionId: sessionId,
    handId: handId,
    pageToken: pageToken,
    pageSize: pageSize,
  );
}

/// Pages the fake history two rows at a time, but answers every
/// continuation page with the token it was just given, so following
/// it again would refetch that page.
final class _RepeatedTokenHistoryPages implements HistorySource {
  final _fake = FakeHistorySource();

  @override
  Future<ListMySessionsResponse> listMySessions({
    String pageToken = '',
    int pageSize = 50,
  }) async {
    final response = await _fake.listMySessions(
      pageToken: pageToken,
      pageSize: 2,
    );
    if (pageToken.isNotEmpty) response.nextPageToken = pageToken;
    return response;
  }

  @override
  Future<ListHandsResponse> listHands({
    required String sessionId,
    String pageToken = '',
    int pageSize = 50,
  }) async {
    final response = await _fake.listHands(
      sessionId: sessionId,
      pageToken: pageToken,
      pageSize: 2,
    );
    if (pageToken.isNotEmpty) response.nextPageToken = pageToken;
    return response;
  }

  @override
  Future<ListChipEntriesResponse> listChipEntries({
    required String sessionId,
    String pageToken = '',
    int pageSize = 50,
  }) async {
    final response = await _fake.listChipEntries(
      sessionId: sessionId,
      pageToken: pageToken,
      pageSize: 2,
    );
    if (pageToken.isNotEmpty) response.nextPageToken = pageToken;
    return response;
  }

  @override
  Never noSuchMethod(Invocation invocation) => throw UnsupportedError(
    'Unexpected history request: ${invocation.memberName}',
  );
}
