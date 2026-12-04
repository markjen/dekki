/// Switch-game preview: presentation of the #84 model
/// (`spec/TableSwitch.tla`, `crates/table/src/flow/switch.rs`).
///
/// This file is pure: it takes a [SessionView] and derives everything the
/// switch UI shows, and it walks one table through successive switches the
/// way the engine does. It makes no decisions the server owns — the server
/// re-checks the leader, the phase and the seat preconditions at commit
/// (`switch_game` in #84), so the confirm gate here is a client-side
/// explanation, never an authorization.
///
/// Presentation only, over a modelled state: no TLA+ model is needed for
/// this change because it adds no shared or durable state — it renders
/// #84's `SwitchPreview` and `RunHistory` in Dart. The seat-selection rule
/// is #84's, restated here so the UI cannot drift from it: the preview is
/// pre-filled with seats 1–4 in clockwise order from the button, and
/// everyone else goes to the rail. Switching to Hold'em keeps every seated
/// member, in the same clockwise order, and leaves the rest of the larger
/// seat map open for the rail to fill. Stacks are untouched by the switch,
/// each game's own score history is kept, and the new run starts at zero.
///
/// Three fields the wire view does not carry yet are explicit inputs so
/// the gap is visible instead of guessed:
///
/// * [SwitchGameModel.fromSession]'s `leaderMemberId`: the projection
///   carries `owner_member_id` but no current-leader id, so without an
///   override the model marks the owner as the leader. The owner leads
///   while connected, so gating leader controls on the owner is sound but
///   incomplete: a non-owner acting leader cannot be identified (or
///   offered the controls) until the projection carries the leader id.
/// * `buttonSeatNumber`: the projection carries no button seat, so the
///   prefill walks clockwise from seat 1 unless the caller passes the
///   button. The table screen knows the button for the current game.
/// * `savedScores`: the projection carries only the live run's
///   `gameScores`, not the per-game saved runs (`RunHistory` in #84),
///   so kept scores show only when the caller supplies them (from the
///   history APIs, #86). Without them the preview still states the new
///   run starts at zero.
/// * `seatCount`: the projection carries no table seat count — Hold'em
///   seats 10 today in the lobby's fallback, but the 6/9 choice has no
///   wire field — so callers that know the table's size pass it. The
///   fallback matches the lobby's
///   (`seatCountForGame` in #87's `lobby_view_model.dart`).
library;

import '../../../api/gen/dekki/card/v1/common.pb.dart' as wire;
import '../../../api/gen/dekki/card/v1/table.pb.dart';

/// Display name for a game, matching the mockups and the lobby's
/// `gameLabel` (#87). Deliberately duplicated here rather than imported
/// from the lobby; the two must agree.
String switchGameLabel(wire.Game game) {
  return switch (game) {
    wire.Game.GAME_TEXAS_HOLD_EM => 'Hold’em',
    wire.Game.GAME_HEARTS => 'Hearts',
    wire.Game.GAME_BIG_TWO => 'Big Two',
    wire.Game.GAME_EUCHRE => 'Euchre',
    _ => 'No game selected',
  };
}

/// Whether `game` is one of the four-seat games: Hearts, Big Two,
/// Euchre. Only those need a full lineup to switch to — a switch to
/// Hold'em keeps whoever is seated (`Fits` in `spec/TableSwitch.tla`,
/// `switch_game` in #84).
bool isFourSeatGame(wire.Game game) {
  return switch (game) {
    wire.Game.GAME_HEARTS ||
    wire.Game.GAME_BIG_TWO ||
    wire.Game.GAME_EUCHRE => true,
    _ => false,
  };
}

/// Whether `game` can use `count` seats: the same rule the engine's
/// `valid_seat_count` enforces (`crates/table/src/flow/switch.rs`), so
/// the two cannot drift.
bool validSwitchSeatCount(wire.Game game, int count) {
  return switch (game) {
    wire.Game.GAME_TEXAS_HOLD_EM => count == 6 || count == 9 || count == 10,
    wire.Game.GAME_HEARTS ||
    wire.Game.GAME_BIG_TWO ||
    wire.Game.GAME_EUCHRE => count == 4,
    _ => false,
  };
}

