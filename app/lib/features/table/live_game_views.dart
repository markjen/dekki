/// Per-game table views derived from the live `HandView` (#541).
///
/// The table adapters (#89–#92) render a per-game view (`HeartsView`,
/// `HoldEmView`, …) supplied by their owner through `viewOf`. The wire
/// projection today delivers only the generic `HandView` inside
/// `SessionView.active_hand` — own cards, board, current play, legal
/// actions, pots, stage — so the live table derives each adapter's
/// view from that. Everything the adapters need to offer the viewer's
/// legal actions is in the generic view: the stage names the phase,
/// `legal_actions` carries the eligible cards and wager ranges, and
/// seats come from the member list.
///
/// What the generic view does not carry stays at its zero value rather
/// than being invented: Hearts pass direction and taken points,
/// Hold'em button/blind seats and last full raise, Big Two other
/// seats' card counts and pattern groups, Euchre trump (after
/// bidding), dealer/maker seats outside the phases where the acting
/// seat is that seat, and team tricks. Some of those zeroes are
/// displayed as-is (e.g. Big Two cards left, Hearts taken points) —
/// a disclosed interim derivation, not a guarded one.
/// When the service projection delivers the per-game views directly
/// (#55), these derivations go away and `viewOf` reads the wire view.
library;

import 'package:fixnum/fixnum.dart';

import '../../api/gen/dekki/card/v1/big_two.pb.dart';
import '../../api/gen/dekki/card/v1/common.pb.dart' as wire;
import '../../api/gen/dekki/card/v1/euchre.pb.dart';
import '../../api/gen/dekki/card/v1/hearts.pb.dart';
import '../../api/gen/dekki/card/v1/holdem.pb.dart';
import '../../api/gen/dekki/card/v1/table.pb.dart';

/// Seat number (1-based) of [memberId], or 0 when unseated/unknown.
int _seatOf(SessionView session, String memberId) {
  for (final member in session.members) {
    if (member.memberId == memberId && member.hasSeatNumber()) {
      return member.seatNumber;
    }
  }
  return 0;
}

int _viewerSeat(SessionView session) =>
    _seatOf(session, session.viewerMemberId);

int _actingSeat(SessionView session) {
  final hand = session.activeHand;
  return hand.hasActingMemberId() ? _seatOf(session, hand.actingMemberId) : 0;
}

/// Match score per seat (index 0 = seat 1) from `game_scores`.
List<int> _scoresBySeat(SessionView session, int seats) {
  final scores = List<int>.filled(seats, 0);
  for (final score in session.gameScores) {
    for (final memberId in score.memberIds) {
      final seat = _seatOf(session, memberId);
      if (seat >= 1 && seat <= seats) scores[seat - 1] = score.points.toInt();
    }
  }
  return scores;
}

bool _sameCard(wire.Card a, wire.Card b) =>
    a.rank == b.rank && a.suit == b.suit;

