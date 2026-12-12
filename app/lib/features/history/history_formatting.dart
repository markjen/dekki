import 'package:dekki/api/gen/dekki/card/v1/common.pb.dart';
import 'package:dekki/api/gen/dekki/card/v1/history.pb.dart';
import 'package:dekki/api/gen/dekki/card/v1/holdem.pb.dart';
import 'package:dekki/api/gen/dekki/card/v1/table.pb.dart';
import 'package:dekki/features/table/table_private_hand.dart';
import 'package:fixnum/fixnum.dart';

/// Display name for a game's rules, from the wire `Game` only.
String gameName(GameRules rules) {
  return switch (rules.game) {
    Game.GAME_TEXAS_HOLD_EM => "Texas Hold'em",
    Game.GAME_HEARTS => 'Hearts',
    Game.GAME_BIG_TWO => 'Big Two',
    Game.GAME_EUCHRE => 'Euchre',
    _ => 'Unknown game',
  };
}

/// Short date label, e.g. `Nov 27, 2026`.
String formatHistoryDate(DateTime date) {
  const months = [
    'Jan',
    'Feb',
    'Mar',
    'Apr',
    'May',
    'Jun',
    'Jul',
    'Aug',
    'Sep',
    'Oct',
    'Nov',
    'Dec',
  ];
  return '${months[date.month - 1]} ${date.day}, ${date.year}';
}

/// Date and time label, e.g. `Nov 27, 2026 · 9:04 PM`.
String formatHistoryDateTime(DateTime date) {
  final hour = date.hour % 12 == 0 ? 12 : date.hour % 12;
  final meridiem = date.hour < 12 ? 'AM' : 'PM';
  final minute = date.minute.toString().padLeft(2, '0');
  return '${formatHistoryDate(date)} · $hour:$minute $meridiem';
}

/// Local date/time of a hand's completion, or null while it is in progress.
DateTime? handCompletedAt(HandSummary hand) {
  if (hand.completedAtUnixMs == Int64.ZERO) {
    return null;
  }
  return DateTime.fromMillisecondsSinceEpoch(
    hand.completedAtUnixMs.toInt(),
    isUtc: true,
  ).toLocal();
}

/// Local date/time a session was last updated, or null when unset.
DateTime? sessionUpdatedAt(SessionSummary session) {
  if (session.updatedAtUnixMs == Int64.ZERO) {
    return null;
  }
  return DateTime.fromMillisecondsSinceEpoch(
    session.updatedAtUnixMs.toInt(),
    isUtc: true,
  ).toLocal();
}

/// Phase label for a table row. Mirrors the Home mapping: a table is
/// resumable while it is playing or waiting between hands, and archived
/// once finished.
String sessionPhaseLabel(Phase phase) {
  return switch (phase) {
    Phase.PHASE_PLAYING => 'In progress',
    Phase.PHASE_ARCHIVED => 'Finished',
    _ => 'Waiting for host',
  };
}

/// Whether a session belongs in the resumable section of the tables list
/// (as opposed to the archived section).
bool sessionIsResumable(SessionSummary session) {
  return session.phase != Phase.PHASE_ARCHIVED;
}

/// Sessions newest-first by last activity, as a new list.
///
/// `ListMySessions` returns sessions in session-ID order and the wire
/// contract leaves display order to the client: "Clients sort each
/// page by `updated_at_unix_ms` for newest-first display"
/// (api/dekki/card/v1/history.proto). Sorting the loaded sessions
/// keeps each section newest-first as further pages append. A table
/// with no recorded activity time (`updatedAtUnixMs` 0, created
/// before activity times were recorded) sorts last, and equal times
/// keep the order the API returned — Dart's sort is not stable, so
/// ties break on the original index.
List<SessionSummary> sortSessionsByRecency(List<SessionSummary> sessions) {
  final indexed = sessions.indexed.toList();
  indexed.sort((a, b) {
    final byRecency = b.$2.updatedAtUnixMs.compareTo(a.$2.updatedAtUnixMs);
    return byRecency != 0 ? byRecency : a.$1.compareTo(b.$1);
  });
  return [for (final entry in indexed) entry.$2];
}

/// Outcome label for a hand row.
String handOutcomeLabel(HandSummary hand) {
  return switch (hand.outcome) {
    HandOutcome.HAND_OUTCOME_PLAYED => 'Played',
    HandOutcome.HAND_OUTCOME_VOID => 'Void',
    _ => 'In progress',
  };
}

