import 'package:dekki/api/gen/dekki/card/v1/table.pb.dart';
import 'package:dekki/core/core.dart';
import 'package:dekki/features/lobby/chips/host_chips_sheet.dart';
import 'package:fixnum/fixnum.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../../../core/test_helpers.dart';

final _members = [
  MemberView(
    memberId: 'priya',
    displayName: 'Priya',
    stack: Int64(2000),
    seatNumber: 1,
  ),
  MemberView(
    memberId: 'leo',
    displayName: 'Leo',
    seatNumber: 3,
  ),
  MemberView(
    memberId: 'jo',
    displayName: 'Jo',
    stack: Int64(900),
    seatNumber: 2,
  ),
  MemberView(memberId: 'sam', displayName: 'Sam', stack: Int64(1150)),
];

enum _Case { betweenHands, withDraft, duringHand }

void main() {
  setUpAll(loadTestFonts);

  final cases = <({_Case kind, Brightness brightness, double scale})>[
    for (final brightness in Brightness.values)
      for (final scale in [1.0, 2.0])
        (kind: _Case.betweenHands, brightness: brightness, scale: scale),
    for (final brightness in Brightness.values)
      (kind: _Case.withDraft, brightness: brightness, scale: 1.0),
    for (final brightness in Brightness.values)
      (kind: _Case.duringHand, brightness: brightness, scale: 1.0),
  ];

  for (final tc in cases) {
    testWidgets('host chips golden (${tc.kind.name}, ${tc.brightness.name}, '
        '${tc.scale}x text)', (tester) async {
      // Taller than a phone so the whole sheet, including the bulk
      // section, is in the golden.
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
            body: HostChipsSheet(
              tableTitle: 'Friday cards',
              members: _members,
              defaultStack: 1000,
              viewerMemberId: 'priya',
              leaderMemberId: 'priya',
              handInProgress: tc.kind == _Case.duringHand,
              onSubmit: (_) {},
            ),
          ),
        ),
      );
      await tester.pumpAndSettle();
      if (tc.kind == _Case.withDraft) {
        await tester.tap(find.byKey(const ValueKey('host-chips-member-leo')));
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
      }

      await expectLater(
        find.byType(MaterialApp),
        matchesGoldenFile(
          'goldens/host_chips_${tc.kind.name}_'
          '${tc.brightness.name}_${tc.scale == 1.0 ? '1x' : '2x'}.png',
        ),
      );
    });
  }
}
