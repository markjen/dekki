import 'package:dekki/api/gen/dekki/card/v1/commands.pb.dart';
import 'package:dekki/api/gen/dekki/card/v1/history.pb.dart';
import 'package:dekki/api/gen/dekki/card/v1/table.pb.dart';
import 'package:dekki/features/lobby/chips/chip_adjustment.dart';
import 'package:fixnum/fixnum.dart';
import 'package:flutter_test/flutter_test.dart';

void main() {
  group('ChipAdjustmentDraft.validate', () {
    const draft = ChipAdjustmentDraft(
      memberId: 'leo',
      previousBalance: 0,
      delta: 1000,
      kind: AdjustKind.ADJUST_KIND_GRANT,
      reason: 'rebuy',
    );

    test('a grant with a reason is valid', () {
      expect(draft.validate(), isNull);
      expect(draft.newBalance, 1000);
      expect(draft.signedChange, '+1,000');
    });

    test('reason is required, blank counts as missing', () {
      const missing = ChipAdjustmentDraft(
        memberId: 'leo',
        previousBalance: 0,
        delta: 1000,
        kind: AdjustKind.ADJUST_KIND_GRANT,
        reason: '   ',
      );
      expect(missing.validate(), 'Add a reason first');
    });

    test('a zero change is refused', () {
      const zero = ChipAdjustmentDraft(
        memberId: 'leo',
        previousBalance: 500,
        delta: 0,
        kind: AdjustKind.ADJUST_KIND_CORRECTION,
        reason: 'fix',
      );
      expect(zero.validate(), 'Enter a change other than 0');
    });

    test('a grant cannot take chips away', () {
      const wrong = ChipAdjustmentDraft(
        memberId: 'leo',
        previousBalance: 500,
        delta: -100,
        kind: AdjustKind.ADJUST_KIND_GRANT,
        reason: 'fix',
      );
      expect(wrong.validate(), 'A grant adds chips');
    });

    test('a removal cannot add chips', () {
      const wrong = ChipAdjustmentDraft(
        memberId: 'leo',
        previousBalance: 500,
        delta: 100,
        kind: AdjustKind.ADJUST_KIND_REMOVAL,
        reason: 'mistake',
      );
      expect(wrong.validate(), 'A removal takes chips away');
    });

    test('a correction may go either way', () {
      const up = ChipAdjustmentDraft(
        memberId: 'leo',
        previousBalance: 500,
        delta: 100,
        kind: AdjustKind.ADJUST_KIND_CORRECTION,
        reason: 'fix',
      );
      const down = ChipAdjustmentDraft(
        memberId: 'leo',
        previousBalance: 500,
        delta: -100,
        kind: AdjustKind.ADJUST_KIND_CORRECTION,
        reason: 'fix',
      );
      expect(up.validate(), isNull);
      expect(down.validate(), isNull);
      expect(down.newBalance, 400);
      expect(down.signedChange, '-100');
    });

    test('a change cannot take more than the stack holds', () {
      const over = ChipAdjustmentDraft(
        memberId: 'leo',
        previousBalance: 100,
        delta: -500,
        kind: AdjustKind.ADJUST_KIND_REMOVAL,
        reason: 'mistake',
      );
      expect(over.validate(), 'That takes 500 more than the stack holds');
    });

    test('fromAmount signs the amount by kind', () {
      final grant = ChipAdjustmentDraft.fromAmount(
        memberId: 'leo',
        previousBalance: 0,
        amount: 1000,
        kind: AdjustKind.ADJUST_KIND_GRANT,
        reason: 'rebuy',
      );
      final removal = ChipAdjustmentDraft.fromAmount(
        memberId: 'leo',
        previousBalance: 1000,
        amount: 250,
        kind: AdjustKind.ADJUST_KIND_REMOVAL,
        reason: 'mistake',
      );
      final correctionDown = ChipAdjustmentDraft.fromAmount(
        memberId: 'leo',
        previousBalance: 1000,
        amount: 50,
        kind: AdjustKind.ADJUST_KIND_CORRECTION,
        reason: 'fix',
        negative: true,
      );
      expect(grant.delta, 1000);
      expect(removal.delta, -250);
      expect(correctionDown.delta, -50);
    });

    test('toCommand carries the trimmed reason', () {
      const spaced = ChipAdjustmentDraft(
        memberId: 'leo',
        previousBalance: 0,
        delta: 1000,
        kind: AdjustKind.ADJUST_KIND_GRANT,
        reason: '  rebuy  ',
      );
      final command = spaced.toCommand();
      expect(command.memberId, 'leo');
      expect(command.delta, Int64(1000));
      expect(command.reason, 'rebuy');
      expect(command.kind, AdjustKind.ADJUST_KIND_GRANT);
    });
  });

  group('ChipBulkDraft', () {
    test('an empty batch is refused', () {
      const bulk = ChipBulkDraft(adjustments: [], reason: 'top-up');
      expect(bulk.validate(), 'Nothing to change');
    });

    test('more than 100 adjustments are refused', () {
      final drafts = [
        for (var i = 0; i < 101; i++)
          ChipAdjustmentDraft(
            memberId: 'm$i',
            previousBalance: 0,
            delta: 100,
            kind: AdjustKind.ADJUST_KIND_GRANT,
            reason: 'top-up',
          ),
      ];
      final bulk = ChipBulkDraft(adjustments: drafts, reason: 'top-up');
      expect(bulk.validate(), 'A bulk change holds at most 100 members');
    });

    test('a batch without a reason is refused', () {
      const bulk = ChipBulkDraft(
        adjustments: [
          ChipAdjustmentDraft(
            memberId: 'leo',
            previousBalance: 0,
            delta: 100,
            kind: AdjustKind.ADJUST_KIND_GRANT,
            reason: 'top-up',
          ),
        ],
        reason: '',
      );
      expect(bulk.validate(), 'Add a reason first');
    });

    test('a bad member draft refuses the whole batch', () {
      const bulk = ChipBulkDraft(
        adjustments: [
          ChipAdjustmentDraft(
            memberId: 'leo',
            previousBalance: 0,
            delta: 100,
            kind: AdjustKind.ADJUST_KIND_GRANT,
            reason: 'top-up',
          ),
          ChipAdjustmentDraft(
            memberId: 'jo',
            previousBalance: 10,
            delta: -500,
            kind: AdjustKind.ADJUST_KIND_REMOVAL,
            reason: 'top-up',
          ),
        ],
        reason: 'top-up',
      );
      expect(bulk.validate(), 'That takes 500 more than the stack holds');
    });

    test('toCommand copies the shared reason into every adjustment', () {
      const bulk = ChipBulkDraft(
        adjustments: [
          ChipAdjustmentDraft(
            memberId: 'leo',
            previousBalance: 0,
            delta: 1000,
            kind: AdjustKind.ADJUST_KIND_GRANT,
            reason: 'top-up to 1,000',
          ),
        ],
        reason: 'top-up to 1,000',
      );
      final command = bulk.toCommand();
      expect(command.adjustments.length, 1);
      expect(command.adjustments.first.reason, 'top-up to 1,000');
    });
  });

  group('topUpBelow', () {
    test('grants only members below the threshold, up to it', () {
      final members = [
        MemberView(memberId: 'leo', displayName: 'Leo'),
        MemberView(memberId: 'jo', displayName: 'Jo', stack: Int64(900)),
        MemberView(memberId: 'sam', displayName: 'Sam', stack: Int64(1000)),
        MemberView(memberId: 'mia', displayName: 'Mia', stack: Int64(1400)),
      ];
      final drafts = topUpBelow(
        members: members,
        threshold: 1000,
        reason: 'top-up to 1,000',
      );
      expect(drafts.map((draft) => draft.memberId), ['leo', 'jo']);
      expect(drafts[0].delta, 1000);
      expect(drafts[0].newBalance, 1000);
      expect(drafts[1].delta, 100);
      expect(drafts[1].newBalance, 1000);
      expect(drafts[0].kind, AdjustKind.ADJUST_KIND_GRANT);
    });
  });

  group('chipEntryKindLabel', () {
    test('names every kind', () {
      expect(
        chipEntryKindLabel(ChipEntryKind.CHIP_ENTRY_KIND_HOST_ADJUSTMENT),
        'Host adjustment',
      );
      expect(
        chipEntryKindLabel(ChipEntryKind.CHIP_ENTRY_KIND_CONTRIBUTION),
        'Contribution',
      );
      expect(chipEntryKindLabel(ChipEntryKind.CHIP_ENTRY_KIND_AWARD), 'Award');
      expect(
        chipEntryKindLabel(ChipEntryKind.CHIP_ENTRY_KIND_REFUND),
        'Refund',
      );
    });
  });
}
