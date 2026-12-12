/// Accessibility guideline coverage for the two destructive account
/// confirmations (#115): "Delete your account?" (opened from Settings
/// when signed in) and "Clear guest data?" (opened from Settings as a
/// guest), both in `features/account/delete_account_dialog.dart`.
///
/// The dialogs previously had feature tests only
/// (`test/features/settings/settings_page_test.dart`), so their
/// actions, title and body were never checked against the tap-target,
/// labelled-target and text-contrast guidelines the rest of the app is
/// held to in this suite, nor read the way a screen reader meets them.
library;

import 'package:dekki/features/account/delete_account_dialog.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../core/test_helpers.dart';
import 'a11y_test_helpers.dart';

/// One destructive confirmation under test.
class _Dialog {
  const _Dialog({
    required this.name,
    required this.show,
    required this.title,
    required this.bodyStart,
    required this.confirm,
  });

  final String name;
  final Future<bool> Function(BuildContext context) show;
  final String title;
  final String bodyStart;
  final String confirm;
}

const _dialogs = [
  _Dialog(
    name: 'delete account',
    show: showDeleteAccountDialog,
    title: 'Delete your account?',
    bodyStart: 'This retires your membership on every table',
    confirm: 'Delete my account',
  ),
  _Dialog(
    name: 'clear guest data',
    show: showClearGuestDataDialog,
    title: 'Clear guest data?',
    bodyStart: 'This removes the guest data stored on this phone',
    confirm: 'Clear guest data',
  ),
];

/// Pumps a host screen whose one button opens [dialog], taps it, and
/// leaves the dialog open. Each answer is appended to [answers].
Future<void> _showDialog(
  WidgetTester tester, {
  required _Dialog dialog,
  required Brightness brightness,
  double textScaleFactor = 1.0,
  List<bool>? answers,
}) async {
  setPhoneSize(tester);
  await tester.pumpWidget(
    buildDekkiTestApp(
      brightness: brightness,
      textScaleFactor: textScaleFactor,
      disableAnimations: true,
      child: Builder(
        builder: (context) => Center(
          child: FilledButton(
            onPressed: () async {
              final answer = await dialog.show(context);
              answers?.add(answer);
            },
            child: const Text('Open dialog'),
          ),
        ),
      ),
    ),
  );
  await tester.pumpAndSettle();
  await tester.tap(find.text('Open dialog'));
  await tester.pumpAndSettle();
}

void main() {
  setUpAll(loadBundledFonts);

  for (final dialog in _dialogs) {
    group('${dialog.name} confirmation', () {
      for (final brightness in Brightness.values) {
        testWidgets('meets the guidelines (${brightness.name})', (
          tester,
        ) async {
          await _showDialog(tester, dialog: dialog, brightness: brightness);
          expect(find.text(dialog.title), findsOneWidget);
          expect(find.textContaining(dialog.bodyStart), findsOneWidget);
          await checkA11yGuidelines(tester);
          expect(tester.takeException(), isNull);
        });
      }

      testWidgets('reads as a named dialog with a heading and two actions', (
        tester,
      ) async {
        await _showDialog(tester, dialog: dialog, brightness: Brightness.light);
        final semantics = tester.ensureSemantics();
        try {
          // The title is announced as a heading, so a screen reader
          // user can jump to it and knows which question is being
          // asked before the consequences are read.
          expect(
            tester.getSemantics(find.text(dialog.title)),
            isSemantics(label: dialog.title, isHeader: true),
          );
          // The body is read as its own node, in full, after the title.
          expect(
            tester.getSemantics(find.textContaining(dialog.bodyStart)).label,
            startsWith(dialog.bodyStart),
          );
          // Both answers are separate, labelled buttons; the destructive
          // one names exactly what it does rather than a bare "OK".
          for (final label in ['Cancel', dialog.confirm]) {
            expect(
              tester.getSemantics(find.widgetWithText(TextButton, label)),
              isSemantics(
                label: label,
                isButton: true,
                isEnabled: true,
                isFocusable: true,
                hasEnabledState: true,
                hasTapAction: true,
                hasFocusAction: true,
              ),
            );
          }
        } finally {
          semantics.dispose();
        }
        expect(tester.takeException(), isNull);
      });

      testWidgets('cancel answers no and confirm answers yes', (tester) async {
        final answers = <bool>[];
        await _showDialog(
          tester,
          dialog: dialog,
          brightness: Brightness.light,
          answers: answers,
        );
        await tester.tap(find.widgetWithText(TextButton, 'Cancel'));
        await tester.pumpAndSettle();
        expect(find.text(dialog.title), findsNothing);

        await tester.tap(find.text('Open dialog'));
        await tester.pumpAndSettle();
        await tester.tap(find.widgetWithText(TextButton, dialog.confirm));
        await tester.pumpAndSettle();
        expect(find.text(dialog.title), findsNothing);
        expect(answers, [false, true]);
      });

      for (final brightness in Brightness.values) {
        testWidgets('at 200% text (${brightness.name})', (tester) async {
          await _showDialog(
            tester,
            dialog: dialog,
            brightness: brightness,
            textScaleFactor: 2.0,
          );
          await checkA11yGuidelines(tester);
          // Both actions stay reachable when the long body and the
          // enlarged buttons no longer fit on one row.
          for (final label in ['Cancel', dialog.confirm]) {
            expect(
              find.widgetWithText(TextButton, label).hitTestable(),
              findsOneWidget,
              reason: label,
            );
          }
          expect(tester.takeException(), isNull);
        });
      }
    });
  }
}
