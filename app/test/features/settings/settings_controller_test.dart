import 'package:dekki/core/core.dart';
import 'package:dekki/features/settings/settings_controller.dart';
import 'package:dekki/features/settings/settings_preferences.dart';
import 'package:dekki/features/settings/settings_store.dart';
import 'package:flutter_test/flutter_test.dart';

class _ThrowingStore implements SettingsStore {
  @override
  Future<SettingsPreferences?> load() async => throw StateError('no storage');

  @override
  Future<void> save(SettingsPreferences preferences) async =>
      throw StateError('no storage');
}

void main() {
  test('load applies stored preferences and reports loaded', () async {
    final store = InMemorySettingsStore();
    await store.save(
      const SettingsPreferences(
        appearance: DekkiThemeMode.dark,
        holdToPeek: HoldToPeek.always,
      ),
    );
    final controller = SettingsController(store);
    expect(controller.loaded, isFalse);

    await controller.load();

    expect(controller.loaded, isTrue);
    expect(
      controller.preferences,
      const SettingsPreferences(
        appearance: DekkiThemeMode.dark,
        holdToPeek: HoldToPeek.always,
      ),
    );
  });

  test('load keeps the initial preferences when nothing was stored', () async {
    final controller = SettingsController(
      InMemorySettingsStore(),
      initialPreferences: const SettingsPreferences(
        appearance: DekkiThemeMode.light,
      ),
    );
    await controller.load();
    expect(controller.loaded, isTrue);
    expect(
      controller.preferences,
      const SettingsPreferences(appearance: DekkiThemeMode.light),
    );
  });

  test('setAppearance and setHoldToPeek update, notify and persist', () async {
    final store = InMemorySettingsStore();
    final controller = SettingsController(store);
    var notifications = 0;
    controller.addListener(() => notifications++);

    await controller.setAppearance(DekkiThemeMode.dark);
    expect(controller.preferences.appearance, DekkiThemeMode.dark);
    expect(await store.load(), controller.preferences);

    await controller.setHoldToPeek(HoldToPeek.never);
    expect(controller.preferences.holdToPeek, HoldToPeek.never);
    expect(await store.load(), controller.preferences);
    expect(notifications, 2);
  });

  test('a failing store never throws out of load or setters', () async {
    final controller = SettingsController(
      _ThrowingStore(),
      initialPreferences: const SettingsPreferences(
        appearance: DekkiThemeMode.light,
      ),
    );
    await controller.load();
    expect(controller.loaded, isTrue);
    expect(controller.preferences.appearance, DekkiThemeMode.light);

    await controller.setAppearance(DekkiThemeMode.dark);
    expect(controller.preferences.appearance, DekkiThemeMode.dark);
  });
}
