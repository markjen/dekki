import 'dart:async';

import 'package:dekki/api/gen/dekki/card/v1/table.pb.dart';
import 'package:dekki/features/lobby/chips/chip_ledger_sheet.dart';
import 'package:dekki/features/lobby/chips/host_chips_sheet.dart';
import 'package:fixnum/fixnum.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../core/test_helpers.dart';
import 'a11y_test_helpers.dart';

void main() {
  setUpAll(loadBundledRobotoFonts);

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
}

Future<void> _openHostChips(
  WidgetTester tester,
  Brightness brightness, {
  bool handInProgress = false,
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
      viewerMemberId: 'priya',
      leaderMemberId: 'priya',
      handInProgress: handInProgress,
      onSubmit: (_) {},
    );
  });
}

Future<void> _openSheet(
  WidgetTester tester,
  Brightness brightness,
  Future<void> Function(BuildContext) show,
) async {
  setPhoneSize(tester);
  await tester.pumpWidget(
    buildDekkiTestApp(
      brightness: brightness,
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
