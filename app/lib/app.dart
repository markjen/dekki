import 'package:material_ui/material_ui.dart';

import 'app/router.dart';
import 'app_config.dart';
import 'core/core.dart';
import 'features/account/delete_guest_data.dart';
import 'features/history/history_source.dart';
import 'features/home/home_shell.dart';
import 'features/home/recent_tables.dart';
import 'features/join/invite_resolution.dart';
import 'features/join/table_service_invite_services.dart';
import 'features/local/nearby_route.dart';
import 'features/settings/settings.dart';
import 'features/table/live_table.dart';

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
  late final SettingsController _settingsController;

  /// Table shown on Home's Table tab; set by Create, Join (including
  /// a `/j/<code>` deep link) and Recent rows, cleared on
  /// Leave/Archive (#541).
  LiveTableHandle? _activeTable;

  /// Create → Nearby and offline Resume (#111, #576), built once per
  /// app run: they share the embedded host runner, which must start
  /// at most once.
  final _nearby = nearbyFlows();

  @override
  void initState() {
    super.initState();
    _themeMode = widget.initialThemeMode;
    // Persisted appearance overrides the initial mode once loaded; until
    // then the initial mode applies. The controller keeps the initial
    // preferences when nothing was persisted (or the load fails), so
    // tests and fresh installs are unaffected.
    _settingsController = SettingsController(
      SharedPreferencesSettingsStore(),
      initialPreferences: SettingsPreferences(
        appearance: widget.initialThemeMode,
      ),
    );
    _settingsController.addListener(_onSettingsChanged);
    _settingsController.load();
  }

  @override
  void dispose() {
    _settingsController.removeListener(_onSettingsChanged);
    _settingsController.dispose();
    super.dispose();
  }

  void _onSettingsChanged() {
    final mode = _settingsController.preferences.appearance;
    if (mode != _themeMode) {
      setState(() => _themeMode = mode);
    }
  }

  @override
  Widget build(BuildContext context) {
    final isDev = widget.config.flavor == AppFlavor.dev;
    // The dev flavor uses the fake invite services; staging and prod
    // use the real table-service client (#73).
    final inviteServices = isDev
        ? const FakeInviteServices()
        : TableServiceInviteServices.forConfig(widget.config);
    // Create/Join land in the live lobby (#541): the dev fake table
    // in dev, the table-service syncs in staging/prod.
    final liveTableBuilder = inviteServices is TableServiceInviteServices
        ? inviteServices.liveTable
        : fakeLiveTable;
    void onTableOpened(LiveTableHandle table) {
      if (mounted) setState(() => _activeTable = table);
    }

    void onTableClosed() {
      if (mounted) setState(() => _activeTable = null);
    }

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
      onGenerateRoute: (settings) => buildInviteRoute(
        settings,
        inviteResolver: inviteServices,
        tableJoiner: inviteServices,
        liveTableBuilder: liveTableBuilder,
        onTableOpened: onTableOpened,
        onTableClosed: onTableClosed,
      ),
      home: HomeShell(
        appName: widget.config.appName,
        linkBase: widget.config.joinLinkBase,
        // Recent tables (#541): fake data in dev, live
        // ListMySessions (#257) in staging/prod.
        recentTablesSource: inviteServices is TableServiceInviteServices
            ? inviteServices
            : FakeRecentTablesSource(),
        // History reads (#99): fake data in dev, live in
        // staging/prod.
        historySource: inviteServices is TableServiceInviteServices
            ? inviteServices
            : FakeHistorySource(),
        liveTableBuilder: liveTableBuilder,
        activeTable: _activeTable,
        onActiveTableChanged: (table) {
          if (mounted) setState(() => _activeTable = table);
        },
        inviteResolver: inviteServices,
        tableCreator: inviteServices,
        tableJoiner: inviteServices,
        // Join nearby (#111): Android and iOS only.
        nearbyJoinBuilder: nearbyJoinBuilder(),
        // Create → Nearby (#111): Android and iOS only.
        nearbyCreate: _nearby?.create,
        // Offline Resume (#576): tables on this device when the
        // cloud list is unavailable; Android and iOS only.
        localTables: _nearby?.resume,
        settingsBuilder: (context) => SettingsPage(
          controller: _settingsController,
          config: widget.config,
          onClearGuestData: () => GuestDataStore().clear(),
          onAccountTap: () {
            // Accounts UI is #88 (sign-in is #69); until it lands, the
            // entry point explains that sign-in is not available yet.
            Navigator.of(context).push<void>(
              MaterialPageRoute(
                builder: (context) => Scaffold(
                  appBar: AppBar(title: const Text('Account')),
                  body: const Center(
                    child: Text('Sign-in is not available yet.'),
                  ),
                ),
              ),
            );
          },
        ),
      ),
    );
  }
}
