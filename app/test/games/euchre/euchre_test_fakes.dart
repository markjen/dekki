import 'package:dekki/api/gen/dekki/card/v1/commands.pb.dart';
import 'package:dekki/api/gen/dekki/card/v1/common.pb.dart' as wire;
import 'package:dekki/api/gen/dekki/card/v1/euchre.pb.dart';
import 'package:dekki/api/gen/dekki/card/v1/history.pb.dart';
import 'package:dekki/api/gen/dekki/card/v1/table.pb.dart';
import 'package:dekki/api/table_command_sync.dart';
import 'package:dekki/api/table_read_sync.dart';
import 'package:dekki/core/core.dart';
import 'package:dekki/features/table/table_screen.dart';
import 'package:dekki/games/euchre/euchre_table_adapter.dart';
import 'package:fixnum/fixnum.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

/// The mockup hand (`docs/ui-mockups/index.html`, Euchre screens):
/// Rowan (the viewer) deals hand 8; Priya sits seat 1, Sam seat 2, Jo
/// seat 3. Teams are Rowan + Sam against Priya + Jo. The upcard is J♦
/// and Rowan's hand is 9♣ A♦ K♦ 10♥ Q♠.
wire.Card euchreCard(wire.Rank rank, wire.Suit suit) =>
    wire.Card(rank: rank, suit: suit);

final _upcard = euchreCard(wire.Rank.RANK_JACK, wire.Suit.SUIT_DIAMONDS);

final _roundOneHand = [
  euchreCard(wire.Rank.RANK_NINE, wire.Suit.SUIT_CLUBS),
  euchreCard(wire.Rank.RANK_ACE, wire.Suit.SUIT_DIAMONDS),
  euchreCard(wire.Rank.RANK_KING, wire.Suit.SUIT_DIAMONDS),
  euchreCard(wire.Rank.RANK_TEN, wire.Suit.SUIT_HEARTS),
  euchreCard(wire.Rank.RANK_QUEEN, wire.Suit.SUIT_SPADES),
];

List<MemberView> get euchreMembers => [
  MemberView(memberId: 'priya', displayName: 'Priya', seatNumber: 1),
  MemberView(memberId: 'sam', displayName: 'Sam', seatNumber: 2),
  MemberView(memberId: 'jo', displayName: 'Jo', seatNumber: 3),
  MemberView(memberId: 'rowan', displayName: 'Rowan', seatNumber: 4),
];

String euchreMemberIdForSeat(int seat) {
  return switch (seat) {
    1 => 'priya',
    2 => 'sam',
    3 => 'jo',
    _ => 'rowan',
  };
}

EuchreHandCard _handCard(
  wire.Card card, {
  bool isLeftBower = false,
  bool countsAsTrump = false,
}) => EuchreHandCard(
  card: card,
  isLeftBower: isLeftBower,
  countsAsTrump: countsAsTrump,
);

EuchreLegalMove _orderUpMove() => EuchreLegalMove(
  command: EuchreCommand(orderUp: wire.Empty()),
  explanation: "Order up: make diamonds (the upcard's suit) trump",
);

EuchreLegalMove _passMove(String explanation) => EuchreLegalMove(
  command: EuchreCommand(pass: wire.Empty()),
  explanation: explanation,
);

EuchreLegalMove _nameTrumpMove(wire.Suit suit) {
  final name = switch (suit) {
    wire.Suit.SUIT_CLUBS => 'clubs',
    wire.Suit.SUIT_DIAMONDS => 'diamonds',
    wire.Suit.SUIT_HEARTS => 'hearts',
    wire.Suit.SUIT_SPADES => 'spades',
    _ => 'trump',
  };
  return EuchreLegalMove(
    command: EuchreCommand(nameTrump: TrumpChoice(suit: suit)),
    explanation: 'Name $name as trump',
  );
}

EuchreLegalMove _discardMove(wire.Card card) => EuchreLegalMove(
  command: EuchreCommand(discard: card),
  explanation: 'Discard $card: you picked up the upcard and hold six cards',
);

