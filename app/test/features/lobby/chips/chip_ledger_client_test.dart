import 'dart:convert';

import 'package:dekki/api/gen/dekki/card/v1/history.pb.dart';
import 'package:dekki/features/lobby/chips/chip_ledger_client.dart';
import 'package:fixnum/fixnum.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';

void main() {
  test('fetchChipEntries posts binary protobuf to the service', () async {
    final expected = ListChipEntriesResponse(
      entries: [
        ChipEntry(
          entryId: 'entry-12',
          sessionId: 'friday',
          memberId: 'leo',
          delta: Int64(700),
          balanceAfter: Int64(1150),
          reason: 'settlement award',
          kind: ChipEntryKind.CHIP_ENTRY_KIND_AWARD,
        ),
      ],
    );
    var calls = 0;
    final client = MockClient((request) async {
      calls++;
      expect(request.method, 'POST');
      expect(
        request.url.toString(),
        'https://tables.example/dekki.card.v1.CardTableService/ListChipEntries',
      );
      expect(request.headers['Content-Type'], 'application/proto');
      expect(request.headers['Connect-Protocol-Version'], '1');
      expect(request.headers['Authorization'], 'Bearer token-1');
      final decoded = ListChipEntriesRequest.fromBuffer(request.bodyBytes);
      expect(decoded.sessionId, 'friday');
      expect(decoded.pageSize, 50);
      return http.Response.bytes(expected.writeToBuffer(), 200);
    });

    final response = await fetchChipEntries(
      client,
      Uri.parse('https://tables.example'),
      sessionId: 'friday',
      token: 'token-1',
    );
    expect(calls, 1);
    expect(response.entries.length, 1);
    expect(response.entries.first.entryId, 'entry-12');
    expect(response.entries.first.delta, Int64(700));
  });

  test('fetchChipEntries surfaces the Connect error code', () async {
    final client = MockClient((_) async {
      return http.Response(
        jsonEncode({'code': 'not_found', 'message': 'no such session'}),
        404,
        headers: {'Content-Type': 'application/json'},
      );
    });

    try {
      await fetchChipEntries(
        client,
        Uri.parse('https://tables.example'),
        sessionId: 'missing',
      );
      fail('expected a ChipLedgerError');
    } on ChipLedgerError catch (error) {
      expect(error.status, 404);
      expect(error.code, 'not_found');
      expect(error.message, 'no such session');
    }
  });

  test('fetchChipEntries without a token sends no auth header', () async {
    final client = MockClient((request) async {
      expect(request.headers.containsKey('Authorization'), isFalse);
      return http.Response.bytes(
        ListChipEntriesResponse().writeToBuffer(),
        200,
      );
    });

    final response = await fetchChipEntries(
      client,
      Uri.parse('https://tables.example'),
      sessionId: 'friday',
    );
    expect(response.entries, isEmpty);
  });
}
