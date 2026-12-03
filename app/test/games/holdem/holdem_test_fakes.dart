import 'dart:async';

import 'package:dekki/api/gen/dekki/card/v1/commands.pb.dart';
import 'package:dekki/api/gen/dekki/card/v1/common.pb.dart' as wire;
import 'package:dekki/api/gen/dekki/card/v1/history.pb.dart';
import 'package:dekki/api/gen/dekki/card/v1/holdem.pb.dart';
import 'package:dekki/api/gen/dekki/card/v1/table.pb.dart';
import 'package:dekki/api/table_command_sync.dart';
import 'package:dekki/api/table_read_sync.dart';
import 'package:dekki/core/core.dart';
import 'package:dekki/features/table/table_screen.dart';
import 'package:dekki/games/holdem/holdem_table_adapter.dart';
import 'package:fixnum/fixnum.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:protobuf/protobuf.dart';

/// The mockup hands (`docs/ui-mockups/index.html`, Hold'em screens):
/// Rowan (the viewer) sits seat 6 at "Friday cards", blinds 10/20.
/// Priya sits seat 1, Sam seat 2, Jo seat 3, Mia seat 4, Leo seat 5
/// and deals. Rowan's hand is A♣ A♦; the flop is 7♣ K♦ 2♠.
///
/// The numbers are self-consistent under the view's semantics
/// (street commitments are current-street only; pots carry total
/// contributions), so they differ from the mockup wherever the mockup
/// shows total-hand contributions ("In this hand"), which the view
/// does not carry.
wire.Card hCard(wire.Rank rank, wire.Suit suit) =>
    wire.Card(rank: rank, suit: suit);

final _flop = [
  hCard(wire.Rank.RANK_SEVEN, wire.Suit.SUIT_CLUBS),
  hCard(wire.Rank.RANK_KING, wire.Suit.SUIT_DIAMONDS),
  hCard(wire.Rank.RANK_TWO, wire.Suit.SUIT_SPADES),
];

final _aces = [
  hCard(wire.Rank.RANK_ACE, wire.Suit.SUIT_CLUBS),
  hCard(wire.Rank.RANK_ACE, wire.Suit.SUIT_DIAMONDS),
];

List<MemberView> get holdemMembers => [
  MemberView(
    memberId: 'priya',
    displayName: 'Priya',
    seatNumber: 1,
    stack: Int64(940),
  ),
  MemberView(
    memberId: 'sam',
    displayName: 'Sam',
    seatNumber: 2,
    stack: Int64(940),
  ),
  MemberView(
    memberId: 'jo',
    displayName: 'Jo',
    seatNumber: 3,
    stack: Int64(610),
  ),
  MemberView(
    memberId: 'mia',
    displayName: 'Mia',
    seatNumber: 4,
    stack: Int64(850),
  ),
  MemberView(
    memberId: 'leo',
    displayName: 'Leo',
    seatNumber: 5,
    stack: Int64(700),
  ),
  MemberView(
    memberId: 'rowan',
    displayName: 'Rowan',
    seatNumber: 6,
    stack: Int64(760),
  ),
];

List<MemberView> get holdemTenMembers => [
  MemberView(
    memberId: 'ana',
    displayName: 'Ana',
    seatNumber: 1,
    stack: Int64(1050),
  ),
  MemberView(
    memberId: 'priya',
    displayName: 'Priya',
    seatNumber: 2,
    stack: Int64(1210),
  ),
  MemberView(
    memberId: 'theo',
    displayName: 'Theo',
    seatNumber: 3,
    stack: Int64(830),
  ),
  MemberView(
    memberId: 'jo',
    displayName: 'Jo',
    seatNumber: 4,
    stack: Int64(610),
  ),
  MemberView(
    memberId: 'rowan',
    displayName: 'Rowan',
    seatNumber: 5,
    stack: Int64(760),
  ),
  MemberView(
    memberId: 'ben',
    displayName: 'Ben',
    seatNumber: 6,
    stack: Int64(455),
  ),
  MemberView(
    memberId: 'sam',
    displayName: 'Sam',
    seatNumber: 7,
    stack: Int64(940),
  ),
  MemberView(
    memberId: 'cleo',
    displayName: 'Cleo',
    seatNumber: 8,
    stack: Int64(1480),
  ),
  MemberView(
    memberId: 'mia',
    displayName: 'Mia',
    seatNumber: 9,
    stack: Int64(880),
  ),
  MemberView(
    memberId: 'leo',
    displayName: 'Leo',
    seatNumber: 10,
    stack: Int64(720),
  ),
];

