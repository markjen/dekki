/// The lobby and table over a paired local host (#575, part of #111).
///
/// [localLiveTableBuilder] is the local counterpart of the online
/// `LiveTableBuilder` (#541): it builds the same lobby-or-table page
/// ([LiveTablePage]) over [LocalTableReadTransport] — `GetSession`,
/// `ReadEvents` and `ApplyCommand` against `https://<host:port>` with
/// the paired credential — so the creator (Create → Nearby) and
/// joiners (Join nearby) land in the lobby instead of stopping at the
/// share screen or a join confirmation. An unreachable host maps to
/// `hostUnavailable`, and the page shows the existing "Waiting for
/// host" banner, kept visible and frozen.
///
/// The handle is marked Nearby (`LiveTableHandle.isNearby`, set by the
/// create/join pages from this builder's flow), so under the
/// hold-to-peek default (`HoldToPeek.nearby`) the table keeps cards
/// face down until held; a saved Always or Never overrides that
/// (#775).
library;

import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';

import '../../api/local_tls.dart';
import '../../api/table_command_sync.dart';
import '../../api/table_read_sync.dart';
import '../table/live_table.dart';
import 'local_table_read_transport.dart';
import 'pairing/local_pairing_service.dart' show PinnedClientFactory;
import 'pairing/secure_credential_store.dart';

/// Builds the lobby/table page for a table on the paired host at
/// [endpoint], pinned by [fingerprint].
///
/// [clientFactory] and [credentialStore] are injection seams; they
/// default to the pinned-TLS client and secure storage.
/// [sharePageBuilder], when given, is what the lobby's Share invite
/// opens — the creator passes the Nearby share screen (pairing QR and
/// host code), which a joiner does not hold.
LiveTableBuilder localLiveTableBuilder({
  required Uri endpoint,
  required String fingerprint,
  PinnedClientFactory? clientFactory,
  LocalCredentialStore? credentialStore,
  WidgetBuilder? sharePageBuilder,
}) {
  final factory =
      clientFactory ??
      (({required endpoint, required fingerprint}) =>
          LocalTls.pinnedClient(fingerprint: fingerprint));
  final store = credentialStore ?? LocalCredentialStore();
  return (context, table, {onClosed}) => _LocalLiveTablePage(
    table: table,
    onClosed: onClosed,
    endpoint: endpoint,
    fingerprint: fingerprint,
    clientFactory: factory,
    credentialStore: store,
    sharePageBuilder: sharePageBuilder,
  );
}

/// Owns the pinned client and the read/command sync pair for one
/// local table; disposing the page closes the client (the inner
/// [LiveTablePage] disposes the read sync).
class _LocalLiveTablePage extends StatefulWidget {
  const _LocalLiveTablePage({
    required this.table,
    required this.endpoint,
    required this.fingerprint,
    required this.clientFactory,
    required this.credentialStore,
    this.onClosed,
    this.sharePageBuilder,
  });

  final LiveTableHandle table;
  final Uri endpoint;
  final String fingerprint;
  final PinnedClientFactory clientFactory;
  final LocalCredentialStore credentialStore;
  final VoidCallback? onClosed;
  final WidgetBuilder? sharePageBuilder;

  @override
  State<_LocalLiveTablePage> createState() => _LocalLiveTablePageState();
}

class _LocalLiveTablePageState extends State<_LocalLiveTablePage> {
  late final http.Client _client;
  late final TableReadSync _sync;
  late final TableCommandSync _commands;

  @override
  void initState() {
    super.initState();
    _client = widget.clientFactory(
      endpoint: widget.endpoint,
      fingerprint: widget.fingerprint,
    );
    final transport = LocalTableReadTransport(
      endpoint: widget.endpoint,
      client: _client,
    );
    final tokens = LocalTableTokens(
      fingerprint: widget.fingerprint,
      store: widget.credentialStore,
    );
    _sync = TableReadSync(
      sessionId: widget.table.sessionId,
      transport: transport,
      tokens: tokens,
    );
    _commands = TableCommandSync(
      reads: _sync,
      transport: transport,
      tokens: tokens,
    );
  }

  @override
  void dispose() {
    // Stop polling before closing the client so no read is started
    // against a closed client; the inner page disposes the sync.
    _sync.hide();
    _client.close();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => LiveTablePage(
    table: widget.table,
    sync: _sync,
    commands: _commands,
    onClosed: widget.onClosed,
    sharePageBuilder: widget.sharePageBuilder,
  );
}