EuchreLegalMove _goAloneMove() => EuchreLegalMove(
  command: EuchreCommand(goAlone: wire.Empty()),
  explanation: 'Go alone: play this hand without your partner',
);

EuchreLegalMove _playMove(wire.Card card, String explanation) =>
    EuchreLegalMove(
      command: EuchreCommand(playCard: card),
      explanation: explanation,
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
    sessionId: 'euchre-table',
    title: 'Euchre',
    stateVersion: Int64.ONE,
    eventCursor: Int64.ZERO,
    authorityEpoch: Int64.ONE,
    authority: wire.Authority.AUTHORITY_CLOUD,
    viewerMemberId: viewerMemberId,
    members: euchreMembers,
    activeHand: includeHand
        ? HandView(
            handId: 'hand-8',
            actingMemberId: actingMemberId,
            ownCards: ownCards,
            legalActions: legalActions,
          )
        : null,
    gameScores: gameScores,
  );
}

/// One scenario: the session view the sync layer delivers and the
/// Euchre view the adapter reads for it.
typedef EuchreScenario = ({SessionView session, EuchreView view});

/// Mockup `eu-call`: round 1, Rowan deals, Priya, Sam and Jo passed.
/// With [turnSeat] other than 4, another seat is to act and the viewer
/// has no legal moves.
EuchreScenario euchreRoundOneScenario({int turnSeat = 4}) {
  final view = EuchreView(
    phase: EuchrePhase.EUCHRE_PHASE_BID_ROUND_ONE,
    upcard: _upcard,
    dealerSeat: 4,
    turnSeat: turnSeat,
    hand: _roundOneHand.map(_handCard),
    teamTricks: [0, 0],
    targetScore: 10,
    legalMoves: turnSeat == 4
        ? [_orderUpMove(), _passMove('Pass: decline to make trump')]
        : const [],
  );
  return (
    session: _session(
      actingMemberId: euchreMemberIdForSeat(turnSeat),
      ownCards: _roundOneHand,
      legalActions: turnSeat == 4
          ? [
              LegalAction(passTurn: wire.Empty()),
              LegalAction(
                chooseTrump: TrumpOptions(
                  eligibleSuits: [wire.Suit.SUIT_DIAMONDS],
                  mayGoAlone: true,
                ),
              ),
            ]
          : const [],
    ),
    view: view,
  );
}

/// Round 2: name trump, any suit except the upcard's. The dealer and
/// turn seat are configurable so both the open round and the
/// stick-the-dealer case (dealer to act, no pass) can be built.
EuchreScenario euchreRoundTwoScenario({
  int dealerSeat = 1,
  int turnSeat = 4,
  bool includePass = true,
}) {
  final suits = [
    wire.Suit.SUIT_CLUBS,
    wire.Suit.SUIT_HEARTS,
    wire.Suit.SUIT_SPADES,
  ];
  final view = EuchreView(
    phase: EuchrePhase.EUCHRE_PHASE_BID_ROUND_TWO,
    upcard: _upcard,
    dealerSeat: dealerSeat,
    turnSeat: turnSeat,
    hand: _roundOneHand.map(_handCard),
    teamTricks: [0, 0],
    targetScore: 10,
    legalMoves: turnSeat == 4
        ? [
            for (final suit in suits) _nameTrumpMove(suit),
            if (includePass) _passMove('Pass: decline to make trump'),
          ]
        : const [],
  );
  return (
    session: _session(
      actingMemberId: euchreMemberIdForSeat(turnSeat),
      ownCards: _roundOneHand,
      legalActions: turnSeat == 4
          ? [
              LegalAction(
                chooseTrump: TrumpOptions(
                  eligibleSuits: suits,
                  mayGoAlone: true,
                ),
              ),
              if (includePass) LegalAction(passTurn: wire.Empty()),
            ]
          : const [],
    ),
    view: view,
  );
}

