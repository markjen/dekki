import 'package:material_ui/material_ui.dart';

import '../history/history_page.dart';
import '../history/history_source.dart';
import '../join/invite_resolution.dart';
import '../join/join_page.dart';
import '../table/live_table.dart';
import 'create_table_page.dart';
import 'recent_tables.dart';

enum _Destination {
  home('Home', Icons.home_outlined),
  table('Table', Icons.table_bar_outlined),
  history('History', Icons.history);

  const _Destination(this.label, this.icon);

  final String label;
  final IconData icon;
}

enum RecentTableStatus { inHand, waiting, finished }

class RecentTable {
  const RecentTable({
    required this.name,
    required this.summary,
    required this.status,
    this.sessionId = '',
  });

  /// Session to reopen in the lobby/table; empty in canned rows.
  final String sessionId;
  final String name;
  final String summary;
  final RecentTableStatus status;
}

/// Tables hosted on this device, for offline Home (#576).
///
/// Home shows these only when the cloud Recent tables list is
/// unavailable: the device may be offline, but a table it hosts
/// itself can still be resumed. The implementation (the local
/// feature) starts this device's embedded host if needed — once per
/// app run — and lists/reopens its tables as the paired principal,
/// so Resume works with no internet. Both calls throw when the host
/// cannot start or answer; Home keeps the cloud error and its Retry
/// alongside either way.
abstract interface class LocalTablesFlow {
  /// The resumable tables on this device's host, in-hand first.
  Future<List<RecentTable>> listLocalTables();

  /// Reopens [table] over this device's host, starting the host
  /// first if needed. The returned handle carries its own builder,
  /// so the lobby and the Table tab stay on the local transport.
  Future<LiveTableHandle> resumeLocalTable(RecentTable table);
}

/// Top-level navigation shell: Home · Table · History.
///
/// Home reads its recent tables from a [RecentTablesSource] — the
/// `ListMySessions` shape (#257), live in staging/prod (#541). The
/// Table tab shows the active table's lobby/table page once Create,
/// Join, or a Recent row opens one.
class HomeShell extends StatefulWidget {
  const HomeShell({
    required this.appName,
    required this.settingsBuilder,
    required this.recentTablesSource,
    this.historySource = const UnavailableHistorySource(),
    this.inviteResolver = const UnavailableInviteServices(),
    this.tableCreator = const UnavailableInviteServices(),
    this.tableJoiner = const UnavailableInviteServices(),
    this.linkBase,
    this.nearbyJoinBuilder,
    this.nearbyCreate,
    this.localTables,
    this.liveTableBuilder,
    this.activeTable,
    this.onActiveTableChanged,
    this.homeSignInEntry,
    this.historySignInEntry,
    super.key,
  });

  final String appName;
  final WidgetBuilder settingsBuilder;
  final RecentTablesSource recentTablesSource;

  /// Base URL for invite join links (#540); threaded to the create flow
  /// so the share invite uses this flavor's play host. Null keeps
  /// `joinLinkForCode`'s prod default.
  final Uri? linkBase;

  /// History reads for the History tab (#99); the app wires the dev
  /// fake in the dev flavor. Defaults to unavailable: the tab shows its
  /// error state rather than fake tables.
  final HistorySource historySource;

  /// Invite collaborators for the create/join flows (#81); the app wires
  /// the dev fakes in the dev flavor.
  final InviteResolver inviteResolver;
  final TableCreator tableCreator;
  final TableJoiner tableJoiner;

  /// Opens the Nearby join screen (the local-network join flow). Null
  /// where nearby play is not offered (web, desktop): Home then shows
  /// no **Join nearby** action.
  final WidgetBuilder? nearbyJoinBuilder;

  /// Create → Nearby on this device's embedded host, or null where the
  /// device cannot host (Create then explains Nearby is unavailable).
  final NearbyCreateFlow? nearbyCreate;

