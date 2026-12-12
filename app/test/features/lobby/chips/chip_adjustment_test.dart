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

  group('TableChipLimits', () {
    const limits = TableChipLimits(
      tableMaximum: 5000,
      ceiling: 8000,
      issued: 6000,
    );

    ChipAdjustmentDraft grant(String member, int previous, int delta) =>
        ChipAdjustmentDraft(
          memberId: member,
          previousBalance: previous,
          delta: delta,
          kind: AdjustKind.ADJUST_KIND_GRANT,
          reason: 'rebuy',
        );

    test('a grant within both limits is valid', () {
      expect(grant('leo', 1000, 2000).validate(limits: limits), isNull);
    });

    test('a grant above the table maximum is refused', () {
      expect(
        grant('leo', 4000, 1500).validate(limits: limits),
        'That puts the stack above the table maximum of 5,000',
      );
    });

    test('a grant past the issued ceiling is refused', () {
      expect(
        grant('leo', 0, 2500).validate(limits: limits),
        'That issues more than the table limit of 8,000 chips',
      );
    });

    test('a removal is never capped, even above the table maximum', () {
      const removal = ChipAdjustmentDraft(
        memberId: 'leo',
        previousBalance: 9000,
        delta: -100,
        kind: AdjustKind.ADJUST_KIND_REMOVAL,
        reason: 'cash out',
      );
      expect(removal.validate(limits: limits), isNull);
    });

    test('a bulk batch counts the issued total in order', () {
      final passes = ChipBulkDraft(
        adjustments: [grant('leo', 0, 1500), grant('jo', 0, 500)],
        reason: 'top-up',
      );
      expect(passes.validate(limits: limits), isNull);
      final crosses = ChipBulkDraft(
        adjustments: [grant('leo', 0, 1500), grant('jo', 0, 1000)],
        reason: 'top-up',
      );
      expect(
        crosses.validate(limits: limits),
        'That issues more than the table limit of 8,000 chips',
      );
    });

    test('a removal earlier in the batch makes room for a grant', () {
      final bulk = ChipBulkDraft(
        adjustments: [
          const ChipAdjustmentDraft(
            memberId: 'mo',
            previousBalance: 3000,
            delta: -1000,
            kind: AdjustKind.ADJUST_KIND_REMOVAL,
            reason: 'rebalance',
          ),
          grant('leo', 0, 2500),
        ],
        reason: 'rebalance',
      );
      expect(bulk.validate(limits: limits), isNull);
    });

    test('the default stack is checked against both limits', () {
      expect(limits.defaultStackError(5000), isNull);
      expect(limits.defaultStackError(5001), 'The table maximum is 5,000');
    });

    test('a view without limits yields none and skips the checks', () {
      expect(TableChipLimits.fromSession(SessionView()), isNull);
      expect(grant('leo', 0, 1 << 40).validate(), isNull);
    });

    test('a view with limits mirrors them', () {
      final view = SessionView(
        chipLimits: ChipLimits(
          tableMaximum: Int64(5000),
          ceiling: Int64(8000),
          issued: Int64(6000),
        ),
      );
      final mirrored = TableChipLimits.fromSession(view)!;
      expect(mirrored.tableMaximum, 5000);
      expect(mirrored.ceiling, 8000);
      expect(mirrored.issued, 6000);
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
