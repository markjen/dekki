import 'package:dekki/api/gen/dekki/card/v1/big_two.pb.dart';
import 'package:dekki/api/gen/dekki/card/v1/commands.pb.dart';
import 'package:dekki/api/gen/dekki/card/v1/common.pb.dart' as wire;
import 'package:dekki/api/gen/dekki/card/v1/history.pb.dart';
import 'package:dekki/api/gen/dekki/card/v1/table.pb.dart';
import 'package:dekki/api/table_command_sync.dart';
import 'package:dekki/api/table_read_sync.dart';
import 'package:dekki/core/core.dart';
import 'package:dekki/features/table/table_screen.dart';
import 'package:dekki/games/bigtwo/bigtwo_table_adapter.dart';
import 'package:fixnum/fixnum.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

/// The mockup hand (`docs/ui-mockups/index.html`, Big Two screens):
/// Rowan (the viewer) holds 3♦ 3♣ 5♠ 6♠ 8♥ 8♠ 9♦ 10♥ J♦ Q♣ K♠ A♥ 2♣
/// in hand 1; Priya sits view seat 0, Sam view seat 1, Jo view seat 2.
/// Session seats are view seats + 1 (see `bigtwo_view_model.dart`).
wire.Card bigtwoCard(wire.Rank rank, wire.Suit suit) =>
    wire.Card(rank: rank, suit: suit);

final _mockupHand = [
  bigtwoCard(wire.Rank.RANK_THREE, wire.Suit.SUIT_DIAMONDS),
  bigtwoCard(wire.Rank.RANK_THREE, wire.Suit.SUIT_CLUBS),
  bigtwoCard(wire.Rank.RANK_FIVE, wire.Suit.SUIT_SPADES),
  bigtwoCard(wire.Rank.RANK_SIX, wire.Suit.SUIT_SPADES),
  bigtwoCard(wire.Rank.RANK_EIGHT, wire.Suit.SUIT_HEARTS),
  bigtwoCard(wire.Rank.RANK_EIGHT, wire.Suit.SUIT_SPADES),
  bigtwoCard(wire.Rank.RANK_NINE, wire.Suit.SUIT_DIAMONDS),
  bigtwoCard(wire.Rank.RANK_TEN, wire.Suit.SUIT_HEARTS),
  bigtwoCard(wire.Rank.RANK_JACK, wire.Suit.SUIT_DIAMONDS),
  bigtwoCard(wire.Rank.RANK_QUEEN, wire.Suit.SUIT_CLUBS),
  bigtwoCard(wire.Rank.RANK_KING, wire.Suit.SUIT_SPADES),
  bigtwoCard(wire.Rank.RANK_ACE, wire.Suit.SUIT_HEARTS),
  bigtwoCard(wire.Rank.RANK_TWO, wire.Suit.SUIT_CLUBS),
];

/// The rank-pattern groups in the mockup hand, from
/// `crates/games/bigtwo/src/grouping.rs`: pair of 3s, pair of 8s,
/// straights 8–Q (two options: 8♥ or 8♠), 9–K and 10–A.
List<BigTwoPatternGroup> get bigtwoMockupGroups => [
  BigTwoPatternGroup(
    kind: BigTwoCombination.BIG_TWO_COMBINATION_PAIR,
    options: [
      wire.CardList(cards: [_mockupHand[0], _mockupHand[1]]),
    ],
  ),
  BigTwoPatternGroup(
    kind: BigTwoCombination.BIG_TWO_COMBINATION_PAIR,
    options: [
      wire.CardList(cards: [_mockupHand[4], _mockupHand[5]]),
    ],
  ),
  BigTwoPatternGroup(
    kind: BigTwoCombination.BIG_TWO_COMBINATION_STRAIGHT,
    options: [
      wire.CardList(
        cards: [
          _mockupHand[4],
          _mockupHand[6],
          _mockupHand[7],
          _mockupHand[8],
          _mockupHand[9],
        ],
      ),
      wire.CardList(
        cards: [
          _mockupHand[5],
          _mockupHand[6],
          _mockupHand[7],
          _mockupHand[8],
          _mockupHand[9],
        ],
      ),
    ],
  ),
  BigTwoPatternGroup(
    kind: BigTwoCombination.BIG_TWO_COMBINATION_STRAIGHT,
    options: [
      wire.CardList(
        cards: [
          _mockupHand[6],
          _mockupHand[7],
          _mockupHand[8],
          _mockupHand[9],
          _mockupHand[10],
        ],
      ),
    ],
  ),
  BigTwoPatternGroup(
    kind: BigTwoCombination.BIG_TWO_COMBINATION_STRAIGHT,
    options: [
      wire.CardList(
        cards: [
          _mockupHand[7],
          _mockupHand[8],
          _mockupHand[9],
          _mockupHand[10],
          _mockupHand[11],
        ],
      ),
    ],
  ),
];

