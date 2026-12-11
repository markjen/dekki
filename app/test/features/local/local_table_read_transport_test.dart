import 'dart:async';
import 'dart:convert';

import 'package:dekki/api/gen/dekki/card/v1/commands.pb.dart';
import 'package:dekki/api/gen/dekki/card/v1/common.pb.dart' as wire;
import 'package:dekki/api/gen/dekki/card/v1/history.pb.dart';
import 'package:dekki/api/local_tls_error.dart';
import 'package:dekki/api/table_command_sync.dart';
import 'package:dekki/api/table_read_sync.dart';
import 'package:dekki/features/local/local_table_read_transport.dart';
import 'package:dekki/features/local/pairing/secure_credential_store.dart';
import 'package:fixnum/fixnum.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';

const _fp = '0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef';
final _endpoint = Uri.parse('https://192.168.1.10:8443');

Map<String, Object?> _session({int version = 3, int cursor = 7}) => {
  'sessionId': 's-1',
  'title': 'Friday',
  'stateVersion': '$version',
  'eventCursor': '$cursor',
};

/// A local host serving one session.
class _Host {
  final calls = <String>[];
  final tokens = <String?>[];
  Future<http.Response> Function(http.Request request)? override;

  http.Client client() => MockClient((request) async {
    final method = request.url.pathSegments.last;
    calls.add(method);
    tokens.add(request.headers['Authorization']);
    expect(request.url.host, '192.168.1.10');
    expect(request.headers['Connect-Protocol-Version'], '1');
    if (override case final override?) return override(request);
    final body = jsonDecode(request.body) as Map<String, Object?>;
    return switch (method) {
      'GetSession' => http.Response(jsonEncode({'session': _session()}), 200),
      'ReadEvents' => http.Response(
        jsonEncode({
          'events': <Object?>[],
          'nextCursor': body['afterCursor'] ?? '0',
          'hasMore': false,
        }),
        200,
      ),
      _ => http.Response('not found', 404),
    };
  });
}