  /// Tables hosted on this device (#576), shown with Resume when the
  /// cloud Recent tables list is unavailable. Null where the device
  /// cannot host: the error state then shows only its Retry.
  final LocalTablesFlow? localTables;

  /// Builds the lobby/table page for Create, Join, Recent rows and
  /// the Table tab (#541). Null keeps the placeholder behaviour.
  final LiveTableBuilder? liveTableBuilder;

  /// The table shown on the Table tab, when the app owns it (a deep
  /// link join lands outside this shell). Null lets the shell track
  /// the last table it opened itself.
  final LiveTableHandle? activeTable;

  /// Notified when the active table changes (opened, left, archived).
  final ValueChanged<LiveTableHandle?>? onActiveTableChanged;

  /// Guest sign-in entry points for the Home and History tabs
  /// (#88). The app passes a builder only while the player is a
  /// guest and a sign-in provider is enabled and configured;
  /// null hides the entry. Opening sign-in from either stays on
  /// the same tab.
  final WidgetBuilder? homeSignInEntry;
  final WidgetBuilder? historySignInEntry;

  @override
  State<HomeShell> createState() => _HomeShellState();
}

class _HomeShellState extends State<HomeShell> {
  _Destination _selected = _Destination.home;
  LiveTableHandle? _activeTable;
  late Future<List<RecentTable>> _recentTables;

  @override
  void initState() {
    super.initState();
    _activeTable = widget.activeTable;
    _recentTables = _loadRecentTables();
  }

  @override
  void didUpdateWidget(HomeShell oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (widget.activeTable != oldWidget.activeTable) {
      _activeTable = widget.activeTable;
    }
  }

  void _setActiveTable(LiveTableHandle? table) {
    if (mounted) setState(() => _activeTable = table);
    widget.onActiveTableChanged?.call(table);
  }

  Future<List<RecentTable>> _loadRecentTables() async {
    final response = await widget.recentTablesSource.listMySessions();
    return response.sessions.map(recentTableFromSummary).toList();
  }

  void _retryRecentTables() {
    // Load outside setState: the async call returns a Future, and a
    // setState closure must not return one.
    final reloaded = _loadRecentTables();
    // The reload can fail before the next frame's FutureBuilder
    // subscribes (e.g. navigating back to Home); ignore() keeps that
    // from surfacing as an unhandled async error, while the
    // FutureBuilder still receives the error for its error state.
    reloaded.ignore();
    setState(() {
      _recentTables = reloaded;
    });
  }

  void _select(int index) {
    setState(() => _selected = _Destination.values[index]);
    if (_selected == _Destination.home) {
      // A table created/joined since the last load belongs in the
      // list; ListMySessions is the source of truth.
      _retryRecentTables();
    }
  }

  Future<void> _openTable(RecentTable table) async {
    final builder = widget.liveTableBuilder;
    switch (table.status) {
      case RecentTableStatus.inHand || RecentTableStatus.waiting:
        if (builder == null || table.sessionId.isEmpty) {
          setState(() => _selected = _Destination.table);
          return;
        }
        // Reopen the live lobby/table (#541) instead of a summary
        // placeholder; it also becomes the Table tab's table.
        final handle = LiveTableHandle(
          sessionId: table.sessionId,
          title: table.name,
          linkBase: widget.linkBase,
        );
        _setActiveTable(handle);
        await Navigator.of(context).push<void>(
          MaterialPageRoute(
            builder: (context) =>
                builder(context, handle, onClosed: () => _setActiveTable(null)),
          ),
        );
        if (mounted) _retryRecentTables();
      case RecentTableStatus.finished:
        setState(() => _selected = _Destination.history);
    }
  }

