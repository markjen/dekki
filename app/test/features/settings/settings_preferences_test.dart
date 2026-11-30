import 'package:dekki/core/core.dart';
import 'package:dekki/features/settings/settings_preferences.dart';
import 'package:flutter_test/flutter_test.dart';

void main() {
  test('defaults are Auto appearance and Nearby-only hold to peek', () {
    const preferences = SettingsPreferences();
    expect(preferences.appearance, DekkiThemeMode.auto);
    expect(preferences.holdToPeek, HoldToPeek.nearby);
  });

  test('copyWith changes only the given field', () {
    const preferences = SettingsPreferences();
    final changed = preferences.copyWith(appearance: DekkiThemeMode.dark);
    expect(changed.appearance, DekkiThemeMode.dark);
    expect(changed.holdToPeek, HoldToPeek.nearby);
    expect(preferences, isNot(changed));
    expect(preferences.copyWith(), preferences);
  });

  test('HoldToPeek.parse falls back to Nearby only', () {
    expect(HoldToPeek.parse('always'), HoldToPeek.always);
    expect(HoldToPeek.parse('never'), HoldToPeek.never);
    expect(HoldToPeek.parse('nearby'), HoldToPeek.nearby);
    expect(HoldToPeek.parse(null), HoldToPeek.nearby);
    expect(HoldToPeek.parse('bogus'), HoldToPeek.nearby);
  });

  test('labels match the mockup wording', () {
    expect(DekkiThemeMode.light.label, 'Light');
    expect(DekkiThemeMode.auto.label, 'Auto');
    expect(DekkiThemeMode.dark.label, 'Dark');
    expect(HoldToPeek.nearby.label, 'Nearby only');
    expect(HoldToPeek.always.label, 'Always');
    expect(HoldToPeek.never.label, 'Never');
  });
}