String holdemMemberIdForSeat(int seat) {
  return switch (seat) {
    1 => 'priya',
    2 => 'sam',
    3 => 'jo',
    4 => 'mia',
    5 => 'leo',
    _ => 'rowan',
  };
}

wire.MemberAmount _commit(String memberId, int amount) =>
    wire.MemberAmount(memberId: memberId, amount: Int64(amount));

HoldEmLegalAction _foldAction() => HoldEmLegalAction(fold: wire.Empty());

HoldEmLegalAction _checkAction() => HoldEmLegalAction(check_1: wire.Empty());

HoldEmLegalAction _callAction(int additional) =>
    HoldEmLegalAction(call: CallOption(additionalChips: Int64(additional)));

HoldEmLegalAction _wagerAction(int min, int max) => HoldEmLegalAction(
  wager: WagerOption(minStreetTotal: Int64(min), maxStreetTotal: Int64(max)),
);

HoldEmLegalAction _allInAction(int total) =>
    HoldEmLegalAction(allIn: AllInOption(streetTotal: Int64(total)));

SessionView _session({
  required String actingMemberId,
  List<MemberView>? members,
  String viewerMemberId = 'rowan',
  Int64? viewerStack,
  List<wire.Card> ownCards = const [],
  bool includeHand = true,
}) {
  final seated = members ?? holdemMembers;
  final resolved = viewerStack == null
      ? seated
      : [
          for (final member in seated)
            if (member.memberId == viewerMemberId)
              MemberView(
                memberId: member.memberId,
                displayName: member.displayName,
                seatNumber: member.seatNumber,
                stack: viewerStack,
              )
            else
              member,
        ];
  return SessionView(
    sessionId: 'holdem-table',
    title: 'Friday cards',
    stateVersion: Int64.ONE,
    eventCursor: Int64.ZERO,
    authorityEpoch: Int64.ONE,
    authority: wire.Authority.AUTHORITY_CLOUD,
    viewerMemberId: viewerMemberId,
    members: resolved,
    activeHand: includeHand
        ? HandView(
            handId: 'hand-12',
            actingMemberId: actingMemberId,
            ownCards: ownCards,
          )
        : null,
  );
}

/// One scenario: the session view the sync layer delivers and the
/// Hold'em view the adapter reads for it.
typedef HoldemScenario = ({SessionView session, HoldEmView view});

/// Mockup `he-table`: hand 12, flop, Sam to act. Priya and Sam are in
/// for 30; Jo committed 30 on the flop and folded. Pot 180.
HoldemScenario holdemTableScenario({int turnSeat = 2}) {
  final view = HoldEmView(
    phase: HoldEmPhase.HOLD_EM_PHASE_FLOP,
    buttonSeat: 5,
    smallBlindSeat: 1,
    bigBlindSeat: 2,
    turnSeat: turnSeat,
    currentBet: Int64(30),
    lastFullRaise: Int64(30),
    smallBlind: Int64(10),
    bigBlind: Int64(20),
    board: _flop,
    ownCards: _aces,
    pots: [
      Pot(
        amount: Int64(180),
        eligibleMemberIds: ['priya', 'sam', 'mia', 'leo', 'rowan'],
      ),
    ],
    legalActions: const [],
    streetCommitments: [
      _commit('priya', 30),
      _commit('sam', 30),
      _commit('jo', 30),
    ],
  );
  return (
    session: _session(
      actingMemberId: holdemMemberIdForSeat(turnSeat),
      ownCards: _aces,
    ),
    view: view,
  );
}

