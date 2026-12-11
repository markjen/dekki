import 'dart:async';

import 'package:dekki/api/gen/dekki/card/v1/commands.pb.dart';
import 'package:dekki/api/gen/dekki/card/v1/common.pb.dart';
import 'package:dekki/api/gen/dekki/card/v1/history.pb.dart';
import 'package:dekki/api/gen/dekki/card/v1/table.pb.dart';
import 'package:dekki/api/table_command_sync.dart';
import 'package:dekki/api/table_read_sync.dart';
import 'package:fixnum/fixnum.dart';
import 'package:flutter_test/flutter_test.dart';

final class _Tokens implements TableTokenProvider {
  var refreshed = false;
  var renewals = 0;

  @override
  Future<String> token({required bool refresh}) async {
    if (refresh) {
      refreshed = true;
      renewals++;
    }
    return refreshed ? 'renewed' : 'initial';
  }
}

SessionView _view(int cursor, {int? version}) => SessionView(
  sessionId: 'table',
  eventCursor: Int64(cursor),
  stateVersion: Int64(version ?? cursor),
);

final class _Transport implements TableReadTransport, TableCommandTransport {
  final cursors = <Int64>[];
  final commands = <List<int>>[];
  var snapshot = _view(4);
  var heads = 0;
  var expire = false;
  TableCommandFailure? commandFailure;
  ReadEventsResponse response = ReadEventsResponse();
  Completer<ReadEventsResponse>? outstanding;

  @override
  Future<ApplyCommandResponse> applyCommand(
    List<int> payload,
    String? token,
  ) async {
    commands.add(List.of(payload));
    final failure = commandFailure;
    if (failure != null) {
      commandFailure = null;
      throw failure;
    }
    return ApplyCommandResponse(session: snapshot);
  }

  @override
  Future<SessionView> getSession(String sessionId, String? token) async =>
      snapshot;

  @override
  Future<ReadEventsResponse> readEvents(
    ReadEventsRequest request,
    String? token,
  ) async {
    cursors.add(request.afterCursor);
    if (expire && token == 'initial') throw TableReadFailure.authExpired;
    final pending = outstanding;
    return pending == null ? response : pending.future;
  }

  @override
  Future<({Int64 cursor, Int64 version})> readHead(
    String sessionId,
    String? token,
  ) async {
    heads++;
    return (cursor: snapshot.eventCursor, version: snapshot.stateVersion);
  }
}

