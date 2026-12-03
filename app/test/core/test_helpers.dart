import 'dart:io';

import 'package:dekki/core/core.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

bool _fontsLoaded = false;
bool _materialIconsLoaded = false;

/// Loads the bundled font assets into the Flutter test engine so golden
/// tests render authentic typography instead of Ahem fallback glyphs:
/// the bundled Roboto weights, plus the bundled Noto Sans Symbols 2
/// subset (`assets/fonts/NotoSansSymbols2-Regular.ttf`) that covers the
/// glyphs Roboto lacks — suit glyphs ♠♥♦♣, 🂠, ▶ ★ ✓ ✕ (see #443).
/// Without the subset, table labels, seat tags, and snackbars render
/// those glyphs as tofu boxes in the goldens.
Future<void> loadBundledFonts() async {
  if (_fontsLoaded) {
    return;
  }
  const files = <String>[
    'assets/fonts/Roboto-Regular.ttf',
    'assets/fonts/Roboto-Italic.ttf',
    'assets/fonts/Roboto-Medium.ttf',
    'assets/fonts/Roboto-MediumItalic.ttf',
    'assets/fonts/Roboto-Bold.ttf',
    'assets/fonts/Roboto-BoldItalic.ttf',
  ];
  final loader = FontLoader(DekkiTheme.fontFamily);
  for (final path in files) {
    final bytes = File(path).readAsBytesSync();
    loader.addFont(Future<ByteData>.value(ByteData.sublistView(bytes)));
  }
  await loader.load();
  final symbolBytes = File('assets/fonts/NotoSansSymbols2-Regular.ttf')
      .readAsBytesSync();
  final symbolLoader = FontLoader(DekkiTheme.symbolFontFamily);
  symbolLoader.addFont(
    Future<ByteData>.value(ByteData.sublistView(symbolBytes)),
  );
  await symbolLoader.load();
  _fontsLoaded = true;
}

/// Loads the MaterialIcons font from the Flutter SDK into the test engine so
/// golden tests render real `Icon(Icons.…)` glyphs instead of tofu boxes.
///
/// The font is read from the SDK at test time — no font file is copied into
/// the repo. `flutter test` runs inside the `flutter_tester` binary under
/// `<sdk>/bin/cache/artifacts/engine/<platform>/`, so the SDK root is found
/// by walking up from the test executable; `FLUTTER_ROOT` is tried as a
/// fallback. Throws a [StateError] with the searched locations when the font
/// cannot be found, instead of silently rendering tofu goldens.
Future<void> loadMaterialIconsFont() async {
  if (_materialIconsLoaded) {
    return;
  }
  final file = _findMaterialIconsFont();
  final bytes = file.readAsBytesSync();
  final loader = FontLoader('MaterialIcons');
  loader.addFont(Future<ByteData>.value(ByteData.sublistView(bytes)));
  await loader.load();
  _materialIconsLoaded = true;
}

File _findMaterialIconsFont() {
  const relativePath =
      'bin/cache/artifacts/material_fonts/MaterialIcons-Regular.otf';
  var dir = File(Platform.resolvedExecutable).parent;
  for (var i = 0; i < 8; i++) {
    final candidate = File('${dir.path}/$relativePath');
    if (candidate.existsSync()) {
      return candidate;
    }
    if (dir.parent.path == dir.path) {
      break;
    }
    dir = dir.parent;
  }
  final flutterRoot = Platform.environment['FLUTTER_ROOT'];
  if (flutterRoot != null) {
    final candidate = File('$flutterRoot/$relativePath');
    if (candidate.existsSync()) {
      return candidate;
    }
  }
  throw StateError(
    'MaterialIcons-Regular.otf not found in the Flutter SDK. '
    'Searched upward from ${Platform.resolvedExecutable} and '
    'FLUTTER_ROOT=$flutterRoot for $relativePath.',
  );
}

/// Loads every font the golden tests need: bundled fonts (Roboto plus the
/// symbol subset) and the MaterialIcons font from the Flutter SDK.
Future<void> loadTestFonts() async {
  await loadBundledFonts();
  await loadMaterialIconsFont();
}

/// Wraps [child] in a themed [MaterialApp] with optional text scaling and
/// reduced-motion settings for widget and golden tests.
Widget buildDekkiTestApp({
  required Widget child,
  Brightness brightness = Brightness.light,
  double textScaleFactor = 1.0,
  bool disableAnimations = false,
}) {
  final theme = brightness == Brightness.dark
      ? DekkiTheme.dark()
      : DekkiTheme.light();
  return MaterialApp(
    debugShowCheckedModeBanner: false,
    theme: theme,
    builder: (context, inner) {
      final media = MediaQuery.of(context);
      return MediaQuery(
        data: media.copyWith(
          textScaler: TextScaler.linear(textScaleFactor),
          disableAnimations: disableAnimations,
        ),
        child: inner!,
      );
    },
    home: Scaffold(body: child),
  );
}