/// Mockup `eu-discard`: Rowan picked up J♦ and holds six cards.
EuchreScenario euchreDiscardScenario() {
  final six = [
    _roundOneHand[0],
    _roundOneHand[1],
    _roundOneHand[2],
    _upcard,
    _roundOneHand[3],
    _roundOneHand[4],
  ];
  final view = EuchreView(
    phase: EuchrePhase.EUCHRE_PHASE_DEALER_DISCARD,
    trump: wire.Suit.SUIT_DIAMONDS,
    dealerSeat: 4,
    turnSeat: 4,
    makerSeat: 4,
    hand: [
      _handCard(six[0]),
      _handCard(six[1], countsAsTrump: true),
      _handCard(six[2], countsAsTrump: true),
      _handCard(six[3], countsAsTrump: true),
      _handCard(six[4]),
      _handCard(six[5]),
    ],
    teamTricks: [0, 0],
    targetScore: 10,
    legalMoves: six.map(_discardMove).toList(),
  );
  return (
    session: _session(
      actingMemberId: 'rowan',
      ownCards: six,
      legalActions: [
        LegalAction(
          discard: wire.CardSelection(
            eligibleCards: six,
            minCards: 1,
            maxCards: 1,
          ),
        ),
      ],
    ),
    view: view,
  );
}

/// The declare-alone step: Rowan made ♦ trump and decides whether Sam
/// sits out.
EuchreScenario euchreDeclareAloneScenario() {
  final view = EuchreView(
    phase: EuchrePhase.EUCHRE_PHASE_DECLARE_ALONE,
    trump: wire.Suit.SUIT_DIAMONDS,
    dealerSeat: 4,
    turnSeat: 4,
    makerSeat: 4,
    hand: _roundOneHand.map(
      (card) =>
          _handCard(card, countsAsTrump: card.suit == wire.Suit.SUIT_DIAMONDS),
    ),
    teamTricks: [0, 0],
    targetScore: 10,
    legalMoves: [_goAloneMove(), _passMove('Play with your partner')],
  );
  return (
    session: _session(actingMemberId: 'rowan', ownCards: _roundOneHand),
    view: view,
  );
}

/// Mockup `eu-trick`: trick 3, ♦ trump, Sam led 9♥, Jo trumped with the
/// left bower J♥, Rowan must follow ♥ and holds only 10♥.
EuchreScenario euchreTrickScenario() {
  final hand = [
    euchreCard(wire.Rank.RANK_ACE, wire.Suit.SUIT_DIAMONDS),
    euchreCard(wire.Rank.RANK_TEN, wire.Suit.SUIT_HEARTS),
    euchreCard(wire.Rank.RANK_QUEEN, wire.Suit.SUIT_SPADES),
  ];
  final tenHearts = hand[1];
  final view = EuchreView(
    phase: EuchrePhase.EUCHRE_PHASE_PLAY,
    trump: wire.Suit.SUIT_DIAMONDS,
    dealerSeat: 4,
    turnSeat: 4,
    makerSeat: 4,
    hand: [
      _handCard(hand[0], countsAsTrump: true),
      _handCard(hand[1]),
      _handCard(hand[2]),
    ],
    currentTrick: [
      euchreCard(wire.Rank.RANK_NINE, wire.Suit.SUIT_HEARTS),
      euchreCard(wire.Rank.RANK_JACK, wire.Suit.SUIT_HEARTS),
    ],
    teamTricks: [0, 2],
    targetScore: 10,
    legalMoves: [
      _playMove(tenHearts, 'Play $tenHearts: it follows the led suit'),
    ],
  );
  return (
    session: _session(
      actingMemberId: 'rowan',
      ownCards: hand,
      legalActions: [
        LegalAction(
          playCards: wire.CardSelection(
            eligibleCards: [tenHearts],
            minCards: 1,
            maxCards: 1,
          ),
        ),
      ],
    ),
    view: view,
  );
}

