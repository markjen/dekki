/// Lobby presentation model: derives everything the lobby screens show
/// from one [SessionView] (`docs/user-flows.md`, "Lobby, game selection
/// and switching" and the Lobby / Acting leader & seating / On the rail
/// mockups).
///
/// The model is pure: it takes no transport and makes no decisions the
/// server owns. The server re-checks the leader, phase and start
/// preconditions at commit (`spec/TableSeating.tla`, #56), so the
/// start gate here is a client-side explanation, never an authorization.
///
/// The leader comes from the projection's `leader_member_id` (#570):
/// the owner while connected, otherwise the acting leader, absent when
/// nobody is connected. The model never approximates the leader as the
/// owner. Service-side presence maintenance (#87) moves the projected
/// leader to an acting leader while the owner is Away, and the server
/// re-checks the same synced leader at commit.
///
/// Per-member presence comes from `MemberView.away` (#75, wired in
/// #613): a member with no authenticated activity for 60 seconds is
/// Away, and any activity clears it. Away is the only presence signal
/// the projection carries, and `away == false` is not proof of
/// connection — a never-seen member, or one the service forgot across
/// a restart, also reads as not Away — so the lobby marks Away members
/// ("Owner · Away", "On the rail · Away") and never claims a member
/// is "Connected". The start gate uses the same signal to explain
/// "filling seats": only a waiting (not Away) rail member holds the
/// start, matching the server's seating check, which follows Away.
///
/// One gap remains explicit so it stays visible instead of guessed:
///
/// * [LobbyRailHand]: derived from `SessionView.active_hand` via
///   [LobbyRailHand.fromSession] (board, current play, pots and acting
///   member). `HandView` does not carry per-seat private card counts
///   yet, so `handSizes` remains empty unless supplied by an override.
library;

import '../../api/gen/dekki/card/v1/common.pb.dart' as wire;
import '../../api/gen/dekki/card/v1/table.pb.dart';
import '../../core/models/playing_card.dart';

/// Seat counts the server uses for a fresh run (`Game::max_seats` in
/// `crates/table`): Hold'em seats 6, 9, or 10 as configured in
/// `HoldEmRules.max_seats` (0 or any other value falls back to 10), and
/// Hearts, Big Two and Euchre seat 4.
int seatCountForGame(wire.Game game, {GameRules? rules}) {
  return switch (game) {
    wire.Game.GAME_TEXAS_HOLD_EM => switch (rules?.holdEm.maxSeats) {
      6 || 9 || 10 => rules!.holdEm.maxSeats,
      _ => 10,
    },
    wire.Game.GAME_HEARTS ||
    wire.Game.GAME_BIG_TWO ||
    wire.Game.GAME_EUCHRE => 4,
    _ => 0,
  };
}

/// Whether the game needs every seat filled before a hand can start.
/// Hold'em plays short-handed; the four-seat games do not.
bool gameNeedsFullTable(wire.Game game) {
  return switch (game) {
    wire.Game.GAME_HEARTS ||
    wire.Game.GAME_BIG_TWO ||
    wire.Game.GAME_EUCHRE => true,
    _ => false,
  };
}

/// Display name for a game, matching the mockups.
String gameLabel(wire.Game game) {
  return switch (game) {
    wire.Game.GAME_TEXAS_HOLD_EM => 'Hold’em',
    wire.Game.GAME_HEARTS => 'Hearts',
    wire.Game.GAME_BIG_TWO => 'Big Two',
    wire.Game.GAME_EUCHRE => 'Euchre',
    _ => 'No game selected',
  };
}

/// Formats a chip amount with thousands separators (1,150).
String formatChips(int value) {
  final digits = value.abs().toString();
  final buffer = StringBuffer();
  for (var i = 0; i < digits.length; i++) {
    if (i > 0 && (digits.length - i) % 3 == 0) buffer.write(',');
    buffer.write(digits[i]);
  }
  final formatted = buffer.toString();
  return value < 0 ? '-$formatted' : formatted;
}

/// The public part of a hand in progress, as the rail sees it: board,
/// pot, who is to act, and how many private cards each seated member
/// holds. No private cards are ever carried here.
class LobbyRailHand {
  const LobbyRailHand({
    required this.board,
    required this.pot,
    required this.actingMemberId,
    this.handSizes = const {},
  });

