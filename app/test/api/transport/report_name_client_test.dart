import 'dart:convert';

import 'package:dekki/api/gen/dekki/card/v1/common.pb.dart';
import 'package:dekki/api/gen/dekki/card/v1/table.pb.dart';
import 'package:dekki/api/transport/report_name_client.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';

void main() {
  test('newReportRequestId is 32 hex characters', () {
    final id = newReportRequestId();
    expect(id.length, 32);
    expect(RegExp(r'^[0-9a-f]{32}$').hasMatch(id), isTrue);
    expect(newReportRequestId(), isNot(newReportRequestId()));
  });

  test(
    'posts protoJSON with the bearer token and decodes the report id',
    () async {
      http.Request? captured;
      final client = MockClient((request) async {
        captured = request;
        return http.Response(jsonEncode({'reportId': 'abc123'}), 200);
      });
      addTearDown(client.close);

      final request = ReportNameRequest(
        requestId: '0123456789abcdef0123456789abcdef',
        sessionId: 'table',
        reportedMemberId: '2',
        reason: ReportReason.REPORT_REASON_OFFENSIVE_NAME,
        detail: 'rude name',
      );
      final response = await reportName(
        client,
        Uri.parse('http://localhost'),
        request: request,
        token: 'token',
      );
      expect(response.reportId, 'abc123');

      final sent = captured!;
      expect(sent.url.path, '/dekki.card.v1.CardTableService/ReportName');
      expect(sent.headers['Content-Type'], 'application/json');
      expect(sent.headers['Connect-Protocol-Version'], '1');
      expect(sent.headers['Authorization'], 'Bearer token');
      final body = jsonDecode(sent.body) as Map<String, Object?>;
      expect(body['requestId'], '0123456789abcdef0123456789abcdef');
      expect(body['sessionId'], 'table');
      expect(body['reportedMemberId'], '2');
      expect(body['reason'], 'REPORT_REASON_OFFENSIVE_NAME');
      expect(body['detail'], 'rude name');
    },
  );

  test('decodes a typed Connect error detail', () async {
    final detail = ErrorInfo(
      domain: 'dekki.card.v1',
      metadata: {'method': 'ReportName'},
    );
    final client = MockClient(
      (_) async => http.Response(
        jsonEncode({
          'code': 'resource_exhausted',
          'message': 'too many reports',
          'details': [
            {
              'type': 'dekki.card.v1.ErrorInfo',
              'value': base64Encode(detail.writeToBuffer()).replaceAll('=', ''),
            },
          ],
        }),
        429,
      ),
    );
    addTearDown(client.close);

    await expectLater(
      reportName(
        client,
        Uri.parse('http://localhost'),
        request: ReportNameRequest(
          requestId: '0123456789abcdef0123456789abcdef',
          sessionId: 'table',
          reason: ReportReason.REPORT_REASON_SPAM,
        ),
        token: 'token',
      ),
      throwsA(
        isA<ReportNameConnectError>()
            .having((error) => error.status, 'status', 429)
            .having((error) => error.code, 'code', 'resource_exhausted')
            .having((error) => error.details, 'details', [detail]),
      ),
    );
  });
}