/// Seat count a fresh run of [target] uses on this table: the table's
/// current count when it fits Hold'em, 6 for a Hold'em table that seats
/// fewer, and 4 for the four-seat games.
int switchSeatCountForGame(wire.Game target, int currentSeatCount) {
  return switch (target) {
    wire.Game.GAME_TEXAS_HOLD_EM =>
      validSwitchSeatCount(target, currentSeatCount) ? currentSeatCount : 6,
    wire.Game.GAME_HEARTS ||
    wire.Game.GAME_BIG_TWO ||
    wire.Game.GAME_EUCHRE => 4,
    _ => 0,
  };
}

/// Formats a chip amount with thousands separators (1,150), matching the
/// lobby's `formatChips` (#87). Deliberately duplicated here rather than
/// imported from the lobby; the two must agree.
String formatSwitchChips(int value) {
  final digits = value.abs().toString();
  final buffer = StringBuffer();
  for (var i = 0; i < digits.length; i++) {
    if (i > 0 && (digits.length - i) % 3 == 0) buffer.write(',');
    buffer.write(digits[i]);
  }
  final formatted = buffer.toString();
  return value < 0 ? '-$formatted' : formatted;
}

/// The switch preview's seat selection: the seated members in clockwise
/// order from the button, up to [targetCount] of them.
///
/// [seats] is the seat map in seat-number order (`seats[0]` is seat 1).
/// The walk starts at the button's seat and wraps, skipping empty seats,
/// so when the button's own seat is empty the first player is the next
/// occupied seat clockwise. An empty table selects nobody. A port of
/// `prefill_selection` (`crates/table/src/flow/switch.rs`, #84).
List<MemberView> prefillSelection(
  List<MemberView?> seats,
  int buttonSeatNumber,
  int targetCount,
) {
  final count = seats.length;
  if (count == 0 || targetCount <= 0) return const [];
  final start = buttonSeatNumber <= 0 ? 0 : (buttonSeatNumber - 1) % count;
  final selected = <MemberView>[];
  for (var offset = 0; offset < count; offset++) {
    if (selected.length >= targetCount) break;
    final member = seats[(start + offset) % count];
    if (member != null) selected.add(member);
  }
  return selected;
}

/// What the switch preview shows: who plays the new game, who goes to
/// the rail, and that the stacks are untouched. The preview is
/// descriptive — it never refuses a shortfall, so the UI can show the
/// open seats — while [applySwitch] refuses to commit one. A Dart mirror
/// of `SwitchPreview` (`crates/table/src/flow/switch.rs`, #84).
class SwitchPreview {
  const SwitchPreview({
    required this.game,
    required this.targetSeatCount,
    required this.seats,
    required this.playing,
    required this.rail,
    this.stacksUnchanged = true,
  });

  /// The game being switched to.
  final wire.Game game;

  /// Seat count of the new game.
  final int targetSeatCount;

  /// The new seat map in seat-number order: the selection first, then
  /// open seats.
  final List<MemberView?> seats;

  /// The members who play the new game, in new-seat order.
  final List<MemberView> playing;

  /// The members on the rail after the switch, in member order:
  /// everyone not playing, including anyone the prefill bumped.
  final List<MemberView> rail;

  /// Always true: the switch never touches the chip ledger, so every
  /// stack is exactly what it was before the switch.
  final bool stacksUnchanged;

  /// Seat numbers left open in the new game.
  List<int> get openSeatNumbers => [
    for (var i = 0; i < seats.length; i++)
      if (seats[i] == null) i + 1,
  ];

  /// How many seats of the new game are open after the prefill. For
  /// a four-seat game the open seats are a shortfall that blocks the
  /// switch; for Hold'em they stay open for the rail to fill.
  int get shortfall => targetSeatCount - playing.length;

  /// Whether the lineup meets the target game's switch requirements.
  /// Four-seat games need a full lineup. Hold'em keeps whoever is seated
  /// and allows any open seats, including when everyone is on the rail.
  bool get isComplete =>
      game == wire.Game.GAME_TEXAS_HOLD_EM ||
      (isFourSeatGame(game) && shortfall == 0);

