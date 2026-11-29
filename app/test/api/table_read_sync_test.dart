import 'dart:async';

import 'package:dekki/api/gen/dekki/card/v1/history.pb.dart';
import 'package:dekki/api/gen/dekki/card/v1/table.pb.dart';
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

final class _Transport implements TableReadTransport {
  final cursors = <Int64>[];
  var snapshot = _view(4);
  var heads = 0;
  var expire = false;
  ReadEventsResponse response = ReadEventsResponse();
  Completer<ReadEventsResponse>? outstanding;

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

  setUp(() {
    transport = _Transport();
    tokens = _Tokens();
    sync = TableReadSync(
      sessionId: 'table',
      transport: transport,
      tokens: tokens,
    );
    addTearDown(sync.dispose);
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
}
