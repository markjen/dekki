/// Joining a table on a paired local host (#103).
///
/// Pairing leaves the client with a reconnect credential for the host
/// pinned by its fingerprint, but not with a seat at any table. To
/// join, the client presents that credential as its bearer token and
/// calls the same `ResolveInvite` / `JoinSession` RPCs the cloud
/// service serves, over the pinned-TLS client.
library;

import 'package:http/http.dart' as http;

import '../../../api/gen/dekki/card/v1/table.pb.dart';
import '../../../api/transport/invite_client.dart';
import '../../join/invite_code.dart';
import 'secure_credential_store.dart';

/// Why a local join could not start.
enum LocalJoinFailure {
  /// No credential is stored for this host: pair first.
  notPaired,

  /// The typed invite code does not parse.
  invalidCode,
}

/// A local join that could not start. RPC failures surface as
/// [InviteConnectError] instead.
final class LocalJoinException implements Exception {
  /// Creates the exception.
  const LocalJoinException(this.failure);

  /// Why the join could not start.
  final LocalJoinFailure failure;

  @override
  String toString() => 'LocalJoinException(${failure.name})';
}

/// Resolves and joins invites on one paired local host.
final class LocalJoinService {
  /// Creates the service for the host at [endpoint], pinned by
  /// [fingerprint]. [client] must be the pinned-TLS client for that
  /// host (`LocalTls.pinnedClient`).
  LocalJoinService({
    required this.endpoint,
    required this.fingerprint,
    required this.client,
    required this.credentialStore,
  });

  /// The host's HTTPS endpoint.
  final Uri endpoint;

  /// The host fingerprint the credential is stored under.
  final String fingerprint;

  /// The pinned-TLS client for this host.
  final http.Client client;

  /// Where the pairing credential for [fingerprint] is stored.
  final LocalCredentialStore credentialStore;

  /// Whether a credential is stored for this host.
  Future<bool> get isPaired async =>
      await credentialStore.read(fingerprint) != null;

  /// Looks up the table [code] opens on this host, as the paired
  /// principal.
  Future<ResolveInviteResponse> resolve(String code) async {
    final normalized = _normalize(code);
    return resolveInvite(
      client,
      endpoint,
      request: ResolveInviteRequest(joinCode: normalized),
      token: await _token(),
    );
  }

  /// Joins the table [code] opens on this host as [displayName].
  ///
  /// [requestId] is the idempotency key: a retry after a lost
  /// response must reuse it, so the host replays the join instead of
  /// treating it as a second one. It defaults to a fresh
  /// [newInviteRequestId].
  Future<JoinSessionResponse> join(
    String code, {
    required String displayName,
    String? requestId,
  }) async {
    final normalized = _normalize(code);
    return joinSession(
      client,
      endpoint,
      request: JoinSessionRequest(
        requestId: requestId ?? newInviteRequestId(),
        joinCode: normalized,
        displayName: displayName,
      ),
      token: await _token(),
    );
  }

  String _normalize(String code) {
    final normalized = normalizeInviteCode(code);
    if (normalized == null) {
      throw const LocalJoinException(LocalJoinFailure.invalidCode);
    }
    return normalized;
  }

  Future<String> _token() async {
    final stored = await credentialStore.read(fingerprint);
    if (stored == null) {
      throw const LocalJoinException(LocalJoinFailure.notPaired);
    }
    return stored.credential;
  }
}
