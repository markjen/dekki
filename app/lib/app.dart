import 'package:material_ui/material_ui.dart';

import 'app_config.dart';
import 'core/core.dart';

/// Root widget for the Dekki Flutter client.
///
/// Uses the Material 3 design system (#51) and exposes the component gallery
/// route in the `dev` flavor only. Navigation shell comes in #68.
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
      home: _ScaffoldHomePage(config: widget.config),
    );
  }
}

class _ScaffoldHomePage extends StatelessWidget {
  const _ScaffoldHomePage({required this.config});

  final AppConfig config;

  @override
  Widget build(BuildContext context) {
    final textTheme = Theme.of(context).textTheme;
    return Scaffold(
      appBar: AppBar(title: Text(config.appName)),
      body: Center(
        child: Padding(
          padding: const EdgeInsets.all(24),
          child: Column(
            mainAxisSize: MainAxisSize.min,
            children: [
              Text('Dekki', style: textTheme.headlineMedium),
              const SizedBox(height: 12),
              Text('Flavor: ${config.flavor.name}'),
              const SizedBox(height: 4),
              Text('API: ${config.apiBaseUrl}'),
              if (config.flavor == AppFlavor.dev) ...[
                const SizedBox(height: 20),
                FilledButton.tonal(
                  onPressed: () =>
                      Navigator.of(context)
                          .pushNamed(ComponentGalleryPage.routeName),
                  child: const Text('Component gallery'),
                ),
              ],
            ],
          ),
        ),
      ),
    );
  }
}