List<MemberView> get bigtwoMembers => [
  MemberView(memberId: 'priya', displayName: 'Priya', seatNumber: 1),
  MemberView(memberId: 'sam', displayName: 'Sam', seatNumber: 2),
  MemberView(memberId: 'jo', displayName: 'Jo', seatNumber: 3),
  MemberView(memberId: 'rowan', displayName: 'Rowan', seatNumber: 4),
];

String bigtwoMemberIdForViewSeat(int viewSeat) {
  return switch (viewSeat) {
    0 => 'priya',
    1 => 'sam',
    2 => 'jo',
    _ => 'rowan',
  };
}

SessionView _session({
  required String actingMemberId,
  String viewerMemberId = 'rowan',
  List<wire.Card> ownCards = const [],
  List<LegalAction> legalActions = const [],
  bool includeHand = true,
}) {
  return SessionView(
    sessionId: 'bigtwo-table',
    title: 'Big Two',
    stateVersion: Int64.ONE,
    eventCursor: Int64.ZERO,
    authorityEpoch: Int64.ONE,
    authority: wire.Authority.AUTHORITY_CLOUD,
    viewerMemberId: viewerMemberId,
    members: bigtwoMembers,
    activeHand: includeHand
        ? HandView(
            handId: 'hand-1',
            actingMemberId: actingMemberId,
            ownCards: ownCards,
            legalActions: legalActions,
          )
        : null,
  );
}

/// One scenario: the session view the sync layer delivers and the
/// Big Two view the adapter reads for it.
typedef BigTwoScenario = ({SessionView session, BigTwoView view});

LegalAction _playAction(List<wire.Card> eligible, int maxCards) {
  return LegalAction(
    playCards: wire.CardSelection(
      eligibleCards: eligible,
      minCards: 1,
      maxCards: maxCards,
    ),
  );
}

/// Mockup `b2-hand`: hand 1, Rowan holds 3♦ and opens; the opening play
/// must include it. With [turnSeat] other than 3, another seat is to
/// act.
BigTwoScenario bigtwoHandScenario({int turnSeat = 3}) {
  final view = BigTwoView(
    turnSeat: turnSeat,
    cardsLeft: [13, 13, 13, 13],
    patternGroups: bigtwoMockupGroups,
    openingCardRequired: true,
  );
  return (
    session: _session(
      actingMemberId: bigtwoMemberIdForViewSeat(turnSeat),
      ownCards: _mockupHand,
      legalActions: [_playAction(_mockupHand, 5)],
    ),
    view: view,
  );
}

