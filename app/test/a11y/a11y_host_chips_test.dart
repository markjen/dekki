/// Accessibility guideline coverage for the host chips sheet and the
/// out-of-chips ledger (#115).
///
/// The guideline checks below (tap-target, labelled-target and WCAG
/// text contrast via `checkA11yGuidelines`, light and dark) cover the
/// adjust, bulk-review, during-play and ledger states. On top of
/// those, exact merged-label assertions pin how the sheet reads to a
/// screen reader: each Stacks row is one button labelled name and seat
/// (its stack chip a node of its own) — the avatar initials beside the name are decoration and
/// must not be announced as a gibberish prefix (the leftover disclosed
/// in the PR #631 review; the lobby and Move deal rows were fixed in
/// #631/#630) — the edit validation error is a live region, the
/// Reset-chips confirmation dialog is labelled in words, a non-leader
/// hears why editing is off, and the sheet stays usable at 200% text.
/// Command submission itself is covered by the host chips feature
/// tests; here the sheet is checked as a screen reader meets it.
library;

import 'dart:async';
import 'dart:ui' as ui;

import 'package:dekki/api/gen/dekki/card/v1/table.pb.dart';
import 'package:dekki/features/lobby/chips/chip_ledger_sheet.dart';
import 'package:dekki/features/lobby/chips/host_chips_sheet.dart';
import 'package:fixnum/fixnum.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../core/test_helpers.dart';
import 'a11y_test_helpers.dart';

/// Every semantics node's data, walked from the render view's root
/// (as in `a11y_seat_picker_test.dart`): the rows merge their label
/// onto a parent node, so assertions read the tree.
Future<List<SemanticsData>> _semantics(WidgetTester tester) async {
  final nodes = <SemanticsData>[];
  final handle = tester.ensureSemantics();
  try {
    await tester.pump();
    SemanticsNode? root;
    for (final renderView in tester.binding.renderViews) {
      root = renderView.owner?.semanticsOwner?.rootSemanticsNode;
      if (root != null) break;
    }
    void visit(SemanticsNode node) {
      nodes.add(node.getSemanticsData());
      node.visitChildren((child) {
        visit(child);
        return true;
      });
    }

    if (root != null) visit(root);
    return nodes;
  } finally {
    handle.dispose();
  }
}

/// The single node labelled exactly [label].
SemanticsData _byLabel(
  List<SemanticsData> nodes,
  String label,
) => nodes.singleWhere(
  (node) => node.label == label,
  orElse: () {
    fail(
      'no semantics node labelled "$label"; labels: '
      '${nodes.map((node) => node.label).where((l) => l.isNotEmpty).toList()}',
    );
  },
);

/// Asserts some node is labelled exactly [label], for sheet titles
/// where uniqueness does not hold: the sheet container carries the
/// title as its semantic label beside the title text.
void _expectLabelPresent(List<SemanticsData> nodes, String label) {
  expect(nodes.where((node) => node.label == label), isNotEmpty, reason: label);
}

/// Asserts [label] is one enabled button target with a tap action.
void _expectButton(List<SemanticsData> nodes, String label) {
  final row = _byLabel(nodes, label);
  expect(row.flagsCollection.isButton, isTrue, reason: label);
  expect(row.flagsCollection.isEnabled, ui.Tristate.isTrue, reason: label);
  expect(row.hasAction(ui.SemanticsAction.tap), isTrue, reason: label);
}

/// Asserts the sheet's Close button is the tooltip-labelled, enabled
/// button the sheet focuses on open.
void _expectCloseFocused(List<SemanticsData> nodes) {
  final close = nodes.singleWhere((node) => node.tooltip == 'Close');
  expect(close.flagsCollection.isButton, isTrue);
  expect(close.flagsCollection.isEnabled, ui.Tristate.isTrue);
  expect(close.flagsCollection.isFocused, ui.Tristate.isTrue);
}