/// Mockup `he-full`: 10 seats, flop, Sam (seat 7) to act. Priya and
/// Cleo are in for 30; Jo committed 30 and folded. Pot 240.
HoldemScenario holdemFullTableScenario() {
  final view = HoldEmView(
    phase: HoldEmPhase.HOLD_EM_PHASE_FLOP,
    buttonSeat: 6,
    smallBlindSeat: 7,
    bigBlindSeat: 8,
    turnSeat: 7,
    currentBet: Int64(30),
    lastFullRaise: Int64(30),
    smallBlind: Int64(10),
    bigBlind: Int64(20),
    board: _flop,
    ownCards: _aces,
    pots: [
      Pot(
        amount: Int64(240),
        eligibleMemberIds: [
          'ana',
          'priya',
          'theo',
          'rowan',
          'ben',
          'sam',
          'cleo',
          'mia',
          'leo',
        ],
      ),
    ],
    legalActions: const [],
    streetCommitments: [
      _commit('priya', 30),
      _commit('jo', 30),
      _commit('cleo', 30),
    ],
  );
  return (
    session: _session(
      actingMemberId: 'sam',
      members: holdemTenMembers,
      ownCards: _aces,
    ),
    view: view,
  );
}

/// Mockup `he-full` at 9 seats: the 10-seat table without Leo.
HoldemScenario holdemNineTableScenario() {
  final full = holdemFullTableScenario();
  final members = [
    for (final member in holdemTenMembers)
      if (member.memberId != 'leo') member,
  ];
  final view = full.view.deepCopy()..pots[0].eligibleMemberIds.remove('leo');
  return (
    session: _session(actingMemberId: 'sam', members: members, ownCards: _aces),
    view: view,
  );
}

/// Mockup `he-hand` / `he-bet`: hand 12, flop, Rowan to act. Call 30,
/// raise to 60–760, all-in 760.
HoldemScenario holdemYourTurnScenario() {
  final table = holdemTableScenario(turnSeat: 6);
  final view = table.view.deepCopy()
    ..turnSeat = 6
    ..legalActions.addAll([
      _foldAction(),
      _callAction(30),
      _wagerAction(60, 760),
      _allInAction(760),
    ]);
  return (
    session: _session(actingMemberId: 'rowan', ownCards: _aces),
    view: view,
  );
}

/// Rowan to act with nothing due: check or bet 20–760.
HoldemScenario holdemCheckScenario() {
  final table = holdemTableScenario(turnSeat: 6);
  final view = table.view.deepCopy()
    ..turnSeat = 6
    ..currentBet = Int64.ZERO
    ..lastFullRaise = Int64(20)
    ..legalActions.addAll([
      _checkAction(),
      _wagerAction(20, 760),
      _allInAction(760),
    ])
    ..streetCommitments.clear();
  return (
    session: _session(actingMemberId: 'rowan', ownCards: _aces),
    view: view,
  );
}

