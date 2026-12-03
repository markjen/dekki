import 'package:material_ui/material_ui.dart';

/// User-selected appearance mode matching `docs/ui-design.md` (Light / Dark / Auto).
enum DekkiThemeMode {
  light,
  dark,
  auto;

  /// Converts this appearance choice to Flutter's [ThemeMode].
  ThemeMode toFlutterThemeMode() {
    switch (this) {
      case DekkiThemeMode.light:
        return ThemeMode.light;
      case DekkiThemeMode.dark:
        return ThemeMode.dark;
      case DekkiThemeMode.auto:
        return ThemeMode.system;
    }
  }
}

/// Custom table, card, and seat tokens extending Material 3's [ColorScheme].
@immutable
class DekkiColors extends ThemeExtension<DekkiColors> {
  const DekkiColors({
    required this.felt,
    required this.feltDeep,
    required this.feltInk,
    required this.cardFace,
    required this.cardInk,
    required this.cardRed,
    required this.cardBorder,
    required this.cardBackPrimary,
    required this.cardBackSecondary,
    required this.cardBackBorder,
    required this.gold,
    required this.onGold,
    required this.positive,
    required this.avatarPalette,
  });

  /// Light-mode table and card tokens from `docs/ui-mockups/index.html`.
  static const light = DekkiColors(
    felt: Color(0xFF2E7D46),
    feltDeep: Color(0xFF17452C),
    feltInk: Color(0xFFEEF7F0),
    cardFace: Color(0xFFFFFFFF),
    cardInk: Color(0xFF1A1C1E),
    cardRed: Color(0xFFB3261E),
    cardBorder: Color(0xFFD8D3C6),
    cardBackPrimary: Color(0xFF0B57D0),
    cardBackSecondary: Color(0xFF0842A0),
    cardBackBorder: Color(0xFFC2E7FF),
    gold: Color(0xFFE8B13C),
    onGold: Color(0xFF241A00),
    positive: Color(0xFF1D7A4E),
    avatarPalette: _defaultAvatarPalette,
  );

  /// Dark-mode table and card tokens from `docs/ui-mockups/index.html`.
  static const dark = DekkiColors(
    felt: Color(0xFF256B3C),
    feltDeep: Color(0xFF123622),
    feltInk: Color(0xFFEEF7F0),
    cardFace: Color(0xFFF5F2EA),
    cardInk: Color(0xFF1A1C1E),
    cardRed: Color(0xFFB3261E),
    cardBorder: Color(0xFFD8D3C6),
    cardBackPrimary: Color(0xFF0B57D0),
    cardBackSecondary: Color(0xFF0842A0),
    cardBackBorder: Color(0xFFC2E7FF),
    gold: Color(0xFFE8B13C),
    onGold: Color(0xFF241A00),
    positive: Color(0xFF7DDBA3),
    avatarPalette: _defaultAvatarPalette,
  );

  static const List<Color> _defaultAvatarPalette = [
    Color(0xFF0B57D0),
    Color(0xFF7A4A2E),
    Color(0xFF00696D),
    Color(0xFF5B3A7A),
    Color(0xFF8C3A2B),
    Color(0xFF9A5B12),
    Color(0xFF205A7A),
    Color(0xFF7A2050),
    Color(0xFF3F6212),
    Color(0xFF8A6D1F),
  ];

  final Color felt;
  final Color feltDeep;
  final Color feltInk;
  final Color cardFace;
  final Color cardInk;
  final Color cardRed;
  final Color cardBorder;
  final Color cardBackPrimary;
  final Color cardBackSecondary;
  final Color cardBackBorder;
  final Color gold;
  final Color onGold;
  final Color positive;
  final List<Color> avatarPalette;

  /// Returns an avatar fill color for [index], wrapping across the 10-seat palette.
  Color avatarColorAt(int index) {
    final safeIndex = index.abs() % avatarPalette.length;
    return avatarPalette[safeIndex];
  }

