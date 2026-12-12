import 'dart:convert';

import 'package:dekki/api/gen/dekki/card/v1/account.pb.dart';
import 'package:dekki/api/gen/dekki/card/v1/common.pb.dart';
import 'package:dekki/features/account/delete_account.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';

void main() {
  group('newDeleteAccountRequestId', () {
    test('produces version 4 UUIDs', () {
      final ids = {for (var i = 0; i < 100; i++) newDeleteAccountRequestId()};
      expect(ids.length, 100, reason: 'IDs must be unique');
      final uuid = RegExp(
        r'^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$',
      );
      for (final id in ids) {
        expect(id, matches(uuid), reason: '$id is not a v4 UUID');
      }
    });
  });

  group('deleteAccount', () {
    test('posts the request with the bearer token and decodes the status', () async {
      final expected = DeleteAccountResponse(
        status: AccountDeletionStatus(
          requestId: 'req-1',
          phase: AccountDeletionPhase.ACCOUNT_DELETION_PHASE_PENDING,
          retiredTables: 1,
          pendingTables: 1,
        ),
      );
      var calls = 0;
      final client = MockClient((request) async {
        calls++;
        expect(
          request.url.toString(),
          'http://localhost/dekki.card.v1.AccountDeletionService/DeleteAccount',
        );
        expect(request.headers['Authorization'], 'Bearer id-token');
        expect(request.headers['Connect-Protocol-Version'], '1');
        expect(
          DeleteAccountRequest.fromBuffer(request.bodyBytes).requestId,
          'req-1',
        );
        return http.Response.bytes(expected.writeToBuffer(), 200);
      });
      addTearDown(client.close);
      final response = await deleteAccount(
        client,
        Uri.parse('http://localhost'),
        idToken: 'id-token',
        requestId: 'req-1',
      );
      expect(calls, 1);
      expect(response, expected);
    });

    test('a non-200 response throws a typed Connect error', () async {
      final detail = ErrorInfo(
        domain: 'dekki.card.v1',
        metadata: {'method': 'DeleteAccount'},
      );
      final client = MockClient(
        (_) async => http.Response(
          jsonEncode({
            'code': 'unimplemented',
            'message': 'not ready yet',
            'details': [
              {
                'type': 'dekki.card.v1.ErrorInfo',
                'value': base64Encode(detail.writeToBuffer())
                    .replaceAll('=', ''),
              },
            ],
          }),
          501,
        ),
      );
      addTearDown(client.close);
      await expectLater(
        deleteAccount(
          client,
          Uri.parse('http://localhost'),
          idToken: 'id-token',
          requestId: 'req-1',
        ),
        throwsA(
          isA<DeleteAccountConnectError>()
              .having((error) => error.status, 'status', 501)
              .having((error) => error.code, 'code', 'unimplemented')
              .having((error) => error.details, 'details', [detail]),
        ),
      );
    });
  });

  group('getAccountDeletionStatus', () {
    test('posts to the status endpoint with the bearer token', () async {
      final expected = GetAccountDeletionStatusResponse(
        status: AccountDeletionStatus(
          requestId: 'req-1',
          phase: AccountDeletionPhase.ACCOUNT_DELETION_PHASE_RETIRED,
          retiredTables: 2,
          pendingTables: 0,
        ),
      );
      final client = MockClient((request) async {
        expect(
          request.url.toString(),
          'http://localhost/dekki.card.v1.AccountDeletionService/GetAccountDeletionStatus',
        );
        expect(request.headers['Authorization'], 'Bearer id-token');
        return http.Response.bytes(expected.writeToBuffer(), 200);
      });
      addTearDown(client.close);
      final response = await getAccountDeletionStatus(
        client,
        Uri.parse('http://localhost'),
        idToken: 'id-token',
      );
      expect(response, expected);
    });
  });

  group('AccountDeletionCoordinator', () {
    // A coordinator over [_FakeDeletionService], which answers
    // [phases] in order (a null phase answers 500) and models the
    // server's recorded-request semantics.
    ({
      AccountDeletionCoordinator coordinator,
      _FakeDeletionService service,
      List<String> completions,
    })
    harness(List<AccountDeletionPhase?> phases, {String? token = 'id-token'}) {
      final service = _FakeDeletionService(phases);
      final completions = <String>[];
      var minted = 0;
      final client = service.client;
      addTearDown(client.close);
      return (
        coordinator: AccountDeletionCoordinator(
          baseUrl: Uri.parse('http://localhost'),
          bearerToken: () async => token,
          onComplete: () async => completions.add('signed-out'),
          httpClient: client,
          requestIdGenerator: () => 'req-${++minted}',
        ),
        service: service,
        completions: completions,
      );
    }

    test('a complete deletion signs out; a later request re-drives the '
        'recorded ID', () async {
      final h = harness([
        AccountDeletionPhase.ACCOUNT_DELETION_PHASE_COMPLETE,
        AccountDeletionPhase.ACCOUNT_DELETION_PHASE_COMPLETE,
      ]);
      expect(
        await h.coordinator.requestDeletion(),
        AccountDeletionPhase.ACCOUNT_DELETION_PHASE_COMPLETE,
      );
      expect(h.completions, ['signed-out']);
      // The server's deletion record persists after completion, so
      // a fresh request ID would be refused; the coordinator
      // recovers and re-drives the recorded one instead.
      await h.coordinator.requestDeletion();
      expect(h.service.deleteRequestIds, ['req-1', 'req-1']);
      expect(h.completions, ['signed-out', 'signed-out']);
    });

    test('pending and retired keep the session and the request ID', () async {
      final h = harness([
        AccountDeletionPhase.ACCOUNT_DELETION_PHASE_PENDING,
        AccountDeletionPhase.ACCOUNT_DELETION_PHASE_RETIRED,
        AccountDeletionPhase.ACCOUNT_DELETION_PHASE_COMPLETE,
      ]);
      expect(
        await h.coordinator.requestDeletion(),
        AccountDeletionPhase.ACCOUNT_DELETION_PHASE_PENDING,
      );
      expect(
        await h.coordinator.requestDeletion(),
        AccountDeletionPhase.ACCOUNT_DELETION_PHASE_RETIRED,
      );
      // Still signed in: the identity exists until completion, and
      // staying signed in is what lets the player retry.
      expect(h.completions, isEmpty);
      await h.coordinator.requestDeletion();
      expect(h.service.deleteRequestIds, ['req-1', 'req-1', 'req-1']);
      expect(h.completions, ['signed-out']);
    });

    test('a failed request retries under the same request ID', () async {
      final h = harness([
        null,
        AccountDeletionPhase.ACCOUNT_DELETION_PHASE_COMPLETE,
      ]);
      await expectLater(
        h.coordinator.requestDeletion(),
        throwsA(isA<DeleteAccountConnectError>()),
      );
      expect(h.completions, isEmpty);
      await h.coordinator.requestDeletion();
      expect(h.service.deleteRequestIds, ['req-1', 'req-1']);
      expect(h.completions, ['signed-out']);
    });

    test('no signed-in token throws without calling the service', () async {
      final h = harness([
        AccountDeletionPhase.ACCOUNT_DELETION_PHASE_COMPLETE,
      ], token: null);
      await expectLater(
        h.coordinator.requestDeletion(),
        throwsA(isA<StateError>()),
      );
      expect(h.service.deleteRequestIds, isEmpty);
      expect(h.service.statusReads, 0);
      expect(h.completions, isEmpty);
    });

    test('a fresh coordinator adopts the recorded request ID instead of '
        'minting one the server would refuse', () async {
      // The app restarted while a deletion was pending or retired:
      // this coordinator holds no ID, but the server has one
      // recorded. Minting 'req-1' here would be refused forever.
      final h = harness([AccountDeletionPhase.ACCOUNT_DELETION_PHASE_COMPLETE]);
      h.service.recordedRequestId = 'req-recorded';
      expect(
        await h.coordinator.requestDeletion(),
        AccountDeletionPhase.ACCOUNT_DELETION_PHASE_COMPLETE,
      );
      expect(h.service.deleteRequestIds, ['req-recorded']);
      expect(h.service.statusReads, 1);
      expect(h.completions, ['signed-out']);
    });

    test('a failed status read mints nothing and drives nothing', () async {
      final h = harness([AccountDeletionPhase.ACCOUNT_DELETION_PHASE_COMPLETE]);
      h.service.statusFails = true;
      await expectLater(
        h.coordinator.requestDeletion(),
        throwsA(isA<DeleteAccountConnectError>()),
      );
      expect(h.service.deleteRequestIds, isEmpty);
      expect(h.completions, isEmpty);
      // The next tap retries the recovery; with no deletion
      // recorded it mints and drives as a first request.
      h.service.statusFails = false;
      expect(
        await h.coordinator.requestDeletion(),
        AccountDeletionPhase.ACCOUNT_DELETION_PHASE_COMPLETE,
      );
      expect(h.service.deleteRequestIds, ['req-1']);
      expect(h.completions, ['signed-out']);
    });

    test(
      'losing the race to another device recovers in the same call',
      () async {
        final h = harness([
          AccountDeletionPhase.ACCOUNT_DELETION_PHASE_COMPLETE,
        ]);
        // Another device records its deletion between this
        // coordinator's status read and its drive, so the minted
        // 'req-1' is refused as a second request.
        h.service.recordAfterNextStatusRead = 'req-other';
        expect(
          await h.coordinator.requestDeletion(),
          AccountDeletionPhase.ACCOUNT_DELETION_PHASE_COMPLETE,
        );
        expect(h.service.deleteRequestIds, ['req-1', 'req-other']);
        expect(h.service.statusReads, 2);
        expect(h.completions, ['signed-out']);
      },
    );
  });
}

