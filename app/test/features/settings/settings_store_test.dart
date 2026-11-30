import 'package:dekki/core/core.dart';
import 'package:dekki/features/settings/settings_preferences.dart';
import 'package:dekki/features/settings/settings_store.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:shared_preferences/shared_preferences.dart';

void main() {
  group('SharedPreferencesSettingsStore', () {
    test('load returns null when nothing was persisted', () async {
      SharedPreferences.setMockInitialValues({});
      final store = SharedPreferencesSettingsStore();
      expect(await store.load(), isNull);
    });

    test('round-trips preferences across restarts', () async {
      SharedPreferences.setMockInitialValues({});
      final store = SharedPreferencesSettingsStore();
      await store.save(
        const SettingsPreferences(
          appearance: DekkiThemeMode.dark,
          holdToPeek: HoldToPeek.always,
        ),
      );

      // A new store instance reads the same backing storage, like a
      // restart of the app.
      final reloaded = SharedPreferencesSettingsStore();
      expect(
        await reloaded.load(),
        const SettingsPreferences(
          appearance: DekkiThemeMode.dark,
          holdToPeek: HoldToPeek.always,
        ),
      );
    });

    test('unknown stored values fall back to the defaults', () async {
      SharedPreferences.setMockInitialValues({
        SharedPreferencesSettingsStore.appearanceKey: 'sepia',
        SharedPreferencesSettingsStore.holdToPeekKey: 'sometimes',
      });
      final store = SharedPreferencesSettingsStore();
      expect(await store.load(), const SettingsPreferences());
    });

    test('a single stored field keeps the default for the other', () async {
      SharedPreferences.setMockInitialValues({
        SharedPreferencesSettingsStore.holdToPeekKey: 'never',
      });
      final store = SharedPreferencesSettingsStore();
      expect(
        await store.load(),
        const SettingsPreferences(holdToPeek: HoldToPeek.never),
      );
    });
  });

  group('InMemorySettingsStore', () {
    test('load returns null until a save, then the saved value', () async {
      final store = InMemorySettingsStore();
      expect(await store.load(), isNull);
      const saved = SettingsPreferences(
        appearance: DekkiThemeMode.light,
        holdToPeek: HoldToPeek.never,
      );
      await store.save(saved);
      expect(await store.load(), saved);
    });
  });
}
