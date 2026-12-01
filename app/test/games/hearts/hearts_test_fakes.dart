import 'package:dekki/api/gen/dekki/card/v1/commands.pb.dart';
import 'package:dekki/api/gen/dekki/card/v1/common.pb.dart' as wire;
import 'package:dekki/api/gen/dekki/card/v1/hearts.pb.dart';
import 'package:dekki/api/gen/dekki/card/v1/history.pb.dart';
import 'package:dekki/api/gen/dekki/card/v1/table.pb.dart';
import 'package:dekki/api/table_command_sync.dart';
import 'package:dekki/api/table_read_sync.dart';
import 'package:dekki/core/core.dart';
import 'package:dekki/features/table/table_screen.dart';
import 'package:dekki/games/hearts/hearts_table_adapter.dart';
import 'package:fixnum/fixnum.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

/// The mockup hands (`docs/ui-mockups/index.html`, Hearts screens):
/// Rowan (the viewer) sits seat 4; Priya sits seat 1 (on the viewer's
/// left), Sam seat 2 (across), Jo seat 3 (on the right). Hand 5 passes
/// left to Priya; the hand scores are Priya 11, Sam 5, Jo 4, Rowan 6,
/// so the match stands at Priya 44, Sam 26, Jo 29, Rowan 31 after it.
wire.Card heartsCard(wire.Rank rank, wire.Suit suit) =>
    wire.Card(rank: rank, suit: suit);

/// The mockup pass hand: J♣ 10♣ 7♣ 4♣ K♦ 8♦ 3♦ 9♥ 5♥ 2♥ A♠ Q♠ 6♠.
final _passHand = [
  heartsCard(wire.Rank.RANK_JACK, wire.Suit.SUIT_CLUBS),
  heartsCard(wire.Rank.RANK_TEN, wire.Suit.SUIT_CLUBS),
  heartsCard(wire.Rank.RANK_SEVEN, wire.Suit.SUIT_CLUBS),
  heartsCard(wire.Rank.RANK_FOUR, wire.Suit.SUIT_CLUBS),
  heartsCard(wire.Rank.RANK_KING, wire.Suit.SUIT_DIAMONDS),
  heartsCard(wire.Rank.RANK_EIGHT, wire.Suit.SUIT_DIAMONDS),
  heartsCard(wire.Rank.RANK_THREE, wire.Suit.SUIT_DIAMONDS),
  heartsCard(wire.Rank.RANK_NINE, wire.Suit.SUIT_HEARTS),
  heartsCard(wire.Rank.RANK_FIVE, wire.Suit.SUIT_HEARTS),
  heartsCard(wire.Rank.RANK_TWO, wire.Suit.SUIT_HEARTS),
  heartsCard(wire.Rank.RANK_ACE, wire.Suit.SUIT_SPADES),
  heartsCard(wire.Rank.RANK_QUEEN, wire.Suit.SUIT_SPADES),
  heartsCard(wire.Rank.RANK_SIX, wire.Suit.SUIT_SPADES),
];

/// The mockup play hand after the pass: 3♣ 9♦ K♥ 5♥ 2♥ 7♠.
final _playHand = [
  heartsCard(wire.Rank.RANK_THREE, wire.Suit.SUIT_CLUBS),
  heartsCard(wire.Rank.RANK_NINE, wire.Suit.SUIT_DIAMONDS),
  heartsCard(wire.Rank.RANK_KING, wire.Suit.SUIT_HEARTS),
  heartsCard(wire.Rank.RANK_FIVE, wire.Suit.SUIT_HEARTS),
  heartsCard(wire.Rank.RANK_TWO, wire.Suit.SUIT_HEARTS),
  heartsCard(wire.Rank.RANK_SEVEN, wire.Suit.SUIT_SPADES),
];

List<MemberView> get heartsMembers => [
  MemberView(memberId: 'priya', displayName: 'Priya', seatNumber: 1),
  MemberView(memberId: 'sam', displayName: 'Sam', seatNumber: 2),
  MemberView(memberId: 'jo', displayName: 'Jo', seatNumber: 3),
  MemberView(memberId: 'rowan', displayName: 'Rowan', seatNumber: 4),
];

