import 'package:dekki/api/gen/dekki/card/v1/commands.pb.dart';
import 'package:dekki/api/gen/dekki/card/v1/table.pb.dart';
import 'package:dekki/core/core.dart';
import 'package:dekki/features/lobby/chips/chip_adjustment.dart';
import 'package:dekki/features/lobby/chips/host_chips_sheet.dart';
import 'package:fixnum/fixnum.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

final _members = [
  MemberView(
    memberId: 'priya',
    displayName: 'Priya',
    stack: Int64(2000),
    seatNumber: 1,
  ),
  MemberView(memberId: 'leo', displayName: 'Leo', seatNumber: 3),
  MemberView(
    memberId: 'jo',
    displayName: 'Jo',
    stack: Int64(900),
    seatNumber: 2,
  ),
  MemberView(memberId: 'sam', displayName: 'Sam', stack: Int64(1150)),
];

Future<void> _pump(
  WidgetTester tester,
  List<ApplyCommandRequest> captured, {
  bool handInProgress = false,
  String viewerMemberId = 'priya',
  int defaultStack = 1000,
  TableChipLimits? chipLimits,
}) async {
  tester.view.physicalSize = const Size(390, 1200);
  tester.view.devicePixelRatio = 1.0;
  addTearDown(tester.view.reset);
  await tester.pumpWidget(
    MaterialApp(
      debugShowCheckedModeBanner: false,
      theme: DekkiTheme.light(),
      home: Scaffold(
        body: HostChipsSheet(
          tableTitle: 'Friday cards',
          members: _members,
          defaultStack: defaultStack,
          viewerMemberId: viewerMemberId,
          leaderMemberId: 'priya',
          handInProgress: handInProgress,
          chipLimits: chipLimits,
          onSubmit: captured.add,
        ),
      ),
    ),
  );
  await tester.pumpAndSettle();
}

Future<void> _selectLeo(WidgetTester tester) async {
  await tester.tap(find.byKey(const ValueKey('host-chips-member-leo')));
  await tester.pumpAndSettle();
  expect(find.text('Adjust Leo'), findsOneWidget);
}

