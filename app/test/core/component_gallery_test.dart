import 'package:dekki/app.dart';
import 'package:dekki/app_config.dart';
import 'package:dekki/core/core.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

void main() {
  testWidgets('Component gallery route is available in dev flavor only', (
    tester,
  ) async {
    await tester.pumpWidget(
      DekkiApp(config: AppConfig.forFlavor(AppFlavor.dev)),
    );

    await tester.tap(find.byTooltip('Settings'));
    await tester.pumpAndSettle();

    // The gallery entry sits in the About section, below the fold on the
    // default test surface. scrollUntilVisible builds it (it stops once
    // the tile's top edge enters the viewport), then ensureVisible brings
    // the whole tile on screen so the tap lands on it.
    await tester.scrollUntilVisible(find.text('Component gallery'), 100);
    await tester.ensureVisible(find.text('Component gallery'));
    await tester.pumpAndSettle();
    final galleryButton = find.text('Component gallery');
    expect(galleryButton, findsOneWidget);

    await tester.tap(galleryButton);
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 400));

    expect(find.byType(ComponentGalleryPage), findsOneWidget);
    expect(find.text('Dekki Component Gallery'), findsOneWidget);
  });

  for (final flavor in const [AppFlavor.staging, AppFlavor.prod]) {
    testWidgets('Component gallery route is absent in ${flavor.name} flavor', (
      tester,
    ) async {
      await tester.pumpWidget(DekkiApp(config: AppConfig.forFlavor(flavor)));

      await tester.tap(find.byTooltip('Settings'));
      await tester.pumpAndSettle();

      expect(find.text('Component gallery'), findsNothing);
      final app = tester.widget<MaterialApp>(find.byType(MaterialApp));
      expect(
        app.routes?.containsKey(ComponentGalleryPage.routeName) ?? false,
        isFalse,
      );
    });
  }
}