String heartsMemberIdForSeat(int seat) {
  return switch (seat) {
    1 => 'priya',
    2 => 'sam',
    3 => 'jo',
    _ => 'rowan',
  };
}

HeartsCardLegality _legality(
  wire.Card card, {
  bool legal = true,
  String explanation = '',
  wire.Suit ledSuit = wire.Suit.SUIT_UNSPECIFIED,
}) => HeartsCardLegality(
  card: card,
  legal: legal,
  illegalReason: legal
      ? HeartsIllegalReason.HEARTS_ILLEGAL_REASON_UNSPECIFIED
      : HeartsIllegalReason.HEARTS_ILLEGAL_REASON_MUST_FOLLOW_SUIT,
  ledSuit: ledSuit,
  explanation: explanation,
);

HeartsCardLegality _mustFollow(wire.Card card) => _legality(
  card,
  legal: false,
  explanation: 'Must follow ♣',
  ledSuit: wire.Suit.SUIT_CLUBS,
);

SessionView _session({
  required String actingMemberId,
  String viewerMemberId = 'rowan',
  List<wire.Card> ownCards = const [],
  List<LegalAction> legalActions = const [],
  List<wire.GameScore> gameScores = const [],
  bool includeHand = true,
}) {
  return SessionView(
    sessionId: 'hearts-table',
    title: 'Hearts',
    stateVersion: Int64.ONE,
    eventCursor: Int64.ZERO,
    authorityEpoch: Int64.ONE,
    authority: wire.Authority.AUTHORITY_CLOUD,
    viewerMemberId: viewerMemberId,
    members: heartsMembers,
    activeHand: includeHand
        ? HandView(
            handId: 'hand-5',
            actingMemberId: actingMemberId,
            ownCards: ownCards,
            legalActions: legalActions,
          )
        : null,
    gameScores: gameScores,
  );
}

/// One scenario: the session view the sync layer delivers and the
/// Hearts view the adapter reads for it.
typedef HeartsScenario = ({SessionView session, HeartsView view});

/// Mockup `ht-pass`: hand 5, pass left to Priya, Rowan to pass.
/// Match totals before the hand: Priya 33, Sam 21, Jo 25, Rowan 25.
HeartsScenario heartsPassScenario({
  List<bool> passed = const [false, false, false, false],
}) {
  final view = HeartsView(
    phase: HeartsPhase.HEARTS_PHASE_PASSING,
    passDirection: HeartsPassDirection.HEARTS_PASS_DIRECTION_LEFT,
    handNumber: 5,
    matchScores: [33, 21, 25, 25],
    targetScore: 100,
    leaderSeat: 1,
    turnSeat: 4,
    hand: _passHand,
    handSizes: [13, 13, 13, 13],
    takenPoints: [0, 0, 0, 0],
    passed: passed,
  );
  return (
    session: _session(
      actingMemberId: 'rowan',
      ownCards: _passHand,
      legalActions: [
        LegalAction(
          passCards: wire.CardSelection(
            eligibleCards: _passHand,
            minCards: 3,
            maxCards: 3,
          ),
        ),
      ],
    ),
    view: view,
  );
}

/// A hold hand: hand 4 passes nowhere, so the passing phase shows the
/// hold note and offers no pass action.
HeartsScenario heartsHoldScenario() {
  final view = HeartsView(
    phase: HeartsPhase.HEARTS_PHASE_PASSING,
    passDirection: HeartsPassDirection.HEARTS_PASS_DIRECTION_HOLD,
    handNumber: 4,
    matchScores: [33, 21, 25, 25],
    targetScore: 100,
    leaderSeat: 1,
    turnSeat: 4,
    hand: _passHand,
    handSizes: [13, 13, 13, 13],
    takenPoints: [0, 0, 0, 0],
    passed: [false, false, false, false],
  );
  return (
    session: _session(actingMemberId: 'rowan', ownCards: _passHand),
    view: view,
  );
}

