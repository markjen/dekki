import 'dart:io';

import 'package:dekki/core/core.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

bool _fontsLoaded = false;

/// Loads the bundled Roboto font assets into the Flutter test engine so
/// golden tests render authentic typography instead of Ahem fallback glyphs.
Future<void> loadBundledRobotoFonts() async {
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
  _fontsLoaded = true;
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
