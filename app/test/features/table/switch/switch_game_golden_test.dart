/// Golden tests for the switch sheet: the three previews the issue
/// calls out — owner, acting leader and member — in light and dark, at
/// 1x and 2x text. Same fixture in all three: a full six-seat Hold'em
/// table previewing Hearts, with the Hold'em run's scores to keep and a
/// kept Hearts run to show.
library;

import 'package:dekki/api/gen/dekki/card/v1/common.pb.dart' as wire;
import 'package:dekki/api/gen/dekki/card/v1/holdem.pb.dart';
import 'package:dekki/api/gen/dekki/card/v1/table.pb.dart';
import 'package:dekki/core/core.dart';
import 'package:dekki/features/table/switch/switch_game_sheet.dart';
import 'package:dekki/features/table/switch/switch_preview.dart';
import 'package:fixnum/fixnum.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../../../core/test_helpers.dart';

/// The three switch viewpoints, in the same fixtures as the widget tests:
/// owner (viewer Priya, leader Priya), acting leader (viewer Sam, leader
/// Sam) and member (viewer Jo, leader Priya).
enum _Viewpoint { owner, actingLeader, member }

void main() {
  setUpAll(loadTestFonts);

  final cases = <({_Viewpoint viewpoint, Brightness brightness, double scale})>[
    for (final viewpoint in _Viewpoint.values)
      for (final brightness in Brightness.values)
        for (final scale in [1.0, 2.0])
          (viewpoint: viewpoint, brightness: brightness, scale: scale),
  ];

  for (final tc in cases) {
    testWidgets('switch golden (${tc.viewpoint.name}, ${tc.brightness.name}, '
        '${tc.scale}x text)', (tester) async {
      // Taller than a phone so the whole preview, including the confirm
      // control or the read-only note, is in the golden.
      tester.view.physicalSize = const Size(390, 1200);
      tester.view.devicePixelRatio = 1.0;
      addTearDown(tester.view.reset);

      await _show(
        tester,
        tc.viewpoint,
        brightness: tc.brightness,
        textScaleFactor: tc.scale,
      );

      await expectLater(
        find.byType(MaterialApp),
        matchesGoldenFile(
          'goldens/switch_${tc.viewpoint.name}_'
          '${tc.brightness.name}_${tc.scale == 1.0 ? '1x' : '2x'}.png',
        ),
      );
    });
  }
}

Future<void> _show(
  WidgetTester tester,
  _Viewpoint viewpoint, {
  Brightness brightness = Brightness.light,
  double textScaleFactor = 1.0,
}) async {
  final viewerId = switch (viewpoint) {
    _Viewpoint.owner => 'priya',
    _Viewpoint.actingLeader => 'sam',
    _Viewpoint.member => 'jo',
  };
  const names = ['Priya', 'Sam', 'Jo', 'Mia', 'Ana', 'Ben'];
  const ids = ['priya', 'sam', 'jo', 'mia', 'ana', 'ben'];
  final model = SwitchGameModel.fromSession(
    SessionView(
      sessionId: 'table',
      title: 'Friday cards',
      phase: wire.Phase.PHASE_BETWEEN_HANDS,
      ownerMemberId: 'priya',
      viewerMemberId: viewerId,
      members: [
        for (var i = 0; i < 6; i++)
          MemberView(
            memberId: ids[i],
            displayName: names[i],
            seatNumber: i + 1,
            stack: Int64(1000 + i * 50),
          ),
      ],
      selectedRules: GameRules(
        game: wire.Game.GAME_TEXAS_HOLD_EM,
        rulesVersion: '1',
        holdEm: HoldEmRules(
          smallBlind: Int64(10),
          bigBlind: Int64(20),
          startingStack: Int64(1000),
        ),
      ),
      defaultStack: Int64(1000),
      gameScores: [
        wire.GameScore(memberIds: ['priya'], points: Int64(2)),
        wire.GameScore(memberIds: ['jo'], points: Int64(1)),
      ],
    ),
    leaderMemberId: viewpoint == _Viewpoint.actingLeader ? 'sam' : null,
    seatCount: 6,
    savedScores: {
      wire.Game.GAME_HEARTS: {'priya': 3, 'sam': 1},
    },
  );
  tester.binding.handleAppLifecycleStateChanged(AppLifecycleState.resumed);
  await tester.pumpWidget(
    MaterialApp(
      debugShowCheckedModeBanner: false,
      theme: brightness == Brightness.dark
          ? DekkiTheme.dark()
          : DekkiTheme.light(),
      builder: (context, inner) {
        final media = MediaQuery.of(context);
        return MediaQuery(
          data: media.copyWith(
            textScaler: TextScaler.linear(textScaleFactor),
            disableAnimations: true,
          ),
          child: inner!,
        );
      },
      home: Scaffold(
        body: SingleChildScrollView(
          child: SwitchGameSheet(model: model, onConfirm: (_) {}),
        ),
      ),
    ),
  );
  await tester.pumpAndSettle();
}
