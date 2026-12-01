import 'package:dekki/api/gen/dekki/card/v1/common.pb.dart';
import 'package:dekki/api/gen/dekki/card/v1/history.pb.dart';
import 'package:dekki/api/gen/dekki/card/v1/holdem.pb.dart';
import 'package:dekki/api/gen/dekki/card/v1/service.pb.dart';
import 'package:dekki/api/gen/dekki/card/v1/table.pb.dart';
import 'package:fixnum/fixnum.dart';

/// The history reads the History screens use.
///
/// This is the seam between the screens in this feature and the table
/// service, mirroring the `RecentTablesSource` seam Home uses for
/// `ListMySessions`.
///
/// API surface, verified against the landed #86 service
/// (`crates/service/src/history/mod.rs`, PR #233):
///
/// * `ListHands`, `GetHand`, `ListChipEntries` are implemented server-side
///   as read-time projections over the committed event log, membership
///   checked, newest first, with opaque page tokens. They are callable
///   today through the generated client — see [GrpcHistorySource].
/// * `ListMySessions` exists in the proto and the generated client, but the
///   service always returns `UNIMPLEMENTED`: the store contract has point
///   lookup only and the accounts index is never populated. It needs a #257
///   follow-up before the RPC can return anything (see #86).
/// * The app has no live transport for `CardTableServiceApi` yet (no
///   `$pb.RpcClient` is wired; the table read sync has its own
///   `TableReadTransport`). [GrpcHistorySource] takes an already-constructed
///   client, so wiring it to a real transport is a one-line change in the
///   app root once #67/#73 lands one.
///
/// Until then the app wires [FakeHistorySource] in the dev flavor and
/// [UnavailableHistorySource] elsewhere: production builds show the
/// screens' honest error state instead of fake tables.
abstract interface class HistorySource {
  Future<ListMySessionsResponse> listMySessions({
    String pageToken = '',
    int pageSize = 50,
  });

  Future<ListHandsResponse> listHands({
    required String sessionId,
    String pageToken = '',
    int pageSize = 50,
  });

  Future<GetHandResponse> getHand({
    required String sessionId,
    required String handId,
    String pageToken = '',
    int pageSize = 50,
  });

  Future<ListChipEntriesResponse> listChipEntries({
    required String sessionId,
    String pageToken = '',
    int pageSize = 50,
  });
}

/// Thrown when history cannot be served yet (see [HistorySource]).
final class HistoryUnavailable implements Exception {
  const HistoryUnavailable(this.message);

  final String message;

  @override
  String toString() => 'HistoryUnavailable: $message';
}

/// A [HistorySource] backed by the real generated `CardTableServiceApi`.
///
/// The caller supplies the client (and therefore the transport and auth);
/// this class only shapes the requests. All four RPCs are called exactly
/// as the service defines them; `ListMySessions` will fail server-side
/// with `UNIMPLEMENTED` until #257 lands — that failure surfaces to the
/// screens as an error state, never as empty data.
final class GrpcHistorySource implements HistorySource {
  GrpcHistorySource(this._api);

  final CardTableServiceApi _api;

  @override
  Future<ListMySessionsResponse> listMySessions({
    String pageToken = '',
    int pageSize = 50,
  }) {
    return _api.listMySessions(
      null,
      ListMySessionsRequest(pageToken: pageToken, pageSize: pageSize),
    );
  }