  /// Resumes a table hosted on this device (#576): the flow starts
  /// the embedded host if needed and returns a handle whose builder
  /// opens the lobby over the local transport. A start failure
  /// throws to the local section, which reports it inline and stays
  /// on Home.
  Future<void> _openLocalTable(RecentTable table) async {
    final flow = widget.localTables;
    if (flow == null) return;
    final handle = await flow.resumeLocalTable(table);
    if (!mounted) return;
    _setActiveTable(handle);
    final builder = handle.builder;
    if (builder == null) {
      setState(() => _selected = _Destination.table);
      return;
    }
    await Navigator.of(context).push<void>(
      MaterialPageRoute(
        builder: (context) =>
            builder(context, handle, onClosed: () => _setActiveTable(null)),
      ),
    );
    if (mounted) _retryRecentTables();
  }

  @override
  Widget build(BuildContext context) {
    return FutureBuilder<List<RecentTable>>(
      future: _recentTables,
      builder: (context, snapshot) =>
          _buildShell(context, _buildBody(snapshot)),
    );
  }

  Widget _buildBody(AsyncSnapshot<List<RecentTable>> recentTables) {
    return switch (_selected) {
      // The primary actions live outside the Recent tables request: Create
      // table and Join table stay visible and usable while the section is
      // loading or awaiting a retry (#469). Only the section itself swaps
      // between its loading, error, and list states.
      _Destination.home => _HomePage(
        recentTablesSection: switch (recentTables.connectionState) {
          // A named live region, not a bare spinner, so a screen
          // reader announces what is loading (#115), as the History
          // and chip-ledger loading states do.
          ConnectionState.waiting || ConnectionState.active => Center(
            child: Semantics(
              container: true,
              liveRegion: true,
              label: 'Loading recent tables',
              excludeSemantics: true,
              child: const CircularProgressIndicator(),
            ),
          ),
          _ when recentTables.hasError => _RecentTablesError(
            onRetry: _retryRecentTables,
            localTables: widget.localTables,
            onResumeLocal: _openLocalTable,
          ),
          _ => _RecentTablesList(
            recentTables: recentTables.data ?? const [],
            onOpenTable: _openTable,
          ),
        },
        inviteResolver: widget.inviteResolver,
        tableCreator: widget.tableCreator,
        tableJoiner: widget.tableJoiner,
        nearbyJoinBuilder: widget.nearbyJoinBuilder,
        nearbyCreate: widget.nearbyCreate,
        linkBase: widget.linkBase,
        liveTableBuilder: widget.liveTableBuilder,
        onTableOpened: _setActiveTable,
        onTableClosed: () => _setActiveTable(null),
        onFlowReturned: _retryRecentTables,
        signInEntry: widget.homeSignInEntry,
      ),
      _Destination.table => _buildTableTab(context),
      _Destination.history => _buildHistoryTab(context),
    };
  }

  Widget _buildTableTab(BuildContext context) {
    final table = _activeTable;
    // A table opened over a local host reopens over that host, not
    // the cloud builder (#575).
    final builder = table?.builder ?? widget.liveTableBuilder;
    if (table == null || builder == null) {
      return const Center(child: Text('No active table'));
    }
    // Keyed by session so switching the active table remounts, and
    // built per mount (see _MountedTableTab): leaving the tab
    // unmounts the page and disposes its read sync, so the page must
    // never be cached in this State across unmounts — a cached page
    // would remount on the disposed sync and sit on "Reconnecting…
    // actions paused" forever (#601 review).
    return _MountedTableTab(
      key: ValueKey('active-table-${table.sessionId}'),
      builder: builder,
      table: table,
      onClosed: () => _setActiveTable(null),
    );
  }

