import 'dart:convert';

import 'package:dekki/api/gen/dekki/card/v1/common.pb.dart';
import 'package:dekki/api/gen/dekki/card/v1/table.pb.dart';
import 'package:dekki/api/table_read_sync.dart';
import 'package:dekki/features/join/invite_resolution.dart';
import 'package:dekki/features/join/table_service_invite_services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';

/// A [TableTokenProvider] with scripted tokens for tests.
final class FakeTokens implements TableTokenProvider {
  FakeTokens({this.initial, this.refreshed});

  String? initial;
  String? refreshed;
  var refreshRequested = false;

  @override
  Future<String?> token({required bool refresh}) async {
    if (refresh) {
      refreshRequested = true;
      return refreshed;
    }
    return initial;
  }
}

/// A Connect JSON error envelope with one `ErrorInfo` detail.
String errorEnvelope({
  required String code,
  required String message,
  required ErrorReason reason,
  required String method,
}) {
  final detail = ErrorInfo(
    reason: reason,
    domain: 'dekki.card.v1',
    metadata: {'method': method},
  );
  return jsonEncode({
    'code': code,
    'message': message,
    'details': [
      {
        'type': 'dekki.card.v1.ErrorInfo',
        'value': base64Encode(detail.writeToBuffer()),
      },
    ],
  });
}

TableServiceInviteServices services({
  required MockClient client,
  required FakeTokens tokens,
}) => TableServiceInviteServices(
  apiBaseUrl: Uri.parse('https://api.staging.dekki.games'),
  tokens: tokens,
  httpClient: client,
);