  /// Derives the public rail hand from [session]'s `active_hand`, or
  /// returns null when no hand is active.
  ///
  /// Reads only public fields (`board`, `current_play`, `pots`,
  /// `acting_member_id`); `own_cards` is never read. `handSizes` stays
  /// empty because `HandView` carries no per-seat private card counts.
  static LobbyRailHand? fromSession(SessionView session) {
    if (!session.hasActiveHand()) return null;
    final hand = session.activeHand;
    final board = <PlayingCard>[
      for (final card in hand.board) ?_playingCard(card),
      for (final play in hand.currentPlay)
        for (final card in play.cards) ?_playingCard(card),
    ];
    var pot = 0;
    for (final entry in hand.pots) {
      pot += entry.amount.toInt();
    }
    return LobbyRailHand(
      board: List.unmodifiable(board),
      pot: pot,
      actingMemberId: hand.hasActingMemberId() ? hand.actingMemberId : '',
    );
  }

  /// Public board cards, in play order.
  final List<PlayingCard> board;

  /// Total chips in the pot(s).
  final int pot;

  /// Member id of the player to act, or '' when nobody is to act.
  final String actingMemberId;

  /// Private-card counts by member id.
  final Map<String, int> handSizes;
}

PlayingCard? _playingCard(wire.Card card) {
  final rank = card.rank.value - wire.Rank.RANK_TWO.value;
  final suit = card.suit.value - wire.Suit.SUIT_CLUBS.value;
  if (rank < 0 ||
      rank >= CardRank.values.length ||
      suit < 0 ||
      suit >= CardSuit.values.length) {
    return null;
  }
  return PlayingCard(CardRank.values[rank], CardSuit.values[suit]);
}

/// Whether the leader may start a hand, and why not when disabled.
/// The reason strings match `docs/user-flows.md` and issue #87.
class LobbyStartGate {
  const LobbyStartGate._(this.enabled, this.reason, this.help);

  /// Start is allowed.
  const LobbyStartGate.enabled() : this._(true, null, null);

  /// Start is disabled for [reason]; [help] explains it in full.
  const LobbyStartGate.disabled({required String reason, required String help})
    : this._(false, reason, help);

  final bool enabled;

  /// Short reason shown beside the disabled Start button.
  final String? reason;

  /// Full explanation shown in the help sheet.
  final String? help;
}

/// One seat in the lobby list: held by a member, held by a computer
/// player, or open.
class LobbySeat {
  const LobbySeat({
    required this.seatNumber,
    required this.member,
    required this.isLeader,
    required this.isViewer,
    required this.isOwner,
    this.isComputer = false,
  });

  final int seatNumber;

  /// The seated member, or null for a computer or open seat. Computer
  /// seats hold no member (`SessionView.computer_seats`, #1563).
  final MemberView? member;

  final bool isLeader;
  final bool isViewer;
  final bool isOwner;

  /// Whether a computer player holds this seat.
  final bool isComputer;

  bool get isOpen => member == null && !isComputer;
}

/// Everything the lobby, seat list and rail view render, derived from one
/// session snapshot.
class LobbyViewModel {
  const LobbyViewModel._({
    required this.session,
    required this.leaderMemberId,
    required this.leaderMember,
    required this.viewerMember,
    required this.railHand,
    required this.game,
    required this.hasGame,
    required this.seatCount,
    required this.seats,
    required this.rail,
    required this.viewerIsOwner,
    required this.viewerIsLeader,
    required this.viewerSeatNumber,
    required this.seatedCount,
    required this.openSeats,
    required this.readyCount,
    required this.seatsFilled,
    required this.shareInviteVisible,
    required this.startGate,
    required this.awayCount,
    required this.waitingRailCount,
    required this.awayRailCount,
  });

