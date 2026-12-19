import 'dart:convert';
import 'dart:ui' as ui;

import 'package:dekki/api/gen/dekki/card/v1/big_two.pb.dart';
import 'package:dekki/api/gen/dekki/card/v1/commands.pb.dart';
import 'package:dekki/api/gen/dekki/card/v1/common.pb.dart' as wire;
import 'package:dekki/api/gen/dekki/card/v1/euchre.pb.dart';
import 'package:dekki/api/gen/dekki/card/v1/hearts.pb.dart';
import 'package:dekki/api/gen/dekki/card/v1/history.pb.dart';
import 'package:dekki/api/gen/dekki/card/v1/holdem.pb.dart';
import 'package:dekki/api/gen/dekki/card/v1/table.pb.dart';
import 'package:dekki/api/table_command_sync.dart';
import 'package:dekki/api/table_read_sync.dart';
import 'package:dekki/core/core.dart';
import 'package:dekki/features/lobby/chips/chip_ledger_sheet.dart';
import 'package:dekki/features/lobby/game_settings.dart';
import 'package:dekki/features/lobby/lobby_screen.dart';
import 'package:dekki/features/lobby/lobby_view_model.dart';
import 'package:dekki/features/table/block_member_action.dart';
import 'package:dekki/features/table/report_name_dialog.dart';
import 'package:dekki/features/table/report_name_submitter.dart';
import 'package:fixnum/fixnum.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:material_ui/material_ui.dart';