/// Mockup `ht-play`: trick 8, ♣ led by Priya (10♣), Sam Q♣, Jo 6♣,
/// Rowan to play. Only 3♣ follows suit; every other card in Rowan's
/// hand is illegal with the module's "Must follow ♣" reason.
HeartsScenario heartsPlayScenario() {
  final threeClubs = _playHand[0];
  final view = HeartsView(
    phase: HeartsPhase.HEARTS_PHASE_PLAYING,
    passDirection: HeartsPassDirection.HEARTS_PASS_DIRECTION_LEFT,
    handNumber: 5,
    matchScores: [44, 26, 29, 31],
    targetScore: 100,
    leaderSeat: 1,
    turnSeat: 4,
    trick: [
      HeartsTrickCard(
        seat: 1,
        card: heartsCard(wire.Rank.RANK_TEN, wire.Suit.SUIT_CLUBS),
      ),
      HeartsTrickCard(
        seat: 2,
        card: heartsCard(wire.Rank.RANK_QUEEN, wire.Suit.SUIT_CLUBS),
      ),
      HeartsTrickCard(
        seat: 3,
        card: heartsCard(wire.Rank.RANK_SIX, wire.Suit.SUIT_CLUBS),
      ),
    ],
    trickNumber: 8,
    heartsBroken: false,
    hand: _playHand,
    cardLegality: [
      _legality(threeClubs),
      for (final card in _playHand.skip(1)) _mustFollow(card),
    ],
    handSizes: [5, 5, 5, 6],
    takenPoints: [3, 0, 4, 0],
    takenCounts: [2, 0, 2, 0],
    passed: [true, true, true, true],
  );
  return (
    session: _session(
      actingMemberId: 'rowan',
      ownCards: _playHand,
      legalActions: [
        LegalAction(
          playCards: wire.CardSelection(
            eligibleCards: [threeClubs],
            minCards: 1,
            maxCards: 1,
          ),
        ),
      ],
    ),
    view: view,
  );
}

/// Mockup `ht-trick`: trick 7, hearts broken, Jo led 4♥, Priya J♥,
/// Rowan played 8♥, Sam to play. Priya's J♥ is winning the trick.
HeartsScenario heartsTrickScenario() {
  final view = HeartsView(
    phase: HeartsPhase.HEARTS_PHASE_PLAYING,
    passDirection: HeartsPassDirection.HEARTS_PASS_DIRECTION_LEFT,
    handNumber: 5,
    matchScores: [44, 26, 29, 31],
    targetScore: 100,
    leaderSeat: 3,
    turnSeat: 2,
    trick: [
      HeartsTrickCard(
        seat: 3,
        card: heartsCard(wire.Rank.RANK_FOUR, wire.Suit.SUIT_HEARTS),
      ),
      HeartsTrickCard(
        seat: 1,
        card: heartsCard(wire.Rank.RANK_JACK, wire.Suit.SUIT_HEARTS),
      ),
      HeartsTrickCard(
        seat: 4,
        card: heartsCard(wire.Rank.RANK_EIGHT, wire.Suit.SUIT_HEARTS),
      ),
    ],
    trickNumber: 7,
    heartsBroken: true,
    hand: _playHand,
    cardLegality: _playHand.map(_legality).toList(),
    handSizes: [6, 7, 6, 6],
    takenPoints: [0, 0, 4, 0],
    takenCounts: [0, 0, 2, 0],
    passed: [true, true, true, true],
  );
  return (
    session: _session(actingMemberId: 'sam', ownCards: _playHand),
    view: view,
  );
}