  /// Derives the model from a session snapshot.
  ///
  /// The leader is the projection's `leader_member_id` (#570), absent
  /// when nobody is connected; it is never approximated as the owner.
  /// [leaderMemberId] overrides the projected leader for previews and
  /// tests that stage an acting leader without a server projection.
  factory LobbyViewModel.fromSession(
    SessionView session, {
    String? leaderMemberId,
    LobbyRailHand? railHand,
  }) {
    final leaderId =
        leaderMemberId ??
        (session.hasLeaderMemberId() ? session.leaderMemberId : '');
    final game = session.selectedRules.game;
    final hasGame =
        session.hasSelectedRules() && game != wire.Game.GAME_UNSPECIFIED;
    final count = seatCountForGame(
      game,
      rules: session.hasSelectedRules() ? session.selectedRules : null,
    );
    final members = session.members;
    final byId = {for (final member in members) member.memberId: member};
    final viewer = byId[session.viewerMemberId];
    final seated = <int, MemberView>{};
    final railMembers = <MemberView>[];
    for (final member in members) {
      if (member.hasSeatNumber() &&
          member.seatNumber >= 1 &&
          member.seatNumber <= count) {
        seated[member.seatNumber] = member;
      } else {
        railMembers.add(member);
      }
    }
    // Computer seats hold no member; a member seated at the same
    // number wins over a stale computer-seat entry.
    final computerSeats = <int>{
      for (final number in session.computerSeats)
        if (number >= 1 && number <= count && !seated.containsKey(number))
          number,
    };
    final seats = <LobbySeat>[
      for (var number = 1; number <= count; number++)
        LobbySeat(
          seatNumber: number,
          member: seated[number],
          isLeader: seated[number]?.memberId == leaderId,
          isViewer: seated[number]?.memberId == session.viewerMemberId,
          isOwner: seated[number]?.memberId == session.ownerMemberId,
          isComputer: computerSeats.contains(number),
        ),
    ];
    final open = <int>[
      for (final seat in seats)
        if (seat.isOpen) seat.seatNumber,
    ];
    final seatedTotal = seated.length + computerSeats.length;
    final filled = count > 0 && seatedTotal >= count;
    return LobbyViewModel._(
      session: session,
      leaderMemberId: leaderId,
      leaderMember: byId[leaderId],
      viewerMember: viewer,
      railHand: railHand,
      game: game,
      hasGame: hasGame,
      seatCount: count,
      seats: List.unmodifiable(seats),
      rail: List.unmodifiable(railMembers),
      viewerIsOwner:
          session.viewerMemberId.isNotEmpty &&
          session.viewerMemberId == session.ownerMemberId,
      viewerIsLeader:
          session.viewerMemberId.isNotEmpty &&
          session.viewerMemberId == leaderId,
      viewerSeatNumber: viewer?.hasSeatNumber() == true
          ? viewer!.seatNumber
          : null,
      seatedCount: seatedTotal,
      openSeats: List.unmodifiable(open),
      readyCount: members.where((member) => member.ready).length,
      seatsFilled: filled,
      shareInviteVisible: !filled,
      awayCount: members.where((member) => member.away).length,
      waitingRailCount: railMembers.where((member) => !member.away).length,
      awayRailCount: railMembers.where((member) => member.away).length,
      startGate: _startGate(
        hasGame: hasGame,
        game: game,
        seatedCount: seatedTotal,
        seatCount: count,
        openSeats: open,
        waitingRail: [
          for (final member in railMembers)
            if (!member.away) member,
        ],
        awayRail: [
          for (final member in railMembers)
            if (member.away) member,
        ],
      ),
    );
  }

  final SessionView session;

  /// The current leader's member id from the projection (or the
  /// override); '' when the projection names no leader.
  final String leaderMemberId;

  /// The leader's member view, when they are at the table.
  final MemberView? leaderMember;

  /// The viewer's member view, when they are at the table.
  final MemberView? viewerMember;

  /// Public hand snapshot for the rail view, when supplied.
  final LobbyRailHand? railHand;

  final wire.Game game;
  final bool hasGame;
  final int seatCount;
  final List<LobbySeat> seats;
  final List<MemberView> rail;
  final bool viewerIsOwner;
  final bool viewerIsLeader;
  final int? viewerSeatNumber;
  final int seatedCount;
  final List<int> openSeats;
  final int readyCount;
  final bool seatsFilled;

  /// Share invite stays visible until seats are filled.
  final bool shareInviteVisible;

  /// Members currently marked Away (`MemberView.away`, #75).
  final int awayCount;

  /// Rail members not marked Away: waiting for an open seat.
  final int waitingRailCount;

  /// Rail members marked Away.
  final int awayRailCount;

  /// Whether the projected leader is marked Away. Presence
  /// maintenance moves leadership off an Away leader, so this only
  /// shows for a stale projection; the lobby still says so instead of
  /// promising a start.
  bool get leaderIsAway => leaderMember?.away ?? false;

  /// The client-side start gate. The server still re-checks at commit.
  final LobbyStartGate startGate;

  /// Whether the viewer may add or remove computer players (#1563):
  /// the acting leader, between hands, in a game that is not played
  /// for chips. Mirrors the server's `Seating::add_computer` /
  /// `remove_computer` refusals (`spec/ComputerSeats.tla`); the
  /// server re-checks at commit, so this only decides whether the
  /// lobby offers the controls.
  bool get canManageComputerSeats =>
      viewerIsLeader &&
      isBetweenHands &&
      hasGame &&
      game != wire.Game.GAME_TEXAS_HOLD_EM;