void main() {
  late _Host host;
  late LocalTableReadTransport transport;

  setUp(() {
    host = _Host();
    transport = LocalTableReadTransport(
      endpoint: _endpoint,
      client: host.client(),
      timeout: const Duration(milliseconds: 200),
    );
  });

  test('reads the session, events and head as the paired principal', () async {
    final session = await transport.getSession('s-1', 'local-jwt');
    expect(session.title, 'Friday');
    final head = await transport.readHead('s-1', 'local-jwt');
    expect(head.cursor, Int64(7));
    expect(head.version, Int64(3));
    final page = await transport.readEvents(
      ReadEventsRequest(sessionId: 's-1', afterCursor: Int64(7)),
      'local-jwt',
    );
    expect(page.hasMore, isFalse);
    expect(host.calls, ['GetSession', 'GetSession', 'ReadEvents']);
    expect(host.tokens.toSet(), {'Bearer local-jwt'});
  });

  Future<void> expectFailure(
    Future<http.Response> Function(http.Request) reply,
    TableReadFailure failure,
  ) async {
    host.override = reply;
    await expectLater(
      transport.getSession('s-1', 'local-jwt'),
      throwsA(failure),
    );
  }

  test('an unreachable host is hostUnavailable', () async {
    await expectFailure(
      (_) async => throw http.ClientException('Connection refused'),
      TableReadFailure.hostUnavailable,
    );
  });

  test('a host failing the TLS pin is hostUnavailable', () async {
    await expectFailure(
      (_) async => throw const LocalTlsRejected('fingerprint mismatch'),
      TableReadFailure.hostUnavailable,
    );
  });

  test('a host that does not answer in time is hostUnavailable', () async {
    await expectFailure(
      (_) => Completer<http.Response>().future,
      TableReadFailure.hostUnavailable,
    );
  });

  test('a refused credential is authExpired', () async {
    await expectFailure(
      (_) async => http.Response('{"code":"unauthenticated"}', 401),
      TableReadFailure.authExpired,
    );
  });

  test('other failures are unavailable', () async {
    await expectFailure(
      (_) async => http.Response('{"code":"internal"}', 500),
      TableReadFailure.unavailable,
    );
    await expectFailure(
      (_) async => http.Response('not json', 200),
      TableReadFailure.unavailable,
    );
    await expectFailure(
      (_) async => http.Response('[]', 200),
      TableReadFailure.unavailable,
    );
  });

  test('commands apply over the paired host', () async {
    host.override = (request) async {
      expect(request.url.pathSegments.last, 'ApplyCommand');
      final body = jsonDecode(request.body) as Map<String, Object?>;
      expect(body['sessionId'], 's-1');
      expect(body['requestId'], 'req-1');
      return http.Response(
        jsonEncode({'committedStateVersion': '4', 'committedEventCursor': '8'}),
        200,
      );
    };
    final payload = ApplyCommandRequest(
      sessionId: 's-1',
      requestId: 'req-1',
      setReady: SetReady(ready: true),
    ).writeToBuffer();
    final receipt = await transport.applyCommand(payload, 'local-jwt');
    expect(receipt.committedStateVersion, Int64(4));
    expect(host.tokens.single, 'Bearer ${'local-jwt'}');
  });

  test('command failures mirror the online transport', () async {
    final payload = ApplyCommandRequest(
      sessionId: 's-1',
      requestId: 'req-1',
      startHand: wire.Empty(),
    ).writeToBuffer();
    Future<void> expectCommandFailure(
      Future<http.Response> Function(http.Request) reply,
      TableCommandFailure failure,
    ) async {
      host.override = reply;
      await expectLater(
        transport.applyCommand(payload, 'local-jwt'),
        throwsA(failure),
      );
    }

    // Unreachable: outcome unknown, payload stays pending for retry.
    await expectCommandFailure(
      (_) async => throw http.ClientException('Connection refused'),
      TableCommandFailure.responseLost,
    );
    await expectCommandFailure(
      (_) async => http.Response('{"code":"unauthenticated"}', 401),
      TableCommandFailure.authExpired,
    );
    await expectCommandFailure(
      (_) async => http.Response('{"code":"aborted"}', 409),
      TableCommandFailure.aborted,
    );
    await expectCommandFailure(
      (_) async => http.Response('{"code":"failed_precondition"}', 400),
      TableCommandFailure.rejected,
    );
    await expectCommandFailure(
      (_) async => http.Response('{"code":"internal"}', 500),
      TableCommandFailure.responseLost,
    );
    await expectCommandFailure(
      (_) async => http.Response('[]', 200),
      TableCommandFailure.responseLost,
    );
  });

  test('tokens come from the pairing store, null when unpaired', () async {
    final memory = _MemoryStore();
    final store = LocalCredentialStore(store: memory);
    final tokens = LocalTableTokens(fingerprint: _fp, store: store);
    expect(await tokens.token(refresh: false), isNull);
    await store.save(
      fingerprint: _fp,
      subject: 'lp-1',
      credential: 'local-jwt',
    );
    expect(await tokens.token(refresh: true), 'local-jwt');
  });

  test('TableReadSync shows Waiting for host when the host drops', () async {
    final memory = _MemoryStore();
    final store = LocalCredentialStore(store: memory);
    await store.save(
      fingerprint: _fp,
      subject: 'lp-1',
      credential: 'local-jwt',
    );
    final sync = TableReadSync(
      sessionId: 's-1',
      transport: transport,
      tokens: LocalTableTokens(fingerprint: _fp, store: store),
    );
    addTearDown(sync.dispose);
    await sync.show(TablePollMode.lobby);
    expect(sync.current.connection, TableConnection.connected);
    expect(sync.current.session?.title, 'Friday');

    host.override = (_) async =>
        throw http.ClientException('Connection refused');
    await sync.show(TablePollMode.playing);
    expect(sync.current.connection, TableConnection.waitingForHost);
    // The table stays visible, frozen, while the host is away.
    expect(sync.current.session?.title, 'Friday');
    expect(sync.current.canAct, isFalse);
  });
}

final class _MemoryStore implements SecureValueStore {
  final values = <String, String>{};

  @override
  Future<String?> read(String key) async => values[key];

  @override
  Future<void> write(String key, String value) async {
    values[key] = value;
  }

  @override
  Future<void> delete(String key) async {
    values.remove(key);
  }
}
