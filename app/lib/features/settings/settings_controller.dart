import 'package:dekki/core/core.dart';
import 'package:material_ui/material_ui.dart';

import 'settings_preferences.dart';
import 'settings_store.dart';

/// Holds the current [SettingsPreferences] and persists changes.
///
/// Created once by [DekkiApp] so the appearance choice applies app-wide:
/// the app listens to this controller and rebuilds with the selected
/// [DekkiThemeMode]. A load or save that fails (for example, a platform
/// without a preferences implementation) keeps the current preferences
/// instead of throwing, so Settings never crashes the app.
class SettingsController extends ChangeNotifier {
  SettingsController(
    this._store, {
    SettingsPreferences initialPreferences = const SettingsPreferences(),
  }) : _preferences = initialPreferences;

  final SettingsStore _store;

  SettingsPreferences _preferences;

  SettingsPreferences get preferences => _preferences;

  bool _loaded = false;

  /// Whether [load] has completed (successfully or with a fallback).
  bool get loaded => _loaded;

  /// Loads persisted preferences, if any, and notifies listeners.
  ///
  /// When nothing was persisted, or the load fails, the initial
  /// preferences are kept.
  Future<void> load() async {
    try {
      final stored = await _store.load();
      if (stored != null) _preferences = stored;
    } catch (_) {
      // Keep the initial preferences; persistence is best-effort.
    }
    _loaded = true;
    notifyListeners();
  }

  /// Applies and persists a new appearance mode.
  Future<void> setAppearance(DekkiThemeMode mode) async {
    await _update(_preferences.copyWith(appearance: mode));
  }

  /// Applies and persists a new hold-to-peek mode.
  Future<void> setHoldToPeek(HoldToPeek mode) async {
    await _update(_preferences.copyWith(holdToPeek: mode));
  }

  Future<void> _update(SettingsPreferences next) async {
    _preferences = next;
    notifyListeners();
    try {
      await _store.save(next);
    } catch (_) {
      // The UI already reflects the choice; a failed save keeps the
      // in-memory value for this session.
    }
  }
}