/// The Hearts view for [session], or null when no Hearts hand is live.
HeartsView? liveHeartsView(SessionView session) {
  if (!session.hasActiveHand()) return null;
  final hand = session.activeHand;
  final phase = switch (hand.stage) {
    'passing' => HeartsPhase.HEARTS_PHASE_PASSING,
    'playing' => HeartsPhase.HEARTS_PHASE_PLAYING,
    'complete' => HeartsPhase.HEARTS_PHASE_COMPLETE,
    _ => HeartsPhase.HEARTS_PHASE_UNSPECIFIED,
  };
  if (phase == HeartsPhase.HEARTS_PHASE_UNSPECIFIED) return null;
  // Legal cards are the union the server offered this viewer; every
  // other card in hand is illegal right now, without a reason (the
  // generic view carries no per-card explanation).
  final eligible = <wire.Card>[
    for (final action in hand.legalActions) ...[
      if (action.hasPlayCards()) ...action.playCards.eligibleCards,
      if (action.hasPassCards()) ...action.passCards.eligibleCards,
    ],
  ];
  final trick = <HeartsTrickCard>[
    for (final play in hand.currentPlay)
      for (final card in play.cards)
        HeartsTrickCard(seat: _seatOf(session, play.memberId), card: card),
  ];
  final viewerSeat = _viewerSeat(session);
  final viewerPlayed = trick.any((play) => play.seat == viewerSeat);
  // Hands shrink uniformly: completed tricks = 13 - own cards, less
  // the card the viewer already played to the current trick.
  final completed = phase == HeartsPhase.HEARTS_PHASE_PLAYING
      ? 13 - hand.ownCards.length - (viewerPlayed ? 1 : 0)
      : 0;
  return HeartsView(
    phase: phase,
    handNumber: 1,
    matchScores: _scoresBySeat(session, 4),
    targetScore: session.selectedRules.hearts.targetScore,
    leaderSeat: trick.isEmpty ? _actingSeat(session) : trick.first.seat,
    turnSeat: _actingSeat(session),
    trick: trick,
    trickNumber: completed + 1,
    hand: hand.ownCards,
    cardLegality: [
      for (final card in hand.ownCards)
        HeartsCardLegality(
          card: card,
          legal: eligible.any((legal) => _sameCard(legal, card)),
        ),
    ],
    handSizes: [
      for (var seat = 1; seat <= 4; seat++)
        seat == viewerSeat
            ? hand.ownCards.length
            : 13 - completed - (trick.any((play) => play.seat == seat) ? 1 : 0),
    ],
    takenPoints: const [0, 0, 0, 0],
    takenCounts: const [0, 0, 0, 0],
  );
}

/// The Hold'em view for [session], or null when no Hold'em hand is live.
HoldEmView? liveHoldemView(SessionView session) {
  if (!session.hasActiveHand()) return null;
  final hand = session.activeHand;
  final phase = switch (hand.stage) {
    'preflop' => HoldEmPhase.HOLD_EM_PHASE_PREFLOP,
    'flop' => HoldEmPhase.HOLD_EM_PHASE_FLOP,
    'turn' => HoldEmPhase.HOLD_EM_PHASE_TURN,
    'river' => HoldEmPhase.HOLD_EM_PHASE_RIVER,
    'complete' => HoldEmPhase.HOLD_EM_PHASE_COMPLETE,
    _ => HoldEmPhase.HOLD_EM_PHASE_UNSPECIFIED,
  };
  if (phase == HoldEmPhase.HOLD_EM_PHASE_UNSPECIFIED) return null;
  final rules = session.selectedRules.holdEm;
  final currentBet = hand.streetCommitments.fold<int>(
    0,
    (max, amount) => amount.amount.toInt() > max ? amount.amount.toInt() : max,
  );
  return HoldEmView(
    phase: phase,
    turnSeat: _actingSeat(session),
    currentBet: Int64(currentBet),
    smallBlind: rules.smallBlind,
    bigBlind: rules.bigBlind,
    board: hand.board,
    ownCards: hand.ownCards,
    pots: hand.pots,
    legalActions: [
      for (final action in hand.legalActions)
        if (action.hasCheck_6())
          HoldEmLegalAction(check_1: wire.Empty())
        else if (action.hasCall())
          HoldEmLegalAction(call: action.call)
        else if (action.hasWager())
          HoldEmLegalAction(wager: action.wager)
        else if (action.hasFold())
          HoldEmLegalAction(fold: wire.Empty())
        else if (action.hasAllIn())
          HoldEmLegalAction(allIn: action.allIn),
    ],
    streetCommitments: hand.streetCommitments,
  );
}

