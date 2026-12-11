import 'package:dekki/api/gen/dekki/card/v1/commands.pb.dart';
import 'package:dekki/api/gen/dekki/card/v1/common.pb.dart' as wire;
import 'package:dekki/api/gen/dekki/card/v1/hearts.pb.dart';
import 'package:dekki/api/gen/dekki/card/v1/history.pb.dart';
import 'package:dekki/api/gen/dekki/card/v1/table.pb.dart';
import 'package:dekki/api/table_command_sync.dart';
import 'package:dekki/api/table_read_sync.dart';
import 'package:dekki/core/core.dart';
import 'package:dekki/features/lobby/lobby_screen.dart';
import 'package:dekki/features/lobby/lobby_view_model.dart';
import 'package:fixnum/fixnum.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../../core/test_helpers.dart';

/// The four lobby viewpoints, in the same fixtures as the widget tests:
/// owner (Hearts, full table, viewer Priya), acting leader (Hearts, three
/// seated + Ana on the rail, viewer Sam, leader Sam), member (Hearts, full
/// table, viewer Jo) and rail (hand in progress, viewer Ana on the rail).
enum _Viewpoint { owner, actingLeader, member, rail }

void main() {
  setUpAll(loadTestFonts);

  final cases = <({_Viewpoint viewpoint, Brightness brightness, double scale})>[
    for (final viewpoint in _Viewpoint.values)
      for (final brightness in Brightness.values)
        for (final scale in [1.0, 2.0])
          (viewpoint: viewpoint, brightness: brightness, scale: scale),
  ];

  for (final tc in cases) {
    testWidgets('lobby golden (${tc.viewpoint.name}, ${tc.brightness.name}, '
        '${tc.scale}x text)', (tester) async {
      // Taller than a phone so the whole lobby, including the bottom
      // action bar, is in the golden.
      tester.view.physicalSize = const Size(390, 1200);
      tester.view.devicePixelRatio = 1.0;
      addTearDown(tester.view.reset);

      final transport = _GoldenTransport(tc.viewpoint);
      final sync = TableReadSync(
        sessionId: 'golden-lobby',
        transport: transport,
        tokens: _Tokens(),
      );
      addTearDown(sync.dispose);
      await _show(
        tester,
        sync,
        tc.viewpoint,
        brightness: tc.brightness,
        textScaleFactor: tc.scale,
      );

      await expectLater(
        find.byType(MaterialApp),
        matchesGoldenFile(
          'goldens/lobby_${tc.viewpoint.name}_'
          '${tc.brightness.name}_${tc.scale == 1.0 ? '1x' : '2x'}.png',
        ),
      );
    });
  }
}

Future<void> _show(
  WidgetTester tester,
  TableReadSync sync,
  _Viewpoint viewpoint, {
  Brightness brightness = Brightness.light,
  double textScaleFactor = 1.0,
}) async {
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
      home: LobbyScreen(
        sync: sync,
        commands: TableCommandSync(
          reads: sync,
          transport: _CommandTransport(),
          tokens: _Tokens(),
        ),
        inviteCode: 'FRIDAY-42',
        onShareInvite: () {},
        railHandOf: viewpoint == _Viewpoint.rail
            ? (_) => const LobbyRailHand(
                board: [
                  PlayingCard(CardRank.seven, CardSuit.clubs),
                  PlayingCard(CardRank.king, CardSuit.diamonds),
                  PlayingCard(CardRank.two, CardSuit.spades),
                ],
                pot: 180,
                actingMemberId: 'sam',
                handSizes: {'priya': 2, 'sam': 2, 'jo': 2},
              )
            : null,
      ),
    ),
  );
  await tester.pumpAndSettle();
}

class _Tokens implements TableTokenProvider {
  @override
  Future<String?> token({required bool refresh}) async => 'token';
}

class _CommandTransport implements TableCommandTransport {
  @override
  Future<ApplyCommandResponse> applyCommand(
    List<int> payload,
    String? token,
  ) async => ApplyCommandResponse(
    committedStateVersion: Int64(1),
    committedEventCursor: Int64(1),
  );
}

GameRules _heartsRules() {
  return GameRules(
    game: wire.Game.GAME_HEARTS,
    rulesVersion: '1',
    hearts: HeartsRules(targetScore: 100),
  );
}

List<MemberView> _members({int seated = 4, List<String> rail = const []}) {
  const names = ['Priya', 'Sam', 'Jo', 'Mia'];
  const ids = ['priya', 'sam', 'jo', 'mia'];
  return [
    for (var i = 0; i < seated; i++)
      MemberView(
        memberId: ids[i],
        displayName: names[i],
        seatNumber: i + 1,
        stack: Int64(1000 + i * 50),
        ready: i != 2,
      ),
    for (final id in rail)
      MemberView(
        memberId: id,
        displayName: id[0].toUpperCase() + id.substring(1),
        stack: Int64(760),
      ),
  ];
}

class _GoldenTransport implements TableReadTransport {
  _GoldenTransport(this.viewpoint);

  final _Viewpoint viewpoint;

  @override
  Future<SessionView> getSession(String sessionId, String? token) async {
    return switch (viewpoint) {
      _Viewpoint.owner => SessionView(
        sessionId: sessionId,
        title: 'Friday cards',
        phase: wire.Phase.PHASE_BETWEEN_HANDS,
        ownerMemberId: 'priya',
        viewerMemberId: 'priya',
        members: _members(),
        selectedRules: _heartsRules(),
        defaultStack: Int64(1000),
        leaderMemberId: 'priya',
      ),
      _Viewpoint.actingLeader => SessionView(
        sessionId: sessionId,
        title: 'Friday cards',
        phase: wire.Phase.PHASE_BETWEEN_HANDS,
        ownerMemberId: 'priya',
        viewerMemberId: 'sam',
        members: _members(seated: 3, rail: ['ana']),
        selectedRules: _heartsRules(),
        defaultStack: Int64(1000),
        leaderMemberId: 'sam',
      ),
      _Viewpoint.member => SessionView(
        sessionId: sessionId,
        title: 'Friday cards',
        phase: wire.Phase.PHASE_BETWEEN_HANDS,
        ownerMemberId: 'priya',
        viewerMemberId: 'jo',
        members: _members(),
        selectedRules: _heartsRules(),
        defaultStack: Int64(1000),
        leaderMemberId: 'priya',
      ),
      _Viewpoint.rail => SessionView(
        sessionId: sessionId,
        title: 'Friday cards',
        phase: wire.Phase.PHASE_PLAYING,
        ownerMemberId: 'priya',
        viewerMemberId: 'ana',
        members: _members(seated: 3, rail: ['ana']),
        selectedRules: _heartsRules(),
        defaultStack: Int64(1000),
        leaderMemberId: 'priya',
      ),
    };
  }

  @override
  Future<ReadEventsResponse> readEvents(
    ReadEventsRequest request,
    String? token,
  ) async => ReadEventsResponse();

  @override
  Future<({Int64 cursor, Int64 version})> readHead(
    String sessionId,
    String? token,
  ) async => (cursor: Int64.ZERO, version: Int64.ZERO);
}
