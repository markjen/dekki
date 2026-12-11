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
    this.liveTableBuilder,
    this.activeTable,
    this.onActiveTableChanged,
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

  /// Builds the lobby/table page for Create, Join, Recent rows and
  /// the Table tab (#541). Null keeps the placeholder behaviour.
  final LiveTableBuilder? liveTableBuilder;

  /// The table shown on the Table tab, when the app owns it (a deep
  /// link join lands outside this shell). Null lets the shell track
  /// the last table it opened itself.
  final LiveTableHandle? activeTable;

  /// Notified when the active table changes (opened, left, archived).
  final ValueChanged<LiveTableHandle?>? onActiveTableChanged;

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
          ConnectionState.waiting || ConnectionState.active => const Center(
            child: CircularProgressIndicator(),
          ),
          _ when recentTables.hasError => _RecentTablesError(
            onRetry: _retryRecentTables,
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
      ),
      _Destination.table => _buildTableTab(context),
      _Destination.history => HistoryPage(source: widget.historySource),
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
  const _RecentTablesError({required this.onRetry});

  final VoidCallback onRetry;

  /// Centered when the section has room; scrolls when the Create/Join
  /// footer leaves less height than the message and Retry need, so Retry
  /// stays reachable on short viewports.
  @override
  Widget build(BuildContext context) {
    return LayoutBuilder(
      builder: (context, constraints) => SingleChildScrollView(
        padding: const EdgeInsets.symmetric(horizontal: 16),
        child: ConstrainedBox(
          constraints: BoxConstraints(minHeight: constraints.maxHeight),
          child: Center(
            child: Column(
              mainAxisSize: MainAxisSize.min,
              children: [
                Semantics(
                  container: true,
                  liveRegion: true,
                  child: const Text("Couldn't load your recent tables."),
                ),
                const SizedBox(height: 12),
                FilledButton(onPressed: onRetry, child: const Text('Retry')),
              ],
            ),
          ),
        ),
      ),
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
        Text('Recent tables', style: Theme.of(context).textTheme.titleLarge),
        const SizedBox(height: 8),
        if (tables.isEmpty) const ListTile(title: Text('No recent tables')),
        for (final table in tables)
          Card(
            child: ListTile(
              leading: CircleAvatar(
                child: Text(
                  table.name.isEmpty ? '?' : table.name.characters.first,
                ),
              ),
              title: Text(table.name),
              subtitle: Text(table.summary),
              trailing: switch (table.status) {
                RecentTableStatus.inHand => FilledButton(
                  onPressed: () => onOpenTable(table),
                  child: const Text('Rejoin'),
                ),
                RecentTableStatus.waiting => OutlinedButton(
                  onPressed: () => onOpenTable(table),
                  child: const Text('Resume'),
                ),
                RecentTableStatus.finished => TextButton(
                  onPressed: () => onOpenTable(table),
                  child: const Text('View'),
                ),
              },
            ),
          ),
      ],
    );
  }
}
