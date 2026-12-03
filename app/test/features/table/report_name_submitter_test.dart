import 'dart:convert';

import 'package:dekki/api/gen/dekki/card/v1/table.pb.dart';
import 'package:dekki/api/table_read_sync.dart';
import 'package:dekki/api/transport/report_name_client.dart';
import 'package:dekki/features/table/report_name_dialog.dart';
import 'package:dekki/features/table/report_name_submitter.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';

void main() {
  test('files a table-title report with the bearer token', () async {
    final sent = <http.Request>[];
    final client = MockClient((request) async {
      sent.add(request);
      return http.Response(jsonEncode({'reportId': 'r-1'}), 200);
    });
    addTearDown(client.close);
    final tokens = _Tokens();
    final submitter = ReportNameSubmitter(
      client: client,
      base: Uri.parse('http://localhost'),
      tokens: tokens,
    );

    await submitter(
      const ReportNameSubmission(
        sessionId: 'table',
        reportedMemberId: '',
        reportedName: 'Friday cards',
        reason: ReportReason.REPORT_REASON_SPAM,
        detail: 'Promotional title',
      ),
    );

    expect(sent, hasLength(1));
    final request = sent.single;
    expect(request.url.path, '/dekki.card.v1.CardTableService/ReportName');
    expect(request.headers['Authorization'], 'Bearer token');
    final body = jsonDecode(request.body) as Map<String, Object?>;
    expect(body['sessionId'], 'table');
    expect(body['reportedMemberId'], '');
    expect(body['reason'], 'REPORT_REASON_SPAM');
    expect(body['detail'], 'Promotional title');
    expect(body['requestId'], matches(RegExp(r'^[0-9a-f]{32}$')));
    expect(tokens.refreshes, [false]);
  });

  test('files a member report with the reported member id', () async {
    final sent = <http.Request>[];
    final client = MockClient((request) async {
      sent.add(request);
      return http.Response(jsonEncode({'reportId': 'r-2'}), 200);
    });
    addTearDown(client.close);
    final submitter = ReportNameSubmitter(
      client: client,
      base: Uri.parse('http://localhost'),
      tokens: _Tokens(),
    );

    await submitter(
      const ReportNameSubmission(
        sessionId: 'table',
        reportedMemberId: 'sam',
        reportedName: 'Sam',
        reason: ReportReason.REPORT_REASON_OFFENSIVE_NAME,
        detail: '',
      ),
    );

    final body = jsonDecode(sent.single.body) as Map<String, Object?>;
    expect(body['reportedMemberId'], 'sam');
    expect(body['reason'], 'REPORT_REASON_OFFENSIVE_NAME');
  });

  test('a rate-limit failure propagates to the dialog', () async {
    final client = MockClient(
      (_) async => http.Response(
        jsonEncode({'code': 'resource_exhausted', 'message': 'slow down'}),
        429,
      ),
    );
    addTearDown(client.close);
    final tokens = _Tokens();
    final submitter = ReportNameSubmitter(
      client: client,
      base: Uri.parse('http://localhost'),
      tokens: tokens,
    );

    await expectLater(
      submitter(
        const ReportNameSubmission(
          sessionId: 'table',
          reportedMemberId: '',
          reportedName: 'Friday cards',
          reason: ReportReason.REPORT_REASON_SPAM,
          detail: '',
        ),
      ),
      throwsA(
        isA<ReportNameConnectError>()
            .having((error) => error.status, 'status', 429)
            .having((error) => error.code, 'code', 'resource_exhausted'),
      ),
    );
    // No refreshed token: only an `unauthenticated` failure retries.
    expect(tokens.refreshes, [false]);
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
      return http.Response(jsonEncode({'reportId': 'r-3'}), 200);
    });
    addTearDown(client.close);
    final tokens = _Tokens();
    final submitter = ReportNameSubmitter(
      client: client,
      base: Uri.parse('http://localhost'),
      tokens: tokens,
    );

    await submitter(
      const ReportNameSubmission(
        sessionId: 'table',
        reportedMemberId: '',
        reportedName: 'Friday cards',
        reason: ReportReason.REPORT_REASON_OTHER,
        detail: 'looks off',
      ),
    );

    expect(sent, hasLength(2));
    expect(sent.first.headers['Authorization'], 'Bearer token');
    expect(sent.last.headers['Authorization'], 'Bearer refreshed-token');
    // The retry reuses the same idempotency key and payload.
    final first = jsonDecode(sent.first.body) as Map<String, Object?>;
    final second = jsonDecode(sent.last.body) as Map<String, Object?>;
    expect(second['requestId'], first['requestId']);
    expect(second['detail'], 'looks off');
    expect(tokens.refreshes, [false, true]);
  });

  test('a second unauthenticated failure propagates', () async {
    final sent = <http.Request>[];
    final client = MockClient((request) async {
      sent.add(request);
      return http.Response(
        jsonEncode({'code': 'unauthenticated', 'message': 'no token works'}),
        401,
      );
    });
    addTearDown(client.close);
    final tokens = _Tokens();
    final submitter = ReportNameSubmitter(
      client: client,
      base: Uri.parse('http://localhost'),
      tokens: tokens,
    );

    await expectLater(
      submitter(
        const ReportNameSubmission(
          sessionId: 'table',
          reportedMemberId: '',
          reportedName: 'Friday cards',
          reason: ReportReason.REPORT_REASON_OTHER,
          detail: '',
        ),
      ),
      throwsA(
        isA<ReportNameConnectError>()
            .having((error) => error.status, 'status', 401)
            .having((error) => error.code, 'code', 'unauthenticated'),
      ),
    );
    expect(sent, hasLength(2));
    expect(tokens.refreshes, [false, true]);
  });

  test(
    'a retry after a lost response reuses the request id and payload',
    () async {
      const submission = ReportNameSubmission(
        sessionId: 'table',
        reportedMemberId: 'sam',
        reportedName: 'Sam',
        reason: ReportReason.REPORT_REASON_SPAM,
        detail: 'Promotional name',
      );
      final sent = <http.Request>[];
      final client = MockClient((request) async {
        sent.add(request);
        if (sent.length == 1) {
          // The first response never arrives: the report may already be
          // stored, so the retry must replay the same request.
          throw http.ClientException('connection lost');
        }
        return http.Response(jsonEncode({'reportId': 'r-4'}), 200);
      });
      addTearDown(client.close);
      final submitter = ReportNameSubmitter(
        client: client,
        base: Uri.parse('http://localhost'),
        tokens: _Tokens(),
      );

      await expectLater(
        submitter(submission),
        throwsA(isA<http.ClientException>()),
      );
      await submitter(submission);

      expect(sent, hasLength(2));
      final first = jsonDecode(sent.first.body) as Map<String, Object?>;
      final second = jsonDecode(sent.last.body) as Map<String, Object?>;
      expect(second, first);
      expect(first['requestId'], matches(RegExp(r'^[0-9a-f]{32}$')));
    },
  );

  test('a retry after a rate-limit failure reuses the request id', () async {
    const submission = ReportNameSubmission(
      sessionId: 'table',
      reportedMemberId: '',
      reportedName: 'Friday cards',
      reason: ReportReason.REPORT_REASON_SPAM,
      detail: '',
    );
    final sent = <http.Request>[];
    final client = MockClient((request) async {
      sent.add(request);
      if (sent.length == 1) {
        return http.Response(
          jsonEncode({'code': 'resource_exhausted', 'message': 'slow down'}),
          429,
        );
      }
      return http.Response(jsonEncode({'reportId': 'r-5'}), 200);
    });
    addTearDown(client.close);
    final submitter = ReportNameSubmitter(
      client: client,
      base: Uri.parse('http://localhost'),
      tokens: _Tokens(),
    );

    await expectLater(
      submitter(submission),
      throwsA(isA<ReportNameConnectError>()),
    );
    await submitter(submission);

    expect(sent, hasLength(2));
    final first = jsonDecode(sent.first.body) as Map<String, Object?>;
    final second = jsonDecode(sent.last.body) as Map<String, Object?>;
    expect(second['requestId'], first['requestId']);
  });

  test(
    'a retry after an unauthenticated failure reuses the request id',
    () async {
      const submission = ReportNameSubmission(
        sessionId: 'table',
        reportedMemberId: '',
        reportedName: 'Friday cards',
        reason: ReportReason.REPORT_REASON_OTHER,
        detail: 'looks off',
      );
      final sent = <http.Request>[];
      final client = MockClient((request) async {
        sent.add(request);
        if (sent.length <= 2) {
          return http.Response(
            jsonEncode({'code': 'unauthenticated', 'message': 'stale token'}),
            401,
          );
        }
        return http.Response(jsonEncode({'reportId': 'r-6'}), 200);
      });
      addTearDown(client.close);
      final tokens = _Tokens();
      final submitter = ReportNameSubmitter(
        client: client,
        base: Uri.parse('http://localhost'),
        tokens: tokens,
      );

      // The first call retries once with a refreshed token and still fails.
      await expectLater(
        submitter(submission),
        throwsA(isA<ReportNameConnectError>()),
      );
      // The dialog retry reuses the same idempotency key.
      await submitter(submission);

      expect(sent, hasLength(3));
      final first = jsonDecode(sent.first.body) as Map<String, Object?>;
      final last = jsonDecode(sent.last.body) as Map<String, Object?>;
      expect(last['requestId'], first['requestId']);
      expect(tokens.refreshes, [false, true, false]);
    },
  );

  test('an edited reason mints a fresh request id', () async {
    const submission = ReportNameSubmission(
      sessionId: 'table',
      reportedMemberId: 'sam',
      reportedName: 'Sam',
      reason: ReportReason.REPORT_REASON_SPAM,
      detail: '',
    );
    final sent = <http.Request>[];
    final client = MockClient((request) async {
      sent.add(request);
      if (sent.length == 1) {
        return http.Response(
          jsonEncode({'code': 'resource_exhausted', 'message': 'slow down'}),
          429,
        );
      }
      return http.Response(jsonEncode({'reportId': 'r-7'}), 200);
    });
    addTearDown(client.close);
    final submitter = ReportNameSubmitter(
      client: client,
      base: Uri.parse('http://localhost'),
      tokens: _Tokens(),
    );

    await expectLater(
      submitter(submission),
      throwsA(isA<ReportNameConnectError>()),
    );
    await submitter(
      const ReportNameSubmission(
        sessionId: 'table',
        reportedMemberId: 'sam',
        reportedName: 'Sam',
        reason: ReportReason.REPORT_REASON_OFFENSIVE_NAME,
        detail: '',
      ),
    );

    expect(sent, hasLength(2));
    final first = jsonDecode(sent.first.body) as Map<String, Object?>;
    final second = jsonDecode(sent.last.body) as Map<String, Object?>;
    expect(second['requestId'], isNot(first['requestId']));
    expect(second['reason'], 'REPORT_REASON_OFFENSIVE_NAME');
  });

  test('an edited detail mints a fresh request id', () async {
    const submission = ReportNameSubmission(
      sessionId: 'table',
      reportedMemberId: 'sam',
      reportedName: 'Sam',
      reason: ReportReason.REPORT_REASON_SPAM,
      detail: 'first note',
    );
    final sent = <http.Request>[];
    final client = MockClient((request) async {
      sent.add(request);
      if (sent.length == 1) {
        return http.Response(
          jsonEncode({'code': 'resource_exhausted', 'message': 'slow down'}),
          429,
        );
      }
      return http.Response(jsonEncode({'reportId': 'r-8'}), 200);
    });
    addTearDown(client.close);
    final submitter = ReportNameSubmitter(
      client: client,
      base: Uri.parse('http://localhost'),
      tokens: _Tokens(),
    );

    await expectLater(
      submitter(submission),
      throwsA(isA<ReportNameConnectError>()),
    );
    await submitter(
      const ReportNameSubmission(
        sessionId: 'table',
        reportedMemberId: 'sam',
        reportedName: 'Sam',
        reason: ReportReason.REPORT_REASON_SPAM,
        detail: 'edited note',
      ),
    );

    expect(sent, hasLength(2));
    final first = jsonDecode(sent.first.body) as Map<String, Object?>;
    final second = jsonDecode(sent.last.body) as Map<String, Object?>;
    expect(second['requestId'], isNot(first['requestId']));
    expect(second['detail'], 'edited note');
  });

  test('a different reported player mints a fresh request id', () async {
    const submission = ReportNameSubmission(
      sessionId: 'table',
      reportedMemberId: 'sam',
      reportedName: 'Sam',
      reason: ReportReason.REPORT_REASON_SPAM,
      detail: '',
    );
    final sent = <http.Request>[];
    final client = MockClient((request) async {
      sent.add(request);
      if (sent.length == 1) {
        return http.Response(
          jsonEncode({'code': 'resource_exhausted', 'message': 'slow down'}),
          429,
        );
      }
      return http.Response(jsonEncode({'reportId': 'r-9'}), 200);
    });
    addTearDown(client.close);
    final submitter = ReportNameSubmitter(
      client: client,
      base: Uri.parse('http://localhost'),
      tokens: _Tokens(),
    );

    await expectLater(
      submitter(submission),
      throwsA(isA<ReportNameConnectError>()),
    );
    await submitter(
      const ReportNameSubmission(
        sessionId: 'table',
        reportedMemberId: 'alex',
        reportedName: 'Alex',
        reason: ReportReason.REPORT_REASON_SPAM,
        detail: '',
      ),
    );

    expect(sent, hasLength(2));
    final first = jsonDecode(sent.first.body) as Map<String, Object?>;
    final second = jsonDecode(sent.last.body) as Map<String, Object?>;
    expect(second['requestId'], isNot(first['requestId']));
    expect(second['reportedMemberId'], 'alex');
  });

  test(
    'a new dialog after a completed report mints a fresh request id',
    () async {
      const submission = ReportNameSubmission(
        sessionId: 'table',
        reportedMemberId: '',
        reportedName: 'Friday cards',
        reason: ReportReason.REPORT_REASON_SPAM,
        detail: 'Promotional title',
      );
      final sent = <http.Request>[];
      final client = MockClient((request) async {
        sent.add(request);
        return http.Response(jsonEncode({'reportId': 'r-10'}), 200);
      });
      addTearDown(client.close);
      final submitter = ReportNameSubmitter(
        client: client,
        base: Uri.parse('http://localhost'),
        tokens: _Tokens(),
      );

      // The first dialog's report completes, ending that attempt.
      await submitter(submission);
      // A new dialog filing the identical report is a new attempt.
      await submitter(submission);

      expect(sent, hasLength(2));
      final first = jsonDecode(sent.first.body) as Map<String, Object?>;
      final second = jsonDecode(sent.last.body) as Map<String, Object?>;
      expect(second['requestId'], isNot(first['requestId']));
      expect(second['requestId'], matches(RegExp(r'^[0-9a-f]{32}$')));
    },
  );
}

final class _Tokens implements TableTokenProvider {
  final refreshes = <bool>[];

  @override
  Future<String?> token({required bool refresh}) async {
    refreshes.add(refresh);
    return refresh ? 'refreshed-token' : 'token';
  }
}
