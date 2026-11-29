/// Environment flavor and runtime configuration for the Dekki client.
///
/// Bundle IDs (`app.dekki*`) and staging/prod API origins are reserved
/// placeholders until domain registration (#53) and store listing (#117)
/// confirm the final values.
enum AppFlavor {
  dev,
  staging,
  prod;

  /// Parses a flavor name (`dev`, `staging`, or `prod`), case-insensitively.
  static AppFlavor parse(String raw) {
    switch (raw.trim().toLowerCase()) {
      case 'dev':
        return AppFlavor.dev;
      case 'staging':
        return AppFlavor.staging;
      case 'prod':
        return AppFlavor.prod;
      default:
        throw ArgumentError.value(
          raw,
          'raw',
          'Unsupported DEKKI_FLAVOR; expected dev, staging, or prod.',
        );
    }
  }
}

/// Immutable per-flavor configuration injected at application startup.
class AppConfig {
  const AppConfig({
    required this.flavor,
    required this.appName,
    required this.apiBaseUrl,
    required this.bundleId,
  });

  /// Returns the default configuration for [flavor], optionally overriding
  /// [apiBaseUrlOverride] (for example, pointing dev at a LAN host).
  factory AppConfig.forFlavor(AppFlavor flavor, {Uri? apiBaseUrlOverride}) {
    switch (flavor) {
      case AppFlavor.dev:
        return AppConfig(
          flavor: AppFlavor.dev,
          appName: 'Dekki Dev',
          apiBaseUrl: apiBaseUrlOverride ?? Uri.parse('http://localhost:8080'),
          bundleId: 'app.dekki.dev',
        );
      case AppFlavor.staging:
        return AppConfig(
          flavor: AppFlavor.staging,
          appName: 'Dekki Staging',
          apiBaseUrl:
              apiBaseUrlOverride ??
              Uri.parse('https://api.staging.dekki.example'),
          bundleId: 'app.dekki.staging',
        );
      case AppFlavor.prod:
        return AppConfig(
          flavor: AppFlavor.prod,
          appName: 'Dekki',
          apiBaseUrl:
              apiBaseUrlOverride ?? Uri.parse('https://api.dekki.example'),
          bundleId: 'app.dekki',
        );
    }
  }

  /// Resolves configuration from compile-time `--dart-define` values:
  /// - `DEKKI_FLAVOR` (`dev`, `staging`, `prod`; defaults to `dev`)
  /// - `DEKKI_API_BASE_URL` (optional absolute URI override)
  factory AppConfig.fromEnvironment() {
    const rawFlavor = String.fromEnvironment(
      'DEKKI_FLAVOR',
      defaultValue: 'dev',
    );
    const rawApiBaseUrl = String.fromEnvironment('DEKKI_API_BASE_URL');
    final flavor = AppFlavor.parse(rawFlavor);
    final override = rawApiBaseUrl.isEmpty ? null : Uri.parse(rawApiBaseUrl);
    return AppConfig.forFlavor(flavor, apiBaseUrlOverride: override);
  }

  final AppFlavor flavor;
  final String appName;
  final Uri apiBaseUrl;
  final String bundleId;
}
