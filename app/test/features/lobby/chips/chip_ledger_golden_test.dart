import 'package:dekki/api/gen/dekki/card/v1/history.pb.dart';
import 'package:dekki/core/core.dart';
import 'package:dekki/features/lobby/chips/chip_ledger_sheet.dart';
import 'package:fixnum/fixnum.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../../../core/test_helpers.dart';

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

enum _Case { ledger, outOfChips }

void main() {
  setUpAll(loadTestFonts);

  final cases = <({_Case kind, Brightness brightness, double scale})>[
    for (final brightness in Brightness.values)
      for (final scale in [1.0, 2.0])
        (kind: _Case.ledger, brightness: brightness, scale: scale),
    (kind: _Case.outOfChips, brightness: Brightness.light, scale: 1.0),
  ];

  for (final tc in cases) {
    testWidgets('chip ledger golden (${tc.kind.name}, ${tc.brightness.name}, '
        '${tc.scale}x text)', (tester) async {
      tester.view.physicalSize = const Size(390, 1200);
      tester.view.devicePixelRatio = 1.0;
      addTearDown(tester.view.reset);

      tester.binding.handleAppLifecycleStateChanged(AppLifecycleState.resumed);
      await tester.pumpWidget(
        MaterialApp(
          debugShowCheckedModeBanner: false,
          theme: tc.brightness == Brightness.dark
              ? DekkiTheme.dark()
              : DekkiTheme.light(),
          builder: (context, inner) {
            final media = MediaQuery.of(context);
            return MediaQuery(
              data: media.copyWith(
                textScaler: TextScaler.linear(tc.scale),
                disableAnimations: true,
              ),
              child: inner!,
            );
          },
          home: Scaffold(
            body: ChipLedgerSheet(
              sessionId: 'friday',
              memberName: 'Leo',
              balance: tc.kind == _Case.outOfChips ? 0 : 1150,
              source: (_) async => _entries(),
              memberNames: const {'priya': 'Priya'},
            ),
          ),
        ),
      );
      await tester.pumpAndSettle();

      await expectLater(
        find.byType(MaterialApp),
        matchesGoldenFile(
          'goldens/chip_ledger_${tc.kind.name}_'
          '${tc.brightness.name}_${tc.scale == 1.0 ? '1x' : '2x'}.png',
        ),
      );
    });
  }
}