  @override
  bool operator ==(Object other) =>
      other is SwitchPreview &&
      other.game == game &&
      other.targetSeatCount == targetSeatCount &&
      _sameSeats(other.seats, seats) &&
      _sameMembers(other.playing, playing) &&
      _sameMembers(other.rail, rail) &&
      other.stacksUnchanged == stacksUnchanged;

  @override
  int get hashCode => Object.hash(
    game,
    targetSeatCount,
    Object.hashAll(seats.map((seat) => seat?.memberId)),
    Object.hashAll(playing.map((member) => member.memberId)),
    Object.hashAll(rail.map((member) => member.memberId)),
    stacksUnchanged,
  );

  static bool _sameSeats(List<MemberView?> a, List<MemberView?> b) {
    if (a.length != b.length) return false;
    for (var i = 0; i < a.length; i++) {
      if (a[i]?.memberId != b[i]?.memberId) return false;
    }
    return true;
  }

  static bool _sameMembers(List<MemberView> a, List<MemberView> b) {
    if (a.length != b.length) return false;
    for (var i = 0; i < a.length; i++) {
      if (a[i].memberId != b[i].memberId) return false;
    }
    return true;
  }
}

/// Build the switch preview for [target] from the current seat map and
/// button. Browsable between hands and during a hand alike: it reads the
/// view and writes nothing, so it checks neither the leader nor the
/// phase. A short selection (fewer seated than the new game takes) comes
/// back short, for the UI to show as open seats.
SwitchPreview buildSwitchPreview({
  required List<MemberView> members,
  required int currentSeatCount,
  required int buttonSeatNumber,
  required wire.Game target,
  int? targetSeatCount,
}) {
  final count =
      targetSeatCount ?? switchSeatCountForGame(target, currentSeatCount);
  if (!validSwitchSeatCount(target, count)) {
    throw ArgumentError.value(
      count,
      'targetSeatCount',
      'does not fit ${switchGameLabel(target)}',
    );
  }
  final seats = List<MemberView?>.filled(currentSeatCount, null);
  for (final member in members) {
    if (member.hasSeatNumber() &&
        member.seatNumber >= 1 &&
        member.seatNumber <= currentSeatCount) {
      seats[member.seatNumber - 1] = member;
    }
  }
  final playing = prefillSelection(seats, buttonSeatNumber, count);
  final newSeats = List<MemberView?>.filled(count, null);
  for (var i = 0; i < playing.length; i++) {
    newSeats[i] = playing[i];
  }
  final playingIds = {for (final member in playing) member.memberId};
  final rail = [
    for (final member in members)
      if (!playingIds.contains(member.memberId)) member,
  ];
  return SwitchPreview(
    game: target,
    targetSeatCount: count,
    seats: List.unmodifiable(newSeats),
    playing: List.unmodifiable(playing),
    rail: List.unmodifiable(rail),
  );
}

/// The viewer's role for a switch: the owner leads while connected, and
/// a connected member leads while the owner is away (marked ★ in the
/// lobby). Only the leader confirms.
enum SwitchRole { owner, actingLeader, member }

/// Each game's own score history: the most recent run's per-member
/// scores, kept across switches so returning to a game finds its last
/// run's scores still there. The live run starts at zero. A Dart mirror
/// of `RunHistory` (`crates/table/src/flow/switch.rs`, #84).
class SwitchRunHistory {
  const SwitchRunHistory([Map<wire.Game, Map<String, int>> saved = const {}])
    : _saved = saved;

  final Map<wire.Game, Map<String, int>> _saved;

  /// Whether any game's run has been saved yet.
  bool get isEmpty => _saved.isEmpty;

  /// The saved run's per-member scores for [game], or empty when the
  /// game has never run on this table.
  Map<String, int> scoresFor(wire.Game game) {
    return Map.unmodifiable(_saved[game] ?? const {});
  }

  /// Save the outgoing run's scores under its game, replacing any
  /// earlier saved run of that game.
  SwitchRunHistory save(wire.Game game, Map<String, int> scores) {
    return SwitchRunHistory({..._saved, game: Map.unmodifiable(scores)});
  }
}

