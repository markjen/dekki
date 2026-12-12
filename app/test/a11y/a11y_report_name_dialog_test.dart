/// Accessibility guideline coverage for the report-name dialog (#115):
/// the modal dialog opened from a player's details sheet (or a table
/// title) to report a display name, with a reason radio group, an
/// optional detail field, and Cancel/Report actions.
///
/// The dialog previously had feature tests only
/// (`test/features/table/report_name_test.dart`), so its radio targets,
/// detail field, busy state and inline error were never checked against
/// the tap-target, labelled-target and text-contrast guidelines the
/// rest of the app is held to in this suite.
library;

import 'dart:async';
import 'dart:ui' as ui;

import 'package:dekki/api/gen/dekki/card/v1/table.pb.dart';
import 'package:dekki/features/table/report_name_dialog.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../core/test_helpers.dart';
import 'a11y_test_helpers.dart';

/// Pumps a host screen whose one button opens the report-name dialog,
/// taps it, and leaves the dialog open for the guideline checks.
Future<void> _showDialog(
  WidgetTester tester, {
  required Brightness brightness,
  required Future<void> Function(ReportNameSubmission submission) onSubmit,
  String reportedName = 'Taylor',
}) async {
  setPhoneSize(tester);
  await tester.pumpWidget(
    buildDekkiTestApp(
      brightness: brightness,
      disableAnimations: true,
      child: Builder(
        builder: (context) => Center(
          child: FilledButton(
            onPressed: () => showReportNameDialog(
              context: context,
              sessionId: 'table-a11y',
              reportedMemberId: 'other',
              reportedName: reportedName,
              onSubmit: onSubmit,
            ),
            child: const Text('Open report'),
          ),
        ),
      ),
    ),
  );
  await tester.pumpAndSettle();
  await tester.tap(find.text('Open report'));
  await tester.pumpAndSettle();
}

void main() {
  setUpAll(loadBundledFonts);

  group('report-name dialog', () {
    for (final brightness in Brightness.values) {
      testWidgets('idle with the default reason (${brightness.name})', (
        tester,
      ) async {
        await _showDialog(
          tester,
          brightness: brightness,
          onSubmit: (_) async {},
        );
        expect(find.text('Report Taylor'), findsOneWidget);
        expect(find.text('Why are you reporting this name?'), findsOneWidget);
        for (final label in reportReasonLabels.values) {
          expect(find.text(label), findsOneWidget);
        }
        expect(find.text('Detail (optional)'), findsOneWidget);
        await checkA11yGuidelines(tester);

        // Each reason is one checked-state radio target carrying its
        // label, with the default reason checked and the rest not, so a
        // screen reader announces the current choice.
        final semantics = tester.ensureSemantics();
        try {
          // The title is a heading, so a screen reader user can jump
          // to who is being reported before the reasons are read.
          expect(
            tester.getSemantics(find.text('Report Taylor')),
            isSemantics(label: 'Report Taylor', isHeader: true),
          );
          for (final entry in reportReasonLabels.entries) {
            expect(
              tester.getSemantics(find.text(entry.value)),
              isSemantics(
                label: entry.value,
                hasCheckedState: true,
                isChecked:
                    entry.key == ReportReason.REPORT_REASON_OFFENSIVE_NAME,
                hasTapAction: true,
              ),
            );
          }
        } finally {
          semantics.dispose();
        }
        for (final label in ['Cancel', 'Report']) {
          expect(
            tester.getSemantics(find.text(label)),
            isSemantics(label: label, isButton: true, hasTapAction: true),
          );
        }
        expect(tester.takeException(), isNull);
      });

      testWidgets('changed reason and detail entered (${brightness.name})', (
        tester,
      ) async {
        final submissions = <ReportNameSubmission>[];
        await _showDialog(
          tester,
          brightness: brightness,
          onSubmit: (submission) async => submissions.add(submission),
        );
        await tester.tap(find.text('Spam'));
        await tester.enterText(find.byType(TextField), 'keeps shouting ads');
        await tester.pumpAndSettle();
        await checkA11yGuidelines(tester);

        // The checked state follows the tap, so the announced choice is
        // the one that will be filed.
        final semantics = tester.ensureSemantics();
        try {
          expect(
            tester.getSemantics(find.text('Spam')),
            isSemantics(
              label: 'Spam',
              hasCheckedState: true,
              isChecked: true,
              hasTapAction: true,
            ),
          );
          expect(
            tester.getSemantics(find.text('Offensive name')),
            isSemantics(
              label: 'Offensive name',
              hasCheckedState: true,
              isChecked: false,
              hasTapAction: true,
            ),
          );
        } finally {
          semantics.dispose();
        }

        await tester.tap(find.widgetWithText(FilledButton, 'Report'));
        await tester.pumpAndSettle();
        expect(find.text('Report Taylor'), findsNothing);
        expect(submissions, hasLength(1));
        expect(submissions.single.reason, ReportReason.REPORT_REASON_SPAM);
        expect(submissions.single.detail, 'keeps shouting ads');
        expect(tester.takeException(), isNull);
      });

      testWidgets('busy while the report is sending (${brightness.name})', (
        tester,
      ) async {
        final pending = Completer<void>();
        await _showDialog(
          tester,
          brightness: brightness,
          onSubmit: (_) => pending.future,
        );
        await tester.tap(find.widgetWithText(FilledButton, 'Report'));
        // Let the buttons' disabled-colour animation settle so the
        // guideline checks see the steady busy state, not a mid-fade
        // frame (white label over the already-faded container).
        await tester.pump();
        await tester.pump(const Duration(milliseconds: 300));
        expect(find.text('Sending…'), findsOneWidget);
        await checkA11yGuidelines(tester);

        // Every control is disabled while a submission is in flight, so
        // the report cannot be sent twice or edited underneath itself.
        final semantics = tester.ensureSemantics();
        try {
          for (final label in ['Cancel', 'Sending…']) {
            expect(
              tester.getSemantics(find.text(label)).flagsCollection.isEnabled,
              ui.Tristate.isFalse,
              reason: label,
            );
          }
        } finally {
          semantics.dispose();
        }
        expect(
          tester.widget<TextField>(find.byType(TextField)).enabled,
          isFalse,
        );

        pending.complete();
        await tester.pumpAndSettle();
        expect(find.text('Report Taylor'), findsNothing);
        expect(tester.takeException(), isNull);
      });

      testWidgets('send failure is announced (${brightness.name})', (
        tester,
      ) async {
        await _showDialog(
          tester,
          brightness: brightness,
          onSubmit: (_) async => throw StateError('offline'),
        );
        await tester.tap(find.widgetWithText(FilledButton, 'Report'));
        await tester.pumpAndSettle();
        const message = 'Couldn’t send the report. Bad state: offline';
        expect(find.text(message), findsOneWidget);

        // The error appears in place without moving focus, so it must be
        // a live region for a screen reader to announce it (the pattern
        // the join and sign-in errors already follow).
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

        // The dialog recovers: Report is enabled again for a retry.
        expect(
          tester.getSemantics(find.text('Report')),
          isSemantics(
            label: 'Report',
            isButton: true,
            hasTapAction: true,
            isEnabled: true,
          ),
        );
        expect(tester.takeException(), isNull);
      });
    }
  });
}