  @override
  DekkiColors copyWith({
    Color? felt,
    Color? feltDeep,
    Color? feltInk,
    Color? cardFace,
    Color? cardInk,
    Color? cardRed,
    Color? cardBorder,
    Color? cardBackPrimary,
    Color? cardBackSecondary,
    Color? cardBackBorder,
    Color? gold,
    Color? onGold,
    Color? positive,
    List<Color>? avatarPalette,
  }) {
    return DekkiColors(
      felt: felt ?? this.felt,
      feltDeep: feltDeep ?? this.feltDeep,
      feltInk: feltInk ?? this.feltInk,
      cardFace: cardFace ?? this.cardFace,
      cardInk: cardInk ?? this.cardInk,
      cardRed: cardRed ?? this.cardRed,
      cardBorder: cardBorder ?? this.cardBorder,
      cardBackPrimary: cardBackPrimary ?? this.cardBackPrimary,
      cardBackSecondary: cardBackSecondary ?? this.cardBackSecondary,
      cardBackBorder: cardBackBorder ?? this.cardBackBorder,
      gold: gold ?? this.gold,
      onGold: onGold ?? this.onGold,
      positive: positive ?? this.positive,
      avatarPalette: avatarPalette ?? this.avatarPalette,
    );
  }

  @override
  DekkiColors lerp(ThemeExtension<DekkiColors>? other, double t) {
    if (other is! DekkiColors) {
      return this;
    }
    return DekkiColors(
      felt: Color.lerp(felt, other.felt, t) ?? felt,
      feltDeep: Color.lerp(feltDeep, other.feltDeep, t) ?? feltDeep,
      feltInk: Color.lerp(feltInk, other.feltInk, t) ?? feltInk,
      cardFace: Color.lerp(cardFace, other.cardFace, t) ?? cardFace,
      cardInk: Color.lerp(cardInk, other.cardInk, t) ?? cardInk,
      cardRed: Color.lerp(cardRed, other.cardRed, t) ?? cardRed,
      cardBorder: Color.lerp(cardBorder, other.cardBorder, t) ?? cardBorder,
      cardBackPrimary:
          Color.lerp(cardBackPrimary, other.cardBackPrimary, t) ??
          cardBackPrimary,
      cardBackSecondary:
          Color.lerp(cardBackSecondary, other.cardBackSecondary, t) ??
          cardBackSecondary,
      cardBackBorder:
          Color.lerp(cardBackBorder, other.cardBackBorder, t) ?? cardBackBorder,
      gold: Color.lerp(gold, other.gold, t) ?? gold,
      onGold: Color.lerp(onGold, other.onGold, t) ?? onGold,
      positive: Color.lerp(positive, other.positive, t) ?? positive,
      avatarPalette: t < 0.5 ? avatarPalette : other.avatarPalette,
    );
  }
}

/// Material 3 theme factory for Dekki (Light and Dark, bundled Roboto, tabular numerals).
abstract final class DekkiTheme {
  /// Bundled Roboto font family declared in `pubspec.yaml`.
  static const String fontFamily = 'Roboto';

  /// Bundled symbol font family declared in `pubspec.yaml`: a subset of
  /// Noto Sans Symbols 2 (OFL) covering the glyphs the bundled Roboto
  /// lacks — suit glyphs ♠♥♦♣ (U+2660–2667), 🂠 (U+1F0A0), ▶ ★ ✓ ✕ —
  /// so table labels, seat tags, and snackbars render them instead of
  /// tofu boxes (see #443). Never a primary family: it is only listed
  /// in [fontFamilyFallback], so Roboto renders everything it covers.
  static const String symbolFontFamily = 'Noto Sans Symbols 2';

  /// Per-glyph fallback families for app text, tried after [fontFamily].
  static const List<String> fontFamilyFallback = [symbolFontFamily];

  /// Font feature enabling tabular (monospaced) numerals for stacks, bets, and scores.
  static const List<FontFeature> tabularFigures = [
    FontFeature.tabularFigures(),
  ];

  /// Returns a copy of [base] with tabular numerals enabled.
  static TextStyle tabular(TextStyle? base) {
    return (base ?? const TextStyle(fontFamily: fontFamily)).copyWith(
      fontFamily: fontFamily,
      fontFeatures: tabularFigures,
    );
  }