void main() {
  testWidgets(
    'keeps adjustment and bulk-review controls reachable in a short modal '
    'after resize',
    (tester) async {
      final captured = <ApplyCommandRequest>[];
      tester.view.physicalSize = const Size(640, 360);
      tester.view.devicePixelRatio = 1.0;
      addTearDown(tester.view.reset);
      await tester.pumpWidget(
        MaterialApp(
          debugShowCheckedModeBanner: false,
          theme: DekkiTheme.light(),
          home: Builder(
            builder: (context) => Scaffold(
              body: TextButton(
                onPressed: () => showHostChipsSheet(
                  context: context,
                  tableTitle: 'Friday cards',
                  members: _members,
                  defaultStack: 1000,
                  viewerMemberId: 'priya',
                  leaderMemberId: 'priya',
                  handInProgress: false,
                  onSubmit: captured.add,
                ),
                child: const Text('Open chips'),
              ),
            ),
          ),
        ),
      );
      await tester.tap(find.text('Open chips'));
      await tester.pumpAndSettle();
      expect(tester.takeException(), isNull);
      expect(find.byTooltip('Close').hitTestable(), findsOneWidget);

      // The adjustment controls stay reachable in the 360px modal: the
      // form scrolls instead of clipping below the header.
      final leoTile = find.byKey(const ValueKey('host-chips-member-leo'));
      await tester.ensureVisible(leoTile);
      await tester.pumpAndSettle();
      await tester.tap(leoTile);
      await tester.pumpAndSettle();
      await tester.enterText(
        find.byKey(const ValueKey('host-chips-amount')),
        '1000',
      );
      await tester.enterText(
        find.byKey(const ValueKey('host-chips-reason')),
        'rebuy',
      );
      await tester.pumpAndSettle();
      final apply = find.byKey(const ValueKey('host-chips-apply'));
      await tester.ensureVisible(apply);
      await tester.pumpAndSettle();
      expect(apply.hitTestable(), findsOneWidget);

      // The bulk-review controls are reachable too, in the same modal.
      final threshold = find.byKey(const ValueKey('host-chips-bulk-threshold'));
      await tester.ensureVisible(threshold);
      await tester.pumpAndSettle();
      await tester.enterText(threshold, '1000');
      await tester.enterText(
        find.byKey(const ValueKey('host-chips-bulk-reason')),
        'top-up to 1,000',
      );
      await tester.pumpAndSettle();
      final review = find.byKey(const ValueKey('host-chips-bulk-review'));
      await tester.ensureVisible(review);
      await tester.pumpAndSettle();
      expect(review.hitTestable(), findsOneWidget);
      await tester.tap(review);
      await tester.pumpAndSettle();
      expect(find.text('Review 2 changes'), findsOneWidget);
      final bulkApply = find.byKey(const ValueKey('host-chips-bulk-apply'));
      await tester.ensureVisible(bulkApply);
      await tester.pumpAndSettle();
      expect(bulkApply.hitTestable(), findsOneWidget);

      // Resize shorter: the review apply stays reachable, and the Close
      // button is not pushed off-screen.
      tester.view.physicalSize = const Size(640, 260);
      await tester.pumpAndSettle();
      expect(tester.takeException(), isNull);
      await tester.ensureVisible(bulkApply);
      await tester.pumpAndSettle();
      expect(bulkApply.hitTestable(), findsOneWidget);
      expect(find.byTooltip('Close').hitTestable(), findsOneWidget);
      await tester.tap(bulkApply);
      await tester.pumpAndSettle();
      expect(captured.length, 1);
      expect(
        captured.single.whichCommand(),
        ApplyCommandRequest_Command.bulkAdjustStack,
      );

      // Reopen at the shorter height: the single adjustment Apply is
      // reachable there as well.
      await tester.tap(find.text('Open chips'));
      await tester.pumpAndSettle();
      await tester.ensureVisible(leoTile);
      await tester.pumpAndSettle();
      await tester.tap(leoTile);
      await tester.pumpAndSettle();
      await tester.enterText(
        find.byKey(const ValueKey('host-chips-amount')),
        '1000',
      );
      await tester.enterText(
        find.byKey(const ValueKey('host-chips-reason')),
        'rebuy',
      );
      await tester.pumpAndSettle();
      await tester.ensureVisible(apply);
      await tester.pumpAndSettle();
      expect(apply.hitTestable(), findsOneWidget);
      await tester.tap(apply);
      await tester.pumpAndSettle();
      expect(captured.length, 2);
      expect(
        captured.last.whichCommand(),
        ApplyCommandRequest_Command.adjustStack,
      );
    },
  );

  testWidgets('per-member edit shows before, change and after', (tester) async {
    final captured = <ApplyCommandRequest>[];
    await _pump(tester, captured);
    await _selectLeo(tester);

    await tester.enterText(
      find.byKey(const ValueKey('host-chips-amount')),
      '1000',
    );
    await tester.pumpAndSettle();
    expect(find.text('Before'), findsOneWidget);
    expect(find.text('+1,000'), findsOneWidget);
    expect(find.text('1,000'), findsWidgets);
  });

  testWidgets('reason is required before Apply', (tester) async {
    final captured = <ApplyCommandRequest>[];
    await _pump(tester, captured);
    await _selectLeo(tester);

    await tester.enterText(
      find.byKey(const ValueKey('host-chips-amount')),
      '1000',
    );
    await tester.pumpAndSettle();
    // The mockup's help: the disabled Apply says why.
    expect(find.text('Add a reason first'), findsOneWidget);
    final apply = tester.widget<FilledButton>(
      find.byKey(const ValueKey('host-chips-apply')),
    );
    expect(apply.onPressed, isNull);

    await tester.enterText(
      find.byKey(const ValueKey('host-chips-reason')),
      'rebuy',
    );
    await tester.pumpAndSettle();
    expect(find.text('Add a reason first'), findsNothing);
    await tester.tap(find.byKey(const ValueKey('host-chips-apply')));
    await tester.pumpAndSettle();

    expect(captured.length, 1);
    final request = captured.single;
    expect(request.whichCommand(), ApplyCommandRequest_Command.adjustStack);
    expect(request.adjustStack.memberId, 'leo');
    expect(request.adjustStack.delta, Int64(1000));
    expect(request.adjustStack.reason, 'rebuy');
    expect(request.adjustStack.kind, AdjustKind.ADJUST_KIND_GRANT);
  });

  testWidgets('a removal past the stack is refused in the sheet', (
    tester,
  ) async {
    final captured = <ApplyCommandRequest>[];
    await _pump(tester, captured);
    await tester.tap(find.byKey(const ValueKey('host-chips-member-jo')));
    await tester.pumpAndSettle();

    await tester.tap(find.text('Removal'));
    await tester.pumpAndSettle();
    await tester.enterText(
      find.byKey(const ValueKey('host-chips-amount')),
      '1000',
    );
    await tester.enterText(
      find.byKey(const ValueKey('host-chips-reason')),
      'mistake',
    );
    await tester.pumpAndSettle();
    expect(
      find.text('That takes 1,000 more than the stack holds'),
      findsOneWidget,
    );
    final apply = tester.widget<FilledButton>(
      find.byKey(const ValueKey('host-chips-apply')),
    );
    expect(apply.onPressed, isNull);
    expect(captured, isEmpty);
  });

  testWidgets('bulk top-up goes through a review list first', (tester) async {
    final captured = <ApplyCommandRequest>[];
    await _pump(tester, captured);

    await tester.enterText(
      find.byKey(const ValueKey('host-chips-bulk-threshold')),
      '1000',
    );
    await tester.enterText(
      find.byKey(const ValueKey('host-chips-bulk-reason')),
      'top-up to 1,000',
    );
    await tester.pumpAndSettle();
    expect(find.text('Review 2'), findsOneWidget);

    await tester.tap(find.byKey(const ValueKey('host-chips-bulk-review')));
    await tester.pumpAndSettle();
    // The review step lists every change before anything is submitted.
    expect(find.text('Review 2 changes'), findsOneWidget);
    expect(find.text('0 → 1,000'), findsOneWidget);
    expect(find.text('900 → 1,000'), findsOneWidget);
    expect(captured, isEmpty);

    await tester.tap(find.byKey(const ValueKey('host-chips-bulk-apply')));
    await tester.pumpAndSettle();
    expect(captured.length, 1);
    final request = captured.single;
    expect(request.whichCommand(), ApplyCommandRequest_Command.bulkAdjustStack);
    final adjustments = request.bulkAdjustStack.adjustments;
    expect(adjustments.map((adjustment) => adjustment.memberId), ['leo', 'jo']);
    expect(adjustments[0].delta, Int64(1000));
    expect(adjustments[1].delta, Int64(100));
    expect(adjustments.map((adjustment) => adjustment.reason).toSet(), {
      'top-up to 1,000',
    });
    expect(adjustments.map((adjustment) => adjustment.kind).toSet(), {
      AdjustKind.ADJUST_KIND_GRANT,
    });
  });

  testWidgets('bulk review can go back without submitting', (tester) async {
    final captured = <ApplyCommandRequest>[];
    await _pump(tester, captured);

    await tester.enterText(
      find.byKey(const ValueKey('host-chips-bulk-threshold')),
      '1000',
    );
    await tester.enterText(
      find.byKey(const ValueKey('host-chips-bulk-reason')),
      'top-up to 1,000',
    );
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const ValueKey('host-chips-bulk-review')));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const ValueKey('host-chips-bulk-back')));
    await tester.pumpAndSettle();
    expect(find.text('Top up everyone below'), findsOneWidget);
    expect(captured, isEmpty);
  });

  testWidgets('a grant above the table maximum is refused in the sheet', (
    tester,
  ) async {
    final captured = <ApplyCommandRequest>[];
    await _pump(
      tester,
      captured,
      chipLimits: const TableChipLimits(
        tableMaximum: 3000,
        ceiling: 10000,
        issued: 4050,
      ),
    );
    await _selectLeo(tester);
    await tester.enterText(
      find.byKey(const ValueKey('host-chips-amount')),
      '3500',
    );
    await tester.enterText(
      find.byKey(const ValueKey('host-chips-reason')),
      'rebuy',
    );
    await tester.pumpAndSettle();
    expect(
      find.text('That puts the stack above the table maximum of 3,000'),
      findsOneWidget,
    );
    final apply = tester.widget<FilledButton>(
      find.byKey(const ValueKey('host-chips-apply')),
    );
    expect(apply.onPressed, isNull);
    expect(captured, isEmpty);
  });

  testWidgets('an over-limit bulk top-up is explained, not reviewed', (
    tester,
  ) async {
    final captured = <ApplyCommandRequest>[];
    await _pump(
      tester,
      captured,
      chipLimits: const TableChipLimits(
        tableMaximum: 10000,
        ceiling: 5000,
        issued: 4050,
      ),
    );
    await tester.enterText(
      find.byKey(const ValueKey('host-chips-bulk-threshold')),
      '2000',
    );
    await tester.enterText(
      find.byKey(const ValueKey('host-chips-bulk-reason')),
      'top-up',
    );
    await tester.pumpAndSettle();
    expect(
      find.text('That issues more than the table limit of 5,000 chips'),
      findsOneWidget,
    );
    final review = tester.widget<FilledButton>(
      find.byKey(const ValueKey('host-chips-bulk-review')),
    );
    expect(review.onPressed, isNull);
    expect(captured, isEmpty);
  });

  testWidgets('a default stack above the table maximum cannot be set', (
    tester,
  ) async {
    final captured = <ApplyCommandRequest>[];
    await _pump(
      tester,
      captured,
      defaultStack: 0,
      chipLimits: const TableChipLimits(
        tableMaximum: 3000,
        ceiling: 10000,
        issued: 4050,
      ),
    );
    await tester.enterText(
      find.byKey(const ValueKey('host-chips-default-stack')),
      '3500',
    );
    await tester.pumpAndSettle();
    expect(find.text('The table maximum is 3,000'), findsOneWidget);
    final set = tester.widget<FilledButton>(
      find.byKey(const ValueKey('host-chips-set-default-stack')),
    );
    expect(set.onPressed, isNull);
    expect(captured, isEmpty);
  });

  testWidgets('default stack submits set_default_stack', (tester) async {
    final captured = <ApplyCommandRequest>[];
    await _pump(tester, captured, defaultStack: 0);

    await tester.enterText(
      find.byKey(const ValueKey('host-chips-default-stack')),
      '1500',
    );
    await tester.pumpAndSettle();
    await tester.tap(
      find.byKey(const ValueKey('host-chips-set-default-stack')),
    );
    await tester.pumpAndSettle();
    expect(captured.length, 1);
    final request = captured.single;
    expect(request.whichCommand(), ApplyCommandRequest_Command.setDefaultStack);
    expect(request.setDefaultStack, Int64(1500));
  });

  testWidgets('during a hand editing is disabled with a note', (tester) async {
    final captured = <ApplyCommandRequest>[];
    await _pump(tester, captured, handInProgress: true);

    expect(
      find.text(
        'Chip adjustments change between hands — available when this hand ends.',
      ),
      findsOneWidget,
    );
    await tester.tap(find.byKey(const ValueKey('host-chips-member-leo')));
    await tester.pumpAndSettle();
    expect(find.text('Adjust Leo'), findsNothing);
    final setDefault = tester.widget<FilledButton>(
      find.byKey(const ValueKey('host-chips-set-default-stack')),
    );
    expect(setDefault.onPressed, isNull);
    final review = tester.widget<FilledButton>(
      find.byKey(const ValueKey('host-chips-bulk-review')),
    );
    expect(review.onPressed, isNull);
    expect(captured, isEmpty);
  });

  testWidgets('a non-leader sees stacks but no editing', (tester) async {
    final captured = <ApplyCommandRequest>[];
    await _pump(tester, captured, viewerMemberId: 'jo');

    expect(find.text('Only the host adjusts chips.'), findsOneWidget);
    await tester.tap(find.byKey(const ValueKey('host-chips-member-leo')));
    await tester.pumpAndSettle();
    expect(find.text('Adjust Leo'), findsNothing);
    expect(find.text('Reset chips'), findsNothing);
    expect(captured, isEmpty);
  });

  testWidgets('reset chips stays enabled during a hand for the leader', (
    tester,
  ) async {
    final captured = <ApplyCommandRequest>[];
    await _pump(tester, captured, handInProgress: true);

    // Adjustments are disabled mid-hand, but the reset is not.
    final setDefault = tester.widget<FilledButton>(
      find.byKey(const ValueKey('host-chips-set-default-stack')),
    );
    expect(setDefault.onPressed, isNull);
    final reset = tester.widget<OutlinedButton>(
      find.byKey(const ValueKey('host-chips-reset')),
    );
    expect(reset.onPressed, isNotNull);

    await tester.ensureVisible(find.byKey(const ValueKey('host-chips-reset')));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const ValueKey('host-chips-reset')));
    await tester.pumpAndSettle();
    expect(find.textContaining('returns to the default stack'), findsOneWidget);
    await tester.tap(find.widgetWithText(FilledButton, 'Reset chips'));
    await tester.pumpAndSettle();

    expect(captured.length, 1);
    expect(
      captured.single.whichCommand(),
      ApplyCommandRequest_Command.resetChips,
    );
  });

  testWidgets('reset chips confirms and submits between hands', (tester) async {
    final captured = <ApplyCommandRequest>[];
    await _pump(tester, captured);

    await tester.ensureVisible(find.byKey(const ValueKey('host-chips-reset')));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const ValueKey('host-chips-reset')));
    await tester.pumpAndSettle();
    await tester.tap(find.widgetWithText(FilledButton, 'Reset chips'));
    await tester.pumpAndSettle();
    expect(captured.length, 1);
    expect(
      captured.single.whichCommand(),
      ApplyCommandRequest_Command.resetChips,
    );
  });

  testWidgets('reset chips cancels without submitting', (tester) async {
    final captured = <ApplyCommandRequest>[];
    await _pump(tester, captured);

    await tester.ensureVisible(find.byKey(const ValueKey('host-chips-reset')));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const ValueKey('host-chips-reset')));
    await tester.pumpAndSettle();
    await tester.tap(find.widgetWithText(TextButton, 'Cancel'));
    await tester.pumpAndSettle();
    expect(captured, isEmpty);
  });

  testWidgets('reset chips is disabled without a default stack', (
    tester,
  ) async {
    final captured = <ApplyCommandRequest>[];
    await _pump(tester, captured, defaultStack: 0);

    expect(find.textContaining('Set a default stack first'), findsOneWidget);
    final reset = tester.widget<OutlinedButton>(
      find.byKey(const ValueKey('host-chips-reset')),
    );
    expect(reset.onPressed, isNull);
    expect(captured, isEmpty);
  });
}
