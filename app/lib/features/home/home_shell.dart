import 'package:material_ui/material_ui.dart';

import '../../app/router.dart';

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

class HomeShell extends StatefulWidget {
  const HomeShell({
    required this.appName,
    required this.settingsBuilder,
    this.recentTables = const [],
    super.key,
  });

  final String appName;
  final WidgetBuilder settingsBuilder;
  final List<RecentTable> recentTables;

  @override
  State<HomeShell> createState() => _HomeShellState();
}

class _HomeShellState extends State<HomeShell> {
  _Destination _selected = _Destination.home;
  RecentTable? _currentTable;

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
    final wide = MediaQuery.sizeOf(context).width >= 720;
    final body = switch (_selected) {
      _Destination.home => _HomePage(
        recentTables: widget.recentTables,
        onOpenTable: _openTable,
      ),
      _Destination.table => Center(
        child: Text(_currentTable?.name ?? 'No active table'),
      ),
      _Destination.history =>
        widget.recentTables.any(
              (table) => table.status == RecentTableStatus.finished,
            )
            ? ListView(
                children: [
                  for (final table in widget.recentTables)
                    if (table.status == RecentTableStatus.finished)
                      ListTile(
                        title: Text(table.name),
                        subtitle: Text(table.summary),
                      ),
                ],
              )
            : const Center(child: Text('No finished tables')),
    };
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

class _HomePage extends StatelessWidget {
  const _HomePage({required this.recentTables, required this.onOpenTable});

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
    return Align(
      alignment: Alignment.topCenter,
      child: ConstrainedBox(
        constraints: const BoxConstraints(maxWidth: 640),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Expanded(
              child: ListView(
                padding: const EdgeInsets.all(16),
                children: [
                  Text(
                    'Recent tables',
                    style: Theme.of(context).textTheme.titleLarge,
                  ),
                  const SizedBox(height: 8),
                  if (tables.isEmpty)
                    const ListTile(title: Text('No recent tables')),
                  for (final table in tables)
                    Card(
                      child: ListTile(
                        leading: const Icon(Icons.table_bar_outlined),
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
              ),
            ),
            SafeArea(
              top: false,
              minimum: const EdgeInsets.all(16),
              child: Wrap(
                alignment: WrapAlignment.end,
                spacing: 8,
                runSpacing: 8,
                children: [
                  FilledButton.tonal(
                    onPressed: () => Navigator.of(context).push<void>(
                      MaterialPageRoute(builder: (context) => const JoinPage()),
                    ),
                    child: const Text('Join table'),
                  ),
                  FilledButton.icon(
                    onPressed: () => Navigator.of(context).push<void>(
                      MaterialPageRoute(
                        builder: (context) => Scaffold(
                          appBar: AppBar(title: const Text('Create table')),
                          body: const Center(
                            child: Text('Table creation is unavailable.'),
                          ),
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
