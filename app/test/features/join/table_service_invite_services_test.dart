import 'dart:convert';

import 'package:dekki/api/gen/dekki/card/v1/common.pb.dart';
import 'package:dekki/api/gen/dekki/card/v1/history.pb.dart';
import 'package:dekki/api/gen/dekki/card/v1/table.pb.dart';
import 'package:dekki/api/identity_auth.dart';
import 'package:dekki/api/table_read_sync.dart';
import 'package:dekki/features/join/invite_resolution.dart';
import 'package:dekki/features/join/table_service_invite_services.dart';
import 'package:dekki/features/lobby/report_name_validation.dart';
import 'package:dekki/features/local/pairing/secure_credential_store.dart';
import 'package:dekki/features/table/live_table.dart';
import 'package:fixnum/fixnum.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:material_ui/material_ui.dart';

/// A [TableTokenProvider] with scripted tokens for tests.
final class FakeTokens implements TableTokenProvider {
  FakeTokens({
    this.initial,
    this.refreshed,
    List<String?>? initialSequence,
    this.throwFirst = 0,
  }) : _initialSequence = initialSequence != null
           ? List.of(initialSequence)
           : null;

  String? initial;
  String? refreshed;

  /// Scripted answers for successive `token(refresh: false)` calls;
  /// when exhausted (or absent), [initial] is returned.
  final List<String?>? _initialSequence;

  /// How many initial lookups throw a network error before answering.
  final int throwFirst;

  var refreshRequested = false;
  var lookupCalls = 0;

  @override
  Future<String?> token({required bool refresh}) async {
    if (refresh) {
      refreshRequested = true;
      return refreshed;
    }
    lookupCalls++;
    if (lookupCalls <= throwFirst) {
      throw http.ClientException('network down');
    }
    // Like the real provider, a refreshed credential is stored: a
    // later plain lookup hands back the refreshed token, not the
    // stale one it replaced.
    if (refreshRequested && refreshed != null) return refreshed;
    final sequence = _initialSequence;
    if (sequence != null && sequence.isNotEmpty) {
      return sequence.removeAt(0);
    }
    return initial;
  }
}

/// In-memory [SecureValueStore] for the real guest auth provider.
final class MemoryStore implements SecureValueStore {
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

/// A Connect JSON error envelope with one `ErrorInfo` detail.
String errorEnvelope({
  required String code,
  required String message,
  required ErrorReason reason,
  required String method,
  Map<String, String>? metadata,
}) {
  final detail = ErrorInfo(
    reason: reason,
    domain: 'dekki.card.v1',
    metadata: {'method': method, ...?metadata},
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
    // The token was fine; the API call itself failed (#1750).
    expect(error.diagnosticCode, 'api-call');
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
    expect(error.diagnosticCode, 'guest-token');
    expect(calls, 0);
  });

  test(
    'a transiently missing token is retried once and the create succeeds',
    () async {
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

      // The first token lookup fails (a blip to Identity Platform);
      // the retry mints the token and the create goes through (#579).
      final tokens = FakeTokens(initialSequence: [null, 'tok-1']);
      final created = await services(
        client: client,
        tokens: tokens,
      ).createTable(title: 'Test', mode: TableMode.online, displayName: 'Mark');
      expect(created.joinCode, 'ABCD-EFGH');
      expect(captured!.headers['Authorization'], 'Bearer tok-1');
      expect(tokens.lookupCalls, 2);
    },
  );

  test(
    'a token missing on both attempts answers unavailable without a call',
    () async {
      var calls = 0;
      final client = MockClient((request) async {
        calls++;
        return http.Response('{}', 200);
      });
      addTearDown(client.close);

      final tokens = FakeTokens(initialSequence: [null, null]);
      final error = await captureInviteException(
        () => services(client: client, tokens: tokens).createTable(
          title: 'Test',
          mode: TableMode.online,
          displayName: 'Mark',
        ),
      );
      expect(error.failure, InviteFailure.unavailable);
      expect(calls, 0);
      // Exactly two lookups: the first attempt plus the one retry.
      expect(tokens.lookupCalls, 2);
    },
  );

  test(
    'a token fetch that throws once is retried and the create succeeds',
    () async {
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

      // The first token lookup throws (a network blip to Identity
      // Platform); the retry mints the token and the create goes
      // through (#579). A throw is not a null: the #582 retry only
      // covered the null case.
      final tokens = FakeTokens(initial: 'tok-1', throwFirst: 1);
      final created = await services(
        client: client,
        tokens: tokens,
      ).createTable(title: 'Test', mode: TableMode.online, displayName: 'Mark');
      expect(created.joinCode, 'ABCD-EFGH');
      expect(captured!.headers['Authorization'], 'Bearer tok-1');
      expect(tokens.lookupCalls, 2);
    },
  );