/// A stub `AccountDeletionService` modeling the server's
/// recorded-request semantics (#97): the first request ID driven is
/// recorded, a different ID is refused while one is recorded, and
/// the status read reports the recorded ID (empty when none).
/// `DeleteAccount` answers [phases] in order; a null phase answers
/// 500.
final class _FakeDeletionService {
  _FakeDeletionService(this.phases);

  final List<AccountDeletionPhase?> phases;

  /// The request ID the server has recorded, if any.
  String? recordedRequestId;

  /// Answer status reads with 500 while true.
  bool statusFails = false;

  /// Record this ID right after answering the next status read,
  /// simulating another device winning the race.
  String? recordAfterNextStatusRead;

  /// Request IDs driven through `DeleteAccount`, in order.
  final List<String> deleteRequestIds = [];

  /// How many status reads were served.
  int statusReads = 0;

  int _call = 0;

  MockClient get client => MockClient(_handle);

  Future<http.Response> _handle(http.Request request) async {
    expect(request.headers['Authorization'], 'Bearer id-token');
    if (request.url.path.endsWith('/GetAccountDeletionStatus')) {
      statusReads++;
      if (statusFails) {
        return http.Response('{"code":"unavailable"}', 500);
      }
      final recorded = recordedRequestId;
      final response = http.Response.bytes(
        GetAccountDeletionStatusResponse(
          status: recorded == null
              ? AccountDeletionStatus()
              : AccountDeletionStatus(
                  requestId: recorded,
                  phase: AccountDeletionPhase.ACCOUNT_DELETION_PHASE_PENDING,
                ),
        ).writeToBuffer(),
        200,
      );
      final racing = recordAfterNextStatusRead;
      if (racing != null) {
        recordAfterNextStatusRead = null;
        recordedRequestId = racing;
      }
      return response;
    }
    expect(
      request.url.toString(),
      'http://localhost/dekki.card.v1.AccountDeletionService/DeleteAccount',
    );
    final requestId = DeleteAccountRequest.fromBuffer(request.bodyBytes)
        .requestId;
    deleteRequestIds.add(requestId);
    final recorded = recordedRequestId;
    if (recorded != null && recorded != requestId) {
      return http.Response(
        jsonEncode({
          'code': 'invalid_argument',
          'message': 'another account deletion is already in progress',
        }),
        400,
      );
    }
    recordedRequestId ??= requestId;
    final phase = phases[_call++];
    if (phase == null) {
      return http.Response('{"code":"unavailable"}', 500);
    }
    return http.Response.bytes(
      DeleteAccountResponse(
        status: AccountDeletionStatus(requestId: requestId, phase: phase),
      ).writeToBuffer(),
      200,
    );
  }
}
