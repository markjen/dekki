import 'package:dekki/dekki.dart';
import 'package:fixnum/fixnum.dart';
import 'package:test/test.dart';

class _PagedClient extends DekkiClient {
  _PagedClient() : super(baseUrl: Uri.parse('http://localhost'));

  @override
  Future<ReadEventsResponse> readEvents(
    String sessionId, {
    Int64? afterCursor,
    int limit = 100,
  }) async {
    final events = [21, 22, 23]
        .map(Int64.new)
        .where((cursor) => cursor > (afterCursor ?? Int64.ZERO))
        .map((cursor) => EventView(cursor: cursor));
    return ReadEventsResponse(events: events, nextCursor: Int64(23));
  }
}

class _SlowPageClient extends DekkiClient {
  _SlowPageClient() : super(baseUrl: Uri.parse('http://localhost'));

  int reads = 0;

  @override
  Future<ReadEventsResponse> readEvents(
    String sessionId, {
    Int64? afterCursor,
    int limit = 100,
  }) async {
    expect(++reads, 1, reason: 'The timeout should prevent another read');
    await Future<void>.delayed(const Duration(milliseconds: 120));
    return ReadEventsResponse(
      events: [EventView(cursor: Int64(21))],
      nextCursor: Int64(21),
      hasMore: true,
    );
  }
}

void main() {
  test('pollEvents resumes with the next undelivered event', () async {
    final client = _PagedClient();
    addTearDown(client.close);
    final seen = <Int64>[];
    final stoppedAt = await client.pollEvents(
      'session',
      afterCursor: Int64(20),
      onEvent: (event) {
        seen.add(event.cursor);
        return false;
      },
    );
    expect(stoppedAt, Int64(21));

    final finishedAt = await client.pollEvents(
      'session',
      afterCursor: stoppedAt,
      onEvent: (event) {
        seen.add(event.cursor);
        return event.cursor < Int64(23);
      },
    );
    expect(seen, [Int64(21), Int64(22), Int64(23)]);
    expect(finishedAt, Int64(23));
  });

  test('an expired poll timeout returns the starting cursor', () async {
    final client = _SlowPageClient();
    addTearDown(client.close);
    final cursor = await client.pollEvents(
      'session',
      afterCursor: Int64(20),
      timeout: Duration.zero,
      onEvent: (_) => fail('Unexpected event after the timeout'),
    );
    expect(client.reads, 0);
    expect(cursor, Int64(20));
  });

  test(
    'pollEvents delivers an in-flight page and stops before reading more',
    () async {
      final client = _SlowPageClient();
      addTearDown(client.close);
      final seen = <Int64>[];
      final cursor = await client.pollEvents(
        'session',
        afterCursor: Int64(20),
        timeout: const Duration(milliseconds: 100),
        onEvent: (event) {
          seen.add(event.cursor);
          return true;
        },
      );
      expect(client.reads, 1);
      expect(seen, [Int64(21)]);
      expect(cursor, Int64(21));
    },
  );
}
