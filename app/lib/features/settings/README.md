Client preferences, accessibility, and diagnostics settings (owned by #82).

`SettingsPage` is the Settings screen reached from the Home ⚙: appearance
(Light / Auto / Dark), hold to peek (Nearby only / Always / Never), account
status with an entry to the accounts flow, and About links to the info site
plus the app version.

- `settings_preferences.dart` — the `SettingsPreferences` value object
  (`DekkiThemeMode` appearance, `HoldToPeek`) with defaults.
- `settings_store.dart` — `SettingsStore` abstraction,
  `SharedPreferencesSettingsStore` (local persistence) and
  `InMemorySettingsStore` (tests).
- `settings_controller.dart` — `SettingsController` (`ChangeNotifier`)
  owned by the app; applies appearance app-wide and persists changes.
  A failed load or save keeps the current preferences instead of throwing.
- `info_site_links.dart` — per-flavor info-site URLs (`dekki.games`,
  `staging.dekki.games`); page paths are provisional until #62 lands the
  site.
- `hold_to_peek_scope.dart` — publishes the saved hold-to-peek choice to
  every route, an open table included.
- `settings_page.dart` — the screen; link opening and version loading are
  injectable for tests.

Account management itself is #88 (sign-in is #69): this screen only shows
the guest/signed-in status and links out. The app publishes the
hold-to-peek preference through `HoldToPeekScope`
(`hold_to_peek_scope.dart`), and the live table maps it to its peek mode
with `tablePeekMode` (#775).
