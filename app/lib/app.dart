import 'package:material_ui/material_ui.dart';

import 'app/router.dart';
import 'app_config.dart';
import 'core/core.dart';
import 'features/home/home_shell.dart';

/// Root widget for the Dekki Flutter client.
///
/// Uses the Material 3 design system (#51) and exposes the component gallery
/// route in the `dev` flavor only.
class DekkiApp extends StatefulWidget {
  const DekkiApp({
    required this.config,
    this.initialThemeMode = DekkiThemeMode.auto,
    super.key,
  });

  final AppConfig config;
  final DekkiThemeMode initialThemeMode;

  @override
  State<DekkiApp> createState() => _DekkiAppState();
}

class _DekkiAppState extends State<DekkiApp> {
  late DekkiThemeMode _themeMode;

  @override
  void initState() {
    super.initState();
    _themeMode = widget.initialThemeMode;
  }

  @override
  Widget build(BuildContext context) {
    final isDev = widget.config.flavor == AppFlavor.dev;
    return MaterialApp(
      title: widget.config.appName,
      theme: DekkiTheme.light(),
      darkTheme: DekkiTheme.dark(),
      themeMode: _themeMode.toFlutterThemeMode(),
      routes: <String, WidgetBuilder>{
        if (isDev)
          ComponentGalleryPage.routeName: (context) => ComponentGalleryPage(
            initialThemeMode: _themeMode,
            onThemeModeChanged: (mode) => setState(() => _themeMode = mode),
          ),
      },
      onGenerateRoute: buildInviteRoute,
      home: HomeShell(
        appName: widget.config.appName,
        recentTables: isDev ? _exampleRecentTables : const [],
        settingsBuilder: (context) => StatefulBuilder(
          builder: (context, updateSettings) => Scaffold(
            appBar: AppBar(title: const Text('Settings')),
            body: ListView(
              children: [
                ListTile(
                  leading: const Icon(Icons.brightness_6_outlined),
                  title: const Text('Appearance'),
                  trailing: DropdownButton<DekkiThemeMode>(
                    value: _themeMode,
                    items: [
                      for (final mode in DekkiThemeMode.values)
                        DropdownMenuItem(
                          value: mode,
                          child: Text(switch (mode) {
                            DekkiThemeMode.light => 'Light',
                            DekkiThemeMode.dark => 'Dark',
                            DekkiThemeMode.auto => 'Auto',
                          }),
                        ),
                    ],
                    onChanged: (mode) {
                      if (mode != null) {
                        setState(() => _themeMode = mode);
                        updateSettings(() {});
                      }
                    },
                  ),
                ),
                if (isDev)
                  ListTile(
                    leading: const Icon(Icons.widgets_outlined),
                    title: const Text('Component gallery'),
                    onTap: () => Navigator.of(
                      context,
                    ).pushNamed(ComponentGalleryPage.routeName),
                  ),
              ],
            ),
          ),
        ),
      ),
    );
  }
}

const _exampleRecentTables = [
  RecentTable(
    name: 'Friday cards',
    summary: 'Hold’em · hand 12 in progress',
    status: RecentTableStatus.inHand,
  ),
  RecentTable(
    name: 'Sunday Hearts',
    summary: 'Hearts · waiting for host',
    status: RecentTableStatus.waiting,
  ),
  RecentTable(
    name: 'Family Big Two',
    summary: 'Big Two · finished',
    status: RecentTableStatus.finished,
  ),
];
