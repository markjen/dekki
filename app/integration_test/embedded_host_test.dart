/// Embedded host on device: the app starts a host through the
/// `dekki_host` plugin, and two clients play against it over HTTPS —
/// the same scripted sequence as `crates/host/tests/host_integration.rs`.
///
/// The lobby script runs first: a paired client that has not joined
/// cannot read the table. Then the mini-game is played (#104): the
/// second client resolves the invite and joins, both members are funded
/// and seated, a heads-up Hold'em hand is dealt, the player to act folds
/// through `Act`, the owner settles the hand, and the chips are
/// conserved.
///
/// Run on an emulator or simulator from `app/`:
///
/// ```sh
/// flutter test integration_test/embedded_host_test.dart
/// ```
///
/// A second test pairs through the production pairing service over the
/// pinned-TLS client (#103): a wrong fingerprint is refused by the TLS
/// pin before the code is sent, a SAS mismatch aborts, and both trust
/// paths (QR, and discovery with the SAS confirmed) pair and store the
/// credential.
///
/// The mobile-native workflow runs this on both.
library;

import 'dart:convert';
import 'dart:io' show Directory, HttpClient;

import 'package:dekki/api/gen/dekki/card/v1/commands.pb.dart';
import 'package:dekki/api/gen/dekki/card/v1/common.pb.dart';
import 'package:dekki/api/gen/dekki/card/v1/history.pb.dart';
import 'package:dekki/api/gen/dekki/card/v1/holdem.pb.dart';
import 'package:dekki/api/gen/dekki/card/v1/table.pb.dart';
import 'package:dekki/api/local_tls.dart';
import 'package:dekki/api/table_read_sync.dart';
import 'package:dekki/api/transport/invite_client.dart';
import 'package:dekki/features/local/local_table_read_transport.dart';
import 'package:dekki/features/local/pairing/local_pairing_service.dart';
import 'package:dekki/features/local/pairing/sas.dart';
import 'package:dekki/features/local/pairing/secure_credential_store.dart';
import 'package:dekki_host/dekki_host.dart';
import 'package:fixnum/fixnum.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/io_client.dart';
import 'package:integration_test/integration_test.dart';
import 'package:protobuf/protobuf.dart' show GeneratedMessage;

/// A non-200 Connect response: the HTTP status and the decoded error
/// body. The test asserts on [status] and [code].
final class _ConnectError implements Exception {
  _ConnectError(this.status, this.body);

  final int status;

  final String body;

  String get code {
    try {
      final parsed = jsonDecode(body);
      if (parsed is Map<String, Object?>) {
        final code = parsed['code'];
        return code is String ? code : '';
      }
    } on FormatException {
      // A malformed body still exposes its HTTP status to callers.
    }
    return '';
  }

  @override
  String toString() => '_ConnectError($status): $body';
}

/// A test-only HTTPS client for one embedded host: the host's
/// certificate is self-signed, so the client accepts it and pins the
/// host by the fingerprint the FFI reports instead (see the test).
final class _HostClient {
  final http.Client _client = IOClient(
    HttpClient()..badCertificateCallback = (_, _, _) => true,
  );

  void close() => _client.close();

  Future<Map<String, Object?>> info(Uri base) async {
    final response = await _client.get(base.resolve('/local/v1/info'));
    expect(response.statusCode, 200);
    final body = jsonDecode(response.body);
    return body as Map<String, Object?>;
  }

  Future<String> pair(Uri base, String code, String subject) async {
    final response = await _client.post(
      base.resolve('/local/v1/pair'),
      headers: {'Content-Type': 'application/json'},
      body: jsonEncode(<String, String>{'code': code, 'subject': subject}),
    );
    if (response.statusCode != 200) {
      throw _ConnectError(response.statusCode, response.body);
    }
    final body = jsonDecode(response.body);
    final credential = (body as Map<String, Object?>)['credential'];
    return credential! as String;
  }