void main() {
  testWidgets('computer seats render as computer players, not open (#1563)', (
    tester,
  ) async {
    final transport = _Transport()
      ..members = _members(seated: 1)
      ..computerSeats = [2, 3, 4];
    final sync = _sync(transport);
    await _show(tester, sync, _CommandTransport());

    expect(find.text('Seat 2 · Computer'), findsOneWidget);
    expect(find.text('Seat 3 · Computer'), findsOneWidget);
    expect(find.text('Seat 4 · Computer'), findsOneWidget);
    expect(find.text('Computer player'), findsNWidgets(3));
    expect(find.textContaining('open'), findsNothing);

    await tester.pumpWidget(const SizedBox.shrink());
    await sync.dispose();
  });

  testWidgets('solo Big Two leader can start against three computers (#1564)', (
    tester,
  ) async {
    final transport = _Transport()
      ..rules = GameRules(
        game: wire.Game.GAME_BIG_TWO,
        rulesVersion: '1',
        bigTwo: BigTwoRules(),
      )
      ..members = _members(seated: 1)
      ..computerSeats = [2, 3, 4];
    final commands = _CommandTransport();
    final sync = _sync(transport);
    await _show(tester, sync, commands);

    expect(find.text('Big Two · 4 seats'), findsOneWidget);
    expect(find.text('Seat 2 · Computer'), findsOneWidget);
    expect(find.text('Seat 3 · Computer'), findsOneWidget);
    expect(find.text('Seat 4 · Computer'), findsOneWidget);
    expect(find.textContaining('open'), findsNothing);

    final start = find.widgetWithText(FilledButton, 'Start hand');
    expect(tester.widget<FilledButton>(start).onPressed, isNotNull);
    await tester.tap(start);
    await tester.pumpAndSettle();

    expect(commands.submitted, hasLength(1));
    expect(
      commands.submitted.single.whichCommand(),
      ApplyCommandRequest_Command.startHand,
    );

    await tester.pumpWidget(const SizedBox.shrink());
    await sync.dispose();
  });

  testWidgets(
    'mixed Big Two lobby can start with two humans and two computers (#1564)',
    (tester) async {
      final transport = _Transport()
        ..rules = GameRules(
          game: wire.Game.GAME_BIG_TWO,
          rulesVersion: '1',
          bigTwo: BigTwoRules(),
        )
        ..members = _members(seated: 2)
        ..computerSeats = [3, 4];
      final commands = _CommandTransport();
      final sync = _sync(transport);
      await _show(tester, sync, commands);

      expect(find.text('Big Two · 4 seats'), findsOneWidget);
      expect(find.textContaining('Priya'), findsWidgets);
      expect(find.textContaining('Sam'), findsWidgets);
      expect(find.text('Seat 3 · Computer'), findsOneWidget);
      expect(find.text('Seat 4 · Computer'), findsOneWidget);
      expect(find.text('Computer player'), findsNWidgets(2));
      expect(find.textContaining('open'), findsNothing);

      final start = find.widgetWithText(FilledButton, 'Start hand');
      expect(tester.widget<FilledButton>(start).onPressed, isNotNull);
      await tester.tap(start);
      await tester.pumpAndSettle();

      expect(commands.submitted, hasLength(1));
      expect(
        commands.submitted.single.whichCommand(),
        ApplyCommandRequest_Command.startHand,
      );

      await tester.pumpWidget(const SizedBox.shrink());
      await sync.dispose();
    },
  );

  testWidgets(
    'Big Two lobby can start with three humans and one computer (#1564)',
    (tester) async {
      final transport = _Transport()
        ..rules = GameRules(
          game: wire.Game.GAME_BIG_TWO,
          rulesVersion: '1',
          bigTwo: BigTwoRules(),
        )
        ..members = _members(seated: 3)
        ..computerSeats = [4];
      final commands = _CommandTransport();
      final sync = _sync(transport);
      await _show(tester, sync, commands);

      expect(find.text('Big Two · 4 seats'), findsOneWidget);
      expect(find.textContaining('Priya'), findsWidgets);
      expect(find.textContaining('Sam'), findsWidgets);
      expect(find.textContaining('Jo'), findsWidgets);
      expect(find.text('Seat 4 · Computer'), findsOneWidget);
      expect(find.text('Computer player'), findsOneWidget);
      expect(find.textContaining('open'), findsNothing);

      final start = find.widgetWithText(FilledButton, 'Start hand');
      expect(tester.widget<FilledButton>(start).onPressed, isNotNull);
      await tester.tap(start);
      await tester.pumpAndSettle();

      expect(commands.submitted, hasLength(1));
      expect(
        commands.submitted.single.whichCommand(),
        ApplyCommandRequest_Command.startHand,
      );

      await tester.pumpWidget(const SizedBox.shrink());
      await sync.dispose();
    },
  );

  testWidgets('Big Two leader adds and removes computer seats (#1564)', (
    tester,
  ) async {
    // The add/remove control test below stages the default Hearts
    // rules; the Big Two host controls the acceptance criteria name
    // (host fills empty seats with computers before the run) get the
    // same pin under Big Two rules.
    final transport = _Transport()
      ..rules = GameRules(
        game: wire.Game.GAME_BIG_TWO,
        rulesVersion: '1',
        bigTwo: BigTwoRules(),
      )
      ..members = _members(seated: 1)
      ..computerSeats = [2];
    final commands = _CommandTransport();
    final sync = _sync(transport);
    await _show(tester, sync, commands);

    expect(find.text('Big Two · 4 seats'), findsOneWidget);
    expect(find.text('Seat 2 · Computer'), findsOneWidget);
    // Open seats offer Add computer; the computer seat offers Remove.
    expect(find.text('Add computer'), findsNWidgets(2));
    expect(find.text('Remove'), findsOneWidget);

    await tester.tap(find.byKey(const ValueKey('lobby-add-computer-3')));
    await tester.pumpAndSettle();
    expect(commands.submitted, hasLength(1));
    expect(
      commands.submitted.single.whichCommand(),
      ApplyCommandRequest_Command.addComputerSeat,
    );
    expect(commands.submitted.single.addComputerSeat.seatNumber, 3);

    await tester.tap(find.byKey(const ValueKey('lobby-remove-computer-2')));
    await tester.pumpAndSettle();
    expect(commands.submitted, hasLength(2));
    expect(
      commands.submitted.last.whichCommand(),
      ApplyCommandRequest_Command.removeComputerSeat,
    );
    expect(commands.submitted.last.removeComputerSeat.seatNumber, 2);

    await tester.pumpWidget(const SizedBox.shrink());
    await sync.dispose();
  });

  testWidgets('Big Two non-leader sees no computer-seat controls (#1564)', (
    tester,
  ) async {
    // The non-leader control test below stages the default Hearts
    // rules; only the acting leader may add or remove a computer
    // seat, so a Big Two guest gets the same pin under Big Two rules.
    final transport = _Transport()
      ..rules = GameRules(
        game: wire.Game.GAME_BIG_TWO,
        rulesVersion: '1',
        bigTwo: BigTwoRules(),
      )
      ..viewerId = 'sam'
      ..members = _members(seated: 2)
      ..computerSeats = [3];
    final sync = _sync(transport);
    await _show(tester, sync, _CommandTransport());

    expect(find.text('Big Two · 4 seats'), findsOneWidget);
    expect(find.text('Seat 3 · Computer'), findsOneWidget);
    expect(find.text('Seat 4 open'), findsOneWidget);
    expect(find.text('Add computer'), findsNothing);
    expect(find.text('Remove'), findsNothing);

    await tester.pumpWidget(const SizedBox.shrink());
    await sync.dispose();
  });

  testWidgets('partial Big Two lobby cannot start until seats fill (#1564)', (
    tester,
  ) async {
    // Full 1H+3C/2H+2C/3H+1C lobby starts are pinned above; the
    // partial fill pins that a computer seat counts toward the
    // four yet an unfilled Big Two table still cannot start, and
    // the leader is offered Add computer on each open seat.
    final transport = _Transport()
      ..rules = GameRules(
        game: wire.Game.GAME_BIG_TWO,
        rulesVersion: '1',
        bigTwo: BigTwoRules(),
      )
      ..members = _members(seated: 1)
      ..computerSeats = [2];
    final sync = _sync(transport);
    await _show(tester, sync, _CommandTransport());

    expect(find.text('Big Two · 4 seats'), findsOneWidget);
    expect(find.text('Seat 2 · Computer'), findsOneWidget);
    expect(find.text('Seat 3 open'), findsOneWidget);
    expect(find.text('Seat 4 open'), findsOneWidget);
    expect(find.text('Add computer'), findsNWidgets(2));

    final start = find.widgetWithText(FilledButton, 'Start hand');
    expect(tester.widget<FilledButton>(start).onPressed, isNull);
    expect(find.text('Big Two needs four seated players'), findsOneWidget);

    await tester.pumpWidget(const SizedBox.shrink());
    await sync.dispose();
  });

  testWidgets('full Big Two lobby offers Remove, not Add (#1564)', (
    tester,
  ) async {
    // Full-lobby start is pinned above and partial-lobby controls
    // by the previous test; a full table has no open seat to fill,
    // so the leader is offered Remove on each computer seat and
    // Add computer nowhere.
    final transport = _Transport()
      ..rules = GameRules(
        game: wire.Game.GAME_BIG_TWO,
        rulesVersion: '1',
        bigTwo: BigTwoRules(),
      )
      ..members = _members(seated: 1)
      ..computerSeats = [2, 3, 4];
    final commands = _CommandTransport();
    final sync = _sync(transport);
    await _show(tester, sync, commands);

    expect(find.text('Big Two · 4 seats'), findsOneWidget);
    expect(find.text('Add computer'), findsNothing);
    expect(find.text('Remove'), findsNWidgets(3));

    await tester.tap(find.byKey(const ValueKey('lobby-remove-computer-4')));
    await tester.pumpAndSettle();
    expect(commands.submitted, hasLength(1));
    expect(
      commands.submitted.single.whichCommand(),
      ApplyCommandRequest_Command.removeComputerSeat,
    );
    expect(commands.submitted.single.removeComputerSeat.seatNumber, 4);

    await tester.pumpWidget(const SizedBox.shrink());
    await sync.dispose();
  });

  testWidgets('leader adds and removes computer seats (#1563)', (tester) async {
    final transport = _Transport()
      ..members = _members(seated: 1)
      ..computerSeats = [2];
    final commands = _CommandTransport();
    final sync = _sync(transport);
    await _show(tester, sync, commands);

    // Open seats offer Add computer; the computer seat offers Remove.
    expect(find.text('Add computer'), findsNWidgets(2));
    expect(find.text('Remove'), findsOneWidget);

    await tester.tap(find.byKey(const ValueKey('lobby-add-computer-3')));
    await tester.pumpAndSettle();
    expect(commands.submitted, hasLength(1));
    expect(
      commands.submitted.single.whichCommand(),
      ApplyCommandRequest_Command.addComputerSeat,
    );
    expect(commands.submitted.single.addComputerSeat.seatNumber, 3);

    await tester.tap(find.byKey(const ValueKey('lobby-remove-computer-2')));
    await tester.pumpAndSettle();
    expect(commands.submitted, hasLength(2));
    expect(
      commands.submitted.last.whichCommand(),
      ApplyCommandRequest_Command.removeComputerSeat,
    );
    expect(commands.submitted.last.removeComputerSeat.seatNumber, 2);

    await tester.pumpWidget(const SizedBox.shrink());
    await sync.dispose();
  });

  testWidgets('non-leader sees no computer-seat controls (#1563)', (
    tester,
  ) async {
    final transport = _Transport()
      ..viewerId = 'sam'
      ..members = _members(seated: 2)
      ..computerSeats = [3];
    final sync = _sync(transport);
    await _show(tester, sync, _CommandTransport());

    expect(find.text('Seat 3 · Computer'), findsOneWidget);
    expect(find.text('Seat 4 open'), findsOneWidget);
    expect(find.text('Add computer'), findsNothing);
    expect(find.text('Remove'), findsNothing);

    await tester.pumpWidget(const SizedBox.shrink());
    await sync.dispose();
  });

  testWidgets('only the viewer can open their chip ledger from Stack', (
    tester,
  ) async {
    final sync = _sync(_Transport());
    final loadedSessions = <String>[];
    await _show(
      tester,
      sync,
      _CommandTransport(),
      chipLedgerSource: (sessionId) async {
        loadedSessions.add(sessionId);
        return <ChipEntry>[];
      },
    );

    await tester.tap(find.text('Sam'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Stack'));
    await tester.pumpAndSettle();
    expect(find.byType(ChipLedgerSheet), findsNothing);
    expect(loadedSessions, isEmpty);
    await tester.tap(find.byTooltip('Close'));
    await tester.pumpAndSettle();

    await tester.tap(find.text('Priya (you)'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Stack'));
    await tester.pumpAndSettle();
    expect(find.text('Priya’s chips'), findsOneWidget);
    expect(find.byType(ChipLedgerSheet), findsOneWidget);
    expect(loadedSessions, ['table']);

    await tester.pumpWidget(const SizedBox.shrink());
    await sync.dispose();
  });

  // #115: the member details sheet must return focus to the row that
  // opened it (docs/ui-design.md), not merely to whatever held input
  // focus before it opened. Activating the row through its semantics
  // tap action — the screen-reader path — does not move input focus
  // to the row first, so framework scope restoration alone would
  // land back on seat 1; the explicit openerFocusNode is what lands
  // on seat 2.
  testWidgets('member sheet returns focus to the opening row', (tester) async {
    final sync = _sync(_Transport());
    await _show(tester, sync, _CommandTransport());

    final seat1 = find.byKey(const ValueKey('lobby-seat-1'));
    final seat2 = find.byKey(const ValueKey('lobby-seat-2'));
    // The lobby screen owns one focus node per member and hands it to
    // the row's ListTile; that node is the opener the sheet must
    // return to.
    final seat1Node = tester.widget<ListTile>(seat1).focusNode;
    final seat2Node = tester.widget<ListTile>(seat2).focusNode;
    expect(seat1Node, isNotNull);
    expect(seat2Node, isNotNull);
    expect(seat2Node, isNot(seat1Node));
    seat1Node!.requestFocus();
    await tester.pump();
    expect(tester.binding.focusManager.primaryFocus, seat1Node);

    final handle = tester.ensureSemantics();
    final seat2Semantics = tester.getSemantics(seat2);
    seat2Semantics.owner!.performAction(
      seat2Semantics.id,
      ui.SemanticsAction.tap,
    );
    handle.dispose();
    await tester.pumpAndSettle();
    expect(find.text('Stack'), findsOneWidget);

    await tester.tap(find.byTooltip('Close'));
    await tester.pumpAndSettle();
    expect(find.text('Stack'), findsNothing);
    expect(
      tester.binding.focusManager.primaryFocus,
      seat2Node,
      reason: 'focus must return to the row that opened the sheet',
    );
    expect(tester.takeException(), isNull);

    await tester.pumpWidget(const SizedBox.shrink());
    await sync.dispose();
  });

  testWidgets('owner sees Start hand, Choose game and the owner menu', (
    tester,
  ) async {
    final transport = _Transport();
    final commands = _CommandTransport();
    final sync = _sync(transport);
    var shared = false;
    await _show(tester, sync, commands, onShareInvite: () => shared = true);
    expect(shared, isFalse);

    expect(find.text('Hearts · 4 seats'), findsOneWidget);
    expect(find.text('Target 100 points'), findsOneWidget);
    expect(find.text('Priya (you)'), findsOneWidget);
    expect(find.byIcon(Icons.star), findsOneWidget);
    final start = find.widgetWithText(FilledButton, 'Start hand');
    expect(tester.widget<FilledButton>(start).onPressed, isNotNull);
    expect(find.text('Choose game'), findsOneWidget);
    // Seats are filled, so Share invite is hidden.
    expect(find.text('Share invite'), findsNothing);

    await tester.tap(start);
    await tester.pumpAndSettle();
    expect(commands.submitted, hasLength(1));
    expect(
      commands.submitted.single.whichCommand(),
      ApplyCommandRequest_Command.startHand,
    );

    await tester.tap(find.byTooltip('Table menu'));
    await tester.pumpAndSettle();
    expect(find.text('Rotate invite'), findsOneWidget);
    expect(find.text('Archive table'), findsOneWidget);
    expect(find.text('Leave table'), findsOneWidget);
    expect(find.text('Report name'), findsNothing);
    await tester.pumpWidget(const SizedBox.shrink());
    await sync.dispose();
  });

  testWidgets('a member reports the table title from the table menu', (
    tester,
  ) async {
    final sync = _sync(_Transport()..viewerId = 'sam');
    final reports = <ReportNameSubmission>[];
    await _show(
      tester,
      sync,
      _CommandTransport(),
      onReportTableName: (report) async => reports.add(report),
    );

    await tester.tap(find.byTooltip('Table menu'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Report name'));
    await tester.pumpAndSettle();
    expect(find.text('Report Friday cards'), findsOneWidget);

    await tester.tap(find.text('Spam'));
    await tester.enterText(find.byType(TextField), 'Promotional title');
    await tester.tap(find.widgetWithText(FilledButton, 'Report'));
    await tester.pumpAndSettle();

    final report = reports.single;
    expect(report.sessionId, 'table');
    expect(report.reportedMemberId, isEmpty);
    expect(report.reportedName, 'Friday cards');
    expect(report.reason, ReportReason.REPORT_REASON_SPAM);
    expect(report.detail, 'Promotional title');
    expect(find.text('Report sent. Thanks for flagging it.'), findsOneWidget);

    await tester.pumpWidget(const SizedBox.shrink());
    await sync.dispose();
  });

  testWidgets('a wired report reaches the ReportName RPC', (tester) async {
    final sent = <http.Request>[];
    final client = MockClient((request) async {
      sent.add(request);
      return http.Response(jsonEncode({'reportId': 'r-1'}), 200);
    });
    addTearDown(client.close);
    final submitter = ReportNameSubmitter(
      client: client,
      base: Uri.parse('http://localhost'),
      tokens: _Tokens(),
    );
    final sync = _sync(_Transport()..viewerId = 'sam');
    await _show(
      tester,
      sync,
      _CommandTransport(),
      onReportTableName: submitter.call,
    );

    await tester.tap(find.byTooltip('Table menu'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Report name'));
    await tester.pumpAndSettle();
    expect(find.text('Report Friday cards'), findsOneWidget);

    await tester.tap(find.text('Spam'));
    await tester.enterText(find.byType(TextField), 'Promotional title');
    await tester.tap(find.widgetWithText(FilledButton, 'Report'));
    await tester.pumpAndSettle();

    expect(sent, hasLength(1));
    final request = sent.single;
    expect(request.url.path, '/dekki.card.v1.CardTableService/ReportName');
    expect(request.headers['Authorization'], 'Bearer token');
    final body = jsonDecode(request.body) as Map<String, Object?>;
    expect(body['sessionId'], 'table');
    expect(body['reportedMemberId'], '');
    expect(body['reason'], 'REPORT_REASON_SPAM');
    expect(body['detail'], 'Promotional title');
    expect(body['requestId'], matches(RegExp(r'^[0-9a-f]{32}$')));
    expect(find.text('Report sent. Thanks for flagging it.'), findsOneWidget);

    await tester.pumpWidget(const SizedBox.shrink());
    await sync.dispose();
  });

  testWidgets('a failed wired report stays in the dialog with its error', (
    tester,
  ) async {
    final client = MockClient(
      (_) async => http.Response(
        jsonEncode({'code': 'resource_exhausted', 'message': 'slow down'}),
        429,
      ),
    );
    addTearDown(client.close);
    final submitter = ReportNameSubmitter(
      client: client,
      base: Uri.parse('http://localhost'),
      tokens: _Tokens(),
    );
    final sync = _sync(_Transport()..viewerId = 'sam');
    await _show(
      tester,
      sync,
      _CommandTransport(),
      onReportTableName: submitter.call,
    );

    await tester.tap(find.byTooltip('Table menu'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Report name'));
    await tester.pumpAndSettle();
    await tester.tap(find.widgetWithText(FilledButton, 'Report'));
    await tester.pumpAndSettle();

    // The dialog stays open with the failure inline; nothing confirms.
    expect(find.text('Report Friday cards'), findsOneWidget);
    expect(
      find.textContaining('Couldn\u2019t send the report'),
      findsOneWidget,
    );
    expect(find.text('Report sent. Thanks for flagging it.'), findsNothing);

    await tester.pumpWidget(const SizedBox.shrink());
    await sync.dispose();
  });

  testWidgets('away owner and rail member show Away presence', (tester) async {
    // #87 slice 4: MemberView.away (#613) drives the lobby presence
    // lines. The owner still projects as leader until service-side
    // presence maintenance moves leadership, so who-starts reads as
    // away instead of promising a start.
    final transport = _Transport()
      ..viewerId = 'sam'
      ..members = _members(seated: 3, rail: ['ana'], away: {'priya', 'ana'});
    final sync = _sync(transport);
    await _show(tester, sync, _CommandTransport());

    expect(
      find.text('Owner and leader · Away · seat 1 · Ready'),
      findsOneWidget,
    );
    expect(find.text('On the rail · Away'), findsOneWidget);
    expect(find.text('Priya is away'), findsOneWidget);
    expect(find.textContaining('Connected'), findsNothing);

    await tester.pumpWidget(const SizedBox.shrink());
    await sync.dispose();
  });

  testWidgets('member sheet blocks a seated member between hands', (
    tester,
  ) async {
    final sync = _sync(_Transport());
    final calls = <({String sessionId, String memberId, bool blocked})>[];
    await _show(
      tester,
      sync,
      _CommandTransport(),
      onBlockPlayer:
          ({required sessionId, required memberId, required blocked}) async {
            calls.add((
              sessionId: sessionId,
              memberId: memberId,
              blocked: blocked,
            ));
          },
    );

    // Sam is seated; the lobby member sheet offers the block entry
    // before any hand starts (#71).
    await tester.tap(find.text('Sam'));
    await tester.pumpAndSettle();
    expect(find.text('Block player'), findsOneWidget);

    await tester.tap(find.text('Block player'));
    await tester.pumpAndSettle();
    expect(find.text('Block Sam?'), findsOneWidget);
    expect(find.textContaining('hidden from your'), findsOneWidget);

    await tester.tap(find.widgetWithText(FilledButton, 'Block'));
    await tester.pumpAndSettle();

    expect(calls, [(sessionId: 'table', memberId: 'sam', blocked: true)]);
    expect(find.text('Sam blocked.'), findsOneWidget);

    await tester.pumpWidget(const SizedBox.shrink());
    await sync.dispose();
  });

  testWidgets('member sheet unblocks a rail member between hands', (
    tester,
  ) async {
    final transport = _Transport()
      ..members = _members(seated: 3, rail: ['ana'], blockedByViewer: {'ana'});
    final sync = _sync(transport);
    final calls = <bool>[];
    await _show(
      tester,
      sync,
      _CommandTransport(),
      onBlockPlayer:
          ({required sessionId, required memberId, required blocked}) async {
            calls.add(blocked);
          },
    );

    // The rail header summary also names Ana; tap her rail row.
    await tester.tap(find.widgetWithText(ListTile, 'Ana'));
    await tester.pumpAndSettle();
    expect(find.text('Unblock player'), findsOneWidget);
    expect(find.text('Block player'), findsNothing);

    await tester.tap(find.text('Unblock player'));
    await tester.pumpAndSettle();
    expect(find.text('Unblock Ana?'), findsOneWidget);

    await tester.tap(find.widgetWithText(FilledButton, 'Unblock'));
    await tester.pumpAndSettle();

    expect(calls, [false]);
    expect(find.text('Ana unblocked.'), findsOneWidget);

    await tester.pumpWidget(const SizedBox.shrink());
    await sync.dispose();
  });

  testWidgets('own sheet and unwired lobby show no block entry', (
    tester,
  ) async {
    final sync = _sync(_Transport());
    await _show(
      tester,
      sync,
      _CommandTransport(),
      onBlockPlayer: ({
        required sessionId,
        required memberId,
        required blocked,
      }) async {},
    );

    // Priya is the viewer: no block entry for yourself.
    await tester.tap(find.text('Priya (you)'));
    await tester.pumpAndSettle();
    expect(find.text('Block player'), findsNothing);
    await tester.tap(find.byTooltip('Close'));
    await tester.pumpAndSettle();

    await tester.pumpWidget(const SizedBox.shrink());
    await sync.dispose();

    // Without a block handler, nobody gets a block entry.
    final unwiredSync = _sync(_Transport());
    await _show(tester, unwiredSync, _CommandTransport());
    await tester.tap(find.text('Sam'));
    await tester.pumpAndSettle();
    expect(find.text('Block player'), findsNothing);

    await tester.pumpWidget(const SizedBox.shrink());
    await unwiredSync.dispose();
  });

  testWidgets('acting leader sees the star, seats members, start waits', (
    tester,
  ) async {
    final transport = _Transport()
      ..viewerId = 'sam'
      ..leaderId = 'sam'
      ..members = _members(seated: 3, rail: ['ana']);
    final commands = _CommandTransport();
    final sync = _sync(transport);
    await _show(tester, sync, commands);

    expect(find.text('Sam (you)'), findsOneWidget);
    expect(find.byIcon(Icons.star), findsOneWidget);
    expect(find.text('Acting leader · seat 2 · Ready'), findsOneWidget);
    expect(find.text('Priya'), findsOneWidget);
    final start = find.widgetWithText(FilledButton, 'Start hand');
    expect(tester.widget<FilledButton>(start).onPressed, isNull);
    expect(find.text('Filling seats'), findsOneWidget);
    expect(find.text('Seat a member'), findsOneWidget);
    expect(find.text('Stand up'), findsOneWidget);

    // The leader's member sheet offers the open seat and the rail.
    await tester.tap(find.text('Jo'));
    await tester.pumpAndSettle();
    expect(find.text('Move to seat 4'), findsOneWidget);
    expect(find.text('Move to rail'), findsOneWidget);
    await tester.tap(find.byTooltip('Close'));
    await tester.pumpAndSettle();

    // Seat a member from the rail into the open seat.
    await tester.tap(find.text('Seat a member'));
    await tester.pumpAndSettle();
    // The sheet lists Ana too, so take the last matching tile (the sheet's).
    await tester.tap(find.widgetWithText(ListTile, 'Ana').last);
    await tester.pumpAndSettle();
    await tester.tap(find.widgetWithText(ListTile, 'Seat 4'));
    await tester.pumpAndSettle();
    expect(commands.submitted, hasLength(1));
    final seat = commands.submitted.single;
    expect(seat.whichCommand(), ApplyCommandRequest_Command.setSeat);
    expect(seat.setSeat.memberId, 'ana');
    expect(seat.setSeat.seatNumber, 4);

    await tester.pumpWidget(const SizedBox.shrink());
    await sync.dispose();
  });

  testWidgets('member sees Ready and who starts, not host controls', (
    tester,
  ) async {
    final transport = _Transport()..viewerId = 'jo';
    final commands = _CommandTransport();
    final sync = _sync(transport);
    await _show(tester, sync, commands);

    expect(find.text('Ready'), findsOneWidget);
    expect(find.text('Priya starts the next hand'), findsOneWidget);
    expect(find.text('Choose game'), findsNothing);
    expect(find.text('Host picks'), findsOneWidget);
    expect(find.text('Start hand'), findsNothing);

    await tester.tap(find.widgetWithText(FilledButton, 'Ready'));
    await tester.pumpAndSettle();
    expect(commands.submitted, hasLength(1));
    final ready = commands.submitted.single;
    expect(ready.whichCommand(), ApplyCommandRequest_Command.setReady);
    expect(ready.setReady.ready, isTrue);

    await tester.tap(find.byTooltip('Table menu'));
    await tester.pumpAndSettle();
    expect(find.text('Rotate invite'), findsNothing);
    expect(find.text('Archive table'), findsNothing);
    expect(find.text('Leave table'), findsOneWidget);
    await tester.pumpWidget(const SizedBox.shrink());
    await sync.dispose();
  });

  testWidgets('rail view during a hand shows public plays only', (
    tester,
  ) async {
    final transport = _Transport()
      ..viewerId = 'ana'
      ..phase = wire.Phase.PHASE_PLAYING
      ..members = _members(seated: 3, rail: ['ana']);
    final commands = _CommandTransport();
    final sync = _sync(transport);
    await _show(
      tester,
      sync,
      commands,
      railHandOf: (_) => const LobbyRailHand(
        board: [
          PlayingCard(CardRank.seven, CardSuit.clubs),
          PlayingCard(CardRank.king, CardSuit.diamonds),
          PlayingCard(CardRank.two, CardSuit.spades),
        ],
        pot: 180,
        actingMemberId: 'sam',
        handSizes: {'priya': 2, 'sam': 2, 'jo': 2},
      ),
    );

    expect(
      find.text('Watching · seats stay fixed during the hand'),
      findsOneWidget,
    );
    expect(find.text('You’re on the rail'), findsOneWidget);
    expect(find.text('Pot 180'), findsOneWidget);
    expect(find.text('Sam to act'), findsOneWidget);
    // The public cards read as one labelled stop (#115), not one
    // stop per card; see a11y_lobby_rail_hand_test.dart.
    expect(
      find.bySemanticsLabel(
        'Public cards: 7 of clubs, King of diamonds, 2 of spades',
      ),
      findsOneWidget,
    );
    expect(find.text('Start hand'), findsNothing);
    expect(find.text('Ready'), findsNothing);
    expect(find.text('How seating works'), findsOneWidget);
    // Private-card counts render per seated member in the rail view.
    expect(find.textContaining('2 cards'), findsNWidgets(3));

    // Seats stay pinned during the hand: seat rows are inert, so
    // tapping a seated member opens no member sheet and tapping the
    // open seat opens no seat picker, and nothing is submitted.
    await tester.tap(find.text('Priya'));
    await tester.pumpAndSettle();
    expect(find.text('Move to rail'), findsNothing);
    await tester.tap(find.text('Seat 4 open'));
    await tester.pumpAndSettle();
    expect(find.text('Seat a member'), findsNothing);
    expect(commands.submitted, isEmpty);

    await tester.pumpWidget(const SizedBox.shrink());
    await sync.dispose();
  });

  testWidgets('a refused Start refreshes the lobby, with no error toast', (
    tester,
  ) async {
    final transport = _Transport();
    final commands = _CommandTransport()..failure = TableCommandFailure.aborted;
    final sync = _sync(transport);
    await _show(tester, sync, commands);
    expect(transport.snapshots, 1);

    await tester.tap(find.widgetWithText(FilledButton, 'Start hand'));
    await tester.pumpAndSettle();
    expect(commands.applies, 1);
    // The aborted draft refetched the snapshot instead of erroring.
    expect(transport.snapshots, 2);
    expect(find.byType(SnackBar), findsNothing);
    expect(find.text('Start hand'), findsOneWidget);
    expect(find.text('Hearts · 4 seats'), findsOneWidget);

    commands.failure = TableCommandFailure.rejected;
    final eventReads = transport.eventReads;
    await tester.tap(find.widgetWithText(FilledButton, 'Start hand'));
    await tester.pumpAndSettle();
    expect(commands.applies, 2);
    // The rejected draft refreshed the lobby (event re-read) instead of
    // erroring; the snapshot itself is unchanged, so no new snapshot.
    expect(transport.eventReads, greaterThan(eventReads));
    expect(transport.snapshots, 2);
    expect(find.byType(SnackBar), findsNothing);

    await tester.pumpWidget(const SizedBox.shrink());
    await sync.dispose();
  });

  testWidgets('a lost response offers a retry of the same command', (
    tester,
  ) async {
    final transport = _Transport();
    final commands = _CommandTransport()
      ..failure = TableCommandFailure.responseLost;
    final sync = _sync(transport);
    await _show(tester, sync, commands);

    final semantics = tester.ensureSemantics();
    try {
      await tester.tap(find.widgetWithText(FilledButton, 'Start hand'));
      await tester.pumpAndSettle();
      const message =
          'Couldn’t reach the table — your change may not have applied.';
      final notice = find.bySemanticsLabel(message);
      expect(
        tester.getSemantics(notice),
        isSemantics(label: message, isLiveRegion: true),
      );
      final retry = find.widgetWithText(TextButton, 'Retry');
      expect(
        tester.getSemantics(retry),
        isSemantics(label: 'Retry', isButton: true, hasTapAction: true),
      );

      commands.failure = null;
      await tester.tap(retry);
      await tester.pumpAndSettle();
      expect(notice, findsNothing);
      expect(retry, findsNothing);
    } finally {
      semantics.dispose();
    }
    expect(commands.applies, 2);
    expect(commands.submitted, hasLength(1));

    await tester.pumpWidget(const SizedBox.shrink());
    await sync.dispose();
  });

  testWidgets('seated leader stands up to the rail', (tester) async {
    final transport = _Transport()
      ..viewerId = 'sam'
      ..leaderId = 'sam';
    final commands = _CommandTransport();
    final sync = _sync(transport);
    await _show(tester, sync, commands);

    await tester.tap(find.text('Stand up'));
    await tester.pumpAndSettle();
    expect(commands.submitted, hasLength(1));
    final seat = commands.submitted.single;
    expect(seat.whichCommand(), ApplyCommandRequest_Command.setSeat);
    expect(seat.setSeat.memberId, 'sam');
    expect(seat.setSeat.hasSeatNumber(), isFalse);

    await tester.pumpWidget(const SizedBox.shrink());
    await sync.dispose();
  });

  // #569: Stand up is offered to any seated member, not just the
  // leader; the server routes a member's own rail move through
  // `Seating::stand_up`. Moving another member stays leader-only, so
  // a non-leader's member sheet for someone else has no rail action.
  testWidgets('seated non-leader stands up to the rail', (tester) async {
    final transport = _Transport()..viewerId = 'jo';
    final commands = _CommandTransport();
    final sync = _sync(transport);
    await _show(tester, sync, commands);

    await tester.tap(find.text('Sam'));
    await tester.pumpAndSettle();
    expect(find.text('Move to rail'), findsNothing);
    await tester.tap(find.byTooltip('Close'));
    await tester.pumpAndSettle();

    expect(find.text('Stand up'), findsOneWidget);
    await tester.tap(find.text('Stand up'));
    await tester.pumpAndSettle();
    expect(commands.submitted, hasLength(1));
    final seat = commands.submitted.single;
    expect(seat.whichCommand(), ApplyCommandRequest_Command.setSeat);
    expect(seat.setSeat.memberId, 'jo');
    expect(seat.setSeat.hasSeatNumber(), isFalse);

    await tester.pumpWidget(const SizedBox.shrink());
    await sync.dispose();
  });

  testWidgets('share invite shows until seats fill', (tester) async {
    final transport = _Transport()
      ..rules = _holdEmRules()
      ..members = _members(seated: 2, rail: ['ana']);
    final commands = _CommandTransport();
    final sync = _sync(transport);
    var shared = false;
    await _show(
      tester,
      sync,
      commands,
      inviteCode: 'K7QX-4MND',
      onShareInvite: () => shared = true,
    );

    expect(find.text('Share invite'), findsOneWidget);
    expect(find.text('Copy code'), findsOneWidget);
    await tester.tap(find.text('Share invite'));
    expect(shared, isTrue);

    await tester.pumpWidget(const SizedBox.shrink());
    await sync.dispose();
  });

  testWidgets('lobby reports a denied invite clipboard write', (tester) async {
    final messenger =
        TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger;
    messenger.setMockMethodCallHandler(SystemChannels.platform, (call) async {
      if (call.method == 'Clipboard.setData') {
        throw PlatformException(code: 'clipboard-denied');
      }
      return null;
    });
    addTearDown(
      () => messenger.setMockMethodCallHandler(SystemChannels.platform, null),
    );

    final transport = _Transport()
      ..rules = _holdEmRules()
      ..members = _members(seated: 2, rail: ['ana']);
    final sync = _sync(transport);
    await _show(
      tester,
      sync,
      _CommandTransport(),
      inviteCode: 'K7QX-4MND',
      onShareInvite: () {},
    );

    await tester.tap(find.text('Copy code'));
    await tester.pumpAndSettle();
    expect(find.text('Couldn’t copy the code. Try again.'), findsOneWidget);
    expect(find.text('Code copied'), findsNothing);

    await tester.pumpWidget(const SizedBox.shrink());
    await sync.dispose();
  });

  testWidgets('choose game sends the selected rules', (tester) async {
    final transport = _Transport()..rules = _holdEmRules();
    final commands = _CommandTransport();
    final sync = _sync(transport);
    await _show(tester, sync, commands);

    await tester.tap(find.text('Choose game'));
    await tester.pumpAndSettle();
    await tester.tap(find.widgetWithText(RadioListTile<LobbyGame>, 'Hearts'));
    await tester.pumpAndSettle();
    await tester.enterText(find.byType(TextField).first, '50');
    await tester.pumpAndSettle();
    final useHearts = find.widgetWithText(FilledButton, 'Use Hearts');
    await tester.tap(useHearts);
    await tester.pumpAndSettle();

    expect(commands.submitted, hasLength(1));
    final select = commands.submitted.single;
    expect(select.whichCommand(), ApplyCommandRequest_Command.selectGame);
    expect(select.selectGame.game, wire.Game.GAME_HEARTS);
    expect(select.selectGame.rulesVersion, '1');
    expect(select.selectGame.hearts.targetScore, 50);

    await tester.pumpWidget(const SizedBox.shrink());
    await sync.dispose();
  });

  testWidgets('choose game stays usable after resizing to short viewports', (
    tester,
  ) async {
    final transport = _Transport()..rules = _holdEmRules();
    final commands = _CommandTransport();
    final sync = _sync(transport);
    await _show(tester, sync, commands);

    await tester.tap(find.text('Choose game'));
    await tester.pumpAndSettle();
    final useHoldEm = find.widgetWithText(FilledButton, 'Use Hold’em');
    for (final size in [const Size(640, 360), const Size(640, 260)]) {
      tester.view.physicalSize = size;
      await tester.pumpAndSettle();
      expect(tester.takeException(), isNull);
      expect(find.byTooltip('Close').hitTestable(), findsOneWidget);
      await tester.ensureVisible(useHoldEm);
      await tester.pumpAndSettle();
      expect(useHoldEm.hitTestable(), findsOneWidget);
    }

    await tester.tap(useHoldEm);
    await tester.pumpAndSettle();
    expect(useHoldEm, findsNothing);
    expect(
      commands.submitted.first.selectGame.game,
      wire.Game.GAME_TEXAS_HOLD_EM,
    );

    await tester.pumpWidget(const SizedBox.shrink());
    await sync.dispose();
  });

  testWidgets('choose Hold’em sends the stack default when it changes', (
    tester,
  ) async {
    final transport = _Transport()..rules = _holdEmRules();
    final commands = _CommandTransport();
    final sync = _sync(transport);
    await _show(tester, sync, commands);

    await tester.tap(find.text('Choose game'));
    await tester.pumpAndSettle();
    // Small blind, big blind, starting stack.
    await tester.enterText(find.byType(TextField).at(2), '2000');
    await tester.pumpAndSettle();
    final useHoldEm = find.widgetWithText(FilledButton, 'Use Hold’em');
    await tester.tap(useHoldEm);
    await tester.pumpAndSettle();

    expect(commands.submitted, hasLength(2));
    final select = commands.submitted[0];
    expect(select.whichCommand(), ApplyCommandRequest_Command.selectGame);
    expect(select.selectGame.holdEm.startingStack, Int64(2000));
    final stack = commands.submitted[1];
    expect(stack.whichCommand(), ApplyCommandRequest_Command.setDefaultStack);
    expect(stack.setDefaultStack, Int64(2000));

    await tester.pumpWidget(const SizedBox.shrink());
    await sync.dispose();
  });

  testWidgets('choose Hold’em with 6 seats sends holdEm.maxSeats == 6', (
    tester,
  ) async {
    final transport = _Transport()..rules = _holdEmRules();
    final commands = _CommandTransport();
    final sync = _sync(transport);
    await _show(tester, sync, commands);

    await tester.tap(find.text('Choose game'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('6 seats'));
    await tester.pumpAndSettle();
    final useHoldEm = find.widgetWithText(FilledButton, 'Use Hold’em');
    await tester.tap(useHoldEm);
    await tester.pumpAndSettle();

    expect(commands.submitted, hasLength(1));
    final select = commands.submitted.single;
    expect(select.whichCommand(), ApplyCommandRequest_Command.selectGame);
    expect(select.selectGame.game, wire.Game.GAME_TEXAS_HOLD_EM);
    expect(select.selectGame.holdEm.maxSeats, 6);

    await tester.pumpWidget(const SizedBox.shrink());
    await sync.dispose();
  });

  testWidgets('choose game refuses invalid blinds', (tester) async {
    final transport = _Transport()..rules = _holdEmRules();
    final commands = _CommandTransport();
    final sync = _sync(transport);
    await _show(tester, sync, commands);

    await tester.tap(find.text('Choose game'));
    await tester.pumpAndSettle();
    await tester.enterText(find.byType(TextField).first, '20');
    await tester.pumpAndSettle();
    expect(
      find.text('The big blind must be larger than the small blind.'),
      findsOneWidget,
    );
    final use = find.widgetWithText(FilledButton, 'Use Hold’em');
    expect(tester.widget<FilledButton>(use).onPressed, isNull);
    expect(commands.submitted, isEmpty);

    await tester.pumpWidget(const SizedBox.shrink());
    await sync.dispose();
  });

  testWidgets('leader menu offers chips and move deal, and reset submits', (
    tester,
  ) async {
    final transport = _Transport();
    final commands = _CommandTransport();
    final sync = _sync(transport);
    await _show(tester, sync, commands);

    await tester.tap(find.byTooltip('Table menu'));
    await tester.pumpAndSettle();
    expect(find.text('Chips'), findsOneWidget);
    expect(find.text('Move deal'), findsOneWidget);
    expect(find.text('Euchre settings'), findsNothing);
    expect(find.text('End hand'), findsNothing);
    expect(commands.submitted, isEmpty);

    await tester.tap(find.text('Chips'));
    await tester.pumpAndSettle();
    expect(find.text('Default stack'), findsOneWidget);
    expect(find.text('Friday cards · between hands'), findsOneWidget);
    await tester.ensureVisible(find.byKey(const ValueKey('host-chips-reset')));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const ValueKey('host-chips-reset')));
    await tester.pumpAndSettle();
    await tester.tap(find.widgetWithText(FilledButton, 'Reset chips'));
    await tester.pumpAndSettle();

    expect(commands.submitted, hasLength(1));
    expect(
      commands.submitted.single.whichCommand(),
      ApplyCommandRequest_Command.resetChips,
    );

    await tester.pumpWidget(const SizedBox.shrink());
    await sync.dispose();
  });

  testWidgets('move deal sends the chosen seat after a confirm', (
    tester,
  ) async {
    final transport = _Transport();
    final commands = _CommandTransport();
    final sync = _sync(transport);
    await _show(tester, sync, commands);

    await tester.tap(find.byTooltip('Table menu'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Move deal'));
    await tester.pumpAndSettle();
    expect(find.text('The dealer button moves to that seat'), findsOneWidget);
    // The sheet lists Sam too, so take the last matching tile (the sheet's).
    await tester.tap(find.widgetWithText(ListTile, 'Sam').last);
    await tester.pumpAndSettle();
    expect(find.text('Move deal to seat 2'), findsOneWidget);
    expect(find.text('Seat 2 (Sam) deals the next hand.'), findsOneWidget);
    await tester.tap(find.widgetWithText(FilledButton, 'Move deal'));
    await tester.pumpAndSettle();

    expect(commands.submitted, hasLength(1));
    final deal = commands.submitted.single;
    expect(deal.whichCommand(), ApplyCommandRequest_Command.moveDeal);
    expect(deal.moveDeal.seatNumber, 2);

    await tester.pumpWidget(const SizedBox.shrink());
    await sync.dispose();
  });

  testWidgets('euchre settings flip stick-the-dealer off and defend on', (
    tester,
  ) async {
    final transport = _Transport()..rules = _euchreRules();
    final commands = _CommandTransport();
    final sync = _sync(transport);
    await _show(tester, sync, commands);

    await tester.tap(find.byTooltip('Table menu'));
    await tester.pumpAndSettle();
    expect(find.text('Euchre settings'), findsOneWidget);

    await tester.tap(find.text('Euchre settings'));
    await tester.pumpAndSettle();
    expect(find.text('Applies to the next hand'), findsOneWidget);
    final defend = find.widgetWithText(SwitchListTile, 'Defend alone');
    expect(tester.widget<SwitchListTile>(defend).value, isFalse);
    expect(tester.widget<SwitchListTile>(defend).onChanged, isNotNull);
    await tester.tap(defend);
    await tester.pumpAndSettle();
    await tester.tap(find.widgetWithText(SwitchListTile, 'Stick the dealer'));
    await tester.pumpAndSettle();
    await tester.tap(find.widgetWithText(FilledButton, 'Save Euchre settings'));
    await tester.pumpAndSettle();

    expect(commands.submitted, hasLength(1));
    final config = commands.submitted.single;
    expect(config.whichCommand(), ApplyCommandRequest_Command.setEuchreConfig);
    expect(config.setEuchreConfig.stickTheDealer, isFalse);
    expect(config.setEuchreConfig.allowDefendAlone, isTrue);

    await tester.pumpWidget(const SizedBox.shrink());
    await sync.dispose();
  });

  testWidgets('big two settings flip submits both variant toggles', (
    tester,
  ) async {
    final transport = _Transport()
      ..rules = GameRules(
        game: wire.Game.GAME_BIG_TWO,
        rulesVersion: '1',
        bigTwo: BigTwoRules(),
      );
    final commands = _CommandTransport();
    final sync = _sync(transport);
    await _show(tester, sync, commands);

    await tester.tap(find.byTooltip('Table menu'));
    await tester.pumpAndSettle();
    expect(find.text('Big Two settings'), findsOneWidget);
    expect(find.text('Euchre settings'), findsNothing);

    await tester.tap(find.text('Big Two settings'));
    await tester.pumpAndSettle();
    expect(find.text('Applies to the next hand'), findsOneWidget);
    await tester.tap(
      find.widgetWithText(SwitchListTile, '3♦ opens every hand'),
    );
    await tester.pumpAndSettle();
    await tester.tap(
      find.widgetWithText(SwitchListTile, 'Stop on first player out'),
    );
    await tester.pumpAndSettle();
    await tester.tap(
      find.widgetWithText(FilledButton, 'Save Big Two settings'),
    );
    await tester.pumpAndSettle();

    expect(commands.submitted, hasLength(1));
    final config = commands.submitted.single;
    expect(config.whichCommand(), ApplyCommandRequest_Command.setBigTwoConfig);
    expect(config.setBigTwoConfig.threeDiamondsEveryHand, isTrue);
    expect(config.setBigTwoConfig.stopOnFirstOut, isTrue);

    await tester.pumpWidget(const SizedBox.shrink());
    await sync.dispose();
  });

  testWidgets('turn timer sheet sets a duration and turns off (#581)', (
    tester,
  ) async {
    final transport = _Transport();
    final commands = _CommandTransport();
    final sync = _sync(transport);
    await _show(tester, sync, commands);

    await tester.tap(find.byTooltip('Table menu'));
    await tester.pumpAndSettle();
    expect(find.text('Turn timer'), findsOneWidget);

    await tester.tap(find.text('Turn timer'));
    await tester.pumpAndSettle();
    expect(find.text('Applies to the next hand'), findsOneWidget);
    final saveButton = find.widgetWithText(FilledButton, 'Save turn timer');
    expect(tester.widget<FilledButton>(saveButton).onPressed, isNull);
    await tester.tap(find.widgetWithText(RadioListTile<int?>, '30 seconds'));
    await tester.pumpAndSettle();
    await tester.tap(saveButton);
    await tester.pumpAndSettle();

    expect(commands.submitted, hasLength(1));
    final enable = commands.submitted.single;
    expect(enable.whichCommand(), ApplyCommandRequest_Command.setTurnTimer);
    expect(enable.setTurnTimer.hasSeconds(), isTrue);
    expect(enable.setTurnTimer.seconds, 30);

    await tester.pumpWidget(const SizedBox.shrink());
    await sync.dispose();

    // Turning it back off submits SetTurnTimer with seconds absent.
    final offTransport = _Transport()..turnTimerSeconds = 30;
    final offSync = _sync(offTransport);
    await _show(tester, offSync, commands);

    await tester.tap(find.byTooltip('Table menu'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Turn timer'));
    await tester.pumpAndSettle();
    expect(tester.widget<FilledButton>(saveButton).onPressed, isNull);
    await tester.tap(find.widgetWithText(RadioListTile<int?>, 'Off'));
    await tester.pumpAndSettle();
    await tester.tap(saveButton);
    await tester.pumpAndSettle();

    expect(commands.submitted, hasLength(2));
    final disable = commands.submitted.last;
    expect(disable.whichCommand(), ApplyCommandRequest_Command.setTurnTimer);
    expect(disable.setTurnTimer.hasSeconds(), isFalse);

    await tester.pumpWidget(const SizedBox.shrink());
    await offSync.dispose();
  });

  testWidgets(
    'turn timer menu entry is hidden for non-owner/leader and during a hand (#581)',
    (tester) async {
      final memberTransport = _Transport()..viewerId = 'sam';
      final memberSync = _sync(memberTransport);
      await _show(tester, memberSync, _CommandTransport());

      await tester.tap(find.byTooltip('Table menu'));
      await tester.pumpAndSettle();
      expect(find.text('Turn timer'), findsNothing);
      await tester.pumpWidget(const SizedBox.shrink());
      await memberSync.dispose();

      final playingTransport = _Transport()..phase = wire.Phase.PHASE_PLAYING;
      final playingSync = _sync(playingTransport);
      await _show(tester, playingSync, _CommandTransport());

      await tester.tap(find.byTooltip('Table menu'));
      await tester.pumpAndSettle();
      expect(find.text('Turn timer'), findsNothing);
      await tester.pumpWidget(const SizedBox.shrink());
      await playingSync.dispose();
    },
  );

  testWidgets('move deal with gapped seats submits the flow seat', (
    tester,
  ) async {
    // Members in table seats 1 and 3 (seat 2 open after a stand-up):
    // picking table seat 3 must submit flow seat 2, the picked member's
    // rank among seated members — not the table seat number.
    final transport = _Transport()
      ..members = [
        MemberView(
          memberId: 'priya',
          displayName: 'Priya',
          seatNumber: 1,
          stack: Int64(1000),
          ready: true,
        ),
        MemberView(
          memberId: 'jo',
          displayName: 'Jo',
          seatNumber: 3,
          stack: Int64(1100),
          ready: false,
        ),
      ];
    final commands = _CommandTransport();
    final sync = _sync(transport);
    await _show(tester, sync, commands);

    await tester.tap(find.byTooltip('Table menu'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Move deal'));
    await tester.pumpAndSettle();
    // The sheet lists Jo too, so take the last matching tile (the sheet's).
    await tester.tap(find.widgetWithText(ListTile, 'Jo').last);
    await tester.pumpAndSettle();
    // The picker and confirm keep showing the table seat number.
    expect(find.text('Move deal to seat 3'), findsOneWidget);
    expect(find.text('Seat 3 (Jo) deals the next hand.'), findsOneWidget);
    await tester.tap(find.widgetWithText(FilledButton, 'Move deal'));
    await tester.pumpAndSettle();

    expect(commands.submitted, hasLength(1));
    final deal = commands.submitted.single;
    expect(deal.whichCommand(), ApplyCommandRequest_Command.moveDeal);
    expect(deal.moveDeal.seatNumber, 2);

    await tester.pumpWidget(const SizedBox.shrink());
    await sync.dispose();
  });

  testWidgets('during a hand the leader menu offers end hand', (tester) async {
    final transport = _Transport()..phase = wire.Phase.PHASE_PLAYING;
    final commands = _CommandTransport();
    final sync = _sync(transport);
    await _show(tester, sync, commands);

    await tester.tap(find.byTooltip('Table menu'));
    await tester.pumpAndSettle();
    expect(find.text('Chips'), findsOneWidget);
    expect(find.text('Move deal'), findsOneWidget);
    expect(find.text('End hand'), findsOneWidget);

    // Chips stays reachable mid-hand, and the sheet says so.
    await tester.tap(find.text('Chips'));
    await tester.pumpAndSettle();
    expect(find.text('Friday cards · hand in progress'), findsOneWidget);
    await tester.tap(find.byTooltip('Close'));
    await tester.pumpAndSettle();

    await tester.tap(find.byTooltip('Table menu'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('End hand'));
    await tester.pumpAndSettle();
    expect(find.text('End hand'), findsWidgets);
    expect(find.textContaining('A finished hand settles'), findsOneWidget);
    await tester.tap(find.widgetWithText(FilledButton, 'End hand'));
    await tester.pumpAndSettle();

    expect(commands.submitted, hasLength(1));
    expect(
      commands.submitted.single.whichCommand(),
      ApplyCommandRequest_Command.endHand,
    );

    await tester.pumpWidget(const SizedBox.shrink());
    await sync.dispose();
  });

  testWidgets('member menu hides the host actions', (tester) async {
    final transport = _Transport()..viewerId = 'jo';
    final commands = _CommandTransport();
    final sync = _sync(transport);
    await _show(tester, sync, commands);

    await tester.tap(find.byTooltip('Table menu'));
    await tester.pumpAndSettle();
    expect(find.text('Chips'), findsNothing);
    expect(find.text('Move deal'), findsNothing);
    expect(find.text('End hand'), findsNothing);
    expect(find.text('Leave table'), findsOneWidget);

    await tester.pumpWidget(const SizedBox.shrink());
    await sync.dispose();
  });

  testWidgets('leave table confirms and calls back', (tester) async {
    final transport = _Transport()..viewerId = 'jo';
    final commands = _CommandTransport();
    final sync = _sync(transport);
    var left = false;
    await _show(tester, sync, commands, onLeftTable: () => left = true);

    await tester.tap(find.byTooltip('Table menu'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Leave table'));
    await tester.pumpAndSettle();
    expect(find.text('Leave table'), findsWidgets);
    await tester.tap(find.widgetWithText(FilledButton, 'Leave table'));
    await tester.pumpAndSettle();
    expect(commands.submitted, hasLength(1));
    expect(
      commands.submitted.single.whichCommand(),
      ApplyCommandRequest_Command.leaveSession,
    );
    expect(left, isTrue);

    await tester.pumpWidget(const SizedBox.shrink());
    await sync.dispose();
  });

  testWidgets('rotate invite confirms and reports success', (tester) async {
    final transport = _Transport();
    final commands = _CommandTransport();
    final sync = _sync(transport);
    await _show(tester, sync, commands);

    await tester.tap(find.byTooltip('Table menu'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Rotate invite'));
    await tester.pumpAndSettle();
    await tester.tap(find.widgetWithText(FilledButton, 'Rotate invite'));
    await tester.pumpAndSettle();
    expect(commands.submitted, hasLength(1));
    expect(
      commands.submitted.single.whichCommand(),
      ApplyCommandRequest_Command.rotateInvite,
    );
    expect(
      find.text('Invite rotated. The old code stopped working.'),
      findsOneWidget,
    );

    await tester.pumpWidget(const SizedBox.shrink());
    await sync.dispose();
  });

  testWidgets('no game selected disables start with a reason', (tester) async {
    final transport = _Transport()..rules = GameRules();
    final commands = _CommandTransport();
    final sync = _sync(transport);
    await _show(tester, sync, commands);

    expect(find.text('No game selected'), findsOneWidget);
    expect(find.text('Choose a game to see seats.'), findsOneWidget);
    final start = find.widgetWithText(FilledButton, 'Start hand');
    expect(tester.widget<FilledButton>(start).onPressed, isNull);
    expect(find.text('Choose a game first'), findsOneWidget);

    await tester.pumpWidget(const SizedBox.shrink());
    await sync.dispose();
  });

  testWidgets('archived table offers restore to the owner', (tester) async {
    final transport = _Transport()..phase = wire.Phase.PHASE_ARCHIVED;
    final commands = _CommandTransport();
    final sync = _sync(transport);
    await _show(tester, sync, commands);

    expect(find.text('This table is archived.'), findsOneWidget);
    await tester.tap(find.widgetWithText(FilledButton, 'Restore table'));
    await tester.pumpAndSettle();
    expect(commands.submitted, hasLength(1));
    expect(
      commands.submitted.single.whichCommand(),
      ApplyCommandRequest_Command.restore,
    );

    await tester.pumpWidget(const SizedBox.shrink());
    await sync.dispose();
  });
}

TableReadSync _sync(_Transport transport) =>
    TableReadSync(sessionId: 'table', transport: transport, tokens: _Tokens());

Future<void> _show(
  WidgetTester tester,
  TableReadSync sync,
  _CommandTransport commands, {
  String? inviteCode,
  VoidCallback? onShareInvite,
  Future<void> Function(ReportNameSubmission submission)? onReportTableName,
  BlockPlayerHandler? onBlockPlayer,
  ChipLedgerSource? chipLedgerSource,
  LobbyRailHand? Function(SessionView session)? railHandOf,
  VoidCallback? onLeftTable,
}) async {
  // Tall enough for the whole lobby and the choose-game sheet, so taps
  // land without scrolling the test viewport.
  tester.view.physicalSize = const Size(390, 1200);
  tester.view.devicePixelRatio = 1.0;
  addTearDown(tester.view.reset);
  tester.binding.handleAppLifecycleStateChanged(AppLifecycleState.resumed);
  await tester.pumpWidget(
    MaterialApp(
      debugShowCheckedModeBanner: false,
      theme: DekkiTheme.light(),
      home: LobbyScreen(
        sync: sync,
        commands: TableCommandSync(
          reads: sync,
          transport: commands,
          tokens: _Tokens(),
        ),
        inviteCode: inviteCode,
        onShareInvite: onShareInvite,
        onReportTableName: onReportTableName,
        onBlockPlayer: onBlockPlayer,
        chipLedgerSource: chipLedgerSource,
        railHandOf: railHandOf,
        onLeftTable: onLeftTable,
      ),
    ),
  );
  await tester.pumpAndSettle();
}

GameRules _euchreRules() {
  return GameRules(
    game: wire.Game.GAME_EUCHRE,
    rulesVersion: '1',
    euchre: EuchreRules(targetScore: 10, stickTheDealer: true),
  );
}

GameRules _heartsRules() {
  return GameRules(
    game: wire.Game.GAME_HEARTS,
    rulesVersion: '1',
    hearts: HeartsRules(targetScore: 100),
  );
}

GameRules _holdEmRules() {
  return GameRules(
    game: wire.Game.GAME_TEXAS_HOLD_EM,
    rulesVersion: '1',
    holdEm: HoldEmRules(
      smallBlind: Int64(10),
      bigBlind: Int64(20),
      startingStack: Int64(1000),
    ),
  );
}

List<MemberView> _members({
  int seated = 4,
  List<String> rail = const [],
  Set<String> away = const {},
  Set<String> blockedByViewer = const {},
}) {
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
        away: away.contains(ids[i]),
        blockedByViewer: blockedByViewer.contains(ids[i]),
      ),
    for (final id in rail)
      MemberView(
        memberId: id,
        displayName: id[0].toUpperCase() + id.substring(1),
        stack: Int64(760),
        away: away.contains(id),
        blockedByViewer: blockedByViewer.contains(id),
      ),
  ];
}

class _Tokens implements TableTokenProvider {
  @override
  Future<String?> token({required bool refresh}) async => 'token';
}

class _Transport implements TableReadTransport {
  var phase = wire.Phase.PHASE_BETWEEN_HANDS;
  var viewerId = 'priya';

  /// Projected leader (#570); the owner leads unless a test stages an
  /// acting leader.
  var leaderId = 'priya';
  var rules = _heartsRules();
  var members = _members();
  var computerSeats = <int>[];
  var snapshots = 0;
  var eventReads = 0;
  var waitingForHost = false;
  int? turnTimerSeconds;

  @override
  Future<SessionView> getSession(String sessionId, String? token) async {
    snapshots++;
    return SessionView(
      sessionId: sessionId,
      title: 'Friday cards',
      phase: phase,
      ownerMemberId: 'priya',
      viewerMemberId: viewerId,
      members: members,
      selectedRules: rules,
      defaultStack: Int64(1000),
      leaderMemberId: leaderId,
      turnTimerSeconds: turnTimerSeconds,
      computerSeats: computerSeats,
    );
  }

  @override
  Future<ReadEventsResponse> readEvents(
    ReadEventsRequest request,
    String? token,
  ) async {
    eventReads++;
    if (waitingForHost) throw TableReadFailure.hostUnavailable;
    return ReadEventsResponse();
  }

  @override
  Future<({Int64 cursor, Int64 version})> readHead(
    String sessionId,
    String? token,
  ) async => (cursor: Int64.ZERO, version: Int64.ZERO);
}

class _CommandTransport implements TableCommandTransport {
  final submitted = <ApplyCommandRequest>[];
  TableCommandFailure? failure;
  var applies = 0;

  @override
  Future<ApplyCommandResponse> applyCommand(
    List<int> payload,
    String? token,
  ) async {
    applies++;
    if (failure != null) throw failure!;
    submitted.add(ApplyCommandRequest.fromBuffer(payload));
    return ApplyCommandResponse(
      committedStateVersion: Int64(1),
      committedEventCursor: Int64(1),
    );
  }
}