  Widget _buildHistoryTab(BuildContext context) {
    final entry = widget.historySignInEntry;
    final page = HistoryPage(source: widget.historySource);
    if (entry == null) return page;
    // The guest sign-in entry (#88) sits above the history list;
    // signing in from it returns to this same tab.
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Padding(
          padding: const EdgeInsets.fromLTRB(16, 16, 16, 0),
          child: Builder(builder: entry),
        ),
        Expanded(child: page),
      ],
    );
  }

  Widget _buildShell(BuildContext context, Widget body) {
    final wide = MediaQuery.sizeOf(context).width >= 720;
    return Scaffold(
      appBar: AppBar(
        title: Text(
          _selected == _Destination.home ? widget.appName : _selected.label,
        ),
        actions: [
          if (_selected == _Destination.home)
            IconButton(
              tooltip: 'Settings',
              icon: const Icon(Icons.settings_outlined),
              onPressed: () => Navigator.of(
                context,
              ).push<void>(MaterialPageRoute(builder: widget.settingsBuilder)),
            ),
        ],
      ),
      body: wide
          ? Row(
              children: [
                NavigationRail(
                  selectedIndex: _selected.index,
                  onDestinationSelected: _select,
                  labelType: NavigationRailLabelType.all,
                  destinations: [
                    for (final destination in _Destination.values)
                      NavigationRailDestination(
                        icon: Icon(destination.icon),
                        label: Text(destination.label),
                      ),
                  ],
                ),
                const VerticalDivider(width: 1),
                Expanded(child: body),
              ],
            )
          : body,
      bottomNavigationBar: wide
          ? null
          : NavigationBar(
              selectedIndex: _selected.index,
              onDestinationSelected: _select,
              destinations: [
                for (final destination in _Destination.values)
                  NavigationDestination(
                    icon: Icon(destination.icon),
                    label: destination.label,
                  ),
              ],
            ),
    );
  }
}

/// The Table tab's page for one mount.
///
/// The builder creates a fresh read sync, and the page disposes that
/// sync when it unmounts (leaving the tab, Leave/Archive clearing the
/// active table). Building the page once per State — lazily on first
/// build, so the builder gets a fully mounted context — means shell
/// rebuilds reuse the same page and sync, while a remount after
/// switching away (or reopening the same session) builds a fresh page
/// on a live sync instead of reviving the disposed one.
class _MountedTableTab extends StatefulWidget {
  const _MountedTableTab({
    required this.builder,
    required this.table,
    required this.onClosed,
    super.key,
  });

  final LiveTableBuilder builder;
  final LiveTableHandle table;
  final VoidCallback onClosed;

  @override
  State<_MountedTableTab> createState() => _MountedTableTabState();
}

class _MountedTableTabState extends State<_MountedTableTab> {
  Widget? _page;

  @override
  Widget build(BuildContext context) {
    return _page ??= widget.builder(
      context,
      widget.table,
      onClosed: widget.onClosed,
    );
  }
}

class _RecentTablesError extends StatelessWidget {
  const _RecentTablesError({
    required this.onRetry,
    this.localTables,
    this.onResumeLocal,
  });

  final VoidCallback onRetry;

  /// Tables on this device (#576); null hides the local section.
  final LocalTablesFlow? localTables;

  /// Resumes one local table; throws when its host cannot start.
  final Future<void> Function(RecentTable table)? onResumeLocal;

  /// Centered when the section has room; scrolls when the Create/Join
  /// footer leaves less height than the message and Retry need, so Retry
  /// stays reachable on short viewports. The local tables (#576) sit
  /// under the cloud error: offline, they are the tables that can
  /// still be resumed.
  @override
  Widget build(BuildContext context) {
    final local = localTables;
    final resume = onResumeLocal;
    return LayoutBuilder(
      builder: (context, constraints) => SingleChildScrollView(
        padding: const EdgeInsets.symmetric(horizontal: 16),
        child: ConstrainedBox(
          constraints: BoxConstraints(minHeight: constraints.maxHeight),
          child: Center(
            child: Column(
              mainAxisSize: MainAxisSize.min,
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                Semantics(
                  container: true,
                  liveRegion: true,
                  child: const Text(
                    "Couldn't load your recent tables.",
                    textAlign: TextAlign.center,
                  ),
                ),
                const SizedBox(height: 12),
                Center(
                  child: FilledButton(
                    onPressed: onRetry,
                    child: const Text('Retry'),
                  ),
                ),
                if (local != null && resume != null) ...[
                  const SizedBox(height: 24),
                  _LocalTablesSection(flow: local, onResume: resume),
                ],
              ],
            ),
          ),
        ),
      ),
    );
  }
}

