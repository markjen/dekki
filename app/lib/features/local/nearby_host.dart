/// Create → Nearby: run the embedded host and create the table on it
/// (#111, over the #104 host).
///
/// Creating a Nearby table starts the embedded host once per app run
/// ([LocalHostRunner]), pairs this device with it over loopback using
/// the host's own local code and fingerprint (the QR trust path: the
/// pin is the fingerprint the host just reported), then calls
/// `CreateSession` on it as the paired principal. The host keeps
/// running for the rest of the app run so nearby players can pair and
/// join; it advertises itself over mDNS.
///
/// The create call carries the screen's `request_id`, so a retry after
/// a lost response replays the original table instead of creating a
/// second one, exactly as online.
library;

import 'dart:async';

import '../../api/gen/dekki/card/v1/table.pb.dart';
import '../../api/local_tls.dart';
import '../../api/transport/invite_client.dart';
import '../join/invite_resolution.dart';
import '../join/table_service_invite_services.dart'
    show defaultGuestDisplayName;
import 'local_invite_services.dart';
import 'pairing/local_pairing_service.dart';
import 'pairing/qr_payload.dart';
import 'pairing/secure_credential_store.dart';

/// A running embedded host: what clients need to reach and pin it.
final class LocalHostInfo {
  /// Creates the info.
  const LocalHostInfo({
    required this.port,
    required this.fingerprint,
    required this.localCode,
  });

  /// The HTTPS port the host listens on (all interfaces).
  final int port;

  /// Lowercase hex SHA-256 of the host public key.
  final String fingerprint;

  /// The pairing code shown to nearby players.
  final String localCode;

  /// The loopback endpoint this device uses to reach its own host.
  Uri get loopback => Uri.parse('https://127.0.0.1:$port');

  /// The pairing QR payload for [address] (this device's LAN address).
  LocalPairQrPayload qrFor(String address) => LocalPairQrPayload(
    host: address.contains(':') ? '[$address]:$port' : '$address:$port',
    fingerprint: fingerprint,
    code: localCode,
  );
}

/// Starts the embedded host, at most once per app run.
abstract interface class LocalHostRunner {
  /// Starts the host if it is not running and returns its info.
  Future<LocalHostInfo> ensureStarted();
}

/// Creates Nearby tables on this device's embedded host.
final class NearbyTableCreator implements TableCreator {
  /// Creates the creator over [runner].
  ///
  /// [clientFactory] and [credentialStore] are injection seams; they
  /// default to the pinned-TLS client and secure storage.
  /// [startTimeout] bounds starting the host and pairing with it.
  NearbyTableCreator({
    required this.runner,
    PinnedClientFactory? clientFactory,
    LocalCredentialStore? credentialStore,
    this.startTimeout = const Duration(seconds: 20),
  }) : _clientFactory =
           clientFactory ??
           (({required endpoint, required fingerprint}) =>
               LocalTls.pinnedClient(fingerprint: fingerprint)),
       _credentialStore = credentialStore ?? LocalCredentialStore();

  /// Starts the host.
  final LocalHostRunner runner;

  /// How long starting the host and pairing may take before Create
  /// reports the host unavailable instead of creating forever, as
  /// offline Resume does. The start itself is not cancelled: the
  /// runner keeps it, so a later retry can still succeed once the
  /// host is up.
  final Duration startTimeout;

  final PinnedClientFactory _clientFactory;
  final LocalCredentialStore _credentialStore;

  /// The host the last successful create ran on, for the share screen.
  LocalHostInfo? get host => _host;
  LocalHostInfo? _host;

  @override
  Future<CreatedTable> createTable({
    required String title,
    required TableMode mode,
    required String displayName,
    String? requestId,
  }) async {
    if (mode != TableMode.nearby) {
      throw const InviteException(InviteFailure.unavailable);
    }
    // A failed create keeps no host: forget any earlier host so [host]
    // only ever reports the host of the last successful create.
    _host = null;
    try {
      final (host, token) = await _startAndPair().timeout(startTimeout);
      final client = _clientFactory(
        endpoint: host.loopback,
        fingerprint: host.fingerprint,
      );
      try {
        final response = await createSession(
          client,
          host.loopback,
          request: CreateSessionRequest(
            requestId: requestId ?? newInviteRequestId(),
            title: title,
            displayName: displayName.trim().isEmpty
                ? defaultGuestDisplayName
                : displayName,
          ),
          token: token,
        );
        if (!response.hasSession() ||
            response.session.sessionId.isEmpty ||
            response.joinCode.isEmpty) {
          throw const InviteException(InviteFailure.unavailable);
        }
        _host = host;
        return CreatedTable(
          sessionId: response.session.sessionId,
          title: response.session.title,
          joinCode: response.joinCode,
          mode: TableMode.nearby,
        );
      } finally {
        client.close();
      }
    } on InviteException {
      rethrow;
    } on Object catch (error) {
      throw InviteException(localInviteFailure(error));
    }
  }

  Future<(LocalHostInfo, String)> _startAndPair() async {
    final host = await runner.ensureStarted();
    final token = await _pairedToken(host);
    return (host, token);
  }

  /// This device's credential on its own host, pairing first if none
  /// is stored.
  Future<String> _pairedToken(LocalHostInfo host) => pairedLocalToken(
    host,
    clientFactory: _clientFactory,
    credentialStore: _credentialStore,
  );
}

/// This device's credential on its own [host], pairing first if none
/// is stored.
///
/// Pairing runs over loopback with the host's own code and pin (the QR
/// trust path), so the paired principal is the one Create → Nearby
/// created tables as — the principal offline Resume lists and reopens
/// them as (#576). Throws [InviteException] (`unavailable`) when
/// pairing stores no credential.
Future<String> pairedLocalToken(
  LocalHostInfo host, {
  required PinnedClientFactory clientFactory,
  required LocalCredentialStore credentialStore,
}) async {
  final stored = await credentialStore.read(host.fingerprint);
  if (stored != null) return stored.credential;
  final pairing = pairingFromQr(
    LocalPairQrPayload(
      host: '127.0.0.1:${host.port}',
      fingerprint: host.fingerprint,
      code: host.localCode,
    ),
    clientFactory: clientFactory,
    credentialStore: credentialStore,
  );
  try {
    await pairing.pair(code: host.localCode);
  } finally {
    pairing.close();
  }
  final paired = await credentialStore.read(host.fingerprint);
  if (paired == null) {
    throw const InviteException(InviteFailure.unavailable);
  }
  return paired.credential;
}
