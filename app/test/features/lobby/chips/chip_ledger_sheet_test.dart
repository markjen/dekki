import 'dart:async';

import 'package:dekki/api/gen/dekki/card/v1/history.pb.dart';
import 'package:dekki/core/core.dart';
import 'package:dekki/features/lobby/chips/chip_ledger_sheet.dart';
import 'package:fixnum/fixnum.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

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
    entryId: 'entry-11',
    sessionId: 'friday',
    handId: 'hand-13',
    memberId: 'leo',
    delta: Int64(120),
    balanceAfter: Int64(450),
    reason: 'uncalled excess returned',
    kind: ChipEntryKind.CHIP_ENTRY_KIND_REFUND,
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
];

Future<void> _pump(
  WidgetTester tester, {
  required int balance,
  required ChipLedgerSource source,
}) async {
  tester.view.physicalSize = const Size(390, 1200);
  tester.view.devicePixelRatio = 1.0;
  addTearDown(tester.view.reset);
  await tester.pumpWidget(
    MaterialApp(
      debugShowCheckedModeBanner: false,
      theme: DekkiTheme.light(),
      home: Scaffold(
        body: ChipLedgerSheet(
          sessionId: 'friday',
          memberName: 'Leo',
          balance: balance,
          source: source,
          memberNames: const {'priya': 'Priya'},
        ),
      ),
    ),
  );
  await tester.pumpAndSettle();
}

void main() {
  testWidgets('keeps ledger rows reachable in a short modal after resize', (
    tester,
  ) async {
    tester.view.physicalSize = const Size(640, 360);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    await tester.pumpWidget(
      MaterialApp(
        theme: DekkiTheme.light(),
        home: Builder(
          builder: (context) => Scaffold(
            body: TextButton(
              onPressed: () => showChipLedgerSheet(
                context: context,
                sessionId: 'friday',
                memberName: 'Leo',
                balance: 1150,
                source: (_) async => _entries(),
              ),
              child: const Text('Open ledger'),
            ),
          ),
        ),
      ),
    );
    await tester.tap(find.text('Open ledger'));
    await tester.pumpAndSettle();
    expect(tester.takeException(), isNull);
    expect(find.byTooltip('Close').hitTestable(), findsOneWidget);

    final lastEntry = find.text('Contribution');
    await tester.ensureVisible(lastEntry);
    await tester.pumpAndSettle();
    expect(lastEntry.hitTestable(), findsOneWidget);

    tester.view.physicalSize = const Size(640, 260);
    await tester.pumpAndSettle();
    expect(tester.takeException(), isNull);
    await tester.ensureVisible(lastEntry);
    await tester.pumpAndSettle();
    expect(lastEntry.hitTestable(), findsOneWidget);
    expect(find.byTooltip('Close').hitTestable(), findsOneWidget);
  });

  testWidgets('shows awards, refunds and host adjustments', (tester) async {
    await _pump(tester, balance: 1150, source: (_) async => _entries());

    expect(find.text('Balance'), findsOneWidget);
    expect(find.text('1,150'), findsWidgets);
    expect(find.text('Award'), findsOneWidget);
    expect(find.text('Refund'), findsOneWidget);
    expect(find.text('Host adjustment'), findsOneWidget);
    expect(find.text('Contribution'), findsOneWidget);
    // Signed changes and the balance after each row.
    expect(find.text('+700'), findsOneWidget);
    expect(find.text('+120'), findsOneWidget);
    expect(find.text('+240'), findsOneWidget);
    expect(find.text('-220'), findsOneWidget);
    expect(find.text('Balance 1,150'), findsOneWidget);
    expect(find.text('Balance 450'), findsOneWidget);
    // The host's reason and the acting leader travel with the row.
    expect(find.text('top-up to 1,000 · by Priya'), findsOneWidget);
    expect(find.text('settlement award · Hand hand-13'), findsOneWidget);
  });

  testWidgets('two Retry taps before a frame issue one ledger read', (
    tester,
  ) async {
    final pending = Completer<List<ChipEntry>>();
    var attempts = 0;
    await _pump(
      tester,
      balance: 500,
      source: (_) async {
        attempts++;
        if (attempts == 1) throw StateError('offline');
        return pending.future;
      },
    );

    final retry = find.byKey(const ValueKey('chip-ledger-retry'));
    await tester.tap(retry);
    await tester.tap(retry);
    expect(attempts, 2);

    pending.complete(_entries());
    await tester.pumpAndSettle();
    expect(find.text('Award'), findsOneWidget);
  });

  testWidgets('a zero stack says to ask the host', (tester) async {
    await _pump(tester, balance: 0, source: (_) async => _entries());

    expect(
      find.text(
        'You’re out of chips. Only the host can add chips, between hands.',
      ),
      findsOneWidget,
    );
  });

  testWidgets('an empty ledger says so', (tester) async {
    await _pump(tester, balance: 500, source: (_) async => const []);
    expect(find.text('No chip entries yet.'), findsOneWidget);
  });

  testWidgets('announces a failed load and offers a retry', (tester) async {
    final semantics = tester.ensureSemantics();
    try {
      var attempts = 0;
      await _pump(
        tester,
        balance: 500,
        source: (_) async {
          attempts++;
          if (attempts == 1) throw StateError('offline');
          return _entries();
        },
      );

      const message = 'Couldn’t load the ledger.';
      final error = find.bySemanticsLabel(message);
      expect(
        tester.getSemantics(error),
        isSemantics(label: message, isLiveRegion: true),
      );
      final retry = find.byKey(const ValueKey('chip-ledger-retry'));
      expect(
        tester.getSemantics(retry),
        isSemantics(label: 'Retry', isButton: true, hasTapAction: true),
      );
      await tester.tap(retry);
      await tester.pumpAndSettle();
      expect(error, findsNothing);
      expect(find.text('Award'), findsOneWidget);
      expect(attempts, 2);
    } finally {
      semantics.dispose();
    }
  });
}