/// One-line result for a hand row, from the awards/scores the API
/// returns. Member IDs are shown verbatim: the history API carries no
/// display names (see `history_source.dart`).
String handResultLabel(HandSummary hand) {
  if (hand.outcome == HandOutcome.HAND_OUTCOME_UNSPECIFIED) {
    return 'In progress';
  }
  if (hand.awards.isNotEmpty) {
    return hand.awards
        .map((award) => '${award.memberId} ${formatChipDelta(award.amount)}')
        .join(', ');
  }
  if (hand.scores.isNotEmpty) {
    return hand.scores
        .map((score) => '${score.memberIds.join(', ')}: ${score.points} pts')
        .join(', ');
  }
  return handOutcomeLabel(hand);
}

/// Chip amount with thousands separators, e.g. `1,150`, `−1,150`, `0`.
///
/// Matches how the lobby and the chip ledger format the same amounts
/// (`formatChips` in the lobby view model); deliberately duplicated
/// here rather than imported from the lobby, as the table switch
/// preview does — the two must agree.
String formatChipAmount(Int64 amount) {
  final digits = amount.abs().toString();
  final buffer = StringBuffer();
  for (var i = 0; i < digits.length; i++) {
    if (i > 0 && (digits.length - i) % 3 == 0) buffer.write(',');
    buffer.write(digits[i]);
  }
  final formatted = buffer.toString();
  return amount < Int64.ZERO ? '−$formatted' : formatted;
}

/// Signed chip amount, e.g. `+510`, `−140`, `0`, `+1,150`.
String formatChipDelta(Int64 delta) {
  if (delta == Int64.ZERO) {
    return '0';
  }
  if (delta < Int64.ZERO) {
    return formatChipAmount(delta);
  }
  return '+${formatChipAmount(delta)}';
}

/// Short label for a chip entry kind.
String chipKindLabel(ChipEntryKind kind) {
  return switch (kind) {
    ChipEntryKind.CHIP_ENTRY_KIND_HOST_ADJUSTMENT => 'Host adjustment',
    ChipEntryKind.CHIP_ENTRY_KIND_CONTRIBUTION => 'Contribution',
    ChipEntryKind.CHIP_ENTRY_KIND_AWARD => 'Pot award',
    ChipEntryKind.CHIP_ENTRY_KIND_REFUND => 'Refund',
    _ => 'Chip change',
  };
}

/// Title for a chip ledger row: the entry's own reason when the server
/// supplied one, otherwise the kind — plus the linked hand when known.
///
/// The server always sends a reason for hand rows (`settlement award`,
/// `chips committed to the hand`, `uncalled excess returned`), so the
/// hand number must be appended to the reason too, or a real linked row
/// never names its hand. A reason that already names that hand (the
/// fake source embeds `· Hand 12`) is left as-is.
String chipEntryTitle(ChipEntry entry, {int? handNumber}) {
  final base = entry.reason.isNotEmpty
      ? entry.reason
      : chipKindLabel(entry.kind);
  if (handNumber == null || RegExp('\\bHand $handNumber\\b').hasMatch(base)) {
    return base;
  }
  return '$base · Hand $handNumber';
}

/// Who made a chip entry, as `by <memberId>`, or null when there is
/// nobody else to name.
///
/// The wire carries `actorMemberId` so a host adjustment still names
/// the acting leader after a leadership transfer
/// (`crates/table/src/projection/chips.rs`), and the lobby chip ledger
/// renders it the same way. A member's own commits and refunds carry
/// the member as their own actor, and settlement awards carry none —
/// naming the viewer on their own rows would be noise, so only an
/// actor other than the entry's member is shown. Member IDs are shown
/// verbatim: the history API carries no display names.
String? chipEntryActorLabel(ChipEntry entry) {
  if (!entry.hasActorMemberId() ||
      entry.actorMemberId.isEmpty ||
      entry.actorMemberId == entry.memberId) {
    return null;
  }
  return 'by ${entry.actorMemberId}';
}

/// A chip amount as a screen reader should hear it, unit included and
/// singularised: `1 chip`, `1,150 chips`. Mirrors the lobby chip
/// ledger's spoken amounts over the same rows.
String spokenChipAmount(Int64 amount) =>
    '${formatChipAmount(amount)} ${amount == Int64.ONE ? 'chip' : 'chips'}';

