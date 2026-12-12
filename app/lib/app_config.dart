/// Environment flavor and runtime configuration for the Dekki client.
///
/// Bundle IDs (`app.dekki*`) are reserved placeholders until store
/// listing (#117) confirms the final values. The staging/prod API
/// origins are the real dekki.games hosts (#61): the web app is
/// served from `play.<env>.dekki.games` and calls `api.<env>.dekki.games`.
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
    required this.joinLinkBase,
    required this.bundleId,
    this.identityApiKey,
    this.googleSignInEnabled = false,
    this.appleSignInEnabled = false,
    this.googleWebClientId,
    this.googleIosClientId,
    this.appleServicesId,
    this.identityProjectId,
  });

  /// Returns the default configuration for [flavor], optionally overriding
  /// [apiBaseUrlOverride] (for example, pointing dev at a LAN host).
  factory AppConfig.forFlavor(
    AppFlavor flavor, {
    Uri? apiBaseUrlOverride,
    String? identityApiKey,
    bool googleSignInEnabled = false,
    bool appleSignInEnabled = false,
    String? googleWebClientId,
    String? googleIosClientId,
    String? appleServicesId,
  }) {
    final validatedOverride = apiBaseUrlOverride == null
        ? null
        : validateApiBaseUrl(apiBaseUrlOverride);
    switch (flavor) {
      case AppFlavor.dev:
        return AppConfig(
          flavor: AppFlavor.dev,
          appName: 'Dekki Dev',
          apiBaseUrl: validatedOverride ?? Uri.parse('http://localhost:8080'),
          joinLinkBase: Uri.parse('http://localhost:8080'),
          bundleId: 'app.dekki.dev',
          identityApiKey: identityApiKey,
          googleSignInEnabled: googleSignInEnabled,
          appleSignInEnabled: appleSignInEnabled,
          googleWebClientId: googleWebClientId,
          googleIosClientId: googleIosClientId,
          appleServicesId: appleServicesId,
        );
      case AppFlavor.staging:
        return AppConfig(
          flavor: AppFlavor.staging,
          appName: 'Dekki Staging',
          apiBaseUrl:
              validatedOverride ?? Uri.parse('https://api.staging.dekki.games'),
          joinLinkBase: Uri.parse('https://play.staging.dekki.games'),
          bundleId: 'app.dekki.staging',
          identityApiKey: identityApiKey,
          googleSignInEnabled: googleSignInEnabled,
          appleSignInEnabled: appleSignInEnabled,
          googleWebClientId: googleWebClientId,
          googleIosClientId: googleIosClientId,
          appleServicesId: appleServicesId,
          identityProjectId: 'dekki-staging',
        );
      case AppFlavor.prod:
        return AppConfig(
          flavor: AppFlavor.prod,
          appName: 'Dekki',
          apiBaseUrl: validatedOverride ?? Uri.parse('https://api.dekki.games'),
          joinLinkBase: Uri.parse('https://play.dekki.games'),
          bundleId: 'app.dekki',
          identityApiKey: identityApiKey,
          googleSignInEnabled: googleSignInEnabled,
          appleSignInEnabled: appleSignInEnabled,
          googleWebClientId: googleWebClientId,
          googleIosClientId: googleIosClientId,
          appleServicesId: appleServicesId,
          identityProjectId: 'dekki-prod',
        );
    }
  }

  /// Resolves configuration from compile-time `--dart-define` values:
  /// - `DEKKI_FLAVOR` (`dev`, `staging`, `prod`; defaults to `dev`)
  /// - `DEKKI_API_BASE_URL` (optional absolute `http`/`https` URI override)
  /// - `DEKKI_IDENTITY_API_KEY` (optional Identity Platform web API key
  ///   for anonymous sign-in; the public client key, not a credential)
  /// - `DEKKI_GOOGLE_SIGN_IN` / `DEKKI_APPLE_SIGN_IN` (`true` once the
  ///   provider is configured in Identity Platform, #69; until then
  ///   the provider button stays hidden and guest play is unaffected)
  /// - `DEKKI_GOOGLE_WEB_CLIENT_ID` / `DEKKI_GOOGLE_IOS_CLIENT_ID` /
  ///   `DEKKI_APPLE_SERVICES_ID` (public OAuth client identifiers for
  ///   the platform credential sources, #69; absent = provider
  ///   unavailable even if its enable define is set)
  factory AppConfig.fromEnvironment() {
    const rawFlavor = String.fromEnvironment(
      'DEKKI_FLAVOR',
      defaultValue: 'dev',
    );
    const rawApiBaseUrl = String.fromEnvironment('DEKKI_API_BASE_URL');
    final flavor = AppFlavor.parse(rawFlavor);
    final override = rawApiBaseUrl.isEmpty
        ? null
        : parseApiBaseUrl(rawApiBaseUrl);
    return AppConfig.forFlavor(
      flavor,
      apiBaseUrlOverride: override,
      identityApiKey: environmentIdentityApiKey(),
      googleSignInEnabled: environmentGoogleSignInEnabled(),
      appleSignInEnabled: environmentAppleSignInEnabled(),
      googleWebClientId: environmentGoogleWebClientId(),
      googleIosClientId: environmentGoogleIosClientId(),
      appleServicesId: environmentAppleServicesId(),
    );
  }

  /// A provider define counts as enabled only when the deploy
  /// workflow sets it to `true` after configuring the provider (#69).
  static bool _providerEnabled(String raw) => raw == 'true';

  /// Reads an optional `DEKKI_API_BASE_URL` compile-time override, or
  /// null when the define is absent. Entrypoints with a pinned flavor
  /// use this so CI can point a flavored build at a different API host
  /// without a code change; the flavor itself stays pinned, unlike
  /// [fromEnvironment], which also reads `DEKKI_FLAVOR` and would
  /// silently downgrade a staging/prod entrypoint to dev when that
  /// define is unset.
  static Uri? environmentApiBaseUrlOverride() {
    const raw = String.fromEnvironment('DEKKI_API_BASE_URL');
    return raw.isEmpty ? null : parseApiBaseUrl(raw);
  }

  /// Reads an optional `DEKKI_IDENTITY_API_KEY` compile-time override,
  /// or null when the define is absent. The Identity Platform web API
  /// key is a public client key — it only identifies the Firebase
  /// project — so it ships in the built app like the API base URL.
  /// Without it the table-service client cannot sign in and answers
  /// `unavailable`; the dev flavor has no key and uses the fake.
  static String? environmentIdentityApiKey() {
    const raw = String.fromEnvironment('DEKKI_IDENTITY_API_KEY');
    return raw.isEmpty ? null : raw;
  }

  /// Provider enable defines (#69), read by the flavor-pinned
  /// entrypoints the same way as [environmentIdentityApiKey]: the
  /// deploy workflow sets them to `true` only after the provider
  /// exists in Identity Platform for that environment.
  static bool environmentGoogleSignInEnabled() =>
      _providerEnabled(const String.fromEnvironment('DEKKI_GOOGLE_SIGN_IN'));

  static bool environmentAppleSignInEnabled() =>
      _providerEnabled(const String.fromEnvironment('DEKKI_APPLE_SIGN_IN'));

  /// Public OAuth client identifiers for the platform credential
  /// sources (#69). Client IDs are not secrets — they ship in the
  /// built app; the matching client secrets live only in Identity
  /// Platform / Terraform state. Absent defines keep the provider
  /// unavailable with a clear message, guest play intact.
  static String? environmentGoogleWebClientId() {
    const raw = String.fromEnvironment('DEKKI_GOOGLE_WEB_CLIENT_ID');
    return raw.isEmpty ? null : raw;
  }

  static String? environmentGoogleIosClientId() {
    const raw = String.fromEnvironment('DEKKI_GOOGLE_IOS_CLIENT_ID');
    return raw.isEmpty ? null : raw;
  }

  static String? environmentAppleServicesId() {
    const raw = String.fromEnvironment('DEKKI_APPLE_SERVICES_ID');
    return raw.isEmpty ? null : raw;
  }

  /// Parses and validates an explicit `DEKKI_API_BASE_URL` override string.
  ///
  /// Requires an absolute `http` or `https` URI with a non-empty host.
  static Uri parseApiBaseUrl(String raw) {
    final trimmed = raw.trim();
    final Uri parsed;
    try {
      parsed = Uri.parse(trimmed);
    } on FormatException catch (error) {
      throw ArgumentError.value(
        raw,
        'DEKKI_API_BASE_URL',
        'Invalid API base URL: ${error.message}',
      );
    }
    return validateApiBaseUrl(parsed, name: 'DEKKI_API_BASE_URL');
  }

  /// Validates that [uri] is an absolute `http` or `https` URI with a
  /// non-empty host.
  static Uri validateApiBaseUrl(Uri uri, {String name = 'apiBaseUrlOverride'}) {
    final scheme = uri.scheme.toLowerCase();
    if (!uri.isAbsolute ||
        (scheme != 'http' && scheme != 'https') ||
        uri.host.isEmpty) {
      throw ArgumentError.value(
        uri.toString(),
        name,
        'Expected an absolute http or https URI with a non-empty host.',
      );
    }
    return uri;
  }

  final AppFlavor flavor;
  final String appName;
  final Uri apiBaseUrl;

  /// Base URL for invite join links (`/j/<code>`), per flavor (#540):
  /// staging shares `play.staging.dekki.games` so the code resolves on
  /// the staging API instead of prod. Dev has no stable play host (the
  /// web app runs on an ephemeral localhost port), so it reuses the
  /// local API origin.
  final Uri joinLinkBase;

  final String bundleId;

  /// Identity Platform web API key for anonymous sign-in, or null when
  /// the build did not define one (dev). See [environmentIdentityApiKey].
  final String? identityApiKey;

  /// Whether the Google provider is configured for this build (#69).
  /// The deploy workflow sets the define only after the provider
  /// exists in Identity Platform, so the button never leads to a
  /// broken sign-in.
  final bool googleSignInEnabled;

  /// Whether Sign in with Apple is configured for this build (#69).
  final bool appleSignInEnabled;

  /// Google Web OAuth client ID (#69): the GIS client on web and
  /// the `serverClientId` audience for native Google ID tokens.
  /// Null until the operator creates the Web client; the Google
  /// button then stays hidden even if [googleSignInEnabled].
  final String? googleWebClientId;

  /// Google iOS OAuth client ID (#69), from the registered Apple
  /// app's GoogleService-Info.plist. Null until supplied; iOS
  /// Google sign-in is then unavailable (web/Android unaffected).
  final String? googleIosClientId;

  /// Sign in with Apple Services ID (#69) for the web Apple flow
  /// (Android Apple is gated off until its callback bounce
  /// endpoint lands). Null until the operator creates it; the Apple button
  /// then stays hidden even if [appleSignInEnabled]. Native iOS
  /// Apple sign-in uses the bundle ID and does not need this.
  final String? appleServicesId;

  /// Identity Platform project for this flavor (`dekki-staging` /
  /// `dekki-prod`; null in dev). Derives the Apple web redirect
  /// (`https://<project>.firebaseapp.com/__/auth/handler`).
  final String? identityProjectId;

  /// Apple web-flow redirect URI for this flavor, or null in dev.
  Uri? get appleRedirectUri => identityProjectId == null
      ? null
      : Uri.parse('https://$identityProjectId.firebaseapp.com/__/auth/handler');

  /// Google is offered only when enabled *and* configured (#69):
  /// a button that leads to a broken sign-in is worse than none.
  bool get googleSignInAvailable =>
      googleSignInEnabled &&
      googleWebClientId != null &&
      googleWebClientId!.isNotEmpty;

  /// Apple is offered only when enabled *and* configured (#69).
  /// The Services ID gates the web flow; native iOS could
  /// work without it, but one gate keeps every platform consistent
  /// until the operator setup lands.
  bool get appleSignInAvailable =>
      appleSignInEnabled &&
      appleServicesId != null &&
      appleServicesId!.isNotEmpty &&
      appleRedirectUri != null;
}