  bool get isBetweenHands => session.phase == wire.Phase.PHASE_BETWEEN_HANDS;
  bool get isPlaying => session.phase == wire.Phase.PHASE_PLAYING;
  bool get isArchived => session.phase == wire.Phase.PHASE_ARCHIVED;
  bool get viewerIsSeated => viewerSeatNumber != null;
  bool get viewerIsOnRail => viewerMember != null && viewerSeatNumber == null;

  bool get isBigTwo => game == wire.Game.GAME_BIG_TWO;

  /// Whether 3♦ opens every Big Two hand (#550). Official default is
  /// false (previous winner leads hands 2 and later).
  bool get bigTwoThreeDiamondsEveryHand {
    if (!session.hasSelectedRules() || !session.selectedRules.hasBigTwo()) {
      return false;
    }
    return session.selectedRules.bigTwo.threeDiamondsEveryHand;
  }

  /// Whether a Big Two hand ends on the first player out (#550). Official
  /// default is false (play to a full finishing order).
  bool get bigTwoStopOnFirstOut {
    if (!session.hasSelectedRules() || !session.selectedRules.hasBigTwo()) {
      return false;
    }
    return session.selectedRules.bigTwo.stopOnFirstOut;
  }

  bool get isEuchre => game == wire.Game.GAME_EUCHRE;

  /// The Euchre config the next hand deals under. Stick-the-dealer is
  /// the official default (#42), so absent settings read as stick.
  bool get euchreStickTheDealer {
    if (!session.hasSelectedRules() || !session.selectedRules.hasEuchre()) {
      return true;
    }
    return session.selectedRules.euchre.stickTheDealer;
  }

  /// Whether a defender may defend alone against a lone maker. Off is
  /// the official default (#42), so absent settings read as off.
  bool get euchreAllowDefendAlone {
    if (!session.hasSelectedRules() || !session.selectedRules.hasEuchre()) {
      return false;
    }
    return session.selectedRules.euchre.allowDefendAlone;
  }

  /// Supported host turn-timer durations in seconds (#581), matching
  /// `SetTurnTimer.seconds` on the server. Absent / null means off.
  static const List<int> turnTimerDurationOptions = [15, 30, 60, 120];

  /// The host turn-timer table setting in seconds for the next hand
  /// (#581), or null when the timer is off (the default).
  int? get turnTimerSeconds =>
      session.hasTurnTimerSeconds() ? session.turnTimerSeconds : null;

  String get title => session.title;

  String get gameLabelText {
    if (!hasGame) return 'No game selected';
    return '$gameName · $seatCount seats';
  }

  String get gameName => gameLabel(game);

  /// One-line summary of the selected game's settings, or null when no
  /// game is selected.
  String? get settingsSummary {
    if (!hasGame) return null;
    final rules = session.selectedRules;
    return switch (game) {
      wire.Game.GAME_TEXAS_HOLD_EM => () {
        final holdEm = rules.hasHoldEm() ? rules.holdEm : null;
        final small = holdEm?.smallBlind.toInt() ?? 0;
        final big = holdEm?.bigBlind.toInt() ?? 0;
        final stack = holdEm?.startingStack.toInt() ?? 0;
        final effectiveStack = stack > 0 ? stack : session.defaultStack.toInt();
        final blinds = small > 0 && big > 0
            ? 'Blinds ${formatChips(small)}/${formatChips(big)}'
            : 'Blinds not set';
        final stackText = effectiveStack > 0
            ? 'start ${formatChips(effectiveStack)}'
            : 'starting stack not set';
        return '$blinds · $stackText';
      }(),
      wire.Game.GAME_HEARTS => () {
        final target = rules.hasHearts() ? rules.hearts.targetScore : 0;
        return 'Target ${target > 0 ? target : 100} points';
      }(),
      wire.Game.GAME_BIG_TWO => () {
        final lead = bigTwoThreeDiamondsEveryHand
            ? '3♦ opens every hand'
            : 'winner leads next hand';
        final end = bigTwoStopOnFirstOut ? 'stop on first out' : 'full finish';
        return '4 seats · $lead · $end';
      }(),
      wire.Game.GAME_EUCHRE => () {
        final target = rules.hasEuchre() ? rules.euchre.targetScore : 0;
        final variant = euchreStickTheDealer
            ? 'stick the dealer'
            : 'redeal if everyone passes';
        return 'Target ${target > 0 ? target : 10} points · '
            'teams 1 & 3 vs 2 & 4 · $variant';
      }(),
      _ => null,
    };
  }