/// The tables hosted on this device, under the cloud error (#576).
///
/// Loading the list starts the embedded host (once per app run), so
/// the section shows its own loading and failure states without
/// disturbing the cloud error above it: a host that cannot start
/// says so here, with its own retry, and Create/Join stay usable.
class _LocalTablesSection extends StatefulWidget {
  const _LocalTablesSection({required this.flow, required this.onResume});

  final LocalTablesFlow flow;
  final Future<void> Function(RecentTable table) onResume;

  @override
  State<_LocalTablesSection> createState() => _LocalTablesSectionState();
}

class _LocalTablesSectionState extends State<_LocalTablesSection> {
  late Future<List<RecentTable>> _tables;

  /// The table whose Resume is in flight; disables every Resume so a
  /// double tap cannot start the host twice or push two lobbies.
  String? _resumingId;

  /// Why the last Resume failed, shown inline under the list.
  String? _resumeError;

  @override
  void initState() {
    super.initState();
    _tables = widget.flow.listLocalTables();
  }

  void _retry() {
    final reloaded = widget.flow.listLocalTables();
    // As with Recent tables: ignore() keeps a failure that lands
    // before the FutureBuilder subscribes from going unhandled.
    reloaded.ignore();
    setState(() {
      _tables = reloaded;
      _resumeError = null;
    });
  }

  Future<void> _resume(RecentTable table) async {
    setState(() {
      _resumingId = table.sessionId;
      _resumeError = null;
    });
    try {
      await widget.onResume(table);
    } on Object {
      if (mounted) {
        setState(() {
          _resumeError =
              "Couldn't reopen that table. This device's host "
              'could not start.';
        });
      }
      return;
    } finally {
      if (mounted) setState(() => _resumingId = null);
    }
    // Back from the lobby: the table may have been archived or
    // finished meanwhile, so list again.
    if (mounted) _retry();
  }

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    return Column(
      key: const ValueKey('home-local-tables'),
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        // A heading, so screen-reader heading navigation can reach
        // the section (#115), as in Settings and History.
        Semantics(
          header: true,
          child: Text(
            'Tables on this device',
            style: theme.textTheme.titleMedium,
          ),
        ),
        const SizedBox(height: 8),
        FutureBuilder<List<RecentTable>>(
          future: _tables,
          builder: (context, snapshot) {
            if (snapshot.connectionState == ConnectionState.waiting ||
                snapshot.connectionState == ConnectionState.active) {
              // One live stop naming the wait, with the spinner
              // excluded, instead of an unlabelled spinner beside
              // plain text (#115).
              return Semantics(
                container: true,
                liveRegion: true,
                label: "Starting this device's host…",
                excludeSemantics: true,
                child: const Row(
                  children: [
                    SizedBox(
                      width: 20,
                      height: 20,
                      child: CircularProgressIndicator(strokeWidth: 2),
                    ),
                    SizedBox(width: 12),
                    Expanded(child: Text("Starting this device's host…")),
                  ],
                ),
              );
            }
            if (snapshot.hasError) {
              return Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Semantics(
                    container: true,
                    liveRegion: true,
                    child: const Text("Couldn't start this device's host."),
                  ),
                  const SizedBox(height: 8),
                  OutlinedButton(
                    onPressed: _retry,
                    child: const Text('Try again'),
                  ),
                ],
              );
            }
            final tables = snapshot.data ?? const <RecentTable>[];
            if (tables.isEmpty) {
              return const Text('No tables on this device.');
            }
            return Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                for (final table in tables)
                  Card(
                    child: ListTile(
                      // The avatar initial is decoration beside the
                      // name; without this it merges into the row's
                      // label as a gibberish prefix
                      // ("F\nFriday cards\nIn progress") for screen
                      // readers (#115), as in the lobby rows.
                      leading: ExcludeSemantics(
                        child: CircleAvatar(
                          child: Text(
                            table.name.isEmpty
                                ? '?'
                                : table.name.characters.first,
                          ),
                        ),
                      ),
                      title: Text(table.name),
                      subtitle: Text(table.summary),
                      trailing: switch (table.status) {
                        RecentTableStatus.inHand => FilledButton(
                          key: ValueKey('home-local-resume-${table.sessionId}'),
                          onPressed: _resumingId == null
                              ? () => _resume(table)
                              : null,
                          // Name the table: a bare "Rejoin" on every
                          // row is indistinguishable in a list (#115).
                          child: Text(
                            'Rejoin',
                            semanticsLabel: 'Rejoin ${table.name}',
                          ),
                        ),
                        _ => OutlinedButton(
                          key: ValueKey('home-local-resume-${table.sessionId}'),
                          onPressed: _resumingId == null
                              ? () => _resume(table)
                              : null,
                          child: Text(
                            'Resume',
                            semanticsLabel: 'Resume ${table.name}',
                          ),
                        ),
                      },
                    ),
                  ),
              ],
            );
          },
        ),
        if (_resumeError case final error?) ...[
          const SizedBox(height: 8),
          Semantics(
            container: true,
            liveRegion: true,
            child: Text(
              error,
              style: TextStyle(color: theme.colorScheme.error),
            ),
          ),
        ],
      ],
    );
  }
}

