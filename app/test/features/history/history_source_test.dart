import 'package:dekki/api/gen/dekki/card/v1/history.pb.dart';
import 'package:dekki/api/gen/dekki/card/v1/service.pb.dart';
import 'package:dekki/features/history/history_source.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:protobuf/protobuf.dart' as $pb;

void main() {
  group('FakeHistorySource', () {
    test('pages sessions with opaque tokens', () async {
      final source = FakeHistorySource();
      final first = await source.listMySessions(pageSize: 2);
      expect(first.sessions.map((s) => s.sessionId), [
        'friday-cards',
        'sunday-hearts',
      ]);
      expect(first.nextPageToken, isNotEmpty);

      final second = await source.listMySessions(
        pageToken: first.nextPageToken,
        pageSize: 2,
      );
      expect(second.sessions.map((s) => s.sessionId), ['family-big-two']);
      expect(second.nextPageToken, isEmpty);
    });

    test('lists hands newest first and pages them', () async {
      final source = FakeHistorySource();
      final first = await source.listHands(
        sessionId: 'friday-cards',
        pageSize: 2,
      );
      expect(first.hands.map((h) => h.handNumber.toInt()), [12, 11]);
      expect(first.nextPageToken, isNotEmpty);
      final second = await source.listHands(
        sessionId: 'friday-cards',
        pageToken: first.nextPageToken,
        pageSize: 2,
      );
      expect(second.hands.map((h) => h.handNumber.toInt()), [10]);
    });

    test('replays a hand with its events', () async {
      final source = FakeHistorySource();
      final response = await source.getHand(
        sessionId: 'friday-cards',
        handId: 'hand-12',
      );
      expect(response.hand.handNumber.toInt(), 12);
      expect(response.events, hasLength(16));
      expect(response.events.first.whichEvent(), EventView_Event.handStarted);
      expect(response.events.last.whichEvent(), EventView_Event.handCompleted);
    });

    test('lists chip entries newest first with balances', () async {
      final source = FakeHistorySource();
      final response = await source.listChipEntries(sessionId: 'friday-cards');
      expect(response.entries.map((e) => e.delta.toInt()), [
        510,
        -140,
        -220,
        240,
      ]);
      expect(response.entries.first.balanceAfter.toInt(), 1150);
    });

    test('empty source returns empty pages', () async {
      final source = FakeHistorySource.empty();
      expect((await source.listMySessions()).sessions, isEmpty);
      expect(
        (await source.listHands(sessionId: 'friday-cards')).hands,
        isEmpty,
      );
      expect(
        (await source.listChipEntries(sessionId: 'friday-cards')).entries,
        isEmpty,
      );
    });

    test('failing source throws the injected error', () async {
      final failure = StateError('boom');
      final source = FakeHistorySource(failWith: failure);
      await expectLater(source.listMySessions(), throwsA(same(failure)));
      await expectLater(
        source.listHands(sessionId: 'friday-cards'),
        throwsA(same(failure)),
      );
    });
  });

  group('UnavailableHistorySource', () {
    test('explains that history is not available yet', () async {
      const source = UnavailableHistorySource();
      await expectLater(
        source.listMySessions(),
        throwsA(
          isA<HistoryUnavailable>().having(
            (e) => e.message,
            'message',
            'Table history is unavailable in this version of Dekki.',
          ),
        ),
      );
      await expectLater(
        source.listHands(sessionId: 'friday-cards'),
        throwsA(isA<HistoryUnavailable>()),
      );
    });
  });

  group('GrpcHistorySource', () {
    test('calls the four RPCs with the right service and method', () async {
      final client = _StubRpcClient({
        'ListMySessions': ListMySessionsResponse(
          sessions: [SessionSummary(sessionId: 's1', title: 'Table 1')],
        ),
        'ListHands': ListHandsResponse(),
        'GetHand': GetHandResponse(),
        'ListChipEntries': ListChipEntriesResponse(),
      });
      final source = GrpcHistorySource(CardTableServiceApi(client));

      final sessions = await source.listMySessions(pageSize: 10);
      expect(sessions.sessions, hasLength(1));
      expect(client.calls.single, (
        service: 'CardTableService',
        method: 'ListMySessions',
      ));
      final request = client.requests.single as ListMySessionsRequest;
      expect(request.pageSize, 10);

      await source.listHands(sessionId: 's1', pageSize: 5);
      expect(client.calls.last.method, 'ListHands');
      expect((client.requests.last as ListHandsRequest).sessionId, 's1');

      await source.getHand(sessionId: 's1', handId: 'h1');
      expect(client.calls.last.method, 'GetHand');
      final handRequest = client.requests.last as GetHandRequest;
      expect(handRequest.handId, 'h1');

      await source.listChipEntries(sessionId: 's1');
      expect(client.calls.last.method, 'ListChipEntries');
    });
  });
}

/// A [$pb.RpcClient] that returns canned responses and records calls.
final class _StubRpcClient implements $pb.RpcClient {
  _StubRpcClient(this._responses);

  final Map<String, $pb.GeneratedMessage> _responses;
  final calls = <({String service, String method})>[];
  final requests = <Object>[];

  @override
  Future<T> invoke<T extends $pb.GeneratedMessage>(
    $pb.ClientContext? ctx,
    String serviceName,
    String methodName,
    $pb.GeneratedMessage request,
    T emptyResponse,
  ) async {
    calls.add((service: serviceName, method: methodName));
    requests.add(request);
    final response = _responses[methodName];
    if (response == null) {
      throw StateError('No stub response for $methodName');
    }
    emptyResponse.mergeFromMessage(response);
    return emptyResponse;
  }
}
