import 'dart:convert';

import 'package:dekki/api/gen/dekki/card/v1/commands.pb.dart';
import 'package:dekki/api/gen/dekki/card/v1/common.pb.dart' as wire;
import 'package:dekki/api/gen/dekki/card/v1/hearts.pb.dart';
import 'package:dekki/api/gen/dekki/card/v1/table.pb.dart';
import 'package:dekki/core/core.dart';
import 'package:dekki/features/lobby/lobby_screen.dart';
import 'package:dekki/features/local/local_live_table.dart';
import 'package:dekki/features/local/pairing/secure_credential_store.dart';
import 'package:dekki/features/table/live_table.dart';
import 'package:dekki/features/table/table_screen.dart';
import 'package:fixnum/fixnum.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:material_ui/material_ui.dart';
import 'package:protobuf/protobuf.dart';

const _fp = '0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef';
final _endpoint = Uri.parse('https://192.168.1.10:8443');

SessionView _session({bool playing = false}) => SessionView(
  sessionId: 's-1',
  title: 'Friday cards',
  stateVersion: Int64(3),
  eventCursor: Int64(7),
  authorityEpoch: Int64.ONE,
  // The service still reports cloud authority for local sessions; the
  // Nearby marking on the handle is what drives hold-to-peek (#575).
  authority: wire.Authority.AUTHORITY_CLOUD,
  phase: playing ? wire.Phase.PHASE_PLAYING : wire.Phase.PHASE_BETWEEN_HANDS,
  ownerMemberId: 'alice',
  viewerMemberId: 'alice',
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
  selectedRules: playing
      ? GameRules(
          game: wire.Game.GAME_HEARTS,
          hearts: HeartsRules(targetScore: 100),
        )
      : null,
  activeHand: playing
      ? HandView(
          handId: 'h-1',
          stage: 'passing',
          actingMemberId: 'alice',
          ownCards: [
            wire.Card(rank: wire.Rank.RANK_ACE, suit: wire.Suit.SUIT_SPADES),
            wire.Card(rank: wire.Rank.RANK_KING, suit: wire.Suit.SUIT_HEARTS),
          ],
        )
      : null,
  joinCode: 'K7QX-4MND',
  defaultStack: Int64(1000),
);

/// A paired local host serving one session over the fake transport.
class _Host {
  _Host(this.session);

  SessionView session;
  var reachable = true;
  final calls = <String>[];
  final commands = <ApplyCommandRequest>[];

  http.Client client() => MockClient((request) async {
    final method = request.url.pathSegments.last;
    calls.add(method);
    expect(request.headers['Authorization'], 'Bearer local-jwt');
    if (!reachable) throw http.ClientException('Connection refused');
    final body = jsonDecode(request.body) as Map<String, Object?>;
    return switch (method) {
      'GetSession' => http.Response(
        jsonEncode({'session': session.toProto3Json()}),
        200,
      ),
      'ReadEvents' => http.Response(
        jsonEncode({
          'events': <Object?>[],
          'nextCursor': body['afterCursor'] ?? '0',
          'hasMore': false,
          'headView': session.toProto3Json(),
        }),
        200,
      ),
      'ApplyCommand' => _apply(body),
      _ => http.Response('not found', 404),
    };
  });

  http.Response _apply(Map<String, Object?> body) {
    commands.add(ApplyCommandRequest()..mergeFromProto3Json(body));
    session = session.deepCopy()
      ..stateVersion = session.stateVersion + Int64.ONE
      ..eventCursor = session.eventCursor + Int64.ONE;
    return http.Response(
      jsonEncode(
        ApplyCommandResponse(
          committedStateVersion: session.stateVersion,
          committedEventCursor: session.eventCursor,
          session: session,
        ).toProto3Json(),
      ),
      200,
    );
  }
}

Future<void> _pump(
  WidgetTester tester,
  _Host host, {
  bool sharePage = false,
}) async {
  tester.view.physicalSize = const Size(390, 1200);
  tester.view.devicePixelRatio = 1;
  addTearDown(tester.view.reset);
  tester.binding.handleAppLifecycleStateChanged(AppLifecycleState.resumed);
  final store = LocalCredentialStore(store: _MemoryStore());
  await store.save(fingerprint: _fp, subject: 'lp-1', credential: 'local-jwt');
  final builder = localLiveTableBuilder(
    endpoint: _endpoint,
    fingerprint: _fp,
    clientFactory: ({required endpoint, required fingerprint}) => host.client(),
    credentialStore: store,
    sharePageBuilder: sharePage
        ? (context) => const Scaffold(body: Text('Nearby share screen'))
        : null,
  );
  const table = LiveTableHandle(
    sessionId: 's-1',
    title: 'Friday cards',
    inviteCode: 'K7QX-4MND',
    displayName: 'Alice',
    isHost: true,
    isNearby: true,
  );
  await tester.pumpWidget(
    MaterialApp(
      theme: DekkiTheme.light(),
      home: Builder(builder: (context) => builder(context, table)),
    ),
  );
  await tester.pumpAndSettle();
}

void main() {
  testWidgets('the lobby reads from the local host over the transport', (
    tester,
  ) async {
    final host = _Host(_session());
    await _pump(tester, host, sharePage: true);

    expect(find.byType(LobbyScreen), findsOneWidget);
    expect(find.text('Friday cards'), findsOneWidget);
    expect(find.textContaining('Alice (you)'), findsWidgets);
    expect(find.textContaining('Bob'), findsWidgets);
    expect(find.text('Waiting for host'), findsNothing);
    expect(host.calls, contains('GetSession'));

    // Share invite opens the Nearby share screen (pairing QR and host
    // code), not the online invite link.
    await tester.tap(find.text('Share invite'));
    await tester.pumpAndSettle();
    expect(find.text('Nearby share screen'), findsOneWidget);
  });

  testWidgets('hostUnavailable shows Waiting for host, lobby frozen', (
    tester,
  ) async {
    final host = _Host(_session());
    await _pump(tester, host);
    expect(find.textContaining('Alice (you)'), findsWidgets);

    // The host drops; the next lobby poll maps the refused connection
    // to hostUnavailable.
    host.reachable = false;
    await tester.pump(const Duration(seconds: 11));
    await tester.pump();

    expect(find.text('Waiting for host'), findsOneWidget);
    // The lobby stays visible, frozen, while the host is away.
    expect(find.byType(LobbyScreen), findsOneWidget);
    expect(find.textContaining('Alice (you)'), findsWidgets);
    expect(find.textContaining('Bob'), findsWidgets);
  });

  testWidgets('an unreachable host from the start waits for the host', (
    tester,
  ) async {
    final host = _Host(_session())..reachable = false;
    await _pump(tester, host);

    expect(find.text('Waiting for host'), findsOneWidget);
  });

  testWidgets('a Nearby table holds cards face down until held', (
    tester,
  ) async {
    final host = _Host(_session(playing: true));
    await _pump(tester, host);

    expect(find.byType(TableScreen), findsOneWidget);
    final cards = tester.widgetList<DekkiPlayingCard>(
      find.byType(DekkiPlayingCard),
    );
    expect(cards, isNotEmpty);
    expect(cards.every((card) => card.faceDown), isTrue);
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
