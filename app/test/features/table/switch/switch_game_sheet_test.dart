/// Widget tests for the switch sheet: the owner, the acting leader and
/// the member previews, browsing between targets, the mid-hand note, the
/// short lineup, and the confirm callback.
library;

import 'dart:async';

import 'package:dekki/api/gen/dekki/card/v1/common.pb.dart' as wire;
import 'package:dekki/api/gen/dekki/card/v1/hearts.pb.dart';
import 'package:dekki/api/gen/dekki/card/v1/holdem.pb.dart';
import 'package:dekki/api/gen/dekki/card/v1/table.pb.dart';
import 'package:dekki/features/table/switch/switch_game_sheet.dart';
import 'package:dekki/features/table/switch/switch_preview.dart';
import 'package:fixnum/fixnum.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

const _holdEm = wire.Game.GAME_TEXAS_HOLD_EM;

List<MemberView> _members({int seated = 6, List<String> rail = const []}) {
  const names = ['Priya', 'Sam', 'Jo', 'Mia', 'Ana', 'Ben'];
  const ids = ['priya', 'sam', 'jo', 'mia', 'ana', 'ben'];
  return [
    for (var i = 0; i < seated; i++)
      MemberView(
        memberId: ids[i],
        displayName: names[i],
        seatNumber: i + 1,
        stack: Int64(1000 + i * 50),
      ),
    for (final id in rail)
      MemberView(
        memberId: id,
        displayName: id[0].toUpperCase() + id.substring(1),
        stack: Int64(760),
      ),
  ];
}

SessionView _session({
  String viewerId = 'priya',
  wire.Phase phase = wire.Phase.PHASE_BETWEEN_HANDS,
  List<MemberView>? members,
  wire.Game game = _holdEm,
}) {
  return SessionView(
    sessionId: 'table',
    title: 'Friday cards',
    phase: phase,
    ownerMemberId: 'priya',
    viewerMemberId: viewerId,
    members: members ?? _members(),
    selectedRules: GameRules(
      game: game,
      rulesVersion: '1',
      holdEm: game == _holdEm
          ? HoldEmRules(
              smallBlind: Int64(10),
              bigBlind: Int64(20),
              startingStack: Int64(1000),
            )
          : null,
    ),
    defaultStack: Int64(1000),
    gameScores: [
      wire.GameScore(memberIds: ['priya'], points: Int64(2)),
      wire.GameScore(memberIds: ['jo'], points: Int64(1)),
    ],
  );
}

SwitchGameModel _model({
  String viewerId = 'priya',
  String? leaderMemberId,
  wire.Phase phase = wire.Phase.PHASE_BETWEEN_HANDS,
  List<MemberView>? members,
  wire.Game game = _holdEm,
}) {
  return SwitchGameModel.fromSession(
    _session(viewerId: viewerId, phase: phase, members: members, game: game),
    leaderMemberId: leaderMemberId,
    seatCount: game == _holdEm ? 6 : 4,
    savedScores: {
      wire.Game.GAME_HEARTS: {'priya': 3, 'sam': 1},
    },
  );
}

Future<void> _show(
  WidgetTester tester,
  SwitchGameModel model, {
  ValueChanged<SwitchPreview>? onConfirm,
  VoidCallback? onClose,
}) async {
  tester.view.physicalSize = const Size(390, 1200);
  tester.view.devicePixelRatio = 1.0;
  addTearDown(tester.view.reset);
  await tester.pumpWidget(
    MaterialApp(
      debugShowCheckedModeBanner: false,
      home: Scaffold(
        body: SingleChildScrollView(
          child: SwitchGameSheet(
            model: model,
            onConfirm: onConfirm,
            onClose: onClose,
          ),
        ),
      ),
    ),
  );
  await tester.pumpAndSettle();
}

