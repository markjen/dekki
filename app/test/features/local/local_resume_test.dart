import 'dart:async';
import 'dart:convert';

import 'package:dekki/api/gen/dekki/card/v1/common.pb.dart' as wire;
import 'package:dekki/api/gen/dekki/card/v1/history.pb.dart';
import 'package:dekki/api/gen/dekki/card/v1/table.pb.dart';
import 'package:dekki/features/home/home_shell.dart';
import 'package:dekki/features/home/recent_tables.dart';
import 'package:dekki/features/join/invite_resolution.dart';
import 'package:dekki/features/lobby/lobby_screen.dart';
import 'package:dekki/features/local/local_resume.dart';
import 'package:dekki/features/local/nearby_host.dart';
import 'package:dekki/features/local/pairing/secure_credential_store.dart';
import 'package:fixnum/fixnum.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:material_ui/material_ui.dart';

import '../../core/test_helpers.dart';

const _fp = '0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef';
const _info = LocalHostInfo(
  port: 8443,
  fingerprint: _fp,
  localCode: 'ABCD-EFGH',
);

/// The embedded-host runner contract: the host starts at most once
/// per app run, however often [ensureStarted] is called; a failed
/// start may be retried.
class _Runner implements LocalHostRunner {
  Object? error;
  int starts = 0;
  bool _started = false;

  /// When set, the start never completes until the test does.
  Completer<LocalHostInfo>? pending;

  @override
  Future<LocalHostInfo> ensureStarted() async {
    if (pending case final pending?) return pending.future;
    if (!_started) {
      if (error case final error?) throw error;
      starts++;
      _started = true;
    }
    return _info;
  }
}

SessionView _session({bool owner = true}) => SessionView(
  sessionId: 'local-1',
  title: 'Friday cards',
  stateVersion: Int64(3),
  eventCursor: Int64(7),
  authorityEpoch: Int64.ONE,
  authority: wire.Authority.AUTHORITY_CLOUD,
  phase: wire.Phase.PHASE_BETWEEN_HANDS,
  ownerMemberId: 'alice',
  viewerMemberId: owner ? 'alice' : 'bob',
  members: [
    MemberView(
      memberId: 'alice',
      displayName: 'Alice',
      seatNumber: 1,
      stack: Int64(1000),
      ready: true,
    ),
    MemberView(
      memberId: 'bob',
      displayName: 'Bob',
      seatNumber: 2,
      stack: Int64(1000),
      ready: true,
    ),
  ],
  joinCode: owner ? 'K7QX-4MND' : null,
  defaultStack: Int64(1000),
);

/// This device's embedded host on loopback: pairs `ABCD-EFGH`, then
/// lists and reads its tables for the paired principal.
class _Host {
  final paths = <String>[];
  final tokens = <String?>[];
  int getSessionStatus = 200;
  bool owner = true;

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
    tokens.add(request.headers['Authorization']);
    final method = request.url.pathSegments.last;
    return switch (method) {
      'ListMySessions' => http.Response(
        jsonEncode(
          ListMySessionsResponse(
            sessions: [
              SessionSummary(
                sessionId: 'local-1',
                title: 'Friday cards',
                phase: wire.Phase.PHASE_BETWEEN_HANDS,
              ),
              SessionSummary(
                sessionId: 'local-2',
                title: 'Sunday Hearts',
                phase: wire.Phase.PHASE_PLAYING,
              ),
              SessionSummary(
                sessionId: 'local-3',
                title: 'Old table',
                phase: wire.Phase.PHASE_ARCHIVED,
              ),
            ],
          ).toProto3Json(),
        ),
        200,
      ),
      'GetSession' =>
        getSessionStatus != 200
            ? http.Response(
                jsonEncode({'code': 'unavailable', 'message': 'down'}),
                getSessionStatus,
              )
            : http.Response(
                jsonEncode({'session': _session(owner: owner).toProto3Json()}),
                200,
              ),
      'ReadEvents' => http.Response(
        jsonEncode({
          'events': <Object?>[],
          'nextCursor': '7',
          'hasMore': false,
          'headView': _session(owner: owner).toProto3Json(),
        }),
        200,
      ),
      _ => http.Response('not found', 404),
    };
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

/// A cloud Recent tables source that always fails: the offline device.
final class _OfflineRecentTablesSource implements RecentTablesSource {
  const _OfflineRecentTablesSource();

