import 'package:dekki/core/core.dart';
import 'package:material_ui/material_ui.dart';

/// Labels for the appearance choices in the Settings segmented control,
/// in the order the mockup shows them (Light / Auto / Dark).
extension DekkiThemeModeLabel on DekkiThemeMode {
  String get label => switch (this) {
    DekkiThemeMode.light => 'Light',
    DekkiThemeMode.dark => 'Dark',
    DekkiThemeMode.auto => 'Auto',
  };
}

/// How long the player's own cards stay face down before a press-and-hold
/// reveals them (see `docs/ui-design.md`, "Hold to peek").
///
/// The default is [nearby]: at a nearby table other players can see the
/// screen, so cards stay face down until held. [always] hides them at every
/// table; [never] shows them face up.
enum HoldToPeek {
  nearby,
  always,
  never;

  /// Short label shown in the Settings segmented control.
  String get label => switch (this) {
    HoldToPeek.nearby => 'Nearby only',
    HoldToPeek.always => 'Always',
    HoldToPeek.never => 'Never',
  };

  /// Parses a value persisted by [SettingsPreferences], falling back to the
  /// default ([nearby]) for unknown or missing values.
  static HoldToPeek parse(String? raw) => switch (raw) {
    'always' => HoldToPeek.always,
    'never' => HoldToPeek.never,
    _ => HoldToPeek.nearby,
  };
}

/// The local, per-device preferences owned by the Settings screen (#82).
///
/// These persist locally only; there is no model for them (see #82).
@immutable
class SettingsPreferences {
  const SettingsPreferences({
    this.appearance = DekkiThemeMode.auto,
    this.holdToPeek = HoldToPeek.nearby,
  });

  /// Appearance mode: Light / Dark / Auto (follows the system theme live).
  final DekkiThemeMode appearance;

  /// When the player's own cards stay face down until held to peek.
  final HoldToPeek holdToPeek;

  SettingsPreferences copyWith({
    DekkiThemeMode? appearance,
    HoldToPeek? holdToPeek,
  }) => SettingsPreferences(
    appearance: appearance ?? this.appearance,
    holdToPeek: holdToPeek ?? this.holdToPeek,
  );

  @override
  bool operator ==(Object other) =>
      other is SettingsPreferences &&
      other.appearance == appearance &&
      other.holdToPeek == holdToPeek;

  @override
  int get hashCode => Object.hash(appearance, holdToPeek);
}