  /// Light Material 3 theme matching `docs/ui-design.md`.
  static ThemeData light() {
    const scheme = ColorScheme(
      brightness: Brightness.light,
      primary: Color(0xFF0B57D0),
      onPrimary: Color(0xFFFFFFFF),
      primaryContainer: Color(0xFFD3E3FD),
      onPrimaryContainer: Color(0xFF041E49),
      secondary: Color(0xFF00639B),
      onSecondary: Color(0xFFFFFFFF),
      secondaryContainer: Color(0xFFC2E7FF),
      onSecondaryContainer: Color(0xFF001D35),
      tertiary: Color(0xFF146C2E),
      onTertiary: Color(0xFFFFFFFF),
      tertiaryContainer: Color(0xFFC4EED0),
      onTertiaryContainer: Color(0xFF072711),
      error: Color(0xFFB3261E),
      onError: Color(0xFFFFFFFF),
      errorContainer: Color(0xFFF9DEDC),
      onErrorContainer: Color(0xFF601410),
      surface: Color(0xFFF8FAFD),
      onSurface: Color(0xFF1F1F1F),
      surfaceContainerLowest: Color(0xFFFFFFFF),
      surfaceContainerLow: Color(0xFFF0F4F9),
      surfaceContainer: Color(0xFFE9EEF6),
      surfaceContainerHigh: Color(0xFFDDE3EA),
      surfaceContainerHighest: Color(0xFFD3DBE5),
      onSurfaceVariant: Color(0xFF444746),
      outline: Color(0xFF747775),
      outlineVariant: Color(0xFFC4C7C5),
      shadow: Color(0xFF000000),
      scrim: Color(0xFF000000),
      inverseSurface: Color(0xFF303030),
      onInverseSurface: Color(0xFFF2F2F2),
      inversePrimary: Color(0xFFA8C7FA),
    );
    return _buildTheme(scheme, DekkiColors.light);
  }

  /// Dark Material 3 theme matching `docs/ui-design.md`.
  static ThemeData dark() {
    const scheme = ColorScheme(
      brightness: Brightness.dark,
      primary: Color(0xFFA8C7FA),
      onPrimary: Color(0xFF0A305F),
      primaryContainer: Color(0xFF004A77),
      onPrimaryContainer: Color(0xFFC2E7FF),
      secondary: Color(0xFF7FCFFF),
      onSecondary: Color(0xFF003355),
      secondaryContainer: Color(0xFF004A77),
      onSecondaryContainer: Color(0xFFC2E7FF),
      tertiary: Color(0xFF6DD58C),
      onTertiary: Color(0xFF0A3818),
      tertiaryContainer: Color(0xFF0F5223),
      onTertiaryContainer: Color(0xFFC4EED0),
      error: Color(0xFFF2B8B5),
      onError: Color(0xFF601410),
      errorContainer: Color(0xFF8C1D18),
      onErrorContainer: Color(0xFFF9DEDC),
      surface: Color(0xFF131314),
      onSurface: Color(0xFFE3E3E3),
      surfaceContainerLowest: Color(0xFF0E0F10),
      surfaceContainerLow: Color(0xFF1E1F20),
      surfaceContainer: Color(0xFF232426),
      surfaceContainerHigh: Color(0xFF2E2F31),
      surfaceContainerHighest: Color(0xFF393A3C),
      onSurfaceVariant: Color(0xFFC4C7C5),
      outline: Color(0xFF8E918F),
      outlineVariant: Color(0xFF444746),
      shadow: Color(0xFF000000),
      scrim: Color(0xFF000000),
      inverseSurface: Color(0xFFE3E3E3),
      onInverseSurface: Color(0xFF1F1F1F),
      inversePrimary: Color(0xFF0B57D0),
    );
    return _buildTheme(scheme, DekkiColors.dark);
  }

  /// Returns [theme] with [fontFamilyFallback] on every style, so a
  /// `Text` widget that sets only `fontFamily: fontFamily` still falls
  /// back to the symbol font for the glyphs Roboto lacks (its style
  /// merges over the theme's `bodyMedium` default, which keeps the
  /// fallback). Without this, suit glyphs in table labels, seat tags,
  /// and snackbars render as tofu in the goldens (see #443).
  static TextTheme _withSymbolFallback(TextTheme theme) {
    TextStyle? withFallback(TextStyle? style) =>
        style?.copyWith(fontFamilyFallback: fontFamilyFallback);
    return TextTheme(
      displayLarge: withFallback(theme.displayLarge),
      displayMedium: withFallback(theme.displayMedium),
      displaySmall: withFallback(theme.displaySmall),
      headlineLarge: withFallback(theme.headlineLarge),
      headlineMedium: withFallback(theme.headlineMedium),
      headlineSmall: withFallback(theme.headlineSmall),
      titleLarge: withFallback(theme.titleLarge),
      titleMedium: withFallback(theme.titleMedium),
      titleSmall: withFallback(theme.titleSmall),
      bodyLarge: withFallback(theme.bodyLarge),
      bodyMedium: withFallback(theme.bodyMedium),
      bodySmall: withFallback(theme.bodySmall),
      labelLarge: withFallback(theme.labelLarge),
      labelMedium: withFallback(theme.labelMedium),
      labelSmall: withFallback(theme.labelSmall),
    );
  }

