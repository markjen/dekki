/// Settings screen (#82): appearance, hold to peek, account entry point,
/// and about/legal links.
///
/// Preferences persist locally via [SettingsStore]; the screen itself is
/// [SettingsPage], driven by a [SettingsController] owned by the app.
library;

export 'info_site_links.dart';
export 'settings_controller.dart';
export 'settings_page.dart';
export 'settings_preferences.dart';
export 'settings_store.dart';