/// Why a switch was refused. A refused switch has no effect.
enum SwitchRefusalReason {
  /// The actor is not the current leader.
  notLeader,

  /// A hand is in progress; switching waits for the hand to end.
  handInProgress,

  /// The target is the game already in play.
  sameGame,

  /// The seat count does not fit the target game.
  invalidSeatCount,

  /// A four-seat game needs four seated members to fill it.
  notEnoughSeated,
}

/// A refused switch, carrying the reason. See [SwitchRefusalReason].
class SwitchRefusal implements Exception {
  const SwitchRefusal(this.reason);

  final SwitchRefusalReason reason;

  @override
  String toString() => 'SwitchRefusal($reason)';
}

/// One table mid-walk: the game in play, every member with their current
/// seat, every stack, the live run's scores, and each game's saved run.
class SwitchTableState {
  const SwitchTableState({
    required this.game,
    required this.members,
    required this.seatCount,
    required this.stacks,
    required this.liveScores,
    required this.history,
    this.buttonSeatNumber = 1,
  });

  /// The game in play.
  final wire.Game game;

  /// Every member of the table, in member order. Seated members carry
  /// their seat number; rail members carry none.
  final List<MemberView> members;

  /// Seat count of the current game.
  final int seatCount;

  /// Chips by member id. A switch never touches this map.
  final Map<String, int> stacks;

  /// The live run's per-member scores.
  final Map<String, int> liveScores;

  /// Each game's saved run.
  final SwitchRunHistory history;

  /// The button's seat number (1-based). The prefill walks clockwise
  /// from here.
  final int buttonSeatNumber;

  /// The current seat map in seat-number order.
  List<MemberView?> get seats {
    final map = List<MemberView?>.filled(seatCount, null);
    for (final member in members) {
      if (member.hasSeatNumber() &&
          member.seatNumber >= 1 &&
          member.seatNumber <= seatCount) {
        map[member.seatNumber - 1] = member;
      }
    }
    return map;
  }

  /// The members on the rail: everyone without a seat.
  List<MemberView> get rail => [
    for (final member in members)
      if (!member.hasSeatNumber()) member,
  ];

  /// Copy with a new live run (a run played out between switches) or a
  /// moved button. Everything else — game, seats, stacks, history —
  /// carries over unchanged.
  SwitchTableState copyWith({
    Map<String, int>? liveScores,
    int? buttonSeatNumber,
  }) {
    return SwitchTableState(
      game: game,
      members: members,
      seatCount: seatCount,
      stacks: stacks,
      liveScores: liveScores ?? this.liveScores,
      history: history,
      buttonSeatNumber: buttonSeatNumber ?? this.buttonSeatNumber,
    );
  }
}

