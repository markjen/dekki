/// Offline Resume: tables hosted on this device (#576, part of #111).
///
/// When Home's cloud Recent tables list is unavailable — the device
/// is offline — Home lists the tables on this device's embedded host
/// instead: [LocalTableResumer] starts the host if needed (once per
/// app run, through the same [LocalHostRunner] Create → Nearby uses),
/// pairs this device with it over loopback as the paired principal
/// ([pairedLocalToken]), and reads `ListMySessions` against the local
/// host. **Resume** ensures the host is running and reopens the table
/// in the lobby over the local transport (#575), with the Nearby
/// share screen behind Share invite — no internet needed at any step.
///
/// Archived tables are not listed: they cannot be resumed, and local
/// history is not part of this flow. A host that cannot start, a
/// pairing failure, or a refused read all surface as
/// [InviteException] (`unavailable`), like Create → Nearby, so Home
/// can report the failure inline and keep its cloud Retry.
library;

import '../../api/gen/dekki/card/v1/common.pb.dart';
import '../../api/local_tls.dart';
import '../home/home_shell.dart';
import '../join/invite_resolution.dart';
import '../table/live_table.dart';
import 'local_invite_services.dart';
import 'local_live_table.dart';
import 'local_table_read_transport.dart';
import 'nearby_host.dart';
import 'nearby_share_page.dart';
import 'pairing/local_pairing_service.dart' show PinnedClientFactory;
import 'pairing/secure_credential_store.dart';
import 'platform/embedded_host_runner.dart' show localNetworkAddresses;

/// Lists and resumes this device's hosted tables for Home (#576).
final class LocalTableResumer implements LocalTablesFlow {
  /// Creates the resumer over [runner].
  ///
  /// [runner] must be the app run's one embedded-host runner, shared
  /// with Create → Nearby, so the host starts at most once however
  /// the player reaches it. [clientFactory], [credentialStore] and
  /// [addresses] are injection seams; they default to the pinned-TLS
  /// client, secure storage and this device's LAN addresses.
  /// [startTimeout] bounds starting the host and pairing with it.
  LocalTableResumer({
    required this.runner,
    PinnedClientFactory? clientFactory,
    LocalCredentialStore? credentialStore,
    this.addresses = localNetworkAddresses,
    this.startTimeout = const Duration(seconds: 20),
  }) : _clientFactory =
           clientFactory ??
           (({required endpoint, required fingerprint}) =>
               LocalTls.pinnedClient(fingerprint: fingerprint)),
       _credentialStore = credentialStore ?? LocalCredentialStore();

  /// Starts the embedded host, at most once per app run.
  final LocalHostRunner runner;

  /// Lists this device's LAN addresses for the share screen.
  final LocalAddressLister addresses;

  /// How long starting the host and pairing may take before Home
  /// reports the host unavailable instead of loading forever. The
  /// start itself is not cancelled: the runner keeps it, so a later
  /// retry can still succeed once the host is up.
  final Duration startTimeout;

  final PinnedClientFactory _clientFactory;
  final LocalCredentialStore _credentialStore;

  @override
  Future<List<RecentTable>> listLocalTables() async {
    final (host, token) = await _hostAndToken();
    final client = _clientFactory(
      endpoint: host.loopback,
      fingerprint: host.fingerprint,
    );
    try {
      final response = await LocalTableReadTransport(
        endpoint: host.loopback,
        client: client,
      ).listMySessions(token);
      final tables = [
        for (final summary in response.sessions)
          if (summary.sessionId.isNotEmpty &&
              summary.phase != Phase.PHASE_ARCHIVED)
            RecentTable(
              sessionId: summary.sessionId,
              name: summary.title,
              summary: summary.phase == Phase.PHASE_PLAYING
                  ? 'In progress'
                  : 'On this device',
              status: summary.phase == Phase.PHASE_PLAYING
                  ? RecentTableStatus.inHand
                  : RecentTableStatus.waiting,
            ),
      ];
      // In-hand first, as on Home's cloud list; the host's order
      // (newest activity first) holds within each group.
      return [
        ...tables.where((table) => table.status == RecentTableStatus.inHand),
        ...tables.where((table) => table.status != RecentTableStatus.inHand),
      ];
    } on InviteException {
      rethrow;
    } on Object catch (error) {
      throw InviteException(localInviteFailure(error));
    } finally {
      client.close();
    }
  }

  @override
  Future<LiveTableHandle> resumeLocalTable(RecentTable table) async {
    final (host, token) = await _hostAndToken();
    final client = _clientFactory(
      endpoint: host.loopback,
      fingerprint: host.fingerprint,
    );
    try {
      // Read the session as the paired principal before opening the
      // lobby: it confirms the table is still there and carries the
      // join code the Nearby share screen needs (the summary Home
      // listed from does not). A host that cannot answer fails here,
      // on Home, instead of opening a lobby that cannot load.
      final session = await LocalTableReadTransport(
        endpoint: host.loopback,
        client: client,
      ).getSession(table.sessionId, token);
      final joinCode = session.hasJoinCode() ? session.joinCode : '';
      final viewerName = session.members
          .where((member) => member.memberId == session.viewerMemberId)
          .map((member) => member.displayName)
          .firstOrNull;
      final title = session.title.isEmpty ? table.name : session.title;
      return LiveTableHandle(
        sessionId: table.sessionId,
        title: title,
        inviteCode: joinCode.isEmpty ? null : joinCode,
        displayName: viewerName,
        isHost:
            session.viewerMemberId.isNotEmpty &&
            session.viewerMemberId == session.ownerMemberId,
        isNearby: true,
        builder: localLiveTableBuilder(
          endpoint: host.loopback,
          fingerprint: host.fingerprint,
          clientFactory: _clientFactory,
          credentialStore: _credentialStore,
          // Only a member with invite permission holds the code;
          // without one there is no share screen to show, and the
          // lobby hides Share invite rather than offering the
          // online share page for a local table.
          sharePageBuilder: joinCode.isEmpty
              ? null
              : (context) => NearbySharePage(
                  tableTitle: title,
                  joinCode: joinCode,
                  host: host,
                  addresses: addresses,
                  hostName: viewerName,
                ),
        ),
      );
    } on InviteException {
      rethrow;
    } on Object catch (error) {
      throw InviteException(localInviteFailure(error));
    } finally {
      client.close();
    }
  }

  /// The running host and this device's credential on it, starting
  /// and pairing first as needed. A start or pairing failure — or
  /// one that takes longer than [startTimeout], e.g. a platform
  /// channel that never answers — is [InviteFailure.unavailable],
  /// as in Create → Nearby, so Home's local section settles on its
  /// failure state instead of loading forever.
  Future<(LocalHostInfo, String)> _hostAndToken() async {
    try {
      return await _startAndPair().timeout(startTimeout);
    } on InviteException {
      rethrow;
    } on Object catch (error) {
      throw InviteException(localInviteFailure(error));
    }
  }

  Future<(LocalHostInfo, String)> _startAndPair() async {
    final host = await runner.ensureStarted();
    final token = await pairedLocalToken(
      host,
      clientFactory: _clientFactory,
      credentialStore: _credentialStore,
    );
    return (host, token);
  }
}