void main() {
  setUpAll(loadBundledFonts);

  for (final brightness in Brightness.values) {
    testWidgets('host chip adjustment (${brightness.name})', (tester) async {
      await _openHostChips(tester, brightness);
      await checkA11yGuidelines(tester);

      await tester.tap(find.byKey(const ValueKey('host-chips-member-leo')));
      await tester.pumpAndSettle();
      final edit = find.text('Adjust Leo');
      await tester.ensureVisible(edit);
      await tester.pumpAndSettle();
      await checkA11yGuidelines(tester);

      final amount = find.byKey(const ValueKey('host-chips-amount'));
      await tester.ensureVisible(amount);
      await tester.enterText(amount, '1000');
      final reason = find.byKey(const ValueKey('host-chips-reason'));
      await tester.ensureVisible(reason);
      await tester.enterText(reason, 'rebuy');
      await tester.pumpAndSettle();

      final apply = find.byKey(const ValueKey('host-chips-apply'));
      await tester.ensureVisible(apply);
      await tester.pumpAndSettle();
      expect(tester.widget<FilledButton>(apply).onPressed, isNotNull);
      await checkA11yGuidelines(tester);
    });

    testWidgets('host chips stacks rows read as name, seat and stack '
        '(${brightness.name})', (tester) async {
      await _openHostChips(tester, brightness);
      await checkA11yGuidelines(tester);

      var nodes = await _semantics(tester);
      // The sheet names itself and the table state in words.
      _expectLabelPresent(nodes, 'Chips');
      _expectLabelPresent(nodes, 'Friday cards · between hands');
      _expectCloseFocused(nodes);
      // Each member is one enabled button target labelled name (the
      // viewer marked as such) and seat — without the avatar initials
      // ("PR", "JO", "LE") as a prefix. The stack chip beside each
      // row is its own labelled node.
      for (final label in [
        'Priya (you)\nSeat 1',
        'Jo\nSeat 2',
        'Leo\nSeat 3',
      ]) {
        _expectButton(nodes, label);
      }
      for (final stack in ['2,000', '900', '0']) {
        _byLabel(nodes, stack);
      }

      // Selecting Leo marks his row selected, so the choice does not
      // rest on the highlight colour alone.
      await tester.tap(find.byKey(const ValueKey('host-chips-member-leo')));
      await tester.pumpAndSettle();
      nodes = await _semantics(tester);
      final leo = _byLabel(nodes, 'Leo\nSeat 3');
      expect(leo.flagsCollection.isSelected, ui.Tristate.isTrue);
      final jo = _byLabel(nodes, 'Jo\nSeat 2');
      expect(jo.flagsCollection.isSelected, isNot(ui.Tristate.isTrue));
      expect(tester.takeException(), isNull);
    });

    testWidgets('host chips validation error is announced '
        '(${brightness.name})', (tester) async {
      await _openHostChips(tester, brightness);
      await tester.tap(find.byKey(const ValueKey('host-chips-member-leo')));
      await tester.pumpAndSettle();

      // The draft cannot apply without a reason; the error appears
      // (and Apply stays disabled) without focus moving, so it must
      // be a live region a screen reader announces. (Guidelines run
      // with the edit card scrolled to its title, as in the
      // adjustment test above: scrolling the error itself to the top
      // clips the kind segments' visible tap target, #489.)
      await tester.ensureVisible(find.text('Adjust Leo'));
      await tester.pumpAndSettle();
      expect(find.text('Add a reason first'), findsOneWidget);
      await checkA11yGuidelines(tester);
      var nodes = await _semantics(tester);
      expect(
        _byLabel(nodes, 'Add a reason first').flagsCollection.isLiveRegion,
        isTrue,
      );
      final apply = _byLabel(nodes, 'Apply');
      expect(apply.flagsCollection.isButton, isTrue);
      expect(apply.flagsCollection.isEnabled, isNot(ui.Tristate.isTrue));

      // A valid draft clears the error and enables Apply.
      final amount = find.byKey(const ValueKey('host-chips-amount'));
      await tester.ensureVisible(amount);
      await tester.enterText(amount, '1000');
      final reason = find.byKey(const ValueKey('host-chips-reason'));
      await tester.ensureVisible(reason);
      await tester.enterText(reason, 'rebuy');
      await tester.pumpAndSettle();
      expect(find.text('Add a reason first'), findsNothing);
      await checkA11yGuidelines(tester);
      nodes = await _semantics(tester);
      _expectButton(nodes, 'Apply');
      expect(tester.takeException(), isNull);
    });

    testWidgets('host bulk chip review (${brightness.name})', (tester) async {
      await _openHostChips(tester, brightness);
      final threshold = find.byKey(const ValueKey('host-chips-bulk-threshold'));
      await tester.ensureVisible(threshold);
      await tester.enterText(threshold, '1000');
      final reason = find.byKey(const ValueKey('host-chips-bulk-reason'));
      await tester.ensureVisible(reason);
      await tester.enterText(reason, 'top-up');
      await tester.pumpAndSettle();

      final review = find.byKey(const ValueKey('host-chips-bulk-review'));
      await tester.ensureVisible(review);
      await tester.pumpAndSettle();
      await checkA11yGuidelines(tester);
      await tester.tap(review);
      await tester.pumpAndSettle();

      expect(find.text('Review 2 changes'), findsOneWidget);
      expect(find.text('0 → 1,000'), findsOneWidget);
      expect(find.text('900 → 1,000'), findsOneWidget);
      final confirm = find.byKey(const ValueKey('host-chips-bulk-apply'));
      await tester.ensureVisible(confirm);
      await tester.pumpAndSettle();
      await checkA11yGuidelines(tester);

      // Each reviewed change reads as name, before → after and the
      // signed change, and both ways out are labelled buttons.
      final nodes = await _semantics(tester);
      _byLabel(nodes, 'Jo\n900 → 1,000\n+100');
      _byLabel(nodes, 'Leo\n0 → 1,000\n+1,000');
      _expectButton(nodes, 'Apply 2 changes');
      _expectButton(nodes, 'Back to edit');
      expect(tester.takeException(), isNull);
    });

    testWidgets('host chips reset confirmation (${brightness.name})', (
      tester,
    ) async {
      await _openHostChips(tester, brightness);
      final reset = find.byKey(const ValueKey('host-chips-reset'));
      await tester.ensureVisible(reset);
      await tester.pumpAndSettle();
      await tester.tap(reset);
      await tester.pumpAndSettle();

      await checkA11yGuidelines(tester);
      final nodes = await _semantics(tester);
      // The dialog says in words what resets, to what, and that it
      // applies at once even during a hand — not colour or position.
      _expectLabelPresent(nodes, 'Reset all chips');
      // The dialog title is a heading (the sheet behind it also says
      // "Reset all chips", but only the dialog title is the heading),
      // so a screen reader user can jump to the question.
      expect(
        nodes
            .where(
              (node) =>
                  node.label == 'Reset all chips' &&
                  node.flagsCollection.isHeader,
            )
            .length,
        1,
      );
      _byLabel(
        nodes,
        'Every funded member’s stack returns to the default stack '
        '(1,000). Members with no chip history stay at 0. This '
        'applies at once, even during a hand.',
      );
      _expectButton(nodes, 'Cancel');
      _expectButton(nodes, 'Reset chips');

      // Cancelling returns to the sheet, nothing submitted.
      await tester.tap(find.widgetWithText(TextButton, 'Cancel'));
      await tester.pumpAndSettle();
      expect(find.text('Reset all chips'), findsOneWidget);
      expect(tester.takeException(), isNull);
    });

    testWidgets('host chips for a non-leader (${brightness.name})', (
      tester,
    ) async {
      await _openHostChips(tester, brightness, viewerMemberId: 'jo');
      await checkA11yGuidelines(tester);

      final nodes = await _semantics(tester);
      // Why editing is off is announced, not just shown.
      final banner = _byLabel(nodes, 'Only the host adjusts chips.');
      expect(banner.flagsCollection.isLiveRegion, isTrue);
      // The stacks still read in full, but the rows are not tap
      // targets for a non-leader, and there is no reset section.
      for (final label in [
        'Priya\nSeat 1',
        'Jo (you)\nSeat 2',
        'Leo\nSeat 3',
      ]) {
        final row = _byLabel(nodes, label);
        expect(row.hasAction(ui.SemanticsAction.tap), isFalse, reason: label);
      }
      expect(find.byKey(const ValueKey('host-chips-reset')), findsNothing);
      final input = find.byKey(const ValueKey('host-chips-default-stack'));
      expect(tester.widget<TextField>(input).enabled, isFalse);
      expect(tester.takeException(), isNull);
    });

    testWidgets('host chips during play (${brightness.name})', (tester) async {
      await _openHostChips(tester, brightness, handInProgress: true);
      expect(
        find.textContaining('available when this hand ends'),
        findsOneWidget,
      );
      final input = find.byKey(const ValueKey('host-chips-default-stack'));
      expect(tester.widget<TextField>(input).enabled, isFalse);
      await checkA11yGuidelines(tester);

      // The wait is announced as a live region, the subtitle names
      // the hand in progress, and the rows are not tap targets until
      // the hand ends — while Reset stays available (#286).
      final nodes = await _semantics(tester);
      final banner = _byLabel(
        nodes,
        'Chip adjustments change between hands — available when '
        'this hand ends.',
      );
      expect(banner.flagsCollection.isLiveRegion, isTrue);
      _expectLabelPresent(nodes, 'Friday cards · hand in progress');
      final leo = _byLabel(nodes, 'Leo\nSeat 3');
      expect(leo.hasAction(ui.SemanticsAction.tap), isFalse);

      final reset = find.byKey(const ValueKey('host-chips-reset'));
      await tester.ensureVisible(reset);
      await tester.pumpAndSettle();
      expect(tester.widget<OutlinedButton>(reset).onPressed, isNotNull);
      await checkA11yGuidelines(tester);
    });

    testWidgets('out of chips ledger (${brightness.name})', (tester) async {
      await _openSheet(tester, brightness, (context) {
        return showChipLedgerSheet(
          context: context,
          sessionId: 'friday',
          memberName: 'Leo',
          balance: 0,
          source: (_) async => const [],
        );
      });
      expect(find.textContaining('You’re out of chips.'), findsOneWidget);
      await checkA11yGuidelines(tester);
    });
  }

  testWidgets('host chips sheet at 200% text', (tester) async {
    await _openHostChips(tester, Brightness.light, textScaleFactor: 2.0);
    await checkA11yGuidelines(tester);
    expect(find.byTooltip('Close').hitTestable(), findsOneWidget);
    expect(
      find.byKey(const ValueKey('host-chips-member-priya')).hitTestable(),
      findsOneWidget,
    );

    // Selecting a member and reaching the edit form still works with
    // the sheet scrolled at double text size.
    final leo = find.byKey(const ValueKey('host-chips-member-leo'));
    await tester.ensureVisible(leo);
    await tester.pumpAndSettle();
    await tester.tap(leo);
    await tester.pumpAndSettle();
    final amount = find.byKey(const ValueKey('host-chips-amount'));
    await tester.ensureVisible(amount);
    await tester.pumpAndSettle();
    expect(amount.hitTestable(), findsOneWidget);
    await checkA11yGuidelines(tester);
    expect(tester.takeException(), isNull);
  });
}