  Future<T> rpc<T extends GeneratedMessage>(
    Uri base,
    String credential,
    String method,
    GeneratedMessage request,
    T Function(List<int> bytes) decode,
  ) async {
    final response = await _client.post(
      base.resolve('/dekki.card.v1.CardTableService/$method'),
      headers: {
        'Content-Type': 'application/proto',
        'Connect-Protocol-Version': '1',
        'Authorization': 'Bearer $credential',
      },
      body: request.writeToBuffer(),
    );
    if (response.statusCode != 200) {
      throw _ConnectError(response.statusCode, response.body);
    }
    return decode(response.bodyBytes);
  }
}

String _requestId(int n) {
  final hex = n.toRadixString(16).padLeft(32, '0');
  return '${hex.substring(0, 8)}-${hex.substring(8, 12)}-'
      '${hex.substring(12, 16)}-${hex.substring(16, 20)}-'
      '${hex.substring(20, 32)}';
}

void main() {
  IntegrationTestWidgetsFlutterBinding.ensureInitialized();

  testWidgets('embedded host plays the lobby script with a second client', (
    _,
  ) async {
    final dir = Directory.systemTemp.createTempSync('dekki_embedded_host_');
    final client = _HostClient();
    final host = DekkiHost();
    HostSession? session;
    try {
      session = await host.start(dataDir: dir.path);
      final events = <HostStatusEvent>[];
      session.status.listen(events.add);
      expect(session.port, greaterThan(0));
      expect(session.fingerprint, matches(RegExp(r'^[0-9a-f]{64}$')));
      expect(session.localCode, isNotEmpty);
      final base = Uri.parse('https://127.0.0.1:${session.port}');

      // The info endpoint serves the fingerprint the FFI reports — the
      // certificate and the pairing identity are the same host.
      final info = await client.info(base);
      expect(info['fingerprint'], session.fingerprint);
      expect(info['service'], 'dekki-host');

      // A wrong code does not pair.
      await expectLater(
        client.pair(base, '0000-0000', 'mallory'),
        throwsA(
          isA<_ConnectError>().having((error) => error.status, 'status', 401),
        ),
      );

      // Client A pairs and creates the table.
      final alice = await client.pair(base, session.localCode, 'alice');
      final created = await client.rpc<CreateSessionResponse>(
        base,
        alice,
        'CreateSession',
        CreateSessionRequest()
          ..requestId = _requestId(1)
          ..title = 'Friday'
          ..displayName = 'Alice',
        CreateSessionResponse.fromBuffer,
      );
      final createdSession = created.session;
      final sessionId = createdSession.sessionId;
      expect(createdSession.title, 'Friday');
      expect(createdSession.members, hasLength(1));
      expect(createdSession.members.first.displayName, 'Alice');
      // The fresh session is version 1 at cursor 1: the mint commit
      // lands with the create.
      expect(createdSession.stateVersion.toInt(), 1);
      expect(createdSession.eventCursor.toInt(), 1);
      final aliceMemberId = createdSession.members.first.memberId;

      // Client B pairs, but it is not a member: it has not joined with
      // the invite code, so the table stays closed to it.
      final bob = await client.pair(base, session.localCode, 'bob');
      await expectLater(
        client.rpc<GetSessionResponse>(
          base,
          bob,
          'GetSession',
          GetSessionRequest()..sessionId = sessionId,
          GetSessionResponse.fromBuffer,
        ),
        throwsA(
          isA<_ConnectError>()
              .having((error) => error.status, 'status', 403)
              .having((error) => error.code, 'code', 'permission_denied'),
        ),
      );

      // The lobby script, as Alice: select the game, fund the table,
      // ready up. Each commit advances the version and the cursor.
      var version = createdSession.stateVersion.toInt();
      var cursor = createdSession.eventCursor.toInt();
      Future<void> apply(int n, ApplyCommandRequest request) async {
        final response = await client.rpc<ApplyCommandResponse>(
          base,
          alice,
          'ApplyCommand',
          request
            ..sessionId = sessionId
            ..requestId = _requestId(n)
            ..expectedStateVersion = Int64(version)
            ..authorityEpoch = Int64.ZERO
            ..expectedTurnToken = Int64.ZERO,
          ApplyCommandResponse.fromBuffer,
        );
        expect(response.committedStateVersion.toInt(), version + 1);
        expect(response.committedEventCursor.toInt(), cursor + 1);
        version = response.committedStateVersion.toInt();
        cursor = response.committedEventCursor.toInt();
      }

      await apply(
        2,
        ApplyCommandRequest()
          ..selectGame = (GameRules()
            ..game = Game.GAME_TEXAS_HOLD_EM
            ..rulesVersion = '1'),
      );
      await apply(3, ApplyCommandRequest()..setDefaultStack = Int64(1000));
      await apply(
        4,
        ApplyCommandRequest()
          ..adjustStack = (AdjustStack()
            ..memberId = aliceMemberId
            ..kind = AdjustKind.ADJUST_KIND_GRANT
            ..delta = Int64(1000)
            ..reason = 'starting stack'),
      );
      await apply(
        5,
        ApplyCommandRequest()..setReady = (SetReady()..ready = true),
      );

      // One member cannot start a hand: the seat check refuses it.
      await expectLater(
        client.rpc<ApplyCommandResponse>(
          base,
          alice,
          'ApplyCommand',
          ApplyCommandRequest()
            ..sessionId = sessionId
            ..requestId = _requestId(6)
            ..expectedStateVersion = Int64(version)
            ..authorityEpoch = Int64.ZERO
            ..expectedTurnToken = Int64.ZERO
            ..startHand = Empty(),
          ApplyCommandResponse.fromBuffer,
        ),
        throwsA(
          isA<_ConnectError>()
              .having((error) => error.status, 'status', 400)
              .having((error) => error.code, 'code', 'failed_precondition'),
        ),
      );

      // The event log replays the script in order, with monotonic
      // cursors; a retry of a committed command replays its receipt
      // instead of committing twice.
      final eventsResponse = await client.rpc<ReadEventsResponse>(
        base,
        alice,
        'ReadEvents',
        ReadEventsRequest()
          ..sessionId = sessionId
          ..afterCursor = Int64.ZERO
          ..limit = 100,
        ReadEventsResponse.fromBuffer,
      );
      expect(eventsResponse.events, hasLength(5));
      expect(eventsResponse.events.map((event) => event.cursor.toInt()), <int>[
        1,
        2,
        3,
        4,
        5,
      ]);
      expect(eventsResponse.nextCursor.toInt(), 5);
      expect(eventsResponse.hasMore, isFalse);

      final replayed = await client.rpc<ApplyCommandResponse>(
        base,
        alice,
        'ApplyCommand',
        ApplyCommandRequest()
          ..sessionId = sessionId
          ..requestId = _requestId(5)
          ..expectedStateVersion = Int64(4)
          ..authorityEpoch = Int64.ZERO
          ..expectedTurnToken = Int64.ZERO
          ..setReady = (SetReady()..ready = true),
        ApplyCommandResponse.fromBuffer,
      );
      expect(replayed.committedStateVersion.toInt(), 5);
      expect(replayed.committedEventCursor.toInt(), 5);

      // A stale write is a conflict, not a silent overwrite.
      await expectLater(
        client.rpc<ApplyCommandResponse>(
          base,
          alice,
          'ApplyCommand',
          ApplyCommandRequest()
            ..sessionId = sessionId
            ..requestId = _requestId(7)
            ..expectedStateVersion = Int64.ZERO
            ..authorityEpoch = Int64.ZERO
            ..expectedTurnToken = Int64.ZERO
            ..setReady = (SetReady()..ready = false),
          ApplyCommandResponse.fromBuffer,
        ),
        throwsA(
          isA<_ConnectError>()
              .having((error) => error.status, 'status', 409)
              .having((error) => error.code, 'code', 'aborted'),
        ),
      );

      // The mini-game: Bob resolves Alice's invite and joins, both are
      // funded and seated, Alice starts a heads-up hand, the player to
      // act folds, and Alice settles it. Every step reads the current
      // version first, so either client can send it.
      expect(createdSession.hasJoinCode(), isTrue);
      final code = createdSession.joinCode;
      final resolved = await client.rpc<ResolveInviteResponse>(
        base,
        bob,
        'ResolveInvite',
        ResolveInviteRequest()..joinCode = code,
        ResolveInviteResponse.fromBuffer,
      );
      expect(resolved.title, 'Friday');
      final joined = await client.rpc<JoinSessionResponse>(
        base,
        bob,
        'JoinSession',
        JoinSessionRequest()
          ..requestId = _requestId(101)
          ..joinCode = code
          ..displayName = 'Bob',
        JoinSessionResponse.fromBuffer,
      );
      expect(joined.session.members, hasLength(2));
      final bobMemberId = joined.session.members
          .firstWhere((member) => member.displayName == 'Bob')
          .memberId;

      Future<SessionView> view(String credential) async {
        final response = await client.rpc<GetSessionResponse>(
          base,
          credential,
          'GetSession',
          GetSessionRequest()..sessionId = sessionId,
          GetSessionResponse.fromBuffer,
        );
        return response.session;
      }

      Future<SessionView> send(
        String credential,
        int n,
        ApplyCommandRequest request,
      ) async {
        final current = await view(credential);
        final response = await client.rpc<ApplyCommandResponse>(
          base,
          credential,
          'ApplyCommand',
          request
            ..sessionId = sessionId
            ..requestId = _requestId(n)
            ..expectedStateVersion = current.stateVersion
            ..authorityEpoch = Int64.ZERO
            ..expectedTurnToken = Int64.ZERO,
          ApplyCommandResponse.fromBuffer,
        );
        return response.session;
      }

      await send(
        alice,
        102,
        ApplyCommandRequest()
          ..adjustStack = (AdjustStack()
            ..memberId = bobMemberId
            ..kind = AdjustKind.ADJUST_KIND_GRANT
            ..delta = Int64(1000)
            ..reason = 'starting stack'),
      );
      await send(
        alice,
        103,
        ApplyCommandRequest()
          ..setSeat = (SeatChange()
            ..memberId = bobMemberId
            ..seatNumber = 2),
      );
      await send(
        bob,
        104,
        ApplyCommandRequest()..setReady = (SetReady()..ready = true),
      );
      final started = await send(
        alice,
        105,
        ApplyCommandRequest()..startHand = Empty(),
      );
      expect(started.hasActiveHand(), isTrue);
      final hand = started.activeHand;
      expect(hand.hasActingMemberId(), isTrue);
      final actor = hand.actingMemberId == bobMemberId ? bob : alice;
      final folded = await send(
        actor,
        106,
        ApplyCommandRequest()
          ..act = (TurnCommand()
            ..handId = hand.handId
            ..holdEm = (HoldEmCommand()..fold = Empty())),
      );
      // A fold heads-up ends the hand: nobody is left to act.
      expect(
        folded.hasActiveHand() && folded.activeHand.hasActingMemberId(),
        isFalse,
      );
      await send(alice, 107, ApplyCommandRequest()..endHand = Empty());
      // Chips are conserved across the settled hand: the blinds moved
      // to the winner, and the table still holds both starting stacks.
      for (final credential in [alice, bob]) {
        final settled = await view(credential);
        expect(settled.phase, Phase.PHASE_BETWEEN_HANDS);
        final total = settled.members.fold<int>(
          0,
          (sum, member) => sum + member.stack.toInt(),
        );
        expect(total, 2000);
      }

      await session.stop();
      session = null;
      // The STOPPED event is posted to the event loop as the serve
      // thread exits; let it arrive before asserting the sequence.
      await Future<void>.delayed(const Duration(milliseconds: 100));
      expect(events.map((event) => event.status), <HostStatus>[
        HostStatus.started,
        HostStatus.stopped,
      ]);
    } finally {
      client.close();
      if (session != null) {
        await session.stop();
      }
      if (dir.existsSync()) {
        dir.deleteSync(recursive: true);
      }
    }
  }, timeout: const Timeout(Duration(minutes: 2)));

  testWidgets('pairs over the pinned-TLS client on device', (_) async {
    final dir = Directory.systemTemp.createTempSync('dekki_pinned_pairing_');
    final host = DekkiHost();
    HostSession? session;
    try {
      session = await host.start(dataDir: dir.path);
      final endpoint = Uri.parse('https://127.0.0.1:${session.port}');
      final fingerprint = session.fingerprint;
      final memory = _MemoryStore();
      final store = LocalCredentialStore(store: memory);

      // A fingerprint that is not the host's: the pinned client refuses
      // the TLS connection, so the code is never sent and nothing is
      // stored.
      final wrong =
          '${fingerprint[0] == '0' ? '1' : '0'}${fingerprint.substring(1)}';
      final impostor = LocalPairingService(
        endpoint: endpoint,
        fingerprint: wrong,
        trust: LocalPairingTrust.qr,
        credentialStore: store,
      );
      await expectLater(
        impostor.pair(code: session.localCode),
        throwsA(
          isA<LocalPairingException>().having(
            (error) => error.failure,
            'failure',
            LocalPairingFailure.wrongFingerprint,
          ),
        ),
      );
      impostor.close();
      expect(memory.values, isEmpty);

      // Discovery path: the SAS comes from the pinned connection; a
      // mismatch aborts the attempt for good.
      final mismatched = LocalPairingService(
        endpoint: endpoint,
        fingerprint: fingerprint,
        trust: LocalPairingTrust.discovered,
        credentialStore: store,
      );
      expect(await mismatched.fetchSas(), shortAuthString(fingerprint));
      expect(mismatched.confirmSas('000-000'), isFalse);
      await expectLater(
        mismatched.pair(code: session.localCode),
        throwsA(
          isA<LocalPairingException>().having(
            (error) => error.failure,
            'failure',
            LocalPairingFailure.aborted,
          ),
        ),
      );
      mismatched.close();
      expect(memory.values, isEmpty);

      // Discovery path with the SAS confirmed pairs and stores the
      // host-minted subject and credential.
      final discovered = LocalPairingService(
        endpoint: endpoint,
        fingerprint: fingerprint,
        trust: LocalPairingTrust.discovered,
        credentialStore: store,
      );
      final sas = await discovered.fetchSas();
      expect(discovered.confirmSas(sas), isTrue);
      final credential = await discovered.pair(code: session.localCode);
      discovered.close();
      final stored = await store.read(fingerprint);
      expect(stored?.credential, credential);
      expect(stored?.subject, startsWith('lp-'));

      // QR path: the fingerprint arrived out of band, so the pinned
      // connection alone authenticates the host. A wrong code is refused.
      final qr = LocalPairingService(
        endpoint: endpoint,
        fingerprint: fingerprint,
        trust: LocalPairingTrust.qr,
        credentialStore: store,
      );
      await expectLater(
        qr.pair(code: '0000-0000'),
        throwsA(
          isA<LocalPairingException>().having(
            (error) => error.failure,
            'failure',
            LocalPairingFailure.wrongCode,
          ),
        ),
      );
      final second = await qr.pair(code: session.localCode);
      qr.close();
      expect(second, isNot(credential));
      expect((await store.read(fingerprint))?.credential, second);

      // Table reads over the paired host (#575): create a table as the
      // paired principal, read it through the local transport, then
      // stop the host and see "Waiting for host".
      final pinned = LocalTls.pinnedClient(fingerprint: fingerprint);
      try {
        final created = await createSession(
          pinned,
          endpoint,
          request: CreateSessionRequest(
            requestId: newInviteRequestId(),
            title: 'Local',
            displayName: 'Ada',
          ),
          token: second,
        );
        final sync = TableReadSync(
          sessionId: created.session.sessionId,
          transport: LocalTableReadTransport(
            endpoint: endpoint,
            client: pinned,
          ),
          tokens: LocalTableTokens(fingerprint: fingerprint, store: store),
        );
        try {
          await sync.show(TablePollMode.lobby);
          expect(sync.current.connection, TableConnection.connected);
          expect(sync.current.session?.title, 'Local');
          expect(sync.current.session?.members.single.displayName, 'Ada');

          await session.stop();
          session = null;
          await sync.show(TablePollMode.playing);
          expect(sync.current.connection, TableConnection.waitingForHost);
          // The table stays visible while the host is away.
          expect(sync.current.session?.title, 'Local');
        } finally {
          await sync.dispose();
        }
      } finally {
        pinned.close();
      }
    } finally {
      if (session != null) {
        await session.stop();
      }
      if (dir.existsSync()) {
        dir.deleteSync(recursive: true);
      }
    }
  }, timeout: const Timeout(Duration(minutes: 2)));
}

/// An in-memory stand-in for secure storage.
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
