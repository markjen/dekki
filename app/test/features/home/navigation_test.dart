import 'package:dekki/app.dart';
import 'package:dekki/app_config.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

void main() {
  const narrow = Size(390, 844);

  Future<void> openHome(WidgetTester tester, {Size size = narrow}) async {
    tester.view.devicePixelRatio = 1;
    tester.view.physicalSize = size;
    addTearDown(tester.view.resetPhysicalSize);
    addTearDown(tester.view.resetDevicePixelRatio);
    await tester.pumpWidget(
      DekkiApp(config: AppConfig.forFlavor(AppFlavor.dev)),
    );
    await tester.pumpAndSettle();
  }

  testWidgets('opens an invite link and goes back to Home', (tester) async {
    tester.binding.platformDispatcher.defaultRouteNameTestValue = '/j/k7qx4mnd';
    addTearDown(
      tester.binding.platformDispatcher.clearDefaultRouteNameTestValue,
    );
    await openHome(tester);

    // The deep link lands on the resolved preview (#81).
    expect(find.text('Friday cards'), findsOneWidget);
    expect(find.text('Join table'), findsOneWidget);
    expect(find.byType(NavigationBar), findsNothing);
    await tester.pageBack();
    await tester.pumpAndSettle();

    expect(find.text('Recent tables'), findsOneWidget);
    expect(find.byType(NavigationBar), findsOneWidget);
  });

  testWidgets('opens a hand full screen and restores navigation on Back', (
    tester,
  ) async {
    await openHome(tester);
    await tester.tap(find.text('Rejoin'));
    await tester.pumpAndSettle();

    expect(find.text('Friday cards'), findsOneWidget);
    expect(find.byType(NavigationBar), findsNothing);

    await tester.pageBack();
    await tester.pumpAndSettle();
    expect(find.byType(NavigationBar), findsOneWidget);
  });

  testWidgets('uses a side rail on wide layouts and opens History', (
    tester,
  ) async {
    await openHome(tester, size: const Size(1040, 700));
    expect(find.byType(NavigationBar), findsNothing);
    expect(find.byType(NavigationRail), findsOneWidget);

    await tester.tap(find.text('History'));
    await tester.pumpAndSettle();
    expect(find.text('Family Big Two'), findsOneWidget);
  });

  testWidgets('previews an entered code without claiming to join', (
    tester,
  ) async {
    await openHome(tester);
    await tester.tap(find.text('Join table'));
    await tester.pumpAndSettle();

    await tester.enterText(find.byType(TextField), 'invalid');
    await tester.tap(find.text('Preview invite'));
    await tester.pumpAndSettle();
    expect(find.text('Enter an 8-character invite code.'), findsOneWidget);

    await tester.enterText(find.byType(TextField), 'k7qx 4mnd');
    await tester.tap(find.text('Preview invite'));
    await tester.pumpAndSettle();
    expect(find.text('Friday cards'), findsOneWidget);
    expect(
      find.text('Hosted by Priya · Hold\'em · 5 of 6 seated'),
      findsOneWidget,
    );
    expect(find.text('Your name at this table'), findsOneWidget);
  });
}
