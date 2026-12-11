/// Accessibility coverage for the member chip ledger sheet (#115):
/// `chip_ledger_sheet.dart` as a screen reader meets it.
///
/// The only prior a11y coverage was the empty out-of-chips state in
/// `a11y_host_chips_test.dart`. The populated sheet fragmented every
/// row into separate stops — kind, reason, "Balance 1,150", "+700" —
/// with the delta's direction carried by its sign alone and no chips
/// unit anywhere; the balance header was two stops ("Balance",
/// "1,150"); and the loading spinner was unlabelled. Each row and the
/// header must now read as one labelled node naming the amount in
/// chips and, for a row, whether chips were added or removed.
library;

import 'dart:async';

import 'package:dekki/api/gen/dekki/card/v1/history.pb.dart';
import 'package:dekki/features/lobby/chips/chip_ledger_sheet.dart';
import 'package:fixnum/fixnum.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../core/test_helpers.dart';
import 'a11y_test_helpers.dart';

/// Every semantics node's data, walked from the render view's root
/// (as in `a11y_turn_timer_test.dart`), so fragmented or duplicated
/// labels can be counted rather than merged by a finder.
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

List<String> _labels(List<SemanticsData> nodes) =>
    nodes.map((node) => node.label).where((l) => l.isNotEmpty).toList();

List<ChipEntry> _entries() => [
  ChipEntry(
    entryId: 'entry-12',
    sessionId: 'friday',
    handId: 'hand-13',
    memberId: 'leo',
    delta: Int64(700),
    balanceAfter: Int64(1150),
    reason: 'settlement award',
    kind: ChipEntryKind.CHIP_ENTRY_KIND_AWARD,
  ),
  ChipEntry(
    entryId: 'entry-9',
    sessionId: 'friday',
    memberId: 'leo',
    delta: Int64(240),
    balanceAfter: Int64(1000),
    reason: 'top-up to 1,000',
    kind: ChipEntryKind.CHIP_ENTRY_KIND_HOST_ADJUSTMENT,
    actorMemberId: 'priya',
  ),
  ChipEntry(
    entryId: 'entry-3',
    sessionId: 'friday',
    memberId: 'leo',
    delta: Int64(-220),
    balanceAfter: Int64(760),
    reason: 'chips committed to the hand',
    kind: ChipEntryKind.CHIP_ENTRY_KIND_CONTRIBUTION,
  ),
  ChipEntry(
    entryId: 'entry-2',
    sessionId: 'friday',
    memberId: 'leo',
    delta: Int64(1),
    balanceAfter: Int64(501),
    reason: 'rounding refund',
    kind: ChipEntryKind.CHIP_ENTRY_KIND_REFUND,
  ),
  ChipEntry(
    entryId: 'entry-1',
    sessionId: 'friday',
    memberId: 'leo',
    balanceAfter: Int64(500),
    kind: ChipEntryKind.CHIP_ENTRY_KIND_UNSPECIFIED,
  ),
];

Future<void> _pump(
  WidgetTester tester, {
  required ChipLedgerSource source,
  Brightness brightness = Brightness.light,
  int balance = 1150,
  bool settle = true,
}) async {
  tester.view.physicalSize = const Size(390, 1200);
  tester.view.devicePixelRatio = 1.0;
  addTearDown(tester.view.reset);
  await tester.pumpWidget(
    buildDekkiTestApp(
      brightness: brightness,
      disableAnimations: true,
      child: ChipLedgerSheet(
        sessionId: 'friday',
        memberName: 'Leo',
        balance: balance,
        source: source,
        memberNames: const {'priya': 'Priya'},
      ),
    ),
  );
  if (settle) await tester.pumpAndSettle();
}

void main() {
  setUpAll(loadBundledFonts);

  for (final brightness in Brightness.values) {
    testWidgets('ledger rows and balance read as single labelled nodes '
        '(${brightness.name})', (tester) async {
      await _pump(
        tester,
        brightness: brightness,
        source: (_) async => _entries(),
      );

      final labels = _labels(await _semantics(tester));
      // The header names its amount and unit in one stop.
      expect(labels, contains('Balance: 1,150 chips'));
      // Each row is one stop: kind, reason/hand/actor, the change in
      // words (not sign alone), and the balance after it.
      expect(
        labels,
        contains(
          'Award. settlement award · Hand hand-13. '
          'Added 700 chips. Balance after: 1,150 chips.',
        ),
      );
      expect(
        labels,
        contains(
          'Host adjustment. top-up to 1,000 · by Priya. '
          'Added 240 chips. Balance after: 1,000 chips.',
        ),
      );
      expect(
        labels,
        contains(
          'Contribution. chips committed to the hand. '
          'Removed 220 chips. Balance after: 760 chips.',
        ),
      );
      // Amounts of one are singularised.
      expect(
        labels,
        contains(
          'Refund. rounding refund. Added 1 chip. '
          'Balance after: 501 chips.',
        ),
      );
      // A zero change with no reason still reads as a complete row.
      expect(
        labels,
        contains(
          'Chip change. No chips added or removed. '
          'Balance after: 500 chips.',
        ),
      );
      // The visible fragments are not announced as separate stops.
      for (final fragment in [
        'Balance',
        '1,150',
        '+700',
        '+240',
        '-220',
        'Balance 760',
        'Award',
        'Contribution',
      ]) {
        expect(labels, isNot(contains(fragment)), reason: fragment);
      }
      await checkA11yGuidelines(tester);
      expect(tester.takeException(), isNull);
    });
  }

  testWidgets('loading state is labelled', (tester) async {
    final completer = Completer<List<ChipEntry>>();
    await _pump(tester, source: (_) => completer.future, settle: false);
    await tester.pump();

    expect(_labels(await _semantics(tester)), contains('Loading chip ledger'));

    completer.complete(const []);
    await tester.pumpAndSettle();
    expect(find.text('No chip entries yet.'), findsOneWidget);
  });

  testWidgets('load failure is announced and retry is labelled', (
    tester,
  ) async {
    await _pump(tester, source: (_) async => throw StateError('offline'));

    final nodes = await _semantics(tester);
    final failure = nodes.where(
      (node) => node.label == 'Couldn’t load the ledger.',
    );
    expect(failure, hasLength(1));
    expect(failure.single.flagsCollection.isLiveRegion, isTrue);
    expect(_labels(nodes), contains('Retry'));
    await checkA11yGuidelines(tester);
  });
}
