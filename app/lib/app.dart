import 'package:material_ui/material_ui.dart';

import 'app_config.dart';

/// Root widget for the Dekki Flutter scaffold.
///
/// Replaced incrementally by the design system (#51) and navigation shell (#68).
class DekkiApp extends StatelessWidget {
  const DekkiApp({required this.config, super.key});

  final AppConfig config;

  @override
  Widget build(BuildContext context) {
    return MaterialApp(
      title: config.appName,
      theme: ThemeData(
        colorScheme: ColorScheme.fromSeed(seedColor: const Color(0xFF1F6E4A)),
      ),
      home: _ScaffoldHomePage(config: config),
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
            ],
          ),
        ),
      ),
    );
  }
}