void main() {
  late _Transport transport;
  late _Tokens tokens;
  late TableReadSync sync;
  late TableCommandSync commands;

  setUp(() {
    transport = _Transport();
    tokens = _Tokens();
    sync = TableReadSync(
      sessionId: 'table',
      transport: transport,
      tokens: tokens,
    );
    commands = TableCommandSync(
      reads: sync,
      transport: transport,
      tokens: tokens,
    );
    addTearDown(sync.dispose);
  });

  test(
    'retries a lost response without changing the serialized request',
    () async {
      await sync.show(TablePollMode.playing);
      transport.commandFailure = TableCommandFailure.responseLost;
      final draft = ApplyCommandRequest(startHand: Empty());
      final deferred = await commands.submit(draft);
      expect(deferred.outcome, TableCommandOutcome.retryable);
      expect(commands.hasPending, isTrue);
      expect(() => commands.submit(draft), throwsStateError);

      draft.clearStartHand();
      transport.snapshot = _view(6);
      await sync.refetchSnapshot();
      final recovered = await commands.retryPending();
      expect(recovered.outcome, TableCommandOutcome.committed);
      expect(commands.hasPending, isFalse);
      expect(transport.commands, hasLength(2));
      expect(transport.commands.first, transport.commands.last);
      final request = ApplyCommandRequest.fromBuffer(transport.commands.last);
      expect(request.requestId, isNotEmpty);
      expect(request.expectedStateVersion, Int64(4));
      expect(request.hasStartHand(), isTrue);
    },
  );

  test(
    'a conflict preserves the intent and refreshes before a new command',
    () async {
      await sync.show(TablePollMode.playing);
      transport.snapshot = _view(9);
      transport.commandFailure = TableCommandFailure.aborted;
      final result = await commands.submit(
        ApplyCommandRequest(startHand: Empty()),
      );
      expect(result.outcome, TableCommandOutcome.conflict);
      expect(result.message, 'The table changed');
      expect(result.draft?.hasStartHand(), isTrue);
      expect(commands.hasPending, isFalse);
      expect(sync.current.cursor, Int64(9));
      expect(() => commands.retryPending(), throwsStateError);

      await commands.submit(result.draft!);
      final first = ApplyCommandRequest.fromBuffer(transport.commands.first);
      final next = ApplyCommandRequest.fromBuffer(transport.commands.last);
      expect(next.requestId, isNot(first.requestId));
      expect(next.expectedStateVersion, Int64(9));
    },
  );

  test('renews a command token without changing the payload', () async {
    await sync.show(TablePollMode.playing);
    transport.commandFailure = TableCommandFailure.authExpired;
    final result = await commands.submit(
      ApplyCommandRequest(startHand: Empty()),
    );
    expect(result.outcome, TableCommandOutcome.committed);
    expect(tokens.renewals, 1);
    expect(transport.commands, hasLength(2));
    expect(transport.commands.first, transport.commands.last);
  });

  test('starts from the snapshot cursor and accepts each event once', () async {
    transport.response = ReadEventsResponse(
      events: [
        EventView(cursor: Int64(4)),
        EventView(cursor: Int64(5)),
        EventView(cursor: Int64(5)),
      ],
      headView: _view(5),
    );
    await sync.show(TablePollMode.playing);
    expect(transport.cursors, [Int64(4)]);
    expect(sync.current.events.map((event) => event.cursor), [Int64(5)]);
    expect(sync.current.session?.eventCursor, Int64(5));
    expect(sync.current.canAct, isTrue);

    transport.snapshot = _view(5);
    transport.response = ReadEventsResponse(
      events: [EventView(cursor: Int64(5))],
    );
    await sync.refresh();
    expect(sync.current.events, isEmpty);
    expect(transport.heads, 1);
  });

  test('replaces the view when the server resets an expired cursor', () async {
    transport.response = ReadEventsResponse(resetSnapshot: _view(20));
    await sync.show(TablePollMode.lobby);
    expect(transport.cursors, [Int64(4)]);
    expect(sync.current.cursor, Int64(20));
    expect(sync.current.session?.eventCursor, Int64(20));
    expect(sync.current.events, isEmpty);
  });

  test('renews auth once and retries the same read cursor', () async {
    transport.expire = true;
    await sync.show(TablePollMode.waitingForOpponents);
    expect(tokens.renewals, 1);
    expect(transport.cursors, [Int64(4), Int64(4)]);
    expect(sync.current.connection, TableConnection.connected);
  });

  test('hiding discards an in-flight result and prevents new reads', () async {
    final outstanding = transport.outstanding = Completer<ReadEventsResponse>();
    final reading = sync.show(TablePollMode.lobby);
    while (transport.cursors.isEmpty) {
      await Future<void>.delayed(Duration.zero);
    }
    sync.hide();
    outstanding.complete(ReadEventsResponse(resetSnapshot: _view(30)));
    await reading;
    await sync.refresh();
    expect(transport.cursors, [Int64(4)]);
    expect(sync.current.cursor, Int64(4));
  });

  test('show waits for a new read after discarding a previous read', () async {
    final outstanding = transport.outstanding = Completer<ReadEventsResponse>();
    final first = sync.show(TablePollMode.playing);
    while (transport.cursors.isEmpty) {
      await Future<void>.delayed(Duration.zero);
    }

    sync.hide();
    transport.outstanding = null;
    transport.response = ReadEventsResponse(resetSnapshot: _view(8));
    final reopened = sync.show(TablePollMode.playing);
    outstanding.complete(ReadEventsResponse(resetSnapshot: _view(30)));
    await first;
    await reopened;

    expect(transport.cursors, [Int64(4), Int64(4)]);
    expect(sync.current.cursor, Int64(8));
    expect(sync.current.canAct, isTrue);
  });

  test('hiding invalidates the view for command submission', () async {
    await sync.show(TablePollMode.playing);
    expect(sync.current.canAct, isTrue);

    sync.hide();
    expect(sync.current.canAct, isFalse);
    expect(
      () => commands.submit(ApplyCommandRequest(startHand: Empty())),
      throwsStateError,
    );
    expect(transport.commands, isEmpty);
  });

  test('mode-scoped hide leaves a successor mode polling (#116)', () async {
    // The live page swaps lobby/table screens on a phase change: the
    // successor shows its mode before the predecessor disposes and
    // hides its own. That stale hide must not kill the successor.
    await sync.show(TablePollMode.lobby);
    await sync.show(TablePollMode.playing);
    sync.hide(TablePollMode.lobby);
    expect(sync.current.connection, TableConnection.connected);
    expect(sync.current.canAct, isTrue);

    // Hiding the active mode still stops polling and stales the view.
    sync.hide(TablePollMode.playing);
    expect(sync.current.canAct, isFalse);
  });

  test('publishes the turn deadline when the snapshot carries one', () async {
    // #231: the optional deadline survives the snapshot copy/freeze so the
    // table screen can render the turn timer from the synced view.
    transport.snapshot = SessionView(
      sessionId: 'table',
      eventCursor: Int64(4),
      stateVersion: Int64(4),
      activeHand: HandView(turnDeadlineUnixMs: Int64(1800000000000)),
    );
    await sync.show(TablePollMode.playing);
    final hand = sync.current.session?.activeHand;
    expect(hand?.hasTurnDeadlineUnixMs(), isTrue);
    expect(hand?.turnDeadlineUnixMs, Int64(1800000000000));
  });

  test('publishes no turn deadline when the snapshot omits one', () async {
    transport.snapshot = SessionView(
      sessionId: 'table',
      eventCursor: Int64(4),
      stateVersion: Int64(4),
      activeHand: HandView(),
    );
    await sync.show(TablePollMode.playing);
    final hand = sync.current.session?.activeHand;
    expect(hand, isNotNull);
    expect(hand?.hasTurnDeadlineUnixMs(), isFalse);
  });
}