/// Commit a switch: change the game run and reseat the table in one
/// step, saving the outgoing run's scores under its game, clearing
/// readiness and resetting the button to seat 1.
///
/// The leader's confirmation is the commit: this re-checks the leader,
/// the idle phase and the game change, so a draft from a deposed leader,
/// or one that went stale when a hand started, is refused. Stacks are
/// preserved by construction: this takes no ledger and performs no chip
/// operation. The new run starts at zero scores. The button reset is
/// the model's rule (`Apply` in `spec/TableSwitch.tla`): a stale button
/// would seat a different four on the next switch. A Dart mirror of
/// `switch_game` (`crates/table/src/flow/switch.rs`, #84).
///
/// Throws [SwitchRefusal] when the switch cannot commit.
SwitchTableState applySwitch(
  SwitchTableState state,
  wire.Game target, {
  required String actorMemberId,
  required String leaderMemberId,
  required bool betweenHands,
  int? targetSeatCount,
}) {
  if (actorMemberId != leaderMemberId) {
    throw const SwitchRefusal(SwitchRefusalReason.notLeader);
  }
  if (!betweenHands) {
    throw const SwitchRefusal(SwitchRefusalReason.handInProgress);
  }
  if (target == state.game) {
    throw const SwitchRefusal(SwitchRefusalReason.sameGame);
  }
  final count =
      targetSeatCount ?? switchSeatCountForGame(target, state.seatCount);
  if (!validSwitchSeatCount(target, count)) {
    throw const SwitchRefusal(SwitchRefusalReason.invalidSeatCount);
  }
  final preview = buildSwitchPreview(
    members: state.members,
    currentSeatCount: state.seatCount,
    buttonSeatNumber: state.buttonSeatNumber,
    target: target,
    targetSeatCount: count,
  );
  // Only a four-seat game needs a full lineup to fill it; a return to
  // Hold'em keeps whoever is seated, with the rest of the seats open
  // (`switch_game` in #84, `Fits` in `spec/TableSwitch.tla`).
  if (isFourSeatGame(target) && !preview.isComplete) {
    throw const SwitchRefusal(SwitchRefusalReason.notEnoughSeated);
  }
  final newSeats = preview.seats;
  final reseated = <MemberView>[
    for (var i = 0; i < newSeats.length; i++)
      if (newSeats[i] != null)
        MemberView(
          memberId: newSeats[i]!.memberId,
          displayName: newSeats[i]!.displayName,
          seatNumber: i + 1,
          stack: newSeats[i]!.stack,
        ),
    for (final member in preview.rail)
      MemberView(
        memberId: member.memberId,
        displayName: member.displayName,
        stack: member.stack,
      ),
  ];
  return SwitchTableState(
    game: target,
    members: List.unmodifiable(reseated),
    seatCount: count,
    stacks: state.stacks,
    liveScores: {for (final member in preview.playing) member.memberId: 0},
    history: state.history.save(state.game, state.liveScores),
    // The model resets the button to seat 1 on a switch (the default).
  );
}

/// Everything the switch sheet renders, derived from one session
/// snapshot.
class SwitchGameModel {
  const SwitchGameModel._({
    required this.session,
    required this.currentGame,
    required this.hasGame,
    required this.currentSeatCount,
    required this.members,
    required this.seats,
    required this.rail,
    required this.leaderMemberId,
    required this.leaderMember,
    required this.viewerMember,
    required this.viewerRole,
    required this.stacks,
    required this.liveScores,
    required Map<wire.Game, Map<String, int>>? savedScores,
    required this.buttonSeatNumber,
  }) : _savedScores = savedScores;

  /// Derives the model from a session snapshot.
  ///
  /// Pass the current leader id when the caller knows it; otherwise the
  /// owner is treated as the leader (see the library doc comment for
  /// why that is only an approximation while the owner is away). Pass
  /// the table's seat count when the caller knows it; otherwise the
  /// lobby's game-based fallback is used. Omit [savedScores] when
  /// history is unavailable. An empty map represents known empty history.
  factory SwitchGameModel.fromSession(
    SessionView session, {
    String? leaderMemberId,
    int? seatCount,
    int buttonSeatNumber = 1,
    Map<wire.Game, Map<String, int>>? savedScores,
  }) {
    final leaderId = leaderMemberId ?? session.ownerMemberId;
    final game = session.selectedRules.game;
    final hasGame =
        session.hasSelectedRules() && game != wire.Game.GAME_UNSPECIFIED;
    final count = seatCount ?? switchSeatCountForGame(game, 10);
    final members = session.members;
    final byId = {for (final member in members) member.memberId: member};
    final viewer = byId[session.viewerMemberId];
    final seatMap = List<MemberView?>.filled(count, null);
    final railMembers = <MemberView>[];
    for (final member in members) {
      if (member.hasSeatNumber() &&
          member.seatNumber >= 1 &&
          member.seatNumber <= count) {
        seatMap[member.seatNumber - 1] = member;
      } else {
        railMembers.add(member);
      }
    }
    final viewerIsOwner =
        session.viewerMemberId.isNotEmpty &&
        session.viewerMemberId == session.ownerMemberId;
    final viewerIsLeader =
        session.viewerMemberId.isNotEmpty && session.viewerMemberId == leaderId;
    final role = viewerIsOwner
        ? SwitchRole.owner
        : viewerIsLeader
        ? SwitchRole.actingLeader
        : SwitchRole.member;
    final stacks = {
      for (final member in members) member.memberId: member.stack.toInt(),
    };
    final liveScores = <String, int>{};
    for (final score in session.gameScores) {
      for (final memberId in score.memberIds) {
        liveScores[memberId] =
            (liveScores[memberId] ?? 0) + score.points.toInt();
      }
    }
    return SwitchGameModel._(
      session: session,
      currentGame: game,
      hasGame: hasGame,
      currentSeatCount: count,
      members: List.unmodifiable(members),
      seats: List.unmodifiable(seatMap),
      rail: List.unmodifiable(railMembers),
      leaderMemberId: leaderId,
      leaderMember: byId[leaderId],
      viewerMember: viewer,
      viewerRole: role,
      stacks: Map.unmodifiable(stacks),
      liveScores: Map.unmodifiable(liveScores),
      savedScores: savedScores,
      buttonSeatNumber: buttonSeatNumber,
    );
  }

