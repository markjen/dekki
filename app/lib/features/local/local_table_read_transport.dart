/// Table reads over a paired local host (#575, part of #111).
///
/// [LocalTableReadTransport] serves `TableReadSync` from the host at
/// `https://<host:port>` over the pinned-TLS client, with this device's
/// pairing credential as the bearer token ([LocalTableTokens]):
///
/// * `getSession` is `GetSession`;
/// * `readEvents` is `ReadEvents`;
/// * `readHead` is `GetSession`'s event cursor and state version (the
///   local host has no separate head read).
///
/// Failures map onto [TableReadFailure] so the existing banners apply:
/// a host that cannot be reached (connection refused or reset, timeout,
/// a TLS pin failure) is [TableReadFailure.hostUnavailable], which the
/// lobby and table show as "Waiting for host", keeping the table
/// visible and frozen. A refused credential (401) is
/// [TableReadFailure.authExpired]; anything else is
/// [TableReadFailure.unavailable].
library;

import 'dart:async';
import 'dart:convert';

import 'package:fixnum/fixnum.dart';
import 'package:http/http.dart' as http;
import 'package:protobuf/protobuf.dart';

import '../../api/gen/dekki/card/v1/history.pb.dart';
import '../../api/gen/dekki/card/v1/table.pb.dart';
import '../../api/local_tls_error.dart';
import '../../api/table_read_sync.dart';
import 'pairing/secure_credential_store.dart';

/// Reads a table from a paired local host.
final class LocalTableReadTransport implements TableReadTransport {
  /// Creates the transport for the host at [endpoint] over [client]
  /// (a pinned-TLS client for that host).
  LocalTableReadTransport({
    required this.endpoint,
    required this.client,
    this.timeout = const Duration(seconds: 5),
  });

  /// The host endpoint, `https://<host:port>`.
  final Uri endpoint;

  /// The pinned-TLS client for the host.
  final http.Client client;

  /// How long one call may take before the host counts as unreachable.
  final Duration timeout;

  @override
  Future<SessionView> getSession(String sessionId, String? token) async {
    final response = await _call(
      'GetSession',
      GetSessionRequest(sessionId: sessionId),
      GetSessionResponse(),
      token,
    );
    if (!response.hasSession()) throw TableReadFailure.unavailable;
    return response.session;
  }

  @override
  Future<ReadEventsResponse> readEvents(
    ReadEventsRequest request,
    String? token,
  ) => _call('ReadEvents', request, ReadEventsResponse(), token);

  @override
  Future<({Int64 cursor, Int64 version})> readHead(
    String sessionId,
    String? token,
  ) async {
    final session = await getSession(sessionId, token);
    return (cursor: session.eventCursor, version: session.stateVersion);
  }

  Future<T> _call<T extends GeneratedMessage>(
    String method,
    GeneratedMessage request,
    T response,
    String? token,
  ) async {
    final http.Response reply;
    try {
      reply = await client
          .post(
            endpoint.resolve('/dekki.card.v1.CardTableService/$method'),
            headers: {
              'Content-Type': 'application/json',
              'Connect-Protocol-Version': '1',
              if (token != null && token.isNotEmpty)
                'Authorization': 'Bearer $token',
            },
            body: jsonEncode(request.toProto3Json()),
          )
          .timeout(timeout);
    } on TimeoutException {
      throw TableReadFailure.hostUnavailable;
    } on LocalTlsRejected {
      throw TableReadFailure.hostUnavailable;
    } on http.ClientException {
      throw TableReadFailure.hostUnavailable;
    }
    switch (reply.statusCode) {
      case 200:
        try {
          final decoded = jsonDecode(utf8.decode(reply.bodyBytes));
          if (decoded is! Map<String, dynamic>) {
            throw TableReadFailure.unavailable;
          }
          return response..mergeFromProto3Json(decoded);
        } on FormatException {
          throw TableReadFailure.unavailable;
        }
      case 401:
        throw TableReadFailure.authExpired;
      case 502 || 503 || 504:
        throw TableReadFailure.hostUnavailable;
      default:
        throw TableReadFailure.unavailable;
    }
  }
}

/// This device's pairing credential for the host with [fingerprint].
///
/// Local credentials are not refreshed: a refresh re-reads the store,
/// so a re-pair elsewhere in the app is picked up. With no credential
/// stored, the token is null and the host refuses the read
/// ([TableReadFailure.authExpired]).
final class LocalTableTokens implements TableTokenProvider {
  /// Creates the provider.
  LocalTableTokens({required this.fingerprint, required this.store});

  /// The host's fingerprint.
  final String fingerprint;

  /// Where pairing stored the credential.
  final LocalCredentialStore store;

  @override
  Future<String?> token({required bool refresh}) async =>
      (await store.read(fingerprint))?.credential;
}