Future<void> _openHostChips(
  WidgetTester tester,
  Brightness brightness, {
  bool handInProgress = false,
  String viewerMemberId = 'priya',
  double textScaleFactor = 1.0,
}) {
  return _openSheet(tester, brightness, (context) {
    return showHostChipsSheet(
      context: context,
      tableTitle: 'Friday cards',
      members: [
        MemberView(
          memberId: 'priya',
          displayName: 'Priya',
          seatNumber: 1,
          stack: Int64(2000),
        ),
        MemberView(
          memberId: 'jo',
          displayName: 'Jo',
          seatNumber: 2,
          stack: Int64(900),
        ),
        MemberView(memberId: 'leo', displayName: 'Leo', seatNumber: 3),
      ],
      defaultStack: 1000,
      viewerMemberId: viewerMemberId,
      leaderMemberId: 'priya',
      handInProgress: handInProgress,
      onSubmit: (_) {},
    );
  }, textScaleFactor: textScaleFactor);
}

Future<void> _openSheet(
  WidgetTester tester,
  Brightness brightness,
  Future<void> Function(BuildContext) show, {
  double textScaleFactor = 1.0,
}) async {
  setPhoneSize(tester);
  await tester.pumpWidget(
    buildDekkiTestApp(
      brightness: brightness,
      textScaleFactor: textScaleFactor,
      child: Builder(
        builder: (context) => Center(
          child: TextButton(
            onPressed: () => unawaited(show(context)),
            child: const Text('Open chips sheet'),
          ),
        ),
      ),
    ),
  );
  await tester.tap(find.text('Open chips sheet'));
  await tester.pumpAndSettle();
}