/// Mockup `he-side`: hand 14, turn, all-in runout. Mia is all-in for
/// 455; Priya and Rowan matched 575. Sam, Jo and Leo committed 30 on
/// the turn and folded. Main 1,455 (Mia, Priya, you), side 240
/// (Priya, you). No one can act.
HoldemScenario holdemSidePotsScenario() {
  final board = [
    hCard(wire.Rank.RANK_QUEEN, wire.Suit.SUIT_HEARTS),
    hCard(wire.Rank.RANK_EIGHT, wire.Suit.SUIT_CLUBS),
    hCard(wire.Rank.RANK_THREE, wire.Suit.SUIT_DIAMONDS),
    hCard(wire.Rank.RANK_QUEEN, wire.Suit.SUIT_SPADES),
  ];
  final hand = [
    hCard(wire.Rank.RANK_JACK, wire.Suit.SUIT_CLUBS),
    hCard(wire.Rank.RANK_JACK, wire.Suit.SUIT_HEARTS),
  ];
  final view = HoldEmView(
    phase: HoldEmPhase.HOLD_EM_PHASE_TURN,
    buttonSeat: 5,
    smallBlindSeat: 1,
    bigBlindSeat: 2,
    turnSeat: 0,
    currentBet: Int64(575),
    lastFullRaise: Int64(120),
    smallBlind: Int64(10),
    bigBlind: Int64(20),
    board: board,
    ownCards: hand,
    pots: [
      Pot(amount: Int64(1455), eligibleMemberIds: ['mia', 'priya', 'rowan']),
      Pot(amount: Int64(240), eligibleMemberIds: ['priya', 'rowan']),
    ],
    legalActions: const [],
    streetCommitments: [
      _commit('priya', 575),
      _commit('sam', 30),
      _commit('jo', 30),
      _commit('mia', 455),
      _commit('leo', 30),
      _commit('rowan', 575),
    ],
  );
  final members = [
    for (final member in holdemMembers)
      if (member.memberId == 'priya')
        MemberView(
          memberId: 'priya',
          displayName: 'Priya',
          seatNumber: 1,
          stack: Int64(545),
        )
      else if (member.memberId == 'mia')
        MemberView(
          memberId: 'mia',
          displayName: 'Mia',
          seatNumber: 4,
          stack: Int64.ZERO,
        )
      else if (member.memberId == 'rowan')
        MemberView(
          memberId: 'rowan',
          displayName: 'Rowan',
          seatNumber: 6,
          stack: Int64(575),
        )
      else
        member,
  ];
  return (
    session: _session(actingMemberId: '', members: members, ownCards: hand),
    view: view,
  );
}

/// Mockup `he-show`: hand 12, showdown. Priya shows K♠ Q♠ (pair of
/// Kings), Sam shows 9♥ 9♣ (three 9s), Rowan shows A♣ A♦ (three Aces)
/// and wins the 510 pot. Mia and Leo folded on the flop.
HoldemScenario holdemShowdownScenario() {
  final board = [
    ..._flop,
    hCard(wire.Rank.RANK_ACE, wire.Suit.SUIT_HEARTS),
    hCard(wire.Rank.RANK_NINE, wire.Suit.SUIT_DIAMONDS),
  ];
  final view = HoldEmView(
    phase: HoldEmPhase.HOLD_EM_PHASE_SHOWDOWN,
    buttonSeat: 5,
    smallBlindSeat: 1,
    bigBlindSeat: 2,
    turnSeat: 0,
    currentBet: Int64(120),
    lastFullRaise: Int64(60),
    smallBlind: Int64(10),
    bigBlind: Int64(20),
    board: board,
    ownCards: _aces,
    pots: [
      Pot(amount: Int64(510), eligibleMemberIds: ['priya', 'sam', 'rowan']),
    ],
    legalActions: const [],
    streetCommitments: [
      _commit('priya', 120),
      _commit('sam', 120),
      _commit('rowan', 120),
    ],
    reveals: [
      HoldEmReveal(
        seat: 1,
        holeCards: [
          hCard(wire.Rank.RANK_KING, wire.Suit.SUIT_SPADES),
          hCard(wire.Rank.RANK_QUEEN, wire.Suit.SUIT_SPADES),
        ],
        handName: 'Pair of Kings',
        shown: true,
      ),
      HoldEmReveal(
        seat: 2,
        holeCards: [
          hCard(wire.Rank.RANK_NINE, wire.Suit.SUIT_HEARTS),
          hCard(wire.Rank.RANK_NINE, wire.Suit.SUIT_CLUBS),
        ],
        handName: 'Three 9s',
        shown: true,
      ),
      HoldEmReveal(
        seat: 6,
        holeCards: _aces,
        handName: 'Three Aces',
        shown: true,
      ),
    ],
    awards: [HoldEmAward(seat: 6, amount: Int64(510))],
  );
  return (
    session: _session(actingMemberId: '', ownCards: _aces, includeHand: false),
    view: view,
  );
}