  @override
  Future<ListMySessionsResponse> listMySessions({int pageSize = 50}) {
    return Future.error(StateError('offline'));
  }
}

void main() {
  late _Host host;
  late _Runner runner;
  late _MemoryStore memory;

  setUp(() {
    host = _Host();
    runner = _Runner();
    memory = _MemoryStore();
  });

  LocalTableResumer resumer({
    Duration startTimeout = const Duration(seconds: 20),
  }) => LocalTableResumer(
    runner: runner,
    startTimeout: startTimeout,
    clientFactory: ({required endpoint, required fingerprint}) {
      expect(fingerprint, _fp);
      expect(endpoint, _info.loopback);
      return host.client();
    },
    credentialStore: LocalCredentialStore(store: memory),
    addresses: () async => ['192.168.1.10'],
  );

  test('lists this device\'s tables as the paired principal, '
      'in-hand first, archived hidden', () async {
    final tables = await resumer().listLocalTables();

    expect(runner.starts, 1);
    expect(host.tokens, everyElement('Bearer local-jwt'));
    expect(tables.map((table) => table.sessionId), ['local-2', 'local-1']);
    expect(tables.first.status, RecentTableStatus.inHand);
    expect(tables.first.summary, 'In progress');
    expect(tables.last.status, RecentTableStatus.waiting);
    expect(tables.last.summary, 'On this device');

    // Listing again reuses the stored credential and the running
    // host: no second pairing, no second start.
    await resumer().listLocalTables();
    expect(host.paths.where((path) => path == '/local/v1/pair'), hasLength(1));
    expect(runner.starts, 1);
  });

  test('a host that does not start reports unavailable', () async {
    runner.error = StateError('ffi');
    await expectLater(
      resumer().listLocalTables(),
      throwsA(
        isA<InviteException>().having(
          (error) => error.failure,
          'failure',
          InviteFailure.unavailable,
        ),
      ),
    );
    expect(host.paths, isEmpty);
  });

  test('a host start that never answers times out as unavailable '
      'instead of loading forever', () async {
    runner.pending = Completer<LocalHostInfo>();
    await expectLater(
      resumer(startTimeout: const Duration(milliseconds: 10)).listLocalTables(),
      throwsA(
        isA<InviteException>().having(
          (error) => error.failure,
          'failure',
          InviteFailure.unavailable,
        ),
      ),
    );
    expect(host.paths, isEmpty);
  });

  test('resume reopens the table as host over the local host', () async {
    final flow = resumer();
    final tables = await flow.listLocalTables();
    final handle = await flow.resumeLocalTable(
      tables.firstWhere((table) => table.sessionId == 'local-1'),
    );

    // Listing already started the host; Resume does not start it again.
    expect(runner.starts, 1);
    expect(handle.sessionId, 'local-1');
    expect(handle.title, 'Friday cards');
    expect(handle.inviteCode, 'K7QX-4MND');
    expect(handle.displayName, 'Alice');
    expect(handle.isHost, isTrue);
    expect(handle.isNearby, isTrue);
    expect(handle.builder, isNotNull);
  });

  test('resume without invite permission holds no join code', () async {
    host.owner = false;
    final handle = await resumer().resumeLocalTable(
      const RecentTable(
        sessionId: 'local-1',
        name: 'Friday cards',
        summary: 'On this device',
        status: RecentTableStatus.waiting,
      ),
    );
    expect(handle.inviteCode, isNull);
    expect(handle.isHost, isFalse);
    expect(handle.displayName, 'Bob');
    expect(handle.isNearby, isTrue);
  });

  test('a resume the host cannot answer reports unavailable', () async {
    host.getSessionStatus = 503;
    await expectLater(
      resumer().resumeLocalTable(
        const RecentTable(
          sessionId: 'local-1',
          name: 'Friday cards',
          summary: 'On this device',
          status: RecentTableStatus.waiting,
        ),
      ),
      throwsA(isA<InviteException>()),
    );
  });

  Future<void> openHome(
    WidgetTester tester, {
    RecentTablesSource source = const _OfflineRecentTablesSource(),
  }) async {
    tester.view.physicalSize = const Size(390, 1200);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    tester.binding.handleAppLifecycleStateChanged(AppLifecycleState.resumed);
    await tester.pumpWidget(
      buildDekkiTestApp(
        child: HomeShell(
          appName: 'Dekki',
          recentTablesSource: source,
          settingsBuilder: (context) =>
              const Scaffold(body: Center(child: Text('Settings'))),
          localTables: resumer(),
        ),
      ),
    );
    await tester.pumpAndSettle();
  }

  testWidgets('offline Home shows local tables and Resume opens the '
      'lobby over the local host', (tester) async {
    await openHome(tester);

    // The cloud error and its Retry stay; the local tables sit under
    // them, in-hand first, archived hidden.
    expect(find.text("Couldn't load your recent tables."), findsOneWidget);
    expect(find.text('Retry'), findsOneWidget);
    expect(find.text('Tables on this device'), findsOneWidget);
    expect(find.text('Sunday Hearts'), findsOneWidget);
    expect(find.text('Rejoin'), findsOneWidget);
    expect(find.text('Friday cards'), findsOneWidget);
    expect(find.text('Resume'), findsOneWidget);
    expect(find.text('Old table'), findsNothing);
    expect(runner.starts, 1);

    await tester.tap(find.byKey(const ValueKey('home-local-resume-local-1')));
    await tester.pumpAndSettle();

    // The lobby over the local transport, host not started twice.
    expect(find.byType(LobbyScreen), findsOneWidget);
    expect(find.text('Friday cards'), findsOneWidget);
    expect(find.textContaining('Alice (you)'), findsWidgets);
    expect(runner.starts, 1);

    // Share invite is the Nearby share screen, not the online link.
    await tester.tap(find.text('Share invite'));
    await tester.pumpAndSettle();
    expect(find.text('Host code'), findsOneWidget);
    expect(find.text('ABCD-EFGH'), findsOneWidget);
    expect(find.text('Table code'), findsOneWidget);
    expect(find.text('K7QX-4MND'), findsOneWidget);
  });

  testWidgets('online Home does not start the local host', (tester) async {
    await openHome(tester, source: const EmptyRecentTablesSource());

    expect(find.text('No recent tables'), findsOneWidget);
    expect(find.text('Tables on this device'), findsNothing);
    expect(runner.starts, 0);
    expect(host.paths, isEmpty);
  });

  testWidgets('a host start failure is reported in the local section '
      'and can be retried', (tester) async {
    runner.error = StateError('ffi');
    await openHome(tester);

    expect(find.text("Couldn't load your recent tables."), findsOneWidget);
    expect(find.text('Retry'), findsOneWidget);
    expect(find.text('Tables on this device'), findsOneWidget);
    expect(find.text("Couldn't start this device's host."), findsOneWidget);
    expect(find.text('Create table'), findsOneWidget);
    expect(find.text('Join table'), findsOneWidget);

    runner.error = null;
    await tester.tap(find.text('Try again'));
    await tester.pumpAndSettle();

    expect(find.text("Couldn't start this device's host."), findsNothing);
    expect(find.text('Friday cards'), findsOneWidget);
    expect(find.text('Resume'), findsOneWidget);
  });

  testWidgets('a failed Resume stays on Home and says why', (tester) async {
    await openHome(tester);
    expect(find.text('Resume'), findsOneWidget);

    host.getSessionStatus = 503;
    await tester.tap(find.byKey(const ValueKey('home-local-resume-local-1')));
    await tester.pumpAndSettle();

    expect(find.byType(LobbyScreen), findsNothing);
    expect(find.textContaining("Couldn't reopen that table"), findsOneWidget);
    // Resume is usable again once the failure is reported.
    final resume = tester.widget<OutlinedButton>(
      find.byKey(const ValueKey('home-local-resume-local-1')),
    );
    expect(resume.onPressed, isNotNull);
  });
}