/// Mockup `ht-score`: after hand 5 — Priya 11, Sam 5, Jo 4, Rowan 6;
/// totals Priya 44, Sam 26, Jo 29, Rowan 31. The hand is over, so the
/// session carries no active hand.
HeartsScenario heartsScoreScenario() {
  final view = HeartsView(
    phase: HeartsPhase.HEARTS_PHASE_COMPLETE,
    passDirection: HeartsPassDirection.HEARTS_PASS_DIRECTION_LEFT,
    handNumber: 5,
    matchScores: [44, 26, 29, 31],
    handScores: [11, 5, 4, 6],
    targetScore: 100,
    leaderSeat: 1,
    turnSeat: 0,
    handSizes: [0, 0, 0, 0],
    takenPoints: [11, 5, 4, 6],
    takenCounts: [6, 3, 3, 4],
    passed: [true, true, true, true],
  );
  return (
    session: _session(
      actingMemberId: '',
      includeHand: false,
      gameScores: [
        wire.GameScore(memberIds: ['priya'], points: Int64(44)),
        wire.GameScore(memberIds: ['sam'], points: Int64(26)),
        wire.GameScore(memberIds: ['jo'], points: Int64(29)),
        wire.GameScore(memberIds: ['rowan'], points: Int64(31)),
      ],
    ),
    view: view,
  );
}

/// The match winner screen: after hand 8 Rowan's total (87) is the
/// lowest and Sam has crossed 100, so the match is over and Rowan wins.
HeartsScenario heartsMatchScenario() {
  final view = HeartsView(
    phase: HeartsPhase.HEARTS_PHASE_COMPLETE,
    passDirection: HeartsPassDirection.HEARTS_PASS_DIRECTION_HOLD,
    handNumber: 8,
    matchScores: [98, 104, 101, 87],
    handScores: [11, 5, 4, 6],
    targetScore: 100,
    leaderSeat: 1,
    turnSeat: 0,
    handSizes: [0, 0, 0, 0],
    takenPoints: [11, 5, 4, 6],
    takenCounts: [6, 3, 3, 4],
    passed: [true, true, true, true],
    matchOver: true,
    winners: [4],
  );
  return (
    session: _session(actingMemberId: '', includeHand: false),
    view: view,
  );
}

/// The moon variant of the score screen: Jo took all 26 points, so Jo
/// scores −26 and everyone else scores 0 for the hand.
HeartsScenario heartsMoonScenario() {
  final view = HeartsView(
    phase: HeartsPhase.HEARTS_PHASE_COMPLETE,
    passDirection: HeartsPassDirection.HEARTS_PASS_DIRECTION_LEFT,
    handNumber: 5,
    matchScores: [33, 21, 25, 25],
    handScores: [0, 0, -26, 0],
    targetScore: 100,
    leaderSeat: 1,
    turnSeat: 0,
    handSizes: [0, 0, 0, 0],
    takenPoints: [0, 0, 26, 0],
    takenCounts: [0, 0, 13, 0],
    passed: [true, true, true, true],
    moonShooterSeat: 3,
  );
  return (
    session: _session(actingMemberId: '', includeHand: false),
    view: view,
  );
}

/// A fake transport holding one mutable scenario. Tests swap
/// [session] and [hearts] in [onApply] to script the next view.
class HeartsFakeServer implements TableReadTransport, TableCommandTransport {
  HeartsFakeServer({required this.session, required this.hearts});

  SessionView session;
  HeartsView hearts;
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

class _HeartsTokens implements TableTokenProvider {
  @override
  Future<String?> token({required bool refresh}) async => 'hearts-token';
}

/// Pumps a [TableScreen] with the Hearts adapter over [server] and
/// returns the sync objects so tests can script the next view. The
/// adapter's illegal-card explanation is wired as the table screen's
/// unplayable-card tap handler, as the owner does when mounting the
/// Hearts table.
Future<({TableReadSync reads, TableCommandSync commands})> showHeartsTable(
  WidgetTester tester,
  HeartsFakeServer server, {
  Brightness brightness = Brightness.light,
  double textScaleFactor = 1.0,
}) async {
  final reads = TableReadSync(
    sessionId: 'hearts-table',
    transport: server,
    tokens: _HeartsTokens(),
  );
  final commands = TableCommandSync(
    reads: reads,
    transport: server,
    tokens: _HeartsTokens(),
  );
  final adapter = HeartsTableAdapter(
    commands: commands,
    reads: reads,
    viewOf: (_) => server.hearts,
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
        onUnplayableCardTap: adapter.explainIllegalCard,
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
