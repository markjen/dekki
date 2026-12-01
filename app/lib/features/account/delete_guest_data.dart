import 'package:shared_preferences/shared_preferences.dart';

/// Guest data held on this device (#97, privacy-data.md §5).
///
/// Guest-scoped values live in [SharedPreferences] under [keyPrefix].
/// Clearing removes them and nothing else: settings preferences and
/// any other stored state survive. The local host's SQLite principal
/// and reconnect credential are not in this store yet (#95 owns that
/// store); when it lands, its clearing joins this call.
class GuestDataStore {
  /// Creates a store using the process-wide [SharedPreferences] instance.
  GuestDataStore({SharedPreferences? instance})
    : _instance = instance == null
          ? SharedPreferences.getInstance()
          : Future.value(instance);

  /// The prefix for every guest-scoped key.
  static const String keyPrefix = 'guest.';

  final Future<SharedPreferences> _instance;

  /// Remove every guest-scoped value from this device.
  Future<void> clear() async {
    final preferences = await _instance;
    final guestKeys = preferences
        .getKeys()
        .where((key) => key.startsWith(keyPrefix))
        .toList();
    for (final key in guestKeys) {
      await preferences.remove(key);
    }
  }
}