  test(
    'a token fetch that throws twice answers unavailable without a call',
    () async {
      var calls = 0;
      final client = MockClient((request) async {
        calls++;
        return http.Response('{}', 200);
      });
      addTearDown(client.close);

      final tokens = FakeTokens(initial: 'tok-1', throwFirst: 2);
      final error = await captureInviteException(
        () => services(client: client, tokens: tokens).createTable(
          title: 'Test',
          mode: TableMode.online,
          displayName: 'Mark',
        ),
      );
      expect(error.failure, InviteFailure.unavailable);
      expect(calls, 0);
      expect(tokens.lookupCalls, 2);
    },
  );

  test('a create that throws a network error once is retried with the same request_id', () async {
    final requestIds = <String?>[];
    var calls = 0;
    final client = MockClient((request) async {
      calls++;
      requestIds.add(
        (jsonDecode(request.body) as Map<String, Object?>)['requestId']
            as String?,
      );
      if (calls == 1) throw http.ClientException('network down');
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
    expect(created.joinCode, 'ABCD-EFGH');
    expect(calls, 2);
    // The retry replays the original receipt (#529): one table, not two.
    expect(requestIds[0], isNotNull);
    expect(requestIds[1], requestIds[0]);
  });

  test(
    'a 5xx from the service is retried once and the create succeeds',
    () async {
      var calls = 0;
      final client = MockClient((request) async {
        calls++;
        if (calls == 1) {
          return http.Response('{"code":"unavailable","message":"boom"}', 500);
        }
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
      expect(created.joinCode, 'ABCD-EFGH');
      expect(calls, 2);
    },
  );

  test(
    'a 5xx after a token refresh retries with the refreshed token',
    () async {
      final authorizations = <String?>[];
      var refreshedCalls = 0;
      final client = MockClient((request) async {
        authorizations.add(request.headers['Authorization']);
        if (authorizations.last == 'Bearer tok-1') {
          return http.Response(
            jsonEncode({'code': 'unauthenticated', 'message': 'expired'}),
            401,
          );
        }
        // The first call on the refreshed token answers 5xx; the
        // retry must reuse the refreshed token, not replay the stale
        // one through another 401 and refresh.
        refreshedCalls++;
        if (refreshedCalls == 1) {
          return http.Response('{"code":"unavailable","message":"boom"}', 500);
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
      expect(authorizations, ['Bearer tok-1', 'Bearer tok-2', 'Bearer tok-2']);
    },
  );

  test('a decode error after a successful response is not retried', () async {
    var calls = 0;
    final client = MockClient((request) async {
      calls++;
      throw const FormatException('malformed response');
    });
    addTearDown(client.close);

    final error = await captureInviteException(
      () => services(
        client: client,
        tokens: FakeTokens(initial: 'tok-1'),
      ).createTable(title: 'Test', mode: TableMode.online, displayName: 'Mark'),
    );
    expect(error.failure, InviteFailure.unavailable);
    // A programming/decode error is a final answer, not a blip.
    expect(calls, 1);
  });

  test(
    'a server name rejection surfaces as invalidName with kind and reason',
    () async {
      var calls = 0;
      final client = MockClient((request) async {
        calls++;
        return http.Response(
          errorEnvelope(
            code: 'invalid_argument',
            message: 'invalid TableTitle name: ReservedWord',
            reason: ErrorReason.ERROR_REASON_INVALID_NAME,
            method: 'CreateSession',
            metadata: {
              'name_kind': 'table_title',
              'name_reason': 'reserved_word',
            },
          ),
          400,
        );
      });
      addTearDown(client.close);

      final error = await captureInviteException(
        () =>
            services(
              client: client,
              tokens: FakeTokens(initial: 'tok-1'),
            ).createTable(
              title: 'Dekki table',
              mode: TableMode.online,
              displayName: 'Mark',
            ),
      );
      expect(error.failure, InviteFailure.invalidName);
      expect(error.nameKind, NameKind.tableTitle);
      expect(error.nameRejection, NameRejection.reservedWord);
      // A known rejection is never retried.
      expect(calls, 1);
    },
  );

  test(
    'a 4xx without a name reason answers unavailable without a retry',
    () async {
      var calls = 0;
      final client = MockClient((request) async {
        calls++;
        return http.Response('{"code":"invalid_argument"}', 400);
      });
      addTearDown(client.close);

      final error = await captureInviteException(
        () =>
            services(
              client: client,
              tokens: FakeTokens(initial: 'tok-1'),
            ).createTable(
              title: 'Test',
              mode: TableMode.online,
              displayName: 'Mark',
            ),
      );
      expect(error.failure, InviteFailure.unavailable);
      expect(calls, 1);
    },
  );

  testWidgets('liveTable wires chipLedgerSource to ListChipEntries', (
    tester,
  ) async {
    String? seenPath;
    String? seenAuth;
    Map<String, dynamic>? seenBody;
    final client = MockClient((request) async {
      seenPath = request.url.path;
      seenAuth = request.headers['Authorization'];
      seenBody = jsonDecode(request.body) as Map<String, dynamic>;
      final response = ListChipEntriesResponse(
        entries: [
          ChipEntry(
            entryId: 'entry-1',
            sessionId: 'sess-42',
            memberId: 'm-1',
            delta: Int64(250),
            reason: 'Host grant',
          ),
        ],
      );
      return http.Response(jsonEncode(response.toProto3Json()), 200);
    });
    addTearDown(client.close);

    late LiveTablePage page;
    await tester.pumpWidget(
      Builder(
        builder: (context) {
          page =
              services(
                    client: client,
                    tokens: FakeTokens(initial: 'tok-chip'),
                  ).liveTable(
                    context,
                    const LiveTableHandle(
                      sessionId: 'sess-42',
                      title: 'Friday Hold’em',
                    ),
                  )
                  as LiveTablePage;
          return const SizedBox.shrink();
        },
      ),
    );
    addTearDown(page.sync.dispose);

    expect(page.chipLedgerSource, isNotNull);
    final entries = await page.chipLedgerSource!('sess-42');
    expect(seenPath, '/dekki.card.v1.CardTableService/ListChipEntries');
    expect(seenAuth, 'Bearer tok-chip');
    expect(seenBody?['sessionId'], 'sess-42');
    expect(entries.single.entryId, 'entry-1');
    expect(entries.single.reason, 'Host grant');
  });
  test(
    'a stale guest credential self-heals on the next create (#1750)',
    () async {
      var apiCalls = 0;
      final client = MockClient((request) async {
        if (request.url.host == 'securetoken.googleapis.com') {
          // The stored guest can never refresh (e.g. only the Secure
          // Token host is blocked): no request reaches the API.
          return http.Response('Service Unavailable', 503);
        }
        if (request.url.host == 'identitytoolkit.googleapis.com') {
          return http.Response(
            jsonEncode({
              'idToken': 'id-new',
              'refreshToken': 'rt-new',
              'localId': 'user-2',
              'expiresIn': '3600',
            }),
            200,
          );
        }
        apiCalls++;
        final response = CreateSessionResponse(
          session: SessionView(sessionId: 'sess-1', title: 'Test'),
          joinCode: 'ABCD-EFGH',
        );
        return http.Response(jsonEncode(response.toProto3Json()), 200);
      });
      addTearDown(client.close);

      final store = MemoryStore()
        ..values['dekki.identity.idToken'] = 'id-old'
        ..values['dekki.identity.refreshToken'] = 'rt-old'
        ..values['dekki.identity.expiresAtMs'] = '0';
      final services = TableServiceInviteServices(
        apiBaseUrl: Uri.parse('https://api.staging.dekki.games'),
        tokens: IdentityPlatformAuth(
          apiKey: 'api-key',
          store: store,
          httpClient: client,
          log: (_) {},
        ),
        httpClient: client,
      );

      // First create: the token retry also fails to refresh, so the
      // failure names the token-refresh step and the API is untouched.
      final error = await captureInviteException(
        () => services.createTable(
          title: 'Test',
          mode: TableMode.online,
          displayName: 'Mark',
        ),
      );
      expect(error.failure, InviteFailure.unavailable);
      expect(error.diagnosticCode, 'token-refresh');
      expect(apiCalls, 0);
      expect(store.values['dekki.identity.idToken'], 'id-old');

      // Second create: the repeated refresh failure self-heals via a
      // fresh anonymous sign-up and the table is created.
      final created = await services.createTable(
        title: 'Test',
        mode: TableMode.online,
        displayName: 'Mark',
      );
      expect(created.joinCode, 'ABCD-EFGH');
      expect(apiCalls, 1);
      expect(store.values['dekki.identity.idToken'], 'id-new');
    },
  );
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
