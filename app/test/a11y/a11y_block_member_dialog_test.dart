/// Accessibility guideline coverage for the Block / Unblock player
/// confirmation dialog (#115): the modal dialog opened from a player's
/// details sheet before blocking or unblocking them, plus the outcome
/// snack bar that reports whether the change was filed.
///
/// The dialog previously had feature tests only
/// (`test/features/table/block_member_test.dart`), so its actions and
/// the outcome announcement were never checked against the tap-target,
/// labelled-target and text-contrast guidelines the rest of the app is
/// held to in this suite.
library;

import 'package:dekki/api/gen/dekki/card/v1/table.pb.dart';
import 'package:dekki/features/table/block_member_action.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../core/test_helpers.dart';
import 'a11y_test_helpers.dart';

/// Pumps a host screen whose button opens a details sheet carrying the
/// block entry (as the table and lobby sheets do), taps through the
/// sheet, and leaves the confirmation dialog open.
Future<void> _showDialog(
  WidgetTester tester, {
  required Brightness brightness,
  required BlockPlayerHandler onBlockPlayer,
  bool blocked = false,
  double textScaleFactor = 1.0,
  String displayName = 'Taylor',
}) async {
  setPhoneSize(tester);
  await tester.pumpWidget(
    buildDekkiTestApp(
      brightness: brightness,
      textScaleFactor: textScaleFactor,
      disableAnimations: true,
      child: Builder(
        builder: (screenContext) => Center(
          child: FilledButton(
            onPressed: () => showModalBottomSheet<void>(
              context: screenContext,
              builder: (sheetContext) => SafeArea(
                child: Padding(
                  padding: const EdgeInsets.all(16),
                  child: blockMemberAction(
                    // The screen behind the sheet, as in production, so
                    // the outcome snack bar outlives the sheet pop.
                    context: screenContext,
                    sessionId: 'table-a11y',
                    viewerMemberId: 'viewer',
                    member: MemberView(
                      memberId: 'other',
                      displayName: displayName,
                      seatNumber: 2,
                      blockedByViewer: blocked,
                    ),
                    onBlockPlayer: onBlockPlayer,
                  ),
                ),
              ),
            ),
            child: const Text('Open details'),
          ),
        ),
      ),
    ),
  );
  await tester.pumpAndSettle();
  await tester.tap(find.text('Open details'));
  await tester.pumpAndSettle();
  await tester.tap(find.text(blocked ? 'Unblock player' : 'Block player'));
  await tester.pumpAndSettle();
}

void main() {
  setUpAll(loadBundledFonts);

  group('block player dialog', () {
    for (final brightness in Brightness.values) {
      testWidgets('block confirmation (${brightness.name})', (tester) async {
        final calls = <bool>[];
        await _showDialog(
          tester,
          brightness: brightness,
          onBlockPlayer:
              ({
                required sessionId,
                required memberId,
                required blocked,
              }) async {
                calls.add(blocked);
              },
        );
        expect(find.text('Block Taylor?'), findsOneWidget);
        expect(find.textContaining('hidden from your'), findsOneWidget);
        expect(find.textContaining('is not told'), findsOneWidget);
        await checkA11yGuidelines(tester);

        // Both actions are labelled buttons a screen reader can reach,
        // and neither is a bare icon.
        final semantics = tester.ensureSemantics();
        try {
          // The title is a heading, so a screen reader user can jump
          // to the question before the consequences are read.
          expect(
            tester.getSemantics(find.text('Block Taylor?')),
            isSemantics(label: 'Block Taylor?', isHeader: true),
          );
          for (final label in ['Cancel', 'Block']) {
            expect(
              tester.getSemantics(find.text(label)),
              isSemantics(
                label: label,
                isButton: true,
                hasTapAction: true,
                isEnabled: true,
              ),
              reason: label,
            );
          }
        } finally {
          semantics.dispose();
        }

        // Cancelling files nothing and leaves no snack bar behind.
        await tester.tap(find.widgetWithText(TextButton, 'Cancel'));
        await tester.pumpAndSettle();
        expect(find.text('Block Taylor?'), findsNothing);
        expect(calls, isEmpty);
        expect(find.byType(SnackBar), findsNothing);
        expect(tester.takeException(), isNull);
      });

      testWidgets('unblock confirmation and outcome (${brightness.name})', (
        tester,
      ) async {
        final calls = <bool>[];
        await _showDialog(
          tester,
          brightness: brightness,
          blocked: true,
          onBlockPlayer:
              ({
                required sessionId,
                required memberId,
                required blocked,
              }) async {
                calls.add(blocked);
              },
        );
        expect(find.text('Unblock Taylor?'), findsOneWidget);
        expect(find.textContaining('share new'), findsOneWidget);
        await checkA11yGuidelines(tester);
        final titleSemantics = tester.ensureSemantics();
        try {
          expect(
            tester.getSemantics(find.text('Unblock Taylor?')),
            isSemantics(label: 'Unblock Taylor?', isHeader: true),
          );
        } finally {
          titleSemantics.dispose();
        }

        await tester.tap(find.widgetWithText(FilledButton, 'Unblock'));
        await tester.pumpAndSettle();
        expect(calls, [false]);

        // The outcome appears without moving focus, so it must be a
        // live region for a screen reader to announce it.
        const message = 'Taylor unblocked.';
        expect(find.text(message), findsOneWidget);
        final semantics = tester.ensureSemantics();
        try {
          expect(
            tester.getSemantics(find.bySemanticsLabel(message)),
            isSemantics(label: message, isLiveRegion: true),
          );
        } finally {
          semantics.dispose();
        }
        await checkA11yGuidelines(tester);
        expect(tester.takeException(), isNull);
      });

      testWidgets('block failure is announced (${brightness.name})', (
        tester,
      ) async {
        await _showDialog(
          tester,
          brightness: brightness,
          onBlockPlayer:
              ({
                required sessionId,
                required memberId,
                required blocked,
              }) async {
                throw StateError('offline');
              },
        );
        await tester.tap(find.widgetWithText(FilledButton, 'Block'));
        await tester.pumpAndSettle();

        const message = 'Couldn’t block Taylor. Try again.';
        expect(find.text(message), findsOneWidget);
        final semantics = tester.ensureSemantics();
        try {
          expect(
            tester.getSemantics(find.bySemanticsLabel(message)),
            isSemantics(label: message, isLiveRegion: true),
          );
        } finally {
          semantics.dispose();
        }
        await checkA11yGuidelines(tester);
        expect(tester.takeException(), isNull);
      });
    }

    testWidgets('block confirmation at 200% text with a long name', (
      tester,
    ) async {
      await _showDialog(
        tester,
        brightness: Brightness.light,
        textScaleFactor: 2.0,
        displayName: 'Alexandria Featherstonehaugh',
        onBlockPlayer: ({
          required sessionId,
          required memberId,
          required blocked,
        }) async {},
      );
      expect(find.text('Block Alexandria Featherstonehaugh?'), findsOneWidget);
      await checkA11yGuidelines(tester);
      expect(
        find.widgetWithText(FilledButton, 'Block').hitTestable(),
        findsOneWidget,
      );
      expect(tester.takeException(), isNull);
    });
  });
}
