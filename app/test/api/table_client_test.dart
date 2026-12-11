import 'dart:convert';

import 'package:dekki/api/gen/dekki/card/v1/commands.pb.dart';
import 'package:dekki/api/gen/dekki/card/v1/common.pb.dart' as wire;
import 'package:dekki/api/gen/dekki/card/v1/history.pb.dart';
import 'package:dekki/api/table_command_sync.dart';
import 'package:dekki/api/table_read_sync.dart';
import 'package:dekki/api/transport/table_client.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';

void main() {
  ConnectTableTransport transportWith(
    Future<http.Response> Function(http.Request request) handler,
  ) {
    return ConnectTableTransport(
      apiBaseUrl: Uri.parse('https://api.example.test'),
      client: MockClient(handler),
    );
  }

  http.Response error(int status, String code) => http.Response(
    jsonEncode({'code': code, 'message': 'nope'}),
    status,
    headers: {'content-type': 'application/json'},
  );

  test('getSession parses the session and sends the bearer token', () async {
    late http.Request seen;
    final transport = transportWith((request) async {
      seen = request;
      return http.Response(
        jsonEncode({
          'session': {'sessionId': 's-1', 'title': 'Friday cards'},
        }),
        200,
      );
    });

    final session = await transport.getSession('s-1', 'token-1');

    expect(session.title, 'Friday cards');
    expect(seen.url.path, '/dekki.card.v1.CardTableService/GetSession');
    expect(seen.headers['Authorization'], 'Bearer token-1');
    expect(seen.headers['Connect-Protocol-Version'], '1');
  });

  test('read failures map unauthenticated to authExpired, else '
      'unavailable', () async {
    final expired = transportWith((_) async => error(401, 'unauthenticated'));
    await expectLater(
      expired.getSession('s-1', 'stale'),
      throwsA(TableReadFailure.authExpired),
    );

    final down = transportWith((_) async => error(503, 'unavailable'));
    await expectLater(
      down.getSession('s-1', 'token'),
      throwsA(TableReadFailure.unavailable),
    );

    final offline = transportWith(
      (_) async => throw http.ClientException('offline'),
    );
    await expectLater(
      offline.readEvents(ReadEventsRequest(sessionId: 's-1'), 'token'),
      throwsA(TableReadFailure.unavailable),
    );
  });

  test('applyCommand preserves the request id and maps failures', () async {
    late Map<String, Object?> body;
    final ok = transportWith((request) async {
      body = jsonDecode(request.body) as Map<String, Object?>;
      return http.Response(jsonEncode({'committedStateVersion': '7'}), 200);
    });
    final payload = ApplyCommandRequest(
      sessionId: 's-1',
      requestId: 'req-123',
      startHand: wire.Empty(),
    ).writeToBuffer();

    final receipt = await ok.applyCommand(payload, 'token');

    expect(receipt.committedStateVersion.toInt(), 7);
    expect(body['requestId'], 'req-123');
    expect(body['sessionId'], 's-1');

    final cases = <(int, String, TableCommandFailure)>[
      (401, 'unauthenticated', TableCommandFailure.authExpired),
      (409, 'aborted', TableCommandFailure.aborted),
      (400, 'failed_precondition', TableCommandFailure.rejected),
      (403, 'permission_denied', TableCommandFailure.rejected),
      (500, 'internal', TableCommandFailure.responseLost),
    ];
    for (final (status, code, failure) in cases) {
      final transport = transportWith((_) async => error(status, code));
      await expectLater(
        transport.applyCommand(payload, 'token'),
        throwsA(failure),
        reason: code,
      );
    }

    final offline = transportWith(
      (_) async => throw http.ClientException('offline'),
    );
    await expectLater(
      offline.applyCommand(payload, 'token'),
      throwsA(TableCommandFailure.responseLost),
    );
  });

  test('listMySessions reads the caller sessions', () async {
    final transport = transportWith((request) async {
      expect(request.url.path, endsWith('/ListMySessions'));
      return http.Response(
        jsonEncode({
          'sessions': [
            {
              'sessionId': 's-1',
              'title': 'Friday cards',
              'phase': 'PHASE_PLAYING',
            },
          ],
        }),
        200,
      );
    });

    final response = await transport.listMySessions(
      ListMySessionsRequest(pageSize: 50),
      'token',
    );

    expect(response.sessions.single.sessionId, 's-1');
    expect(response.sessions.single.phase, wire.Phase.PHASE_PLAYING);
  });
}