class _HomePage extends StatelessWidget {
  const _HomePage({
    required this.recentTablesSection,
    required this.inviteResolver,
    required this.tableCreator,
    required this.tableJoiner,
    this.linkBase,
    this.nearbyJoinBuilder,
    this.nearbyCreate,
    this.liveTableBuilder,
    this.onTableOpened,
    this.onTableClosed,
    this.onFlowReturned,
    this.signInEntry,
  });

  /// The Recent tables section: loading spinner, retryable error, or the
  /// table list. The section swaps independently of the Create/Join
  /// actions below it (#469).
  final Widget recentTablesSection;
  final InviteResolver inviteResolver;
  final TableCreator tableCreator;
  final TableJoiner tableJoiner;

  /// Base URL for invite join links (#540), passed to the create flow.
  final Uri? linkBase;

  /// Opens the Nearby join screen; null hides **Join nearby**.
  final WidgetBuilder? nearbyJoinBuilder;

  /// Create → Nearby, passed to the create flow.
  final NearbyCreateFlow? nearbyCreate;

  /// Lobby/table builder for Create and Join (#541).
  final LiveTableBuilder? liveTableBuilder;

  /// Notified when Create/Join opens a table (Table tab).
  final LiveTableOpened? onTableOpened;

  /// Notified after Leave/Archive in the lobby (clears Table tab).
  final VoidCallback? onTableClosed;

  /// Called when a Create/Join flow returns, to refresh Recent tables.
  final VoidCallback? onFlowReturned;

  /// Guest sign-in entry (#88), shown above the Create/Join
  /// actions; null hides it.
  final WidgetBuilder? signInEntry;

