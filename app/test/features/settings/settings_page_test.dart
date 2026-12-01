import 'package:dekki/app.dart';
import 'package:dekki/app_config.dart';
import 'package:dekki/core/core.dart';
import 'package:dekki/features/home/home_shell.dart';
import 'package:dekki/features/settings/settings_controller.dart';
import 'package:dekki/features/settings/settings_page.dart';
import 'package:dekki/features/settings/settings_preferences.dart';
import 'package:dekki/features/settings/settings_store.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../../core/test_helpers.dart';

Future<SettingsController> _pumpSettings(
  WidgetTester tester, {
  required void Function() onAccountTap,
  AppFlavor flavor = AppFlavor.dev,
  SettingsPreferences initialPreferences = const SettingsPreferences(),
  List<Uri>? openedLinks,
  bool Function()? openLinkShouldThrow,
  Future<void> Function()? onDeleteAccount,
  Future<void> Function()? onClearGuestData,
}) async {
  final store = InMemorySettingsStore();
  final controller = SettingsController(
    store,
    initialPreferences: initialPreferences,
  );
  await tester.pumpWidget(
    buildDekkiTestApp(
      disableAnimations: true,
      child: SettingsPage(
        controller: controller,
        config: AppConfig.forFlavor(flavor),
        onAccountTap: onAccountTap,
        onDeleteAccount: onDeleteAccount,
        onClearGuestData: onClearGuestData,
        openLink: openedLinks == null && openLinkShouldThrow == null
            ? null
            : (url) async {
                if (openLinkShouldThrow != null && openLinkShouldThrow()) {
                  throw StateError('refused');
                }
                openedLinks?.add(url);
              },
        loadAppVersion: () async => '1.0.0+1',
      ),
    ),
  );
  await tester.pumpAndSettle();
  return controller;
}