  static ThemeData _buildTheme(ColorScheme scheme, DekkiColors dekkiColors) {
    final base = ThemeData(
      useMaterial3: true,
      colorScheme: scheme,
      fontFamily: fontFamily,
      scaffoldBackgroundColor: scheme.surface,
    );

    final textTheme = _withSymbolFallback(
      base.textTheme.apply(
        fontFamily: fontFamily,
        bodyColor: scheme.onSurface,
        displayColor: scheme.onSurface,
      ),
    );

    return base.copyWith(
      textTheme: textTheme,
      appBarTheme: AppBarTheme(
        backgroundColor: scheme.surfaceContainerLow,
        foregroundColor: scheme.onSurface,
        elevation: 0,
        scrolledUnderElevation: 0,
      ),
      filledButtonTheme: FilledButtonThemeData(
        style: FilledButton.styleFrom(
          shape: const StadiumBorder(),
          minimumSize: const Size(48, 44),
          textStyle: const TextStyle(
            fontFamily: fontFamily,
            fontFamilyFallback: fontFamilyFallback,
            fontWeight: FontWeight.w500,
          ),
        ),
      ),
      outlinedButtonTheme: OutlinedButtonThemeData(
        style: OutlinedButton.styleFrom(
          shape: const StadiumBorder(),
          minimumSize: const Size(48, 44),
          side: BorderSide(color: scheme.outline),
          textStyle: const TextStyle(
            fontFamily: fontFamily,
            fontFamilyFallback: fontFamilyFallback,
            fontWeight: FontWeight.w500,
          ),
        ),
      ),
      bottomSheetTheme: BottomSheetThemeData(
        backgroundColor: scheme.surface,
        surfaceTintColor: Colors.transparent,
        shape: const RoundedRectangleBorder(
          borderRadius: BorderRadius.vertical(top: Radius.circular(28)),
        ),
      ),
      extensions: [dekkiColors],
    );
  }
}

/// Convenience accessors for Dekki design tokens and motion preferences.
extension DekkiThemeContext on BuildContext {
  /// Returns the active [DekkiColors], falling back to light/dark defaults by brightness.
  DekkiColors get dekkiColors {
    final ext = Theme.of(this).extension<DekkiColors>();
    if (ext != null) {
      return ext;
    }
    return Theme.of(this).brightness == Brightness.dark
        ? DekkiColors.dark
        : DekkiColors.light;
  }

  /// Whether the platform or accessibility settings request reduced motion.
  bool get reduceMotion => MediaQuery.disableAnimationsOf(this);
}

/// Borderless green felt table surface from `docs/ui-design.md`.
///
/// When [stale] is true (e.g. reconnecting), the felt desaturates and dims.
class DekkiFeltSurface extends StatelessWidget {
  const DekkiFeltSurface({required this.child, this.stale = false, super.key});

  final Widget child;
  final bool stale;

  // Saturation 0.35 + brightness 0.85 approximation matching `.felt.stale`.
  static const ColorFilter _staleFilter = ColorFilter.matrix(<double>[
    0.450, 0.365, 0.035, 0, 0, //
    0.153, 0.662, 0.035, 0, 0, //
    0.153, 0.365, 0.332, 0, 0, //
    0, 0, 0, 1, 0, //
  ]);

  @override
  Widget build(BuildContext context) {
    final colors = context.dekkiColors;
    final felt = DecoratedBox(
      decoration: BoxDecoration(
        gradient: LinearGradient(
          begin: const Alignment(-0.2, -1),
          end: const Alignment(0.2, 1),
          colors: [colors.felt, colors.feltDeep],
        ),
      ),
      child: DefaultTextStyle.merge(
        style: TextStyle(color: colors.feltInk),
        child: child,
      ),
    );

    if (!stale) {
      return felt;
    }
    return ColorFiltered(colorFilter: _staleFilter, child: felt);
  }
}
