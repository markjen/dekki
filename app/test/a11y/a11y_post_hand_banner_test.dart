/// Accessibility guideline coverage for the post-hand sign-in banner
/// (#115): the quiet prompt shown to guests between hands, offering
/// sign-in without blocking the next hand.
///
/// The banner previously had feature tests only
/// (`test/features/account/account_flow_test.dart`), so its tap targets,
/// labels and text contrast were never checked against the guidelines
/// the rest of the app is held to in this suite, and nothing pinned how
/// it is announced when it appears between hands.
library;

import 'package:dekki/features/account/post_hand_sign_in_banner.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../core/test_helpers.dart';
import 'a11y_test_helpers.dart';

const _message = 'Save your tables and history across devices.';

/// Pumps the banner on a phone-sized screen, optionally at a larger
/// text scale.
Future<void> _showBanner(
  WidgetTester tester, {
  required Brightness brightness,
  double textScaleFactor = 1.0,
  void Function()? onSignIn,
  void Function()? onDismiss,
}) async {
  setPhoneSize(tester);
  await tester.pumpWidget(
    buildDekkiTestApp(
      brightness: brightness,
      textScaleFactor: textScaleFactor,
      disableAnimations: true,
      child: Padding(
        padding: const EdgeInsets.all(16),
        child: Align(
          alignment: Alignment.topCenter,
          child: PostHandSignInPrompt(
            onSignIn: onSignIn ?? () {},
            onDismiss: onDismiss ?? () {},
          ),
        ),
      ),
    ),
  );
  await tester.pumpAndSettle();
}

void main() {
  setUpAll(loadBundledFonts);

  group('post-hand sign-in banner', () {
    for (final brightness in Brightness.values) {
      testWidgets('idle (${brightness.name})', (tester) async {
        var signIns = 0;
        var dismissals = 0;
        await _showBanner(
          tester,
          brightness: brightness,
          onSignIn: () => signIns++,
          onDismiss: () => dismissals++,
        );
        expect(find.text(_message), findsOneWidget);
        expect(find.text('Sign in'), findsOneWidget);
        expect(find.byTooltip('Dismiss'), findsOneWidget);
        await checkA11yGuidelines(tester);

        // The banner is one labelled live-region group: the container
        // label merges with the message into the node a screen reader
        // announces when the prompt appears between hands, while both
        // actions stay individually reachable labelled buttons.
        final semantics = tester.ensureSemantics();
        try {
          expect(
            tester.getSemantics(find.text(_message)),
            isSemantics(
              label: 'Optional sign in prompt\n$_message',
              isLiveRegion: true,
            ),
          );
          expect(
            tester.getSemantics(find.text('Sign in')),
            isSemantics(label: 'Sign in', isButton: true, hasTapAction: true),
          );
          expect(
            tester.getSemantics(find.byTooltip('Dismiss')),
            isSemantics(tooltip: 'Dismiss', isButton: true, hasTapAction: true),
          );
        } finally {
          semantics.dispose();
        }

        await tester.tap(find.text('Sign in'));
        await tester.tap(find.byTooltip('Dismiss'));
        await tester.pumpAndSettle();
        expect(signIns, 1);
        expect(dismissals, 1);
        expect(tester.takeException(), isNull);
      });

      testWidgets('appearing between hands does not steal focus '
          '(${brightness.name})', (tester) async {
        setPhoneSize(tester);
        var shown = false;
        var dismissals = 0;
        await tester.pumpWidget(
          buildDekkiTestApp(
            brightness: brightness,
            disableAnimations: true,
            child: StatefulBuilder(
              builder: (context, setState) => Padding(
                padding: const EdgeInsets.all(16),
                child: Column(
                  children: [
                    FilledButton(
                      onPressed: () => setState(() => shown = true),
                      child: const Text('Hand finished'),
                    ),
                    if (shown)
                      PostHandSignInPrompt(
                        onSignIn: () {},
                        onDismiss: () => setState(() {
                          shown = false;
                          dismissals++;
                        }),
                      ),
                  ],
                ),
              ),
            ),
          ),
        );
        await tester.pumpAndSettle();
        expect(find.text(_message), findsNothing);

        await tester.tap(find.text('Hand finished'));
        await tester.pumpAndSettle();
        expect(find.text(_message), findsOneWidget);
        await checkA11yGuidelines(tester);

        // The prompt is quiet: it announces itself through its live
        // region (asserted in the idle case) instead of moving focus
        // away from the table, so neither action grabs focus on
        // insertion.
        final focusedContext = FocusManager.instance.primaryFocus?.context;
        expect(
          focusedContext?.findAncestorWidgetOfExactType<PostHandSignInPrompt>(),
          isNull,
        );

        // Dismissing removes the prompt and leaves the host usable.
        await tester.tap(find.byTooltip('Dismiss'));
        await tester.pumpAndSettle();
        expect(find.text(_message), findsNothing);
        expect(dismissals, 1);
        expect(tester.takeException(), isNull);
      });

      testWidgets('large text (${brightness.name})', (tester) async {
        var signIns = 0;
        await _showBanner(
          tester,
          brightness: brightness,
          textScaleFactor: 2.0,
          onSignIn: () => signIns++,
        );
        expect(find.text(_message), findsOneWidget);
        await checkA11yGuidelines(tester);
        expect(tester.takeException(), isNull);

        // Both actions stay reachable at 2x text on a phone width.
        await tester.ensureVisible(find.text('Sign in'));
        await tester.tap(find.text('Sign in'));
        await tester.pumpAndSettle();
        expect(signIns, 1);
        expect(tester.takeException(), isNull);
      });
    }
  });
}
