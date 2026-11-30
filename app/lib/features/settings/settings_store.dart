import 'package:dekki/core/core.dart';
import 'package:shared_preferences/shared_preferences.dart';

import 'settings_preferences.dart';

/// Durable storage for [SettingsPreferences].
///
/// [load] returns `null` when nothing has been persisted yet, so the caller
/// keeps its initial preferences; a corrupt or unknown stored value falls
/// back to the default for that field instead of failing the load.
abstract class SettingsStore {
  Future<SettingsPreferences?> load();

  Future<void> save(SettingsPreferences preferences);
}

/// [SettingsStore] backed by `shared_preferences` (local, per-device).
class SharedPreferencesSettingsStore implements SettingsStore {
  /// Creates a store using the process-wide [SharedPreferences] instance.
  ///
  /// Pass [instance] to inject a fake in tests; otherwise the instance is
  /// fetched lazily so a missing platform implementation fails only when a
  /// load or save is attempted, not at construction.
  SharedPreferencesSettingsStore({SharedPreferences? instance})
    : _instance = instance != null
          ? Future.value(instance)
          : SharedPreferences.getInstance();

  static const String appearanceKey = 'dekki.settings.appearance';
  static const String holdToPeekKey = 'dekki.settings.hold_to_peek';

  final Future<SharedPreferences> _instance;

  @override
  Future<SettingsPreferences?> load() async {
    final prefs = await _instance;
    final appearanceRaw = prefs.getString(appearanceKey);
    final holdToPeekRaw = prefs.getString(holdToPeekKey);
    if (appearanceRaw == null && holdToPeekRaw == null) return null;
    return SettingsPreferences(
      appearance: _parseAppearance(appearanceRaw),
      holdToPeek: HoldToPeek.parse(holdToPeekRaw),
    );
  }

  @override
  Future<void> save(SettingsPreferences preferences) async {
    final prefs = await _instance;
    await prefs.setString(appearanceKey, preferences.appearance.name);
    await prefs.setString(holdToPeekKey, preferences.holdToPeek.name);
  }

  static DekkiThemeMode _parseAppearance(String? raw) => switch (raw) {
    'light' => DekkiThemeMode.light,
    'dark' => DekkiThemeMode.dark,
    _ => DekkiThemeMode.auto,
  };
}

/// In-memory [SettingsStore] for widget tests and previews.
///
/// Nothing is persisted; [load] returns the last saved value, or `null`
/// when nothing has been saved yet.
class InMemorySettingsStore implements SettingsStore {
  SettingsPreferences? _saved;

  @override
  Future<SettingsPreferences?> load() async => _saved;

  @override
  Future<void> save(SettingsPreferences preferences) async {
    _saved = preferences;
  }
}