/// Mockup `eu-score`: Rowan called ♦ and took 4 of 5 for +1; the match
/// stands at 7–5 with a target of 10. The hand is over, so the session
/// carries no active hand.
EuchreScenario euchreScoreScenario() {
  final view = EuchreView(
    phase: EuchrePhase.EUCHRE_PHASE_COMPLETE,
    trump: wire.Suit.SUIT_DIAMONDS,
    dealerSeat: 4,
    turnSeat: 0,
    makerSeat: 4,
    teamTricks: [1, 4],
    handPoints: [0, 1],
    targetScore: 10,
  );
  return (
    session: _session(
      actingMemberId: '',
      includeHand: false,
      gameScores: [
        wire.GameScore(memberIds: ['rowan', 'sam'], points: Int64(7)),
        wire.GameScore(memberIds: ['priya', 'jo'], points: Int64(5)),
      ],
    ),
    view: view,
  );
}

/// The redeal variant of the complete phase: everyone passed out.
EuchreScenario euchreThrownInScenario() {
  final view = EuchreView(
    phase: EuchrePhase.EUCHRE_PHASE_COMPLETE,
    dealerSeat: 4,
    turnSeat: 0,
    teamTricks: [0, 0],
    targetScore: 10,
    thrownIn: true,
  );
  return (
    session: _session(actingMemberId: '', includeHand: false),
    view: view,
  );
}

/// Trick play with the left bower in the viewer's hand: J♥ must stay in
/// its printed-suit position in the fan, among the hearts, even though
/// it counts as ♦ trump. Priya leads trick 1, so the viewer is not to
/// act and no trick cards are on the table yet.
EuchreScenario euchreLeftBowerFanScenario() {
  final hand = [
    euchreCard(wire.Rank.RANK_ACE, wire.Suit.SUIT_DIAMONDS),
    euchreCard(wire.Rank.RANK_JACK, wire.Suit.SUIT_HEARTS),
    euchreCard(wire.Rank.RANK_TEN, wire.Suit.SUIT_HEARTS),
    euchreCard(wire.Rank.RANK_QUEEN, wire.Suit.SUIT_SPADES),
  ];
  final view = EuchreView(
    phase: EuchrePhase.EUCHRE_PHASE_PLAY,
    trump: wire.Suit.SUIT_DIAMONDS,
    dealerSeat: 4,
    turnSeat: 1,
    makerSeat: 4,
    hand: [
      _handCard(hand[0], countsAsTrump: true),
      _handCard(hand[1], isLeftBower: true, countsAsTrump: true),
      _handCard(hand[2]),
      _handCard(hand[3]),
    ],
    teamTricks: [0, 0],
    targetScore: 10,
  );
  return (
    session: _session(actingMemberId: 'priya', ownCards: hand),
    view: view,
  );
}

/// Going alone in play: Rowan made ♦ trump and plays without Sam. Priya
/// leads trick 1. With [viewerMemberId] `sam`, the viewer is the
/// sitting-out partner holding all five cards.
EuchreScenario euchreAlonePlayScenario({String viewerMemberId = 'rowan'}) {
  final makerHand = [
    euchreCard(wire.Rank.RANK_ACE, wire.Suit.SUIT_DIAMONDS),
    euchreCard(wire.Rank.RANK_KING, wire.Suit.SUIT_DIAMONDS),
    euchreCard(wire.Rank.RANK_QUEEN, wire.Suit.SUIT_SPADES),
  ];
  final sitterHand = _roundOneHand;
  final isSitter = viewerMemberId == 'sam';
  final hand = isSitter ? sitterHand : makerHand;
  final view = EuchreView(
    phase: EuchrePhase.EUCHRE_PHASE_PLAY,
    trump: wire.Suit.SUIT_DIAMONDS,
    dealerSeat: 4,
    turnSeat: 1,
    makerSeat: 4,
    aloneSeat: 4,
    hand: hand.map(
      (card) =>
          _handCard(card, countsAsTrump: card.suit == wire.Suit.SUIT_DIAMONDS),
    ),
    teamTricks: [0, 0],
    targetScore: 10,
  );
  return (
    session: _session(
      actingMemberId: 'priya',
      viewerMemberId: viewerMemberId,
      ownCards: hand,
    ),
    view: view,
  );
}

