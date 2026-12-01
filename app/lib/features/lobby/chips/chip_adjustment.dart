/// Host chip adjustments: the client-side drafts for `AdjustStack`,
/// `BulkAdjustStack` and `set_default_stack` (#100, over the #63 engine).
///
/// The validation here mirrors the server exactly where the client can
/// know the answer, so a refused draft is explained before it is sent:
///
/// * `Ledger::adjust` (`crates/ledger`): the note is required and
///   non-empty, the amount is non-zero, a grant adds chips and a removal
///   takes them away, and the new balance cannot go below zero.
/// * `Chips::apply` (`crates/table/src/chips`): a bulk batch is non-empty
///   and holds at most `MAX_BULK_ADJUSTMENTS` (100) adjustments; the
///   engine applies it atomically or refuses it as a whole.
///
/// Two server checks have no client-side mirror and are refused at
/// commit instead: the table maximum and the ceiling on what an
/// adjustment may add (the projection carries no limits), and authority
/// (the actor must be the current leader, between hands). The sheet
/// disables editing during a hand; a refused draft still shows the
/// refreshed lobby, never an error toast, per the lobby's `_submit`.
library;

import 'package:fixnum/fixnum.dart';

import '../../../api/gen/dekki/card/v1/commands.pb.dart';
import '../../../api/gen/dekki/card/v1/history.pb.dart';
import '../../../api/gen/dekki/card/v1/table.pb.dart';
import '../lobby_view_model.dart';

/// The most adjustments one bulk command may carry
/// (`MAX_BULK_ADJUSTMENTS`, `crates/table/src/chips`, #63).
const int maxBulkAdjustments = 100;

/// Formats a signed chip change the way the mockups show it: `+1,000`,
/// `-500`.
String formatSignedChips(int value) {
  return value > 0 ? '+${formatChips(value)}' : formatChips(value);
}

/// One host adjustment, drafted: whose stack changes, from what, by how
/// much, of which kind, and why.
class ChipAdjustmentDraft {
  const ChipAdjustmentDraft({
    required this.memberId,
    required this.previousBalance,
    required this.delta,
    required this.kind,
    required this.reason,
  });

  /// Builds a draft from an unsigned [amount] and its direction: a
  /// grant is always positive, a removal always negative, and a
  /// correction takes [negative] as its sign.
  factory ChipAdjustmentDraft.fromAmount({
    required String memberId,
    required int previousBalance,
    required int amount,
    required AdjustKind kind,
    required String reason,
    bool negative = false,
  }) {
    final delta = switch (kind) {
      AdjustKind.ADJUST_KIND_GRANT => amount,
      AdjustKind.ADJUST_KIND_REMOVAL => -amount,
      AdjustKind.ADJUST_KIND_CORRECTION => negative ? -amount : amount,
      _ => amount,
    };
    return ChipAdjustmentDraft(
      memberId: memberId,
      previousBalance: previousBalance,
      delta: delta,
      kind: kind,
      reason: reason,
    );
  }

  final String memberId;

  /// The member's stack before this change, from the session view.
  final int previousBalance;

  /// Signed change; the sign must match [kind].
  final int delta;

  final AdjustKind kind;

  /// The host's note; required, non-empty. It becomes the ledger row
  /// players see, so it is never optional.
  final String reason;

  /// The member's stack after this change.
  int get newBalance => previousBalance + delta;

  /// The signed change as shown in the sheet: `+1,000`, `-500`.
  String get signedChange => formatSignedChips(delta);

  /// Why this draft cannot be submitted yet, or null when it can.
  /// Mirrors `Ledger::adjust` (#63).
  String? validate() {
    if (reason.trim().isEmpty) {
      return 'Add a reason first';
    }
    if (delta == 0) {
      return 'Enter a change other than 0';
    }
    if (kind == AdjustKind.ADJUST_KIND_GRANT && delta < 0) {
      return 'A grant adds chips';
    }
    if (kind == AdjustKind.ADJUST_KIND_REMOVAL && delta > 0) {
      return 'A removal takes chips away';
    }
    if (newBalance < 0) {
      return 'That takes ${formatChips(-delta)} more than the stack holds';
    }
    return null;
  }

  /// The wire command for this one adjustment.
  AdjustStack toCommand() => AdjustStack(
    memberId: memberId,
    delta: Int64(delta),
    reason: reason.trim(),
    kind: kind,
  );
}

/// A bulk adjustment, drafted: several adjustments sharing one host
/// reason, presented for an explicit review step before submitting
/// (`docs/user-flows.md`, "Stack setup and betting"). The wire carries
/// one reason per adjustment, so the shared reason is copied into each.
class ChipBulkDraft {
  const ChipBulkDraft({required this.adjustments, required this.reason});

  final List<ChipAdjustmentDraft> adjustments;

  /// The one reason for the whole batch, copied into every adjustment.
  final String reason;

  /// Why this batch cannot be submitted yet, or null when it can.
  String? validate() {
    if (adjustments.isEmpty) {
      return 'Nothing to change';
    }
    if (adjustments.length > maxBulkAdjustments) {
      return 'A bulk change holds at most $maxBulkAdjustments members';
    }
    if (reason.trim().isEmpty) {
      return 'Add a reason first';
    }
    for (final adjustment in adjustments) {
      final error = adjustment.validate();
      if (error != null) return error;
    }
    return null;
  }

  /// The wire command for the whole batch, applied atomically (#63).
  BulkAdjustStack toCommand() => BulkAdjustStack(
    adjustments: [for (final draft in adjustments) draft.toCommand()],
  );
}

/// Builds the top-up batch for the bulk flow: every member below
/// [threshold] gets a grant up to [threshold], each with [reason].
/// Members already at or above the threshold are untouched, so the
/// batch holds only members who actually change.
List<ChipAdjustmentDraft> topUpBelow({
  required List<MemberView> members,
  required int threshold,
  required String reason,
}) {
  return [
    for (final member in members)
      if (member.stack.toInt() < threshold)
        ChipAdjustmentDraft(
          memberId: member.memberId,
          previousBalance: member.stack.toInt(),
          delta: threshold - member.stack.toInt(),
          kind: AdjustKind.ADJUST_KIND_GRANT,
          reason: reason,
        ),
  ];
}

/// Short label for a ledger row's kind, matching the mockups' ledger.
String chipEntryKindLabel(ChipEntryKind kind) {
  return switch (kind) {
    ChipEntryKind.CHIP_ENTRY_KIND_HOST_ADJUSTMENT => 'Host adjustment',
    ChipEntryKind.CHIP_ENTRY_KIND_CONTRIBUTION => 'Contribution',
    ChipEntryKind.CHIP_ENTRY_KIND_AWARD => 'Award',
    ChipEntryKind.CHIP_ENTRY_KIND_REFUND => 'Refund',
    _ => 'Chip change',
  };
}
