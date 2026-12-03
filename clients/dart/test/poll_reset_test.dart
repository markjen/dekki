import 'package:dekki/dekki.dart';
import 'package:fixnum/fixnum.dart';
import 'package:test/test.dart';

class _ResetClient extends DekkiClient {
  _ResetClient() : super(baseUrl: Uri.parse('http://localhost'));

  final reads = <Int64>[];

  @override
  Future<ReadEventsResponse> readEvents(
    String sessionId, {
    Int64? afterCursor,
    int limit = 100,
  }) async {
    final cursor = afterCursor ?? Int64.ZERO;
    reads.add(cursor);
    if (cursor == Int64(10)) {
      return ReadEventsResponse(
        nextCursor: Int64(20),
        resetSnapshot: SessionView(eventCursor: Int64(20)),
      );
    }
    expect(cursor, Int64(20));
    return ReadEventsResponse(
      events: [EventView(cursor: Int64(21))],
      nextCursor: Int64(21),
    );
  }
}

void main() {
  test('pollEvents applies the reset before delivering later events', () async {
    final client = _ResetClient();
    addTearDown(client.close);
    final delivered = <Int64>[];
    final lastCursor = await client.pollEvents(
      'session',
      afterCursor: Int64(10),
      pollInterval: Duration.zero,
      onReset: (snapshot) async {
        await Future<void>.delayed(const Duration(milliseconds: 10));
        delivered.add(snapshot.eventCursor);
      },
      onEvent: (event) {
        expect(delivered, [Int64(20)]);
        delivered.add(event.cursor);
        return false;
      },
    );
    expect(client.reads, [Int64(10), Int64(20)]);
    expect(delivered, [Int64(20), Int64(21)]);
    expect(lastCursor, Int64(21));
  });

  test('pollEvents rejects a reset without a reset callback', () async {
    final client = _ResetClient();
    addTearDown(client.close);
    await expectLater(
      client.pollEvents(
        'session',
        afterCursor: Int64(10),
        pollInterval: Duration.zero,
        onEvent: (_) => fail('An event was delivered after an unapplied reset'),
      ),
      throwsA(isA<StateError>()),
    );
    expect(client.reads, [Int64(10)]);
  });
}
