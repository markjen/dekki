import 'package:material_ui/material_ui.dart';

import '../history/history_page.dart';
import '../history/history_source.dart';
import '../join/invite_resolution.dart';
import '../join/join_page.dart';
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
  });

  final String name;
  final String summary;
  final RecentTableStatus status;
}

/// Top-level navigation shell: Home · Table · History.
///
/// Home reads its recent tables from a [RecentTablesSource] — the
/// `ListMySessions` shape from the sync layer (#67) — so the rows update
/// once the table service (#73) lands without changing this widget.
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

  @override
  State<HomeShell> createState() => _HomeShellState();
}

class _HomeShellState extends State<HomeShell> {
  _Destination _selected = _Destination.home;
  RecentTable? _currentTable;
  late Future<List<RecentTable>> _recentTables;

  @override
  void initState() {
    super.initState();
    _recentTables = _loadRecentTables();
  }

  Future<List<RecentTable>> _loadRecentTables() async {
    final response = await widget.recentTablesSource.listMySessions();
    return response.sessions.map(recentTableFromSummary).toList();
  }

  void _retryRecentTables() {
    // Load outside setState: the async call returns a Future, and a
    // setState closure must not return one.
    final reloaded = _loadRecentTables();
    setState(() {
      _recentTables = reloaded;
    });
  }

  void _select(int index) =>
      setState(() => _selected = _Destination.values[index]);

  void _openTable(RecentTable table) {
    switch (table.status) {
      case RecentTableStatus.inHand:
        Navigator.of(context).push<void>(
          MaterialPageRoute(
            builder: (context) => Scaffold(
              appBar: AppBar(title: Text(table.name)),
              body: Center(child: Text(table.summary)),
            ),
          ),
        );
      case RecentTableStatus.waiting:
        setState(() {
          _currentTable = table;
          _selected = _Destination.table;
        });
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
      ),
      _Destination.table => Center(
        child: Text(_currentTable?.name ?? 'No active table'),
      ),
      _Destination.history => HistoryPage(source: widget.historySource),
    };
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
                    onPressed: () => Navigator.of(context).push<void>(
                      MaterialPageRoute(
                        builder: (context) => JoinPage(
                          inviteResolver: inviteResolver,
                          tableJoiner: tableJoiner,
                        ),
                      ),
                    ),
                    child: const Text('Join table'),
                  ),
                  FilledButton.icon(
                    onPressed: () => Navigator.of(context).push<void>(
                      MaterialPageRoute(
                        builder: (context) => CreateTablePage(
                          tableCreator: tableCreator,
                          linkBase: linkBase,
                          nearby: nearbyCreate,
                        ),
                      ),
                    ),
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
