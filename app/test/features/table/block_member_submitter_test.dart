import 'dart:convert';

import 'package:dekki/api/table_read_sync.dart';
import 'package:dekki/api/transport/block_member_client.dart';
import 'package:dekki/features/table/block_member_submitter.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';

void main() {
  test('blocks a member over the BlockMember RPC', () async {
    final sent = <http.Request>[];
    final client = MockClient((request) async {
      sent.add(request);
      return http.Response(jsonEncode({'blocked': true}), 200);
    });
    addTearDown(client.close);
    final tokens = _Tokens();
    final submitter = BlockMemberSubmitter(
      client: client,
      base: Uri.parse('http://localhost'),
      tokens: tokens,
    );

    await submitter(sessionId: 'table', memberId: '2', blocked: true);

    expect(sent, hasLength(1));
    final request = sent.single;
    expect(request.url.path, '/dekki.card.v1.CardTableService/BlockMember');
    expect(request.headers['Authorization'], 'Bearer token');
    final body = jsonDecode(request.body) as Map<String, Object?>;
    expect(body['sessionId'], 'table');
    expect(body['memberId'], '2');
    expect(body['requestId'], matches(RegExp(r'^[0-9a-f]{32}$')));
    expect(tokens.refreshes, [false]);
  });

  test('unblocks over the UnblockMember RPC', () async {
    final sent = <http.Request>[];
    final client = MockClient((request) async {
      sent.add(request);
      return http.Response(jsonEncode({'blocked': false}), 200);
    });
    addTearDown(client.close);
    final submitter = BlockMemberSubmitter(
      client: client,
      base: Uri.parse('http://localhost'),
      tokens: _Tokens(),
    );

    await submitter(sessionId: 'table', memberId: '2', blocked: false);

    expect(
      sent.single.url.path,
      '/dekki.card.v1.CardTableService/UnblockMember',
    );
  });

  test('an unauthenticated failure retries once with a fresh token', () async {
    final sent = <http.Request>[];
    final client = MockClient((request) async {
      sent.add(request);
      if (sent.length == 1) {
        return http.Response(
          jsonEncode({'code': 'unauthenticated', 'message': 'stale token'}),
          401,
        );
      }
      return http.Response(jsonEncode({'blocked': true}), 200);
    });
    addTearDown(client.close);
    final tokens = _Tokens();
    final submitter = BlockMemberSubmitter(
      client: client,
      base: Uri.parse('http://localhost'),
      tokens: tokens,
    );

    await submitter(sessionId: 'table', memberId: '2', blocked: true);

    expect(sent, hasLength(2));
    expect(tokens.refreshes, [false, true]);
  });

  test('other failures propagate to the sheet', () async {
    final client = MockClient(
      (_) async => http.Response(
        jsonEncode({'code': 'permission_denied', 'message': 'not a member'}),
        403,
      ),
    );
    addTearDown(client.close);
    final tokens = _Tokens();
    final submitter = BlockMemberSubmitter(
      client: client,
      base: Uri.parse('http://localhost'),
      tokens: tokens,
    );

    await expectLater(
      submitter(sessionId: 'table', memberId: '2', blocked: true),
      throwsA(
        isA<BlockMemberConnectError>()
            .having((error) => error.status, 'status', 403)
            .having((error) => error.code, 'code', 'permission_denied'),
      ),
    );
    expect(tokens.refreshes, [false]);
  });
}

class _Tokens implements TableTokenProvider {
  final refreshes = <bool>[];

  @override
  Future<String?> token({required bool refresh}) async {
    refreshes.add(refresh);
    return 'token';
  }
}