/// Spoken label for the chips balance card: `Balance: 1,150 chips`,
/// as the lobby chip ledger announces its balance header — one stop
/// naming the amount and its unit, not "Balance" and a bare number.
String chipBalanceSpokenLabel(Int64 balance) =>
    'Balance: ${spokenChipAmount(balance)}';

/// One spoken label for a chip row: its title, kind and actor when
/// the title does not already name them, the change in words, and the
/// balance after it.
///
/// The visible row carries the delta's direction by sign and color
/// alone and never names the chips unit; the lobby chip ledger over
/// the same [ChipEntry] rows already reads each row this way, so
/// History matches it: `top-up to 1,000. Host adjustment · by priya.
/// Added 240 chips. Balance after: 1,000 chips.`
String chipEntrySpokenLabel(ChipEntry entry, {int? handNumber}) {
  final title = chipEntryTitle(
    entry,
    handNumber: handNumber,
  ).replaceFirst(RegExp(r'\.$'), '');
  final kind = chipKindLabel(entry.kind);
  final actor = chipEntryActorLabel(entry);
  // The kind is already spoken when the title carries it (the fake
  // source's `Pot award · Hand 12`, or the no-reason fallback);
  // repeating it would read the same words twice.
  final detail = [if (!title.contains(kind)) kind, ?actor].join(' · ');
  final change = switch (entry.delta) {
    final delta when delta > Int64.ZERO => 'Added ${spokenChipAmount(delta)}',
    final delta when delta < Int64.ZERO =>
      'Removed ${spokenChipAmount(-delta)}',
    _ => 'No chips added or removed',
  };
  final label = [
    title,
    if (detail.isNotEmpty) detail,
    change,
    'Balance after: ${spokenChipAmount(entry.balanceAfter)}',
  ].join('. ');
  return '$label.';
}

/// One group of hands sharing a game and a completion date, in the order
/// the API returned them (newest first). [inProgress] hands have no
/// outcome yet; a finished group can still have a null [date] when the
/// API carries no completion time for it.
typedef HandGroup = ({
  String game,
  DateTime? date,
  bool inProgress,
  List<HandSummary> hands,
});

/// Groups hands by game and completion date, preserving API order.
///
/// In-progress is the outcome, not the absence of a completion time:
/// the server does not record completion times yet
/// (`completedAtUnixMs` stays unset), so played and void hands also
/// arrive dateless and must not merge into — or be labelled as — the
/// in-progress group.
List<HandGroup> groupHandsByGameAndDate(List<HandSummary> hands) {
  final groups = <HandGroup>[];
  for (final hand in hands) {
    final inProgress = hand.outcome == HandOutcome.HAND_OUTCOME_UNSPECIFIED;
    final completed = inProgress ? null : handCompletedAt(hand);
    final date = completed == null
        ? null
        : DateTime(completed.year, completed.month, completed.day);
    final game = gameName(hand.rules);
    final index = groups.indexWhere(
      (group) =>
          group.game == game &&
          group.date == date &&
          group.inProgress == inProgress,
    );
    if (index < 0) {
      groups.add((
        game: game,
        date: date,
        inProgress: inProgress,
        hands: [hand],
      ));
    } else {
      groups[index].hands.add(hand);
    }
  }
  return groups;
}

/// Header label for a [HandGroup]: `Texas Hold'em · Nov 27, 2026`,
/// `Texas Hold'em · In progress` while the hands have no outcome, or
/// `Texas Hold'em · Date unknown` for finished hands the API gives no
/// completion time.
String handGroupLabel(HandGroup group) {
  if (group.inProgress) {
    return '${group.game} · In progress';
  }
  if (group.date == null) {
    return '${group.game} · Date unknown';
  }
  return '${group.game} · ${formatHistoryDate(group.date!)}';
}

String _cardName(Card card) =>
    tablePlayingCard(card)?.accessibleName ?? 'Unknown card';

