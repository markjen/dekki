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
}
