import 'dart:async';
import 'dart:convert';

import 'package:dekki/features/join/invite_resolution.dart';
import 'package:dekki/features/local/nearby_host.dart';
import 'package:dekki/features/local/pairing/secure_credential_store.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';

const _fp = '0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef';
const _info = LocalHostInfo(
  port: 8443,
  fingerprint: _fp,
  localCode: 'ABCD-EFGH',
);

class _Runner implements LocalHostRunner {
  _Runner({this.error});
  final Object? error;

  /// When set, the start never answers (a hung platform channel).
  Completer<LocalHostInfo>? pending;
  int starts = 0;

  @override
  Future<LocalHostInfo> ensureStarted() async {
    starts++;
    if (pending case final pending?) return pending.future;
    if (error case final error?) throw error;
    return _info;
  }
}

/// An embedded host on loopback: pairs `ABCD-EFGH`, then creates.
class _Host {
  final paths = <String>[];
  final creates = <Map<String, Object?>>[];
  final tokens = <String?>[];
  int createStatus = 200;

  http.Client client() => MockClient((request) async {
    expect(request.url.host, '127.0.0.1');
    expect(request.url.port, 8443);
    paths.add(request.url.path);
    if (request.url.path == '/local/v1/pair') {
      final body = jsonDecode(request.body) as Map<String, Object?>;
      expect(body['code'], 'ABCD-EFGH');
      return http.Response(
        jsonEncode({
          'subject': 'lp-0123456789abcdef0123456789abcdef',
          'credential': 'local-jwt',
          'expires_in_s': 2592000,
        }),
        200,
      );
    }
    if (request.url.path.endsWith('/CreateSession')) {
      tokens.add(request.headers['Authorization']);
      creates.add(jsonDecode(request.body) as Map<String, Object?>);
      if (createStatus != 200) {
        return http.Response(
          jsonEncode({'code': 'unavailable', 'message': 'down'}),
          createStatus,
        );
      }
      return http.Response(
        jsonEncode({
          'session': {'sessionId': 'local-1', 'title': 'Friday'},
          'joinCode': 'K7QX-4MND',
        }),
        200,
      );
    }
    return http.Response('not found', 404);
  });
}

void main() {
  late _Host host;
  late _MemoryStore memory;

  setUp(() {
    host = _Host();
    memory = _MemoryStore();
  });

  NearbyTableCreator creator(
    _Runner runner, {
    Duration startTimeout = const Duration(seconds: 20),
  }) => NearbyTableCreator(
    runner: runner,
    startTimeout: startTimeout,
    clientFactory: ({required endpoint, required fingerprint}) {
      expect(fingerprint, _fp);
      return host.client();
    },
    credentialStore: LocalCredentialStore(store: memory),
  );

  test('pairs with its own host once, then creates as the paired '
      'principal', () async {
    final runner = _Runner();
    final nearby = creator(runner);
    final created = await nearby.createTable(
      title: 'Friday',
      mode: TableMode.nearby,
      displayName: 'Ada',
      requestId: 'req-1',
    );
    expect(created.joinCode, 'K7QX-4MND');
    expect(created.sessionId, 'local-1');
    expect(created.mode, TableMode.nearby);
    expect(nearby.host, same(_info));
    expect(host.creates.single['requestId'], 'req-1');
    expect(host.creates.single['displayName'], 'Ada');
    expect(host.tokens.single, 'Bearer local-jwt');

    // A second table reuses the stored credential: no second pairing.
    await nearby.createTable(
      title: 'Saturday',
      mode: TableMode.nearby,
      displayName: '',
    );
    expect(host.paths.where((path) => path == '/local/v1/pair'), hasLength(1));
    expect(host.creates.last['displayName'], 'Guest');
    expect(runner.starts, 2);
  });

  test('a host that does not start reports unavailable', () async {
    final nearby = creator(_Runner(error: StateError('ffi')));
    await expectLater(
      nearby.createTable(
        title: 'Friday',
        mode: TableMode.nearby,
        displayName: 'Ada',
      ),
      throwsA(
        isA<InviteException>().having(
          (error) => error.failure,
          'failure',
          InviteFailure.unavailable,
        ),
      ),
    );
    expect(host.paths, isEmpty);
    expect(nearby.host, isNull);
  });

  test('a host start that never answers times out as unavailable '
      'instead of creating forever', () async {
    final runner = _Runner()..pending = Completer<LocalHostInfo>();
    final nearby = creator(
      runner,
      startTimeout: const Duration(milliseconds: 10),
    );
    await expectLater(
      nearby.createTable(
        title: 'Friday',
        mode: TableMode.nearby,
        displayName: 'Ada',
      ),
      throwsA(
        isA<InviteException>().having(
          (error) => error.failure,
          'failure',
          InviteFailure.unavailable,
        ),
      ),
    );
    expect(host.paths, isEmpty);
    expect(nearby.host, isNull);
  });

  test('a failed create reports unavailable and keeps no host', () async {
    host.createStatus = 503;
    final nearby = creator(_Runner());
    await expectLater(
      nearby.createTable(
        title: 'Friday',
        mode: TableMode.nearby,
        displayName: 'Ada',
      ),
      throwsA(isA<InviteException>()),
    );
    expect(nearby.host, isNull);
  });

  test('a failed create after a success reports no stale host', () async {
    final nearby = creator(_Runner());
    await nearby.createTable(
      title: 'Friday',
      mode: TableMode.nearby,
      displayName: 'Ada',
    );
    expect(nearby.host, same(_info));
    host.createStatus = 503;
    await expectLater(
      nearby.createTable(
        title: 'Saturday',
        mode: TableMode.nearby,
        displayName: 'Ada',
      ),
      throwsA(isA<InviteException>()),
    );
    expect(nearby.host, isNull);
  });

  test('online mode is refused', () async {
    await expectLater(
      creator(_Runner()).createTable(
        title: 'Friday',
        mode: TableMode.online,
        displayName: 'Ada',
      ),
      throwsA(isA<InviteException>()),
    );
    expect(host.paths, isEmpty);
  });

  test('the QR payload carries the LAN address, port, key and code', () {
    expect(
      _info.qrFor('192.168.1.10').encode(),
      'dekki://pair?v=1&host=192.168.1.10%3A8443&fp=$_fp&code=ABCD-EFGH',
    );
    expect(_info.qrFor('fe80::1').host, '[fe80::1]:8443');
    expect(_info.loopback, Uri.parse('https://127.0.0.1:8443'));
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