void main() {
  testWidgets('appearance segments reflect and change the preference', (
    tester,
  ) async {
    var accountTaps = 0;
    final controller = await _pumpSettings(
      tester,
      onAccountTap: () => accountTaps++,
    );
    expect(controller.preferences.appearance, DekkiThemeMode.auto);

    await tester.tap(find.text('Dark'));
    await tester.pump();

    expect(controller.preferences.appearance, DekkiThemeMode.dark);
    // The change is applied immediately; the page rebuilds from the
    // controller, so Dark stays the selected segment.
    final darkSegment = tester.widget<SegmentedButton<DekkiThemeMode>>(
      find.byType(SegmentedButton<DekkiThemeMode>).first,
    );
    expect(darkSegment.selected, {DekkiThemeMode.dark});
    expect(accountTaps, 0);
  });

  testWidgets('hold-to-peek segments reflect and persist the preference', (
    tester,
  ) async {
    final store = InMemorySettingsStore();
    final controller = SettingsController(store);
    await tester.pumpWidget(
      buildDekkiTestApp(
        disableAnimations: true,
        child: SettingsPage(
          controller: controller,
          config: AppConfig.forFlavor(AppFlavor.dev),
          onAccountTap: () {},
          loadAppVersion: () async => '1.0.0+1',
        ),
      ),
    );
    await tester.pumpAndSettle();
    expect(controller.preferences.holdToPeek, HoldToPeek.nearby);

    await tester.tap(find.text('Never'));
    await tester.pump();

    expect(controller.preferences.holdToPeek, HoldToPeek.never);
    expect(
      await store.load(),
      const SettingsPreferences(holdToPeek: HoldToPeek.never),
    );
  });

  testWidgets('About links open the info-site URL for the flavor', (
    tester,
  ) async {
    final opened = <Uri>[];
    await _pumpSettings(
      tester,
      flavor: AppFlavor.staging,
      openedLinks: opened,
      onAccountTap: () {},
    );

    await tester.tap(find.text('Privacy policy'));
    await tester.pump();
    await tester.tap(find.text('How to play'));
    await tester.pump();

    expect(opened, [
      Uri.parse('https://staging.dekki.games/privacy'),
      Uri.parse('https://staging.dekki.games/how-to-play'),
    ]);
  });

  testWidgets('a refused link tells the user instead of crashing', (
    tester,
  ) async {
    await _pumpSettings(
      tester,
      openLinkShouldThrow: () => true,
      onAccountTap: () {},
    );

    // 'Support' is the last About link, below the fold on the default
    // test surface; scroll it into view so the ListView builds it.
    await tester.scrollUntilVisible(find.text('Support'), 100);
    await tester.tap(find.text('Support'));
    await tester.pump();

    expect(find.text("Couldn't open the link."), findsOneWidget);
  });

  testWidgets('account row shows guest status and opens the accounts flow', (
    tester,
  ) async {
    var accountTaps = 0;
    await _pumpSettings(tester, onAccountTap: () => accountTaps++);

    expect(find.text('Guest on this phone'), findsOneWidget);
    await tester.tap(find.text('Sign in'));
    await tester.pump();
    expect(accountTaps, 1);
  });

  testWidgets('delete and clear rows are hidden until wired', (tester) async {
    await _pumpSettings(tester, onAccountTap: () {});
    expect(find.text('Delete account'), findsNothing);
    expect(find.text('Clear guest data'), findsNothing);
  });

  testWidgets('delete account asks for confirmation before acting', (
    tester,
  ) async {
    var deletes = 0;
    await _pumpSettings(
      tester,
      onAccountTap: () {},
      onDeleteAccount: () async => deletes++,
    );

    await tester.tap(find.text('Delete account'));
    await tester.pumpAndSettle();
    expect(find.text('Delete your account?'), findsOneWidget);

    // Cancelling leaves the account alone.
    await tester.tap(find.text('Cancel'));
    await tester.pumpAndSettle();
    expect(deletes, 0);

    await tester.tap(find.text('Delete account'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Delete my account'));
    await tester.pumpAndSettle();
    expect(deletes, 1);
    expect(find.text('Account deletion requested.'), findsOneWidget);
  });

  testWidgets('clear guest data asks for confirmation before acting', (
    tester,
  ) async {
    var clears = 0;
    await _pumpSettings(
      tester,
      onAccountTap: () {},
      onClearGuestData: () async => clears++,
    );

    await tester.tap(find.text('Clear guest data'));
    await tester.pumpAndSettle();
    expect(find.text('Clear guest data?'), findsOneWidget);

    // The tile behind the dialog shares the label; tap the dialog button.
    await tester.tap(find.widgetWithText(TextButton, 'Clear guest data'));
    await tester.pumpAndSettle();
    expect(clears, 1);
    expect(find.text('Guest data cleared.'), findsOneWidget);
  });

  testWidgets('a failed deletion tells the user instead of crashing', (
    tester,
  ) async {
    await _pumpSettings(
      tester,
      onAccountTap: () {},
      onDeleteAccount: () async => throw StateError('offline'),
    );

    await tester.tap(find.text('Delete account'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Delete my account'));
    await tester.pumpAndSettle();
    expect(
      find.text('Couldn\u2019t delete your account. Try again.'),
      findsOneWidget,
    );
  });

  testWidgets('version row shows the app version', (tester) async {
    await _pumpSettings(tester, onAccountTap: () {});
    // The version row is last in the list, below the fold on the default
    // test surface; scroll it into view so the ListView builds it.
    await tester.scrollUntilVisible(find.text('1.0.0+1'), 100);
    expect(find.text('1.0.0+1'), findsOneWidget);
  });

  testWidgets('Auto follows the system theme live', (tester) async {
    await tester.pumpWidget(
      DekkiApp(config: AppConfig.forFlavor(AppFlavor.dev)),
    );
    await tester.pumpAndSettle();

    BuildContext appContext() => tester.element(find.byType(HomeShell).first);
    // The test platform starts in light mode.
    expect(Theme.of(appContext()).brightness, Brightness.light);

    tester.platformDispatcher.platformBrightnessTestValue = Brightness.dark;
    addTearDown(tester.platformDispatcher.clearPlatformBrightnessTestValue);
    // The theme follows one frame after the MediaQuery update: the
    // brightness change rebuilds MediaQuery first, which then marks the
    // app dirty, so a single pump leaves the old theme in place.
    await tester.pumpAndSettle();

    expect(Theme.of(appContext()).brightness, Brightness.dark);

    tester.platformDispatcher.platformBrightnessTestValue = Brightness.light;
    await tester.pumpAndSettle();

    expect(Theme.of(appContext()).brightness, Brightness.light);
  });
}