void main() {
  test('createTable maps the session, title and join code', () async {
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

    final created = await services(
      client: client,
      tokens: FakeTokens(initial: 'tok-1'),
    ).createTable(title: 'Test', mode: TableMode.online, displayName: 'Mark');
    expect(created.sessionId, 'sess-1');
    expect(created.title, 'Test');
    expect(created.joinCode, 'ABCD-EFGH');
    expect(created.mode, TableMode.online);
    expect(captured!.headers['Authorization'], 'Bearer tok-1');
    final body = jsonDecode(captured!.body) as Map<String, Object?>;
    expect(body['title'], 'Test');
    expect(body['displayName'], 'Mark');
    expect(body['requestId'], isNotNull);
  });

  test('createTable sends a caller-supplied requestId verbatim', () async {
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

    await services(
      client: client,
      tokens: FakeTokens(initial: 'tok-1'),
    ).createTable(
      title: 'Test',
      mode: TableMode.online,
      displayName: 'Mark',
      requestId: 'req-screen-retry',
    );
    final body = jsonDecode(captured!.body) as Map<String, Object?>;
    expect(body['requestId'], 'req-screen-retry');
  });

  test('joinTable sends a caller-supplied requestId verbatim', () async {
    http.Request? captured;
    final client = MockClient((request) async {
      captured = request;
      final response = JoinSessionResponse(
        session: SessionView(sessionId: 'sess-1', title: 'Test'),
      );
      return http.Response(jsonEncode(response.toProto3Json()), 200);
    });
    addTearDown(client.close);

    final joined =
        await services(
          client: client,
          tokens: FakeTokens(initial: 'tok-1'),
        ).joinTable(
          canonicalCode: 'ABCD-EFGH',
          displayName: 'Mark',
          requestId: 'req-screen-retry',
        );
    expect(joined.sessionId, 'sess-1');
    final body = jsonDecode(captured!.body) as Map<String, Object?>;
    expect(body['requestId'], 'req-screen-retry');
  });

  test('createTable sends Guest for a blank display name', () async {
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

    await services(
      client: client,
      tokens: FakeTokens(initial: 'tok-1'),
    ).createTable(title: 'Test', mode: TableMode.online, displayName: '   ');
    final body = jsonDecode(captured!.body) as Map<String, Object?>;
    expect(body['displayName'], 'Guest');
  });

  test('createTable answers unavailable for Nearby without a call', () async {
    var calls = 0;
    final client = MockClient((request) async {
      calls++;
      return http.Response('{}', 200);
    });
    addTearDown(client.close);

    final error = await captureInviteException(
      () => services(
        client: client,
        tokens: FakeTokens(initial: 'tok-1'),
      ).createTable(title: 'Test', mode: TableMode.nearby, displayName: 'Mark'),
    );
    expect(error.failure, InviteFailure.unavailable);
    expect(calls, 0);
  });

  test('resolveInvite returns the preview for a live code', () async {
    final client = MockClient((request) async {
      final response = ResolveInviteResponse(title: 'Friday cards');
      return http.Response(jsonEncode(response.toProto3Json()), 200);
    });
    addTearDown(client.close);

    final resolution = await services(
      client: client,
      tokens: FakeTokens(initial: 'tok-1'),
    ).resolveInvite('ABCD-EFGH');
    expect(resolution, isA<InviteResolved>());
    final preview = (resolution as InviteResolved).preview;
    expect(preview.code, 'ABCD-EFGH');
    expect(preview.title, 'Friday cards');
  });

  test('resolveInvite maps an inactive code', () async {
    final client = MockClient((request) async {
      return http.Response(
        errorEnvelope(
          code: 'failed_precondition',
          message: 'the invite is not active',
          reason: ErrorReason.ERROR_REASON_INVITE_INACTIVE,
          method: 'ResolveInvite',
        ),
        400,
      );
    });
    addTearDown(client.close);

    final resolution = await services(
      client: client,
      tokens: FakeTokens(initial: 'tok-1'),
    ).resolveInvite('XXXX-XXXX');
    expect(resolution, isA<InviteNotResolved>());
    expect((resolution as InviteNotResolved).failure, InviteFailure.inactive);
  });

  test('joinTable maps a rate limit', () async {
    final client = MockClient((request) async {
      return http.Response(
        errorEnvelope(
          code: 'resource_exhausted',
          message: 'rate limited',
          reason: ErrorReason.ERROR_REASON_RATE_LIMITED,
          method: 'JoinSession',
        ),
        429,
      );
    });
    addTearDown(client.close);

    final error = await captureInviteException(
      () => services(
        client: client,
        tokens: FakeTokens(initial: 'tok-1'),
      ).joinTable(canonicalCode: 'ABCD-EFGH', displayName: 'Mark'),
    );
    expect(error.failure, InviteFailure.rateLimited);
  });

  test('a network failure answers unavailable', () async {
    final client = MockClient((request) async {
      throw http.ClientException('connection failed');
    });
    addTearDown(client.close);

    final error = await captureInviteException(
      () => services(
        client: client,
        tokens: FakeTokens(initial: 'tok-1'),
      ).createTable(title: 'Test', mode: TableMode.online, displayName: 'Mark'),
    );
    expect(error.failure, InviteFailure.unavailable);
  });

  test(
    'an unauthenticated call refreshes the token and retries once',
    () async {
      final authorizations = <String?>[];
      final requestIds = <String?>[];
      final client = MockClient((request) async {
        authorizations.add(request.headers['Authorization']);
        requestIds.add(
          (jsonDecode(request.body) as Map<String, Object?>)['requestId']
              as String?,
        );
        if (authorizations.length == 1) {
          return http.Response(
            jsonEncode({'code': 'unauthenticated', 'message': 'expired'}),
            401,
          );
        }
        final response = CreateSessionResponse(
          session: SessionView(sessionId: 'sess-1', title: 'Test'),
          joinCode: 'ABCD-EFGH',
        );
        return http.Response(jsonEncode(response.toProto3Json()), 200);
      });
      addTearDown(client.close);

      final tokens = FakeTokens(initial: 'tok-1', refreshed: 'tok-2');
      final created = await services(
        client: client,
        tokens: tokens,
      ).createTable(title: 'Test', mode: TableMode.online, displayName: 'Mark');
      expect(created.joinCode, 'ABCD-EFGH');
      expect(tokens.refreshRequested, isTrue);
      expect(authorizations, ['Bearer tok-1', 'Bearer tok-2']);
      // The retry replays the original request: same request_id, so
      // the server returns the original receipt instead of a second
      // table.
      expect(requestIds, hasLength(2));
      expect(requestIds[0], isNotNull);
      expect(requestIds[1], requestIds[0]);
    },
  );

  test('a missing token answers unavailable without a call', () async {
    var calls = 0;
    final client = MockClient((request) async {
      calls++;
      return http.Response('{}', 200);
    });
    addTearDown(client.close);

    final error = await captureInviteException(
      () => services(
        client: client,
        tokens: FakeTokens(),
      ).createTable(title: 'Test', mode: TableMode.online, displayName: 'Mark'),
    );
    expect(error.failure, InviteFailure.unavailable);
    expect(calls, 0);
  });
}

/// Run [call] and return the [InviteException] it throws.
Future<InviteException> captureInviteException(
  Future<void> Function() call,
) async {
  try {
    await call();
  } on InviteException catch (error) {
    return error;
  }
  fail('expected an InviteException');
}