/// One-line, human-readable description of a replay event, using only
/// what the event carries. Member IDs are shown verbatim: the history
/// API carries no display names.
///
/// This is the only text the replay viewer shows per step. It never
/// invents card faces: a deal renders the faces in `visibleCards` as
/// "your cards" only when the deal's member is [viewerMemberId] — the
/// server populates `visibleCards` only for the receiving player
/// (api/dekki/card/v1/history.proto) — and only a count otherwise.
String replayEventDescription(EventView event, {String? viewerMemberId}) {
  return switch (event.whichEvent()) {
    EventView_Event.gameSelected =>
      'Game selected: ${gameName(event.gameSelected.rules)}',
    EventView_Event.handStarted => 'Hand started',
    EventView_Event.cardsDealt => _describeDealt(
      event.cardsDealt,
      viewerMemberId,
    ),
    EventView_Event.cardsPlayed => _describePlayed(event.cardsPlayed),
    EventView_Event.wager => _describeWager(event.wager),
    EventView_Event.handCompleted =>
      'Hand completed · ${handResultLabel(event.handCompleted.summary)}',
    EventView_Event.chipEntry =>
      'Chip entry ${formatChipDelta(event.chipEntry.delta)}'
          '${event.chipEntry.reason.isEmpty ? '' : ' · ${event.chipEntry.reason}'}',
    EventView_Event.sessionChanged => 'Table updated',
    EventView_Event.boardRevealed =>
      'Board: ${event.boardRevealed.cards.map(_cardName).join(', ')}',
    EventView_Event.ruleProgress => _describeProgress(event.ruleProgress),
    EventView_Event.cardsRevealed =>
      '${event.cardsRevealed.memberId} showed '
          '${event.cardsRevealed.cards.map(_cardName).join(', ')}',
    EventView_Event.privateCardMove => _describePrivateMove(
      event.privateCardMove,
    ),
    EventView_Event.notSet => 'Event ${event.cursor}',
  };
}

String _describeDealt(CardsDealt dealt, String? viewerMemberId) {
  final count = '${dealt.count} card${dealt.count == 1 ? '' : 's'}';
  if (dealt.visibleCards.isEmpty) {
    return '${dealt.memberId} dealt $count';
  }
  // Faces are "your cards" only when this deal is the viewer's. Faces
  // on any other member's deal are never labeled as the viewer's —
  // without a known viewer they render as a count only.
  if (viewerMemberId == null || dealt.memberId != viewerMemberId) {
    return '${dealt.memberId} dealt $count';
  }
  final faces = dealt.visibleCards.map(_cardName).join(', ');
  return '${dealt.memberId} dealt $count · your cards: $faces';
}

String _describePlayed(PlayedCards played) {
  final faces = played.cards.map(_cardName).join(', ');
  return '${played.memberId} played $faces';
}

String _describeWager(BettingEvent wager) {
  final verb = switch (wager.kind) {
    BetKind.BET_KIND_BLIND => 'posts blind',
    BetKind.BET_KIND_CHECK => 'checks',
    BetKind.BET_KIND_CALL => 'calls',
    BetKind.BET_KIND_BET => 'bets',
    BetKind.BET_KIND_RAISE => 'raises to',
    BetKind.BET_KIND_FOLD => 'folds',
    BetKind.BET_KIND_ALL_IN => 'goes all-in',
    _ => 'wagers',
  };
  // "Raises to" names the resulting street total, not the increment:
  // a member who already had chips in on this street (a blind, an
  // earlier call) raises by `additionalChips` to reach `streetTotal`
  // (api/dekki/card/v1/holdem.proto). The other verbs name the chips
  // this action adds, as the live "Call <amount>" label does. A raise
  // with no street total recorded falls back to the increment rather
  // than printing "raises to 0".
  final chips =
      wager.kind == BetKind.BET_KIND_RAISE && wager.streetTotal != Int64.ZERO
      ? wager.streetTotal
      : wager.additionalChips;
  final amount = chips == Int64.ZERO ? '' : ' ${formatChipAmount(chips)}';
  return '${wager.memberId} $verb$amount';
}

String _describeProgress(RuleProgress progress) {
  final actor = progress.hasActingMemberId()
      ? ' · ${progress.actingMemberId} to act'
      : '';
  final trump = progress.hasTrump() ? ' · trump ${progress.trump.name}' : '';
  return 'Stage: ${progress.stage}$actor$trump';
}

String _describePrivateMove(PrivateCardMove move) {
  final count = '${move.count} card${move.count == 1 ? '' : 's'}';
  final recipient = move.hasRecipientMemberId()
      ? ' to ${move.recipientMemberId}'
      : '';
  if (move.visibleCards.isEmpty) {
    return '${move.memberId} passed $count$recipient';
  }
  final faces = move.visibleCards.map(_cardName).join(', ');
  return '${move.memberId} passed $count$recipient · $faces';
}
