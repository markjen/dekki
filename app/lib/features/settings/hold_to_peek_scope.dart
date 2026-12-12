import 'package:material_ui/material_ui.dart';

import 'settings_preferences.dart';

/// The saved [HoldToPeek] setting, published from the app root so every
/// route sees it, including a table that is already open when the
/// setting changes (#775).
///
/// The Settings page writes the setting through `SettingsController`;
/// the app rebuilds this scope when it changes, and dependents such as
/// the table rebuild with it.
class HoldToPeekScope extends InheritedWidget {
  const HoldToPeekScope({
    required this.holdToPeek,
    required super.child,
    super.key,
  });

  final HoldToPeek holdToPeek;

  /// The saved setting, or the default ([HoldToPeek.nearby]) when no
  /// scope is above [context], as in tests and previews.
  static HoldToPeek of(BuildContext context) =>
      context
          .dependOnInheritedWidgetOfExactType<HoldToPeekScope>()
          ?.holdToPeek ??
      HoldToPeek.nearby;

  @override
  bool updateShouldNotify(HoldToPeekScope oldWidget) =>
      oldWidget.holdToPeek != holdToPeek;
}
