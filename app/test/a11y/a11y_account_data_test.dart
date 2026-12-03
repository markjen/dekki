import 'package:dekki/app_config.dart';
import 'package:dekki/features/settings/settings_controller.dart';
import 'package:dekki/features/settings/settings_page.dart';
import 'package:dekki/features/settings/settings_store.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../core/test_helpers.dart';
import 'a11y_test_helpers.dart';

void main() {
  setUpAll(loadBundledRobotoFonts);

  for (final brightness in Brightness.values) {
    for (final textScale in [1.0, 2.0]) {
      for (final deleteAccount in [true, false]) {
        final entry = deleteAccount ? 'Delete account' : 'Clear guest data';
        final title = deleteAccount
            ? 'Delete your account?'
            : 'Clear guest data?';
        final confirm = deleteAccount
            ? 'Delete my account'
            : 'Clear guest data';

        testWidgets('$entry (${brightness.name}, ${textScale}x text)', (
          tester,
        ) async {
          setPhoneSize(tester);
          final controller = SettingsController(InMemorySettingsStore());
          addTearDown(controller.dispose);
          var confirmations = 0;
          Future<void> onConfirmed() async => confirmations++;

          await tester.pumpWidget(
            buildDekkiTestApp(
              brightness: brightness,
              textScaleFactor: textScale,
              disableAnimations: true,
              child: SettingsPage(
                controller: controller,
                config: AppConfig.forFlavor(AppFlavor.dev),
                accountStatus: deleteAccount
                    ? 'Signed in'
                    : 'Guest on this phone',
                onAccountTap: () {},
                onDeleteAccount: deleteAccount ? onConfirmed : null,
                onClearGuestData: deleteAccount ? null : onConfirmed,
                loadAppVersion: () async => '1.0.0+1',
              ),
            ),
          );
          await tester.pumpAndSettle();
          final row = find.widgetWithText(ListTile, entry);
          await tester.scrollUntilVisible(row, 120);
          await tester.tap(row);
          await tester.pumpAndSettle();

          final dialog = find.byType(AlertDialog);
          expect(
            find.descendant(of: dialog, matching: find.text(title)),
            findsOneWidget,
          );
          final confirmButton = find.descendant(
            of: dialog,
            matching: find.widgetWithText(TextButton, confirm),
          );
          expect(confirmButton.hitTestable(), findsOneWidget);
          await checkA11yGuidelines(tester);

          final cancel = find.descendant(
            of: dialog,
            matching: find.widgetWithText(TextButton, 'Cancel'),
          );
          expect(cancel.hitTestable(), findsOneWidget);
          await tester.tap(cancel);
          await tester.pumpAndSettle();
          expect(dialog, findsNothing);
          expect(confirmations, 0);
          expect(tester.takeException(), isNull);
        });
      }
    }
  }
}