/// Mockup `b2-play`: Priya played K♣, Sam and Jo passed, Rowan must
/// beat a single K♣ with 5 cards left; A♥ and 2♣ beat it.
BigTwoScenario bigtwoPlayScenario() {
  final hand = [
    bigtwoCard(wire.Rank.RANK_FIVE, wire.Suit.SUIT_SPADES),
    bigtwoCard(wire.Rank.RANK_SIX, wire.Suit.SUIT_SPADES),
    bigtwoCard(wire.Rank.RANK_EIGHT, wire.Suit.SUIT_SPADES),
    bigtwoCard(wire.Rank.RANK_ACE, wire.Suit.SUIT_HEARTS),
    bigtwoCard(wire.Rank.RANK_TWO, wire.Suit.SUIT_CLUBS),
  ];
  final view = BigTwoView(
    currentPlay: wire.CardList(
      cards: [bigtwoCard(wire.Rank.RANK_KING, wire.Suit.SUIT_CLUBS)],
    ),
    currentOwnerSeat: 0,
    passedSeats: [1, 2],
    turnSeat: 3,
    cardsLeft: [9, 11, 4, 5],
  );
  return (
    session: _session(
      actingMemberId: 'rowan',
      ownCards: hand,
      legalActions: [
        _playAction([hand[3], hand[4]], 1),
      ],
    ),
    view: view,
  );
}

/// The state just before the lead reset: Rowan played 2♣, Priya and Sam
/// passed, Jo is to act. The adapter remembers the 2♣ from this view.
BigTwoScenario bigtwoPlayedTwoScenario() {
  final hand = [
    bigtwoCard(wire.Rank.RANK_FIVE, wire.Suit.SUIT_SPADES),
    bigtwoCard(wire.Rank.RANK_SIX, wire.Suit.SUIT_SPADES),
    bigtwoCard(wire.Rank.RANK_EIGHT, wire.Suit.SUIT_SPADES),
  ];
  final view = BigTwoView(
    currentPlay: wire.CardList(
      cards: [bigtwoCard(wire.Rank.RANK_TWO, wire.Suit.SUIT_CLUBS)],
    ),
    currentOwnerSeat: 3,
    passedSeats: [0, 1],
    turnSeat: 2,
    cardsLeft: [9, 11, 4, 3],
  );
  return (
    session: _session(
      actingMemberId: 'jo',
      ownCards: hand,
      legalActions: [_playAction(hand, 5)],
    ),
    view: view,
  );
}

/// Mockup `b2-lead`: everyone passed on Rowan's 2♣, the centre cleared
/// and the lead is Rowan's again with 3 cards left.
BigTwoScenario bigtwoLeadScenario() {
  final hand = [
    bigtwoCard(wire.Rank.RANK_FIVE, wire.Suit.SUIT_SPADES),
    bigtwoCard(wire.Rank.RANK_SIX, wire.Suit.SUIT_SPADES),
    bigtwoCard(wire.Rank.RANK_EIGHT, wire.Suit.SUIT_SPADES),
  ];
  final view = BigTwoView(turnSeat: 3, cardsLeft: [9, 11, 4, 3]);
  return (
    session: _session(
      actingMemberId: 'rowan',
      ownCards: hand,
      legalActions: [_playAction(hand, 5)],
    ),
    view: view,
  );
}

/// Mockup `b2-end`: Jo finished 1st, Rowan 2nd, Priya 3rd, Sam last
/// with 6 cards left. The hand is over, so the session carries no
/// active hand.
BigTwoScenario bigtwoFinishScenario() {
  final view = BigTwoView(
    turnSeat: 0,
    finishOrder: [2, 3, 0],
    cardsLeft: [0, 6, 0, 0],
    handComplete: true,
  );
  return (
    session: _session(actingMemberId: '', includeHand: false),
    view: view,
  );
}