  @override
  Widget build(BuildContext context) {
    final nearby = nearbyJoinBuilder;
    return Align(
      alignment: Alignment.topCenter,
      child: ConstrainedBox(
        constraints: const BoxConstraints(maxWidth: 640),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Expanded(child: recentTablesSection),
            if (signInEntry != null)
              Padding(
                padding: const EdgeInsets.fromLTRB(16, 0, 16, 8),
                child: Builder(builder: signInEntry!),
              ),
            SafeArea(
              top: false,
              minimum: const EdgeInsets.all(16),
              child: Wrap(
                alignment: WrapAlignment.end,
                spacing: 8,
                runSpacing: 8,
                children: [
                  if (nearby != null)
                    OutlinedButton.icon(
                      key: const ValueKey('home-join-nearby'),
                      onPressed: () =>
                          Navigator.of(context)
                              .push<void>(MaterialPageRoute(builder: nearby)),
                      icon: const Icon(Icons.wifi_tethering),
                      label: const Text('Join nearby'),
                    ),
                  FilledButton.tonal(
                    onPressed: () async {
                      await Navigator.of(context).push<void>(
                        MaterialPageRoute(
                          builder: (context) => JoinPage(
                            inviteResolver: inviteResolver,
                            tableJoiner: tableJoiner,
                            liveTableBuilder: liveTableBuilder,
                            onTableOpened: onTableOpened,
                            onTableClosed: onTableClosed,
                          ),
                        ),
                      );
                      onFlowReturned?.call();
                    },
                    child: const Text('Join table'),
                  ),
                  FilledButton.icon(
                    onPressed: () async {
                      await Navigator.of(context).push<void>(
                        MaterialPageRoute(
                          builder: (context) => CreateTablePage(
                            tableCreator: tableCreator,
                            linkBase: linkBase,
                            nearby: nearbyCreate,
                            liveTableBuilder: liveTableBuilder,
                            onTableOpened: onTableOpened,
                            onTableClosed: onTableClosed,
                          ),
                        ),
                      );
                      onFlowReturned?.call();
                    },
                    icon: const Icon(Icons.add),
                    label: const Text('Create table'),
                  ),
                ],
              ),
            ),
          ],
        ),
      ),
    );
  }
}

/// The Recent tables list: heading, empty state, and one row per table
/// with its Rejoin/Resume/View action.
class _RecentTablesList extends StatelessWidget {
  const _RecentTablesList({
    required this.recentTables,
    required this.onOpenTable,
  });

  final List<RecentTable> recentTables;
  final ValueChanged<RecentTable> onOpenTable;

  @override
  Widget build(BuildContext context) {
    final tables = [
      ...recentTables.where(
        (table) => table.status == RecentTableStatus.inHand,
      ),
      ...recentTables.where(
        (table) => table.status != RecentTableStatus.inHand,
      ),
    ];
    return ListView(
      padding: const EdgeInsets.all(16),
      children: [
        // A heading, so screen-reader heading navigation can reach
        // the section (#115), as in Settings and History.
        Semantics(
          header: true,
          child: Text(
            'Recent tables',
            style: Theme.of(context).textTheme.titleLarge,
          ),
        ),
        const SizedBox(height: 8),
        if (tables.isEmpty) const ListTile(title: Text('No recent tables')),
        for (final table in tables)
          Card(
            child: ListTile(
              // Avatar initial excluded as in the on-device rows
              // above (#115).
              leading: ExcludeSemantics(
                child: CircleAvatar(
                  child: Text(
                    table.name.isEmpty ? '?' : table.name.characters.first,
                  ),
                ),
              ),
              title: Text(table.name),
              subtitle: Text(table.summary),
              trailing: switch (table.status) {
                RecentTableStatus.inHand => FilledButton(
                  onPressed: () => onOpenTable(table),
                  // Name the table, as in the on-device rows (#115).
                  child: Text('Rejoin', semanticsLabel: 'Rejoin ${table.name}'),
                ),
                RecentTableStatus.waiting => OutlinedButton(
                  onPressed: () => onOpenTable(table),
                  child: Text('Resume', semanticsLabel: 'Resume ${table.name}'),
                ),
                RecentTableStatus.finished => TextButton(
                  onPressed: () => onOpenTable(table),
                  child: Text('View', semanticsLabel: 'View ${table.name}'),
                ),
              },
            ),
          ),
      ],
    );
  }
}