/// The defend-alone step: Rowan made ♦ trump and went alone, and Priya,
/// the first defender to Rowan's left, decides whether to defend alone.
/// [viewerMemberId] picks who watches.
EuchreScenario euchreDefendAloneScenario({String viewerMemberId = 'priya'}) {
  final view = EuchreView(
    phase: EuchrePhase.EUCHRE_PHASE_DECLARE_DEFEND_ALONE,
    trump: wire.Suit.SUIT_DIAMONDS,
    dealerSeat: 4,
    turnSeat: 1,
    makerSeat: 4,
    aloneSeat: 4,
    hand: _roundOneHand.map(
      (card) =>
          _handCard(card, countsAsTrump: card.suit == wire.Suit.SUIT_DIAMONDS),
    ),
    teamTricks: [0, 0],
    targetScore: 10,
    legalMoves: viewerMemberId == 'priya'
        ? [
            EuchreLegalMove(
              command: EuchreCommand(goAlone: wire.Empty()),
              explanation:
                  'Defend alone: your partner sits out and you play the '
                  'maker one on one',
            ),
            _passMove('Play with your partner'),
          ]
        : const [],
  );
  return (
    session: _session(
      actingMemberId: 'priya',
      viewerMemberId: viewerMemberId,
      ownCards: _roundOneHand,
    ),
    view: view,
  );
}

/// Both sides alone in play: Rowan went alone and Priya defends alone, so
/// Sam and Jo sit out. Priya leads trick 1; Rowan watches.
EuchreScenario euchreLoneDefenderPlayScenario() {
  final hand = [
    euchreCard(wire.Rank.RANK_ACE, wire.Suit.SUIT_DIAMONDS),
    euchreCard(wire.Rank.RANK_KING, wire.Suit.SUIT_DIAMONDS),
    euchreCard(wire.Rank.RANK_QUEEN, wire.Suit.SUIT_SPADES),
  ];
  final view = EuchreView(
    phase: EuchrePhase.EUCHRE_PHASE_PLAY,
    trump: wire.Suit.SUIT_DIAMONDS,
    dealerSeat: 4,
    turnSeat: 1,
    makerSeat: 4,
    aloneSeat: 4,
    defendAloneSeat: 1,
    hand: hand.map(
      (card) =>
          _handCard(card, countsAsTrump: card.suit == wire.Suit.SUIT_DIAMONDS),
    ),
    teamTricks: [0, 0],
    targetScore: 10,
  );
  return (
    session: _session(actingMemberId: 'priya', ownCards: hand),
    view: view,
  );
}

/// A fake transport holding one mutable scenario. Tests swap
/// [session] and [euchre] in [onApply] to script the next view.
class EuchreFakeServer implements TableReadTransport, TableCommandTransport {
  EuchreFakeServer({required this.session, required this.euchre});

  SessionView session;
  EuchreView euchre;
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

class _EuchreTokens implements TableTokenProvider {
  @override
  Future<String?> token({required bool refresh}) async => 'euchre-token';
}

/// Pumps a [TableScreen] with the Euchre adapter over [server] and
/// returns the sync objects so tests can script the next view.
Future<({TableReadSync reads, TableCommandSync commands})> showEuchreTable(
  WidgetTester tester,
  EuchreFakeServer server, {
  Brightness brightness = Brightness.light,
  double textScaleFactor = 1.0,
}) async {
  final reads = TableReadSync(
    sessionId: 'euchre-table',
    transport: server,
    tokens: _EuchreTokens(),
  );
  final commands = TableCommandSync(
    reads: reads,
    transport: server,
    tokens: _EuchreTokens(),
  );
  final adapter = EuchreTableAdapter(
    commands: commands,
    reads: reads,
    viewOf: (_) => server.euchre,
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