  /// Display name of the leader, or 'The leader' when unknown.
  String get leaderName => leaderMember?.displayName.isNotEmpty == true
      ? leaderMember!.displayName
      : 'The leader';

  /// Short help beside the primary button: who starts the next hand.
  /// An away leader cannot start anything until they are active
  /// again, and no projected leader means nobody is connected to
  /// lead, so neither case promises a start.
  String get startsText {
    if (viewerIsLeader) return 'You start the next hand';
    if (leaderMemberId.isEmpty) return 'Waiting for a leader';
    if (leaderIsAway) return '$leaderName is away';
    return '$leaderName starts the next hand';
  }

  /// Role line for a member row, matching the mockups, with the Away
  /// presence mark when the projection carries one ("Owner · Away").
  String roleFor(MemberView member) {
    final isLeader = member.memberId == leaderMemberId;
    final isOwner = member.memberId == session.ownerMemberId;
    final role = switch ((isOwner, isLeader)) {
      (true, true) => 'Owner and leader',
      (true, false) => 'Owner',
      (false, true) => 'Acting leader',
      (false, false) => 'Member',
    };
    return member.away ? '$role · Away' : role;
  }

  /// Meta line for a member row: role, seat or rail, and Ready.
  /// A plain rail member reads "On the rail" (or "On the rail ·
  /// Away"); an owner or leader on the rail keeps their role first.
  /// Presence is only ever the Away mark — never "Connected", which
  /// `away == false` does not prove (see the library doc).
  String metaLabelFor(MemberView member, {required int? seatNumber}) {
    final isLeader = member.memberId == leaderMemberId;
    final isOwner = member.memberId == session.ownerMemberId;
    final base = switch (seatNumber) {
      final seat? => '${roleFor(member)} · seat $seat',
      null when isOwner || isLeader => '${roleFor(member)} · on the rail',
      null => member.away ? 'On the rail · Away' : 'On the rail',
    };
    return member.ready ? '$base · Ready' : base;
  }

  static LobbyStartGate _startGate({
    required bool hasGame,
    required wire.Game game,
    required int seatedCount,
    required int seatCount,
    required List<int> openSeats,
    required List<MemberView> waitingRail,
    required List<MemberView> awayRail,
  }) {
    if (!hasGame) {
      return const LobbyStartGate.disabled(
        reason: 'Choose a game first',
        help:
            'Pick a game in Choose game first. Choosing a game sets '
            'the seats and the starting stack for the next hand.',
      );
    }
    if (seatedCount < 2) {
      return const LobbyStartGate.disabled(
        reason: 'Need at least two seated players',
        help:
            'At least two seated players are needed to start a hand. '
            'Seat members from the rail, or share the invite.',
      );
    }
    // A rail member waiting for an open seat holds the start while
    // seats fill. An away rail member does not: the server's seating
    // check follows Away (#87), so the hand can start without them.
    // The help names who is waiting and who is away.
    final railWaits = openSeats.isNotEmpty && waitingRail.isNotEmpty;
    if (railWaits) {
      return LobbyStartGate.disabled(
        reason: 'Filling seats',
        help: _fillingSeatsHelp(waitingRail, awayRail),
      );
    }
    if (gameNeedsFullTable(game) && seatedCount < seatCount) {
      final name = gameLabel(game);
      return LobbyStartGate.disabled(
        reason: '$name needs four seated players',
        help:
            '$name needs four seated players before the hand can '
            'start. Seat members from the rail, or share the invite.',
      );
    }
    return const LobbyStartGate.enabled();
  }

  static String _fillingSeatsHelp(
    List<MemberView> waitingRail,
    List<MemberView> awayRail,
  ) {
    String names(List<MemberView> members) => members
        .map(
          (member) =>
              member.displayName.isNotEmpty ? member.displayName : 'A member',
        )
        .join(', ');
    final parts = <String>[
      if (waitingRail.isNotEmpty)
        '${names(waitingRail)} ${waitingRail.length == 1 ? 'is' : 'are'} '
            'waiting on the rail for an open seat. Open seats fill '
            'from the rail between hands, so Start becomes available '
            'once nobody is waiting for a seat.',
      if (awayRail.isNotEmpty)
        '${names(awayRail)} ${awayRail.length == 1 ? 'is' : 'are'} '
            'away on the rail; away rail members do not hold the start.',
    ];
    return parts.join(' ');
  }
}