  @override
  Future<ListHandsResponse> listHands({
    required String sessionId,
    String pageToken = '',
    int pageSize = 50,
  }) {
    return _api.listHands(
      null,
      ListHandsRequest(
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
    return _api.getHand(
      null,
      GetHandRequest(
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
    return _api.listChipEntries(
      null,
      ListChipEntriesRequest(
        sessionId: sessionId,
        pageToken: pageToken,
        pageSize: pageSize,
      ),
    );
  }
}

/// A [HistorySource] that always fails, explaining why.
///
/// Used outside the dev flavor until a live transport exists and
/// `ListMySessions` is implemented. The screens render this as their
/// error state with a retry button; nothing here invents data.
final class UnavailableHistorySource implements HistorySource {
  const UnavailableHistorySource();

  static const _transportMessage =
      'History is not available yet: no live table-service transport is '
      'wired in the app (#67/#73).';

  static const _sessionsMessage =
      'The tables list is not available yet: the service ListMySessions '
      'RPC is unimplemented until store enumeration lands (#257, see #86).';

  @override
  Future<ListMySessionsResponse> listMySessions({
    String pageToken = '',
    int pageSize = 50,
  }) {
    return Future.error(const HistoryUnavailable(_sessionsMessage));
  }

  @override
  Future<ListHandsResponse> listHands({
    required String sessionId,
    String pageToken = '',
    int pageSize = 50,
  }) {
    return Future.error(const HistoryUnavailable(_transportMessage));
  }

  @override
  Future<GetHandResponse> getHand({
    required String sessionId,
    required String handId,
    String pageToken = '',
    int pageSize = 50,
  }) {
    return Future.error(const HistoryUnavailable(_transportMessage));
  }

  @override
  Future<ListChipEntriesResponse> listChipEntries({
    required String sessionId,
    String pageToken = '',
    int pageSize = 50,
  }) {
    return Future.error(const HistoryUnavailable(_transportMessage));
  }
}

/// A [HistorySource] backed by canned proto-shaped data.
///
/// Used in the dev flavor and in tests. The rows mirror the
/// `docs/ui-mockups/index.html` "History & chips" screen (Friday cards,
/// hand 12, the +510 / −140 / −220 / +240 ledger ending at a 1,150
/// balance) so the screens render the same rows the real service will
/// return once it is wired in.
///
/// Page tokens are opaque to callers; this fake encodes the offset as a
/// decimal string, which is its own local format — never construct or
/// parse a token outside a source implementation.
final class FakeHistorySource implements HistorySource {
  FakeHistorySource({
    List<SessionSummary>? sessions,
    Map<String, List<HandSummary>>? handsBySession,
    Map<String, List<EventView>>? eventsByHand,
    Map<String, List<ChipEntry>>? entriesBySession,
    this.failWith,
  }) : _sessions = sessions ?? _exampleSessions,
       _handsBySession = handsBySession ?? _exampleHands,
       _eventsByHand = eventsByHand ?? _exampleEvents,
       _entriesBySession = entriesBySession ?? _exampleEntries;

  /// A source with no sessions at all, for empty-state tests.
  FakeHistorySource.empty()
    : _sessions = const [],
      _handsBySession = const {},
      _eventsByHand = const {},
      _entriesBySession = const {},
      failWith = null;

  final List<SessionSummary> _sessions;
  final Map<String, List<HandSummary>> _handsBySession;
  final Map<String, List<EventView>> _eventsByHand;
  final Map<String, List<ChipEntry>> _entriesBySession;

  /// When non-null, every call throws this instead of returning data.
  final Object? failWith;

  static int _ms(int year, int month, int day, [int hour = 20]) =>
      DateTime.utc(year, month, day, hour).millisecondsSinceEpoch;

  static final _exampleSessions = [
    SessionSummary(
      sessionId: 'friday-cards',
      title: 'Friday cards',
      phase: Phase.PHASE_PLAYING,
      updatedAtUnixMs: Int64(_ms(2026, 11, 27, 21)),
    ),
    SessionSummary(
      sessionId: 'sunday-hearts',
      title: 'Sunday Hearts',
      phase: Phase.PHASE_BETWEEN_HANDS,
      updatedAtUnixMs: Int64(_ms(2026, 11, 22, 18)),
    ),
    SessionSummary(
      sessionId: 'family-big-two',
      title: 'Family Big Two',
      phase: Phase.PHASE_ARCHIVED,
      updatedAtUnixMs: Int64(_ms(2026, 11, 15, 16)),
    ),
  ];

  static final _exampleHands = <String, List<HandSummary>>{
    'friday-cards': [
      HandSummary(
        handId: 'hand-12',
        handNumber: Int64(12),
        rules: GameRules(game: Game.GAME_TEXAS_HOLD_EM),
        outcome: HandOutcome.HAND_OUTCOME_PLAYED,
        awards: [MemberAmount(memberId: 'rowan', amount: Int64(510))],
        gameRunId: 'run-1',
        completedAtUnixMs: Int64(_ms(2026, 11, 27, 21)),
      ),
      HandSummary(
        handId: 'hand-11',
        handNumber: Int64(11),
        rules: GameRules(game: Game.GAME_TEXAS_HOLD_EM),
        outcome: HandOutcome.HAND_OUTCOME_PLAYED,
        awards: [MemberAmount(memberId: 'mia', amount: Int64(220))],
        gameRunId: 'run-1',
        completedAtUnixMs: Int64(_ms(2026, 11, 27)),
      ),
      HandSummary(
        handId: 'hand-10',
        handNumber: Int64(10),
        rules: GameRules(game: Game.GAME_TEXAS_HOLD_EM),
        outcome: HandOutcome.HAND_OUTCOME_UNSPECIFIED,
        gameRunId: 'run-1',
      ),
    ],
    'sunday-hearts': [
      HandSummary(
        handId: 'hearts-hand-3',
        handNumber: Int64(3),
        rules: GameRules(game: Game.GAME_HEARTS),
        outcome: HandOutcome.HAND_OUTCOME_PLAYED,
        scores: [
          GameScore(memberIds: ['rowan'], points: Int64(12)),
          GameScore(memberIds: ['priya'], points: Int64(4)),
        ],
        gameRunId: 'run-1',
        completedAtUnixMs: Int64(_ms(2026, 11, 22, 18)),
      ),
    ],
    'family-big-two': [
      HandSummary(
        handId: 'bigtwo-hand-7',
        handNumber: Int64(7),
        rules: GameRules(game: Game.GAME_BIG_TWO),
        outcome: HandOutcome.HAND_OUTCOME_PLAYED,
        awards: [MemberAmount(memberId: 'leo', amount: Int64(300))],
        gameRunId: 'run-1',
        completedAtUnixMs: Int64(_ms(2026, 11, 15, 16)),
      ),
    ],
  };

  static List<EventView> _hand12Events() {
    final holdem = GameRules(game: Game.GAME_TEXAS_HOLD_EM);
    return [
      EventView(
        cursor: Int64(101),
        handStarted: HandStarted(rules: holdem),
      ),
      EventView(
        cursor: Int64(102),
        cardsDealt: CardsDealt(
          memberId: 'rowan',
          count: 2,
          visibleCards: [
            Card(rank: Rank.RANK_ACE, suit: Suit.SUIT_SPADES),
            Card(rank: Rank.RANK_KING, suit: Suit.SUIT_SPADES),
          ],
        ),
      ),
      EventView(
        cursor: Int64(103),
        cardsDealt: CardsDealt(memberId: 'priya', count: 2),
      ),
      EventView(
        cursor: Int64(104),
        cardsDealt: CardsDealt(memberId: 'sam', count: 2),
      ),
      EventView(
        cursor: Int64(105),
        wager: BettingEvent(
          memberId: 'priya',
          kind: BetKind.BET_KIND_BLIND,
          additionalChips: Int64(10),
          streetTotal: Int64(10),
        ),
      ),
      EventView(
        cursor: Int64(106),
        wager: BettingEvent(
          memberId: 'sam',
          kind: BetKind.BET_KIND_BLIND,
          additionalChips: Int64(20),
          streetTotal: Int64(20),
        ),
      ),
      EventView(
        cursor: Int64(107),
        wager: BettingEvent(
          memberId: 'rowan',
          kind: BetKind.BET_KIND_CALL,
          additionalChips: Int64(20),
          streetTotal: Int64(20),
        ),
      ),
      EventView(
        cursor: Int64(108),
        boardRevealed: CardList(
          cards: [
            Card(rank: Rank.RANK_ACE, suit: Suit.SUIT_CLUBS),
            Card(rank: Rank.RANK_KING, suit: Suit.SUIT_DIAMONDS),
            Card(rank: Rank.RANK_FIVE, suit: Suit.SUIT_HEARTS),
          ],
        ),
      ),
      EventView(
        cursor: Int64(109),
        wager: BettingEvent(
          memberId: 'priya',
          kind: BetKind.BET_KIND_BET,
          additionalChips: Int64(30),
          streetTotal: Int64(30),
        ),
      ),
      EventView(
        cursor: Int64(110),
        wager: BettingEvent(
          memberId: 'sam',
          kind: BetKind.BET_KIND_CALL,
          additionalChips: Int64(30),
          streetTotal: Int64(30),
        ),
      ),
      EventView(
        cursor: Int64(111),
        wager: BettingEvent(
          memberId: 'rowan',
          kind: BetKind.BET_KIND_RAISE,
          additionalChips: Int64(120),
          streetTotal: Int64(120),
        ),
      ),
      EventView(
        cursor: Int64(112),
        boardRevealed: CardList(
          cards: [Card(rank: Rank.RANK_QUEEN, suit: Suit.SUIT_SPADES)],
        ),
      ),
      EventView(
        cursor: Int64(113),
        boardRevealed: CardList(
          cards: [Card(rank: Rank.RANK_TWO, suit: Suit.SUIT_DIAMONDS)],
        ),
      ),
      EventView(
        cursor: Int64(114),
        cardsRevealed: CardsRevealed(
          memberId: 'priya',
          cards: [
            Card(rank: Rank.RANK_ACE, suit: Suit.SUIT_DIAMONDS),
            Card(rank: Rank.RANK_JACK, suit: Suit.SUIT_CLUBS),
          ],
        ),
      ),
      EventView(
        cursor: Int64(115),
        cardsRevealed: CardsRevealed(
          memberId: 'sam',
          cards: [
            Card(rank: Rank.RANK_QUEEN, suit: Suit.SUIT_HEARTS),
            Card(rank: Rank.RANK_QUEEN, suit: Suit.SUIT_DIAMONDS),
          ],
        ),
      ),
      EventView(
        cursor: Int64(116),
        handCompleted: HandCompleted(
          summary: _exampleHands['friday-cards']![0],
        ),
      ),
    ];
  }

  static final _exampleEvents = <String, List<EventView>>{
    'hand-12': _hand12Events(),
  };

  static final _exampleEntries = <String, List<ChipEntry>>{
    'friday-cards': [
      ChipEntry(
        entryId: 'entry-4',
        sessionId: 'friday-cards',
        handId: 'hand-12',
        memberId: 'rowan',
        delta: Int64(510),
        balanceAfter: Int64(1150),
        reason: 'Pot award · Hand 12',
        kind: ChipEntryKind.CHIP_ENTRY_KIND_AWARD,
        eventCursor: Int64(116),
      ),
      ChipEntry(
        entryId: 'entry-3',
        sessionId: 'friday-cards',
        handId: 'hand-12',
        memberId: 'rowan',
        delta: Int64(-140),
        balanceAfter: Int64(640),
        reason: 'Your contributions · Hand 12',
        kind: ChipEntryKind.CHIP_ENTRY_KIND_CONTRIBUTION,
        eventCursor: Int64(111),
      ),
      ChipEntry(
        entryId: 'entry-2',
        sessionId: 'friday-cards',
        handId: 'hand-11',
        memberId: 'rowan',
        delta: Int64(-220),
        balanceAfter: Int64(780),
        reason: 'Your contributions · Hand 11',
        kind: ChipEntryKind.CHIP_ENTRY_KIND_CONTRIBUTION,
        eventCursor: Int64(90),
      ),
      ChipEntry(
        entryId: 'entry-1',
        sessionId: 'friday-cards',
        memberId: 'rowan',
        delta: Int64(240),
        balanceAfter: Int64(1000),
        reason: 'top-up to 1,000',
        kind: ChipEntryKind.CHIP_ENTRY_KIND_HOST_ADJUSTMENT,
        eventCursor: Int64(80),
        actorMemberId: 'priya',
      ),
    ],
  };

  ({List<T> items, String nextPageToken}) _page<T>(
    List<T> all,
    String pageToken,
    int pageSize,
  ) {
    final offset = pageToken.isEmpty ? 0 : int.parse(pageToken);
    final end = (offset + pageSize).clamp(0, all.length);
    final items = all.sublist(offset, end);
    final nextPageToken = end < all.length ? end.toString() : '';
    return (items: items, nextPageToken: nextPageToken);
  }

  Future<T> _maybeFail<T>(Future<T> Function() run) {
    final failure = failWith;
    if (failure != null) {
      return Future<T>.error(failure);
    }
    return run();
  }

  @override
  Future<ListMySessionsResponse> listMySessions({
    String pageToken = '',
    int pageSize = 50,
  }) {
    return _maybeFail(() async {
      final page = _page(_sessions, pageToken, pageSize);
      return ListMySessionsResponse(
        sessions: page.items,
        nextPageToken: page.nextPageToken,
      );
    });
  }

  @override
  Future<ListHandsResponse> listHands({
    required String sessionId,
    String pageToken = '',
    int pageSize = 50,
  }) {
    return _maybeFail(() async {
      final hands = _handsBySession[sessionId] ?? const <HandSummary>[];
      final page = _page(hands, pageToken, pageSize);
      return ListHandsResponse(
        hands: page.items,
        nextPageToken: page.nextPageToken,
      );
    });
  }

  @override
  Future<GetHandResponse> getHand({
    required String sessionId,
    required String handId,
    String pageToken = '',
    int pageSize = 50,
  }) {
    return _maybeFail(() async {
      final hands = _handsBySession[sessionId] ?? const <HandSummary>[];
      final hand = hands.where((h) => h.handId == handId).firstOrNull;
      if (hand == null) {
        throw StateError('Unknown hand $handId on session $sessionId');
      }
      final events = _eventsByHand[handId] ?? const <EventView>[];
      final page = _page(events, pageToken, pageSize);
      return GetHandResponse(
        hand: hand,
        events: page.items,
        nextPageToken: page.nextPageToken,
      );
    });
  }

  @override
  Future<ListChipEntriesResponse> listChipEntries({
    required String sessionId,
    String pageToken = '',
    int pageSize = 50,
  }) {
    return _maybeFail(() async {
      final entries = _entriesBySession[sessionId] ?? const <ChipEntry>[];
      final page = _page(entries, pageToken, pageSize);
      return ListChipEntriesResponse(
        entries: page.items,
        nextPageToken: page.nextPageToken,
      );
    });
  }
}