/// Two-pot showdown where the amounts force the attribution: Priya is
/// eligible for both pots, Mia for the main only. Mia's 50 can only
/// come from the main, so the rest of the main (150) and the whole
/// side (100) are forced to Priya.
HoldemScenario holdemForcedShowdownScenario() {
  final board = [
    ..._flop,
    hCard(wire.Rank.RANK_ACE, wire.Suit.SUIT_HEARTS),
    hCard(wire.Rank.RANK_NINE, wire.Suit.SUIT_DIAMONDS),
  ];
  final view = HoldEmView(
    phase: HoldEmPhase.HOLD_EM_PHASE_SHOWDOWN,
    buttonSeat: 5,
    smallBlindSeat: 1,
    bigBlindSeat: 2,
    turnSeat: 0,
    currentBet: Int64(120),
    lastFullRaise: Int64(60),
    smallBlind: Int64(10),
    bigBlind: Int64(20),
    board: board,
    ownCards: _aces,
    pots: [
      Pot(amount: Int64(200), eligibleMemberIds: ['priya', 'mia']),
      Pot(amount: Int64(100), eligibleMemberIds: ['priya']),
    ],
    legalActions: const [],
    streetCommitments: [
      _commit('priya', 120),
      _commit('mia', 120),
      _commit('rowan', 120),
    ],
    reveals: [
      HoldEmReveal(
        seat: 1,
        holeCards: [
          hCard(wire.Rank.RANK_KING, wire.Suit.SUIT_SPADES),
          hCard(wire.Rank.RANK_QUEEN, wire.Suit.SUIT_SPADES),
        ],
        handName: 'Pair of Kings',
        shown: true,
      ),
      HoldEmReveal(
        seat: 4,
        holeCards: [
          hCard(wire.Rank.RANK_NINE, wire.Suit.SUIT_HEARTS),
          hCard(wire.Rank.RANK_NINE, wire.Suit.SUIT_CLUBS),
        ],
        handName: 'Three 9s',
        shown: true,
      ),
    ],
    awards: [
      HoldEmAward(seat: 1, amount: Int64(250)),
      HoldEmAward(seat: 4, amount: Int64(50)),
    ],
  );
  return (
    session: _session(actingMemberId: '', ownCards: _aces, includeHand: false),
    view: view,
  );
}

/// The hand ends by fold win: everyone else folded, Rowan takes 180.
HoldemScenario holdemFoldWinScenario() {
  final table = holdemTableScenario(turnSeat: 0);
  final view = table.view.deepCopy()
    ..phase = HoldEmPhase.HOLD_EM_PHASE_COMPLETE
    ..turnSeat = 0
    ..legalActions.clear()
    ..awards.add(HoldEmAward(seat: 6, amount: Int64(180)))
    ..foldWinSeat = 6;
  return (
    session: _session(actingMemberId: '', ownCards: _aces, includeHand: false),
    view: view,
  );
}

/// The same scenario with the live table stream's settled pots on the
/// session's active hand and the Hold'em view's awards cleared, so a
/// test proves the adapter reads the winners from the live stream
/// rather than the view's awards.
HoldemScenario holdemLiveSettled(HoldemScenario scenario, List<Pot> pots) {
  final session = scenario.session.deepCopy()
    ..activeHand = HandView(handId: 'settled', stage: 'complete', pots: pots);
  final view = scenario.view.deepCopy()..awards.clear();
  return (session: session, view: view);
}