/// The Big Two view for [session], or null when no Big Two hand is live.
/// Seats in `BigTwoView` are 0-based; session seats are 1-based.
BigTwoView? liveBigTwoView(SessionView session) {
  if (!session.hasActiveHand()) return null;
  final hand = session.activeHand;
  if (hand.stage != 'playing' && hand.stage != 'complete') return null;
  final current = hand.currentPlay.isEmpty ? null : hand.currentPlay.first;
  final viewerSeat = _viewerSeat(session);
  return BigTwoView(
    currentPlay: wire.CardList(cards: current?.cards ?? const []),
    currentOwnerSeat: current == null
        ? null
        : _seatOf(session, current.memberId) - 1,
    turnSeat: _actingSeat(session) == 0 ? 0 : _actingSeat(session) - 1,
    cardsLeft: [
      for (var seat = 1; seat <= 4; seat++)
        seat == viewerSeat ? hand.ownCards.length : 0,
    ],
    handComplete: hand.stage == 'complete',
  );
}

/// The Euchre view for [session], or null when no Euchre hand is live.
EuchreView? liveEuchreView(SessionView session) {
  if (!session.hasActiveHand()) return null;
  final hand = session.activeHand;
  final phase = switch (hand.stage) {
    'bid-round-one' => EuchrePhase.EUCHRE_PHASE_BID_ROUND_ONE,
    'bid-round-two' => EuchrePhase.EUCHRE_PHASE_BID_ROUND_TWO,
    'dealer-discard' => EuchrePhase.EUCHRE_PHASE_DEALER_DISCARD,
    'declare-alone' => EuchrePhase.EUCHRE_PHASE_DECLARE_ALONE,
    'declare-defend-alone' => EuchrePhase.EUCHRE_PHASE_DECLARE_DEFEND_ALONE,
    'play' => EuchrePhase.EUCHRE_PHASE_PLAY,
    'complete' => EuchrePhase.EUCHRE_PHASE_COMPLETE,
    _ => EuchrePhase.EUCHRE_PHASE_UNSPECIFIED,
  };
  if (phase == EuchrePhase.EUCHRE_PHASE_UNSPECIFIED) return null;
  final actingSeat = _actingSeat(session);
  final bidding =
      phase == EuchrePhase.EUCHRE_PHASE_BID_ROUND_ONE ||
      phase == EuchrePhase.EUCHRE_PHASE_BID_ROUND_TWO;
  return EuchreView(
    phase: phase,
    // The upcard rides on the board while bidding; trump is its suit
    // only once ordered up, which the generic view does not say, so
    // trump stays unspecified until the per-game projection lands.
    upcard: bidding && hand.board.isNotEmpty ? hand.board.first : null,
    // In the discard phase the acting seat is the dealer; in the
    // declare-alone phase it is the maker. Elsewhere unknown (0).
    dealerSeat: phase == EuchrePhase.EUCHRE_PHASE_DEALER_DISCARD
        ? actingSeat
        : 0,
    turnSeat: actingSeat,
    makerSeat: phase == EuchrePhase.EUCHRE_PHASE_DECLARE_ALONE ? actingSeat : 0,
    hand: [for (final card in hand.ownCards) EuchreHandCard(card: card)],
    currentTrick: [for (final play in hand.currentPlay) ...play.cards],
    teamTricks: const [0, 0],
    targetScore: session.selectedRules.euchre.targetScore,
    legalMoves: [
      for (final action in hand.legalActions) ...[
        if (action.hasPassTurn())
          EuchreLegalMove(command: EuchreCommand(pass: wire.Empty())),
        if (action.hasChooseTrump() &&
            phase == EuchrePhase.EUCHRE_PHASE_BID_ROUND_ONE)
          EuchreLegalMove(command: EuchreCommand(orderUp: wire.Empty())),
        if (action.hasChooseTrump() &&
            phase == EuchrePhase.EUCHRE_PHASE_BID_ROUND_TWO)
          for (final suit in action.chooseTrump.eligibleSuits)
            EuchreLegalMove(
              command: EuchreCommand(nameTrump: TrumpChoice(suit: suit)),
            ),
        if (action.hasDiscard())
          for (final card in action.discard.eligibleCards)
            EuchreLegalMove(command: EuchreCommand(discard: card)),
        if (action.hasPlayCards())
          for (final card in action.playCards.eligibleCards)
            EuchreLegalMove(command: EuchreCommand(playCard: card)),
      ],
    ],
  );
}