void main() {
  testWidgets('owner sees the Hearts preview and can confirm', (tester) async {
    SwitchPreview? confirmed;
    await _show(tester, _model(), onConfirm: (preview) => confirmed = preview);

    expect(find.text('Switch game'), findsOneWidget);
    expect(find.text('From Hold’em · 6 seats'), findsOneWidget);
    expect(find.text('Playing Hearts · 4 of 4'), findsOneWidget);
    expect(
      find.text('Seat 1 · Priya (you) · leader · 1,000 chips'),
      findsOneWidget,
    );
    expect(find.text('Seat 2 · Sam · 1,050 chips'), findsOneWidget);
    expect(find.text('Seat 3 · Jo · 1,100 chips'), findsOneWidget);
    expect(find.text('Seat 4 · Mia · 1,150 chips'), findsOneWidget);
    expect(find.text('Ana'), findsOneWidget);
    expect(find.text('Ben'), findsOneWidget);
    expect(
      find.text('Hold’em scores are kept: Priya 2 · Jo 1'),
      findsOneWidget,
    );
    expect(find.text('Hearts scores kept: Priya 3 · Sam 1'), findsOneWidget);
    expect(find.text('The new Hearts run starts at zero.'), findsOneWidget);
    expect(
      find.text('Stacks are unchanged by the switch — no buy-in, no cash-out.'),
      findsOneWidget,
    );

    final confirm = find.widgetWithText(FilledButton, 'Switch to Hearts');
    expect(tester.widget<FilledButton>(confirm).onPressed, isNotNull);
    expect(find.text('Everyone returns to the lobby.'), findsOneWidget);

    await tester.tap(confirm);
    await tester.pumpAndSettle();
    expect(confirmed, isNotNull);
    expect(confirmed!.game, wire.Game.GAME_HEARTS);
    expect(
      [for (final member in confirmed!.playing) member.memberId],
      ['priya', 'sam', 'jo', 'mia'],
    );
    expect(
      [for (final member in confirmed!.rail) member.memberId],
      ['ana', 'ben'],
    );
    expect(confirmed!.stacksUnchanged, isTrue);
  });

  testWidgets('leader can browse without a confirmation handler', (
    tester,
  ) async {
    await _show(tester, _model());

    expect(
      find.text('Switching is unavailable here. You can still browse games.'),
      findsOneWidget,
    );
    expect(find.text('Switch to Hearts'), findsNothing);
    expect(find.text('Everyone returns to the lobby.'), findsNothing);

    await tester.tap(find.widgetWithText(ChoiceChip, 'Big Two'));
    await tester.pumpAndSettle();
    expect(find.text('Playing Big Two · 4 of 4'), findsOneWidget);
    expect(find.text('Switch to Big Two'), findsNothing);
  });

  testWidgets('refresh replaces the target only if it became current', (
    tester,
  ) async {
    SwitchPreview? confirmed;
    void onConfirm(SwitchPreview preview) => confirmed = preview;

    await _show(tester, _model(), onConfirm: onConfirm);
    final bigTwo = find.widgetWithText(ChoiceChip, 'Big Two');
    await tester.tap(bigTwo);
    await tester.pumpAndSettle();

    await _show(
      tester,
      _model(game: wire.Game.GAME_HEARTS),
      onConfirm: onConfirm,
    );
    expect(tester.widget<ChoiceChip>(bigTwo).selected, isTrue);
    expect(find.text('Playing Big Two · 4 of 4'), findsOneWidget);

    await _show(
      tester,
      _model(game: wire.Game.GAME_BIG_TWO),
      onConfirm: onConfirm,
    );
    expect(bigTwo, findsNothing);
    expect(find.text('Switch to Big Two'), findsNothing);
    expect(
      tester
          .widget<ChoiceChip>(find.widgetWithText(ChoiceChip, 'Hold’em'))
          .selected,
      isTrue,
    );
    await tester.tap(find.widgetWithText(FilledButton, 'Switch to Hold’em'));
    await tester.pumpAndSettle();
    expect(confirmed?.game, _holdEm);
  });

  testWidgets('acting leader sees the confirm control', (tester) async {
    var confirmed = false;
    await _show(
      tester,
      _model(viewerId: 'sam', leaderMemberId: 'sam'),
      onConfirm: (_) => confirmed = true,
    );

    expect(
      find.text('Seat 2 · Sam (you) · leader · 1,050 chips'),
      findsOneWidget,
    );
    final confirm = find.widgetWithText(FilledButton, 'Switch to Hearts');
    expect(tester.widget<FilledButton>(confirm).onPressed, isNotNull);
    await tester.tap(confirm);
    expect(confirmed, isTrue);
  });

  testWidgets('member sees a read-only preview naming the leader', (
    tester,
  ) async {
    var confirmed = false;
    await _show(
      tester,
      _model(viewerId: 'jo'),
      onConfirm: (_) => confirmed = true,
    );

    expect(find.text('Playing Hearts · 4 of 4'), findsOneWidget);
    expect(
      find.text(
        'Only Priya can confirm this switch. This preview is read-only.',
      ),
      findsOneWidget,
    );
    expect(find.widgetWithText(FilledButton, 'Switch to Hearts'), findsNothing);
    expect(confirmed, isFalse);
  });

  testWidgets('during a hand the sheet is browsing only', (tester) async {
    await _show(tester, _model(phase: wire.Phase.PHASE_PLAYING));

    expect(
      find.text('Available when the hand ends — browse the games for now.'),
      findsOneWidget,
    );
    expect(find.widgetWithText(FilledButton, 'Switch to Hearts'), findsNothing);

    // Browsing still works: the Big Two lineup replaces the Hearts one.
    await tester.tap(find.widgetWithText(ChoiceChip, 'Big Two'));
    await tester.pumpAndSettle();
    expect(find.text('Playing Big Two · 4 of 4'), findsOneWidget);
    expect(
      find.text('Big Two has no saved scores on this table.'),
      findsOneWidget,
    );
  });

  testWidgets('browsing targets updates the lineup and the confirm label', (
    tester,
  ) async {
    SwitchPreview? confirmed;
    await _show(tester, _model(), onConfirm: (preview) => confirmed = preview);

    await tester.tap(find.widgetWithText(ChoiceChip, 'Euchre'));
    await tester.pumpAndSettle();
    expect(find.text('Playing Euchre · 4 of 4'), findsOneWidget);
    await tester.tap(find.widgetWithText(FilledButton, 'Switch to Euchre'));
    await tester.pumpAndSettle();
    expect(confirmed!.game, wire.Game.GAME_EUCHRE);
  });

  testWidgets('a short lineup shows the open seat and blocks confirm', (
    tester,
  ) async {
    await _show(
      tester,
      _model(members: _members(seated: 3, rail: ['ana', 'ben', 'mia'])),
    );

    expect(find.text('Playing Hearts · 3 of 4'), findsOneWidget);
    expect(find.text('Seat 4 · Open seat'), findsOneWidget);
    expect(
      find.text('Hearts needs 4 seated players — 1 seat open.'),
      findsOneWidget,
    );
    expect(find.widgetWithText(FilledButton, 'Switch to Hearts'), findsNothing);
  });

  testWidgets('the leader can switch to Hold’em with everyone on the rail', (
    tester,
  ) async {
    SwitchPreview? confirmed;
    await _show(
      tester,
      _model(
        game: wire.Game.GAME_HEARTS,
        members: _members(seated: 0, rail: ['priya', 'sam']),
      ),
      onConfirm: (preview) => confirmed = preview,
    );

    expect(find.text('Playing Hold’em · 0 of 6'), findsOneWidget);
    await tester.tap(find.widgetWithText(FilledButton, 'Switch to Hold’em'));
    await tester.pumpAndSettle();

    expect(confirmed?.game, _holdEm);
    expect(confirmed?.openSeatNumbers, [1, 2, 3, 4, 5, 6]);
    expect(confirmed?.rail.map((member) => member.memberId), ['priya', 'sam']);
  });

  testWidgets('Close calls back', (tester) async {
    var closed = false;
    await _show(tester, _model(), onClose: () => closed = true);

    await tester.tap(find.byTooltip('Close'));
    expect(closed, isTrue);
  });

  testWidgets('short landscape viewport bounds the body and scrolls', (
    tester,
  ) async {
    // A 360px landscape viewport: the old 320px body floor plus the
    // sheet chrome overflowed and clipped the lower controls. The body
    // bound now follows the modal's current constraints, so the sheet
    // fits and the confirm control is reachable by scrolling.
    tester.view.physicalSize = const Size(640, 360);
    tester.view.devicePixelRatio = 1.0;
    addTearDown(tester.view.reset);
    await tester.pumpWidget(
      MaterialApp(
        debugShowCheckedModeBanner: false,
        home: Builder(
          builder: (context) => Scaffold(
            body: Center(
              child: TextButton(
                onPressed: () => unawaited(
                  showSwitchGameSheet(
                    context,
                    model: _model(),
                    onConfirm: (_) {},
                  ),
                ),
                child: const Text('Preview game switch'),
              ),
            ),
          ),
        ),
      ),
    );
    await tester.tap(find.text('Preview game switch'));
    await tester.pumpAndSettle();
    expect(find.text('Switch game'), findsOneWidget);
    expect(tester.takeException(), isNull);

    final confirm = find.widgetWithText(FilledButton, 'Switch to Hearts');
    await tester.ensureVisible(confirm);
    await tester.pumpAndSettle();
    expect(confirm.hitTestable(), findsOneWidget);
    expect(tester.takeException(), isNull);

    // A resize re-bounds the body instead of leaving the pre-open cap:
    // taller, then short again, with no overflow either way.
    tester.view.physicalSize = const Size(390, 844);
    await tester.pumpAndSettle();
    expect(tester.takeException(), isNull);
    tester.view.physicalSize = const Size(640, 360);
    await tester.pumpAndSettle();
    expect(tester.takeException(), isNull);
    await tester.ensureVisible(confirm);
    await tester.pumpAndSettle();
    expect(confirm.hitTestable(), findsOneWidget);
    expect(tester.takeException(), isNull);
  });

  testWidgets('Hearts table previews the return to Hold’em', (tester) async {
    final model = SwitchGameModel.fromSession(
      SessionView(
        sessionId: 'table',
        title: 'Friday cards',
        phase: wire.Phase.PHASE_BETWEEN_HANDS,
        ownerMemberId: 'priya',
        viewerMemberId: 'priya',
        members: _members(seated: 4),
        selectedRules: GameRules(
          game: wire.Game.GAME_HEARTS,
          rulesVersion: '1',
          hearts: HeartsRules(targetScore: 100),
        ),
        defaultStack: Int64(1000),
      ),
      seatCount: 4,
    );
    SwitchPreview? confirmed;
    await _show(tester, model, onConfirm: (preview) => confirmed = preview);

    expect(find.text('From Hearts · 4 seats'), findsOneWidget);
    await tester.tap(find.widgetWithText(ChoiceChip, 'Hold’em'));
    await tester.pumpAndSettle();
    expect(find.text('Playing Hold’em · 4 of 6'), findsOneWidget);
    expect(find.text('Seat 5 · Open seat'), findsOneWidget);
    expect(find.text('Seat 6 · Open seat'), findsOneWidget);
    expect(find.text('On the rail'), findsOneWidget);
    expect(find.text('Nobody on the rail'), findsOneWidget);
    await tester.tap(find.widgetWithText(FilledButton, 'Switch to Hold’em'));
    expect(confirmed!.game, _holdEm);
    expect(confirmed!.targetSeatCount, 6);
  });
}
