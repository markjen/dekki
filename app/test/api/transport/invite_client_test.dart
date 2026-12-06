import 'dart:convert';

import 'package:dekki/api/gen/dekki/card/v1/common.pb.dart';
import 'package:dekki/api/gen/dekki/card/v1/table.pb.dart';
import 'package:dekki/api/transport/invite_client.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';

void main() {
  test('newInviteRequestId is a UUID v4', () {
    final id = newInviteRequestId();
    expect(
      RegExp(
        r'^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$',
      ).hasMatch(id),
      isTrue,
    );
    expect(newInviteRequestId(), isNot(newInviteRequestId()));
  });

  test('createSession posts ProtoJSON with the bearer token', () async {
    http.Request? captured;
    final client = MockClient((request) async {
      captured = request;
      final response = CreateSessionResponse(
        session: SessionView(sessionId: 'sess-1', title: 'Test'),
        joinCode: 'ABCD-EFGH',
      );
      return http.Response(jsonEncode(response.toProto3Json()), 200);
    });
    addTearDown(client.close);

    final response = await createSession(
      client,
      Uri.parse('https://api.staging.dekki.games'),
      request: CreateSessionRequest(
        requestId: '11111111-1111-4111-8111-111111111111',
        title: 'Test',
        displayName: 'Mark',
      ),
      token: 'id-token',
    );
    expect(response.session.sessionId, 'sess-1');
    expect(response.session.title, 'Test');
    expect(response.joinCode, 'ABCD-EFGH');

    final sent = captured!;
    expect(sent.url.path, '/dekki.card.v1.CardTableService/CreateSession');
    expect(sent.headers['Content-Type'], 'application/json');
    expect(sent.headers['Connect-Protocol-Version'], '1');
    expect(sent.headers['Authorization'], 'Bearer id-token');
    final body = jsonDecode(sent.body) as Map<String, Object?>;
    expect(body['requestId'], '11111111-1111-4111-8111-111111111111');
    expect(body['title'], 'Test');
    expect(body['displayName'], 'Mark');
  });

  test(
    'resolveInvite decodes the title without a bearer <redacted> when absent',
    () async {
      http.Request? captured;
      final client = MockClient((request) async {
        captured = request;
        final response = ResolveInviteResponse(title: 'Friday cards');
        return http.Response(jsonEncode(response.toProto3Json()), 200);
      });
      addTearDown(client.close);

      final response = await resolveInvite(
        client,
        Uri.parse('https://api.staging.dekki.games'),
        request: ResolveInviteRequest(joinCode: 'ABCD-EFGH'),
        token: null,
      );
      expect(response.title, 'Friday cards');
      expect(captured!.headers.containsKey('Authorization'), isFalse);
    },
  );

  test('joinSession posts the code and display name', () async {
    final client = MockClient((request) async {
      final response = JoinSessionResponse(
        session: SessionView(sessionId: 'sess-1', title: 'Friday cards'),
      );
      return http.Response(jsonEncode(response.toProto3Json()), 200);
    });
    addTearDown(client.close);

    final response = await joinSession(
      client,
      Uri.parse('https://api.staging.dekki.games'),
      request: JoinSessionRequest(
        requestId: '22222222-2222-4222-8222-222222222222',
        joinCode: 'ABCD-EFGH',
        displayName: 'Mark',
      ),
      token: 'id-token',
    );
    expect(response.session.sessionId, 'sess-1');
    expect(response.session.title, 'Friday cards');
  });

  test('decodes a typed Connect error detail', () async {
    final detail = ErrorInfo(
      reason: ErrorReason.ERROR_REASON_INVITE_INACTIVE,
      domain: 'dekki.card.v1',
      metadata: {'method': 'ResolveInvite'},
    );
    final client = MockClient((request) async {
      return http.Response(
        jsonEncode({
          'code': 'failed_precondition',
          'message': 'the invite is not active',
          'details': [
            {
              'type': 'dekki.card.v1.ErrorInfo',
              'value': base64Encode(detail.writeToBuffer()),
            },
          ],
        }),
        400,
      );
    });
    addTearDown(client.close);

    final error = await captureInviteError(
      () => resolveInvite(
        client,
        Uri.parse('https://api.staging.dekki.games'),
        request: ResolveInviteRequest(joinCode: 'XXXX-XXXX'),
        token: 'id-token',
      ),
    );
    expect(error.status, 400);
    expect(error.code, 'failed_precondition');
    expect(error.message, 'the invite is not active');
    expect(error.errorInfo?.reason, ErrorReason.ERROR_REASON_INVITE_INACTIVE);
    expect(error.errorInfo?.metadata['method'], 'ResolveInvite');
  });

  test('a malformed error body still exposes the HTTP status', () async {
    final client = MockClient((request) async {
      return http.Response('not json', 500);
    });
    addTearDown(client.close);

    final error = await captureInviteError(
      () => createSession(
        client,
        Uri.parse('https://api.staging.dekki.games'),
        request: CreateSessionRequest(
          requestId: '33333333-3333-4333-8333-333333333333',
          title: 'Test',
          displayName: 'Mark',
        ),
        token: 'id-token',
      ),
    );
    expect(error.status, 500);
    expect(error.code, 'unknown');
    expect(error.details, isEmpty);
  });
}

/// Run [call] and return the [InviteConnectError] it throws.
Future<InviteConnectError> captureInviteError(
  Future<void> Function() call,
) async {
  try {
    await call();
  } on InviteConnectError catch (error) {
    return error;
  }
  fail('expected an InviteConnectError');
}