  final SessionView session;

  /// The game in play.
  final wire.Game currentGame;
  final bool hasGame;

  /// Seat count of the current game.
  final int currentSeatCount;

  final List<MemberView> members;

  /// The current seat map in seat-number order.
  final List<MemberView?> seats;

  /// The members on the rail.
  final List<MemberView> rail;

  /// The current leader's member id: the override, or the owner.
  final String leaderMemberId;

  /// The leader's member view, when they are at the table.
  final MemberView? leaderMember;

  /// The viewer's member view, when they are at the table.
  final MemberView? viewerMember;

  /// The viewer's role for this switch.
  final SwitchRole viewerRole;

  /// Chips by member id.
  final Map<String, int> stacks;

  /// The live run's per-member scores.
  final Map<String, int> liveScores;

  final Map<wire.Game, Map<String, int>>? _savedScores;

  /// Whether the caller supplied saved score history.
  bool get hasSavedScores => _savedScores != null;

  /// Each game's saved run, when the caller supplies it.
  Map<wire.Game, Map<String, int>> get savedScores => _savedScores ?? const {};

  /// The button's seat number (1-based) the prefill walks from.
  final int buttonSeatNumber;

  bool get isBetweenHands => session.phase == wire.Phase.PHASE_BETWEEN_HANDS;
  bool get isPlaying => session.phase == wire.Phase.PHASE_PLAYING;

  bool get viewerIsOwner => viewerRole == SwitchRole.owner;
  bool get viewerIsLeader => viewerRole != SwitchRole.member;

  /// Display name of the current game.
  String get currentGameName => switchGameLabel(currentGame);

  /// Display name of the leader, or 'The leader' when unknown.
  String get leaderName => leaderMember?.displayName.isNotEmpty == true
      ? leaderMember!.displayName
      : 'The leader';

  /// The games a switch can target: every game except the one in play.
  List<wire.Game> get availableTargets => [
    for (final game in const [
      wire.Game.GAME_TEXAS_HOLD_EM,
      wire.Game.GAME_HEARTS,
      wire.Game.GAME_BIG_TWO,
      wire.Game.GAME_EUCHRE,
    ])
      if (game != currentGame) game,
  ];

  /// The preview for switching to [target], pre-filled from the button.
  SwitchPreview previewFor(wire.Game target, {int? targetSeatCount}) {
    return buildSwitchPreview(
      members: members,
      currentSeatCount: currentSeatCount,
      buttonSeatNumber: buttonSeatNumber,
      target: target,
      targetSeatCount: targetSeatCount,
    );
  }

  /// Whether the viewer may confirm [preview]: the leader, between
  /// hands, with a lineup that meets the target game's requirements.
  /// The server re-checks all three at commit.
  bool canConfirm(SwitchPreview preview) {
    return viewerIsLeader && isBetweenHands && preview.isComplete;
  }

  /// The saved run's per-member scores for [game], or empty when the
  /// game has never run on this table.
  Map<String, int> keptScores(wire.Game game) {
    return Map.unmodifiable(savedScores[game] ?? const {});
  }

  /// Display name of a member, or the member id when unknown.
  String nameOf(String memberId) {
    for (final member in members) {
      if (member.memberId == memberId) return member.displayName;
    }
    return memberId;
  }
}