/// Following a pair: Priya played a pair of 9s and Rowan holds a lower
/// pair of 5s, so the pair does not beat it. Two-card selections are
/// allowed, so the "Doesn't beat" state is reachable.
BigTwoScenario bigtwoPairScenario() {
  final hand = [
    bigtwoCard(wire.Rank.RANK_FIVE, wire.Suit.SUIT_DIAMONDS),
    bigtwoCard(wire.Rank.RANK_FIVE, wire.Suit.SUIT_CLUBS),
    bigtwoCard(wire.Rank.RANK_NINE, wire.Suit.SUIT_SPADES),
    bigtwoCard(wire.Rank.RANK_ACE, wire.Suit.SUIT_HEARTS),
    bigtwoCard(wire.Rank.RANK_TWO, wire.Suit.SUIT_CLUBS),
  ];
  final view = BigTwoView(
    currentPlay: wire.CardList(
      cards: [
        bigtwoCard(wire.Rank.RANK_NINE, wire.Suit.SUIT_DIAMONDS),
        bigtwoCard(wire.Rank.RANK_NINE, wire.Suit.SUIT_CLUBS),
      ],
    ),
    currentOwnerSeat: 0,
    turnSeat: 3,
    cardsLeft: [11, 13, 13, 5],
    patternGroups: [
      BigTwoPatternGroup(
        kind: BigTwoCombination.BIG_TWO_COMBINATION_PAIR,
        options: [
          wire.CardList(cards: [hand[0], hand[1]]),
        ],
      ),
    ],
  );
  return (
    session: _session(
      actingMemberId: 'rowan',
      ownCards: hand,
      legalActions: [_playAction(hand, 2)],
    ),
    view: view,
  );
}

/// A fake transport holding one mutable scenario. Tests swap
/// [session] and [bigtwo] in [onApply] to script the next view.
class BigTwoFakeServer implements TableReadTransport, TableCommandTransport {
  BigTwoFakeServer({required this.session, required this.bigtwo});

  SessionView session;
  BigTwoView bigtwo;
  final requests = <ApplyCommandRequest>[];
  void Function(ApplyCommandRequest request)? onApply;

  @override
  Future<SessionView> getSession(String sessionId, String? token) async =>
      session;

  @override
  Future<ReadEventsResponse> readEvents(
    ReadEventsRequest request,
    String? token,
  ) async => ReadEventsResponse(
    events: [],
    nextCursor: session.eventCursor,
    headView: session,
  );

  @override
  Future<({Int64 cursor, Int64 version})> readHead(
    String sessionId,
    String? token,
  ) async => (cursor: session.eventCursor, version: session.stateVersion);

  @override
  Future<ApplyCommandResponse> applyCommand(
    List<int> payload,
    String? token,
  ) async {
    final request = ApplyCommandRequest.fromBuffer(payload);
    requests.add(request);
    onApply?.call(request);
    return ApplyCommandResponse(
      committedStateVersion: session.stateVersion,
      committedEventCursor: session.eventCursor,
      session: session,
    );
  }
}

class _BigTwoTokens implements TableTokenProvider {
  @override
  Future<String?> token({required bool refresh}) async => 'bigtwo-token';
}

/// Pumps a [TableScreen] with the Big Two adapter over [server] and
/// returns the sync objects so tests can script the next view. The
/// hand renders in Big Two order, as the table is constructed with
/// `handSortOrder: HandSortOrder.bigTwoRank`.
Future<({TableReadSync reads, TableCommandSync commands})> showBigTwoTable(
  WidgetTester tester,
  BigTwoFakeServer server, {
  Brightness brightness = Brightness.light,
  double textScaleFactor = 1.0,
}) async {
  final reads = TableReadSync(
    sessionId: 'bigtwo-table',
    transport: server,
    tokens: _BigTwoTokens(),
  );
  final commands = TableCommandSync(
    reads: reads,
    transport: server,
    tokens: _BigTwoTokens(),
  );
  final adapter = BigTwoTableAdapter(
    commands: commands,
    reads: reads,
    viewOf: (_) => server.bigtwo,
  );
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
      home: TableScreen(
        sync: reads,
        seatCount: TableSeatCount.four,
        adapter: adapter,
        handSortOrder: HandSortOrder.bigTwoRank,
      ),
    ),
  );
  await tester.pumpAndSettle();
  addTearDown(() async {
    await tester.pumpWidget(const SizedBox.shrink());
    await reads.dispose();
  });
  return (reads: reads, commands: commands);
}