/// Mockup `he-stale`: the table after Mia raised to 60 — the view a
/// refused wager refreshes to. Call 60, raise to 90–760, draft 120
/// still legal. Pot 270.
HoldemScenario holdemStaleScenario() {
  final table = holdemTableScenario(turnSeat: 6);
  final view = table.view.deepCopy()
    ..turnSeat = 6
    ..currentBet = Int64(60)
    ..lastFullRaise = Int64(30)
    ..pots.clear()
    ..pots.add(
      Pot(
        amount: Int64(270),
        eligibleMemberIds: ['priya', 'sam', 'mia', 'leo', 'rowan'],
      ),
    )
    ..legalActions.addAll([
      _foldAction(),
      _callAction(60),
      _wagerAction(90, 760),
      _allInAction(760),
    ])
    ..streetCommitments.add(_commit('mia', 60));
  return (
    session: _session(actingMemberId: 'rowan', ownCards: _aces),
    view: view,
  );
}

/// Mockup `zero`: Rowan sits seat 6 with no chips while hand 12
/// plays on. Sam is to act; Rowan watches.
HoldemScenario holdemZeroStackScenario() {
  final table = holdemTableScenario();
  return (
    session: _session(
      actingMemberId: 'sam',
      ownCards: _aces,
      viewerStack: Int64.ZERO,
    ),
    view: table.view,
  );
}

/// A fake transport holding one mutable scenario. Tests swap
/// [session] and [holdem] in [onApply] to script the next view, set
/// [commandFailure] to refuse a command, or gate [applyGate] to hold a
/// command in flight.
class HoldemFakeServer implements TableReadTransport, TableCommandTransport {
  HoldemFakeServer({required this.session, required this.holdem});

  SessionView session;
  HoldEmView holdem;
  final requests = <ApplyCommandRequest>[];
  void Function(ApplyCommandRequest request)? onApply;
  TableCommandFailure? commandFailure;
  Completer<void>? applyGate;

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
    final gate = applyGate;
    if (gate != null) {
      await gate.future;
    }
    final failure = commandFailure;
    if (failure != null) {
      throw failure;
    }
    return ApplyCommandResponse(
      committedStateVersion: session.stateVersion,
      committedEventCursor: session.eventCursor,
      session: session,
    );
  }
}

class _HoldemTokens implements TableTokenProvider {
  @override
  Future<String?> token({required bool refresh}) async => 'holdem-token';
}

/// Pumps a [TableScreen] with the Hold'em adapter over [server] and
/// returns the sync objects so tests can script the next view.
Future<({TableReadSync reads, TableCommandSync commands})> showHoldemTable(
  WidgetTester tester,
  HoldemFakeServer server, {
  Brightness brightness = Brightness.light,
  double textScaleFactor = 1.0,
  TableSeatCount seatCount = TableSeatCount.six,
}) async {
  final reads = TableReadSync(
    sessionId: 'holdem-table',
    transport: server,
    tokens: _HoldemTokens(),
  );
  final commands = TableCommandSync(
    reads: reads,
    transport: server,
    tokens: _HoldemTokens(),
  );
  final adapter = HoldemTableAdapter(
    commands: commands,
    reads: reads,
    viewOf: (_) => server.holdem,
  );
  // Phone viewport, as in the golden tests: the betting panel must fit
  // the felt without scrolling the submit button out of reach.
  tester.view.physicalSize = const Size(390, 844);
  tester.view.devicePixelRatio = 1.0;
  addTearDown(tester.view.reset);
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
      home: TableScreen(sync: reads, seatCount: seatCount, adapter: adapter),
    ),
  );
  await tester.pumpAndSettle();
  addTearDown(() async {
    await tester.pumpWidget(const SizedBox.shrink());
    await reads.dispose();
  });
  return (reads: reads, commands: commands);
}

/// The submitted Hold'em command from a recorded request.
HoldEmCommand submittedHoldem(ApplyCommandRequest request) =>
    request.act.holdEm;
