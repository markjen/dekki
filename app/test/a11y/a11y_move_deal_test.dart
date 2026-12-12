/// Accessibility guideline coverage for the lobby Move deal flow
/// (#115): the dealer-seat picker sheet a leader opens from the table
/// menu, plus the confirmation dialog shown before the deal moves.
///
/// The lobby screen itself is covered in `a11y_guidelines_test.dart`
/// and its member sheet and Choose game sheet have their own files,
/// but no a11y test opened Move deal, so its seated-member rows and
/// the confirmation dialog (the shared `_confirm` dialog also used by
/// End hand, Rotate invite, Archive table and Leave table) were never
/// checked against the tap-target, labelled-target and text-contrast
/// guidelines the rest of the app is held to in this suite. The flow's
/// command submission is covered by the lobby feature tests; here the
/// picker and dialog are checked as a screen reader meets them.
library;

import 'dart:ui' as ui;

import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../core/test_helpers.dart';
import 'a11y_test_helpers.dart';

/// Pumps the owner lobby (Hearts selected, viewer leads, four seated)
/// and opens Move deal from the table menu, leaving the picker up.
Future<void> _openPicker(
  WidgetTester tester, {
  required Brightness brightness,
  double textScaleFactor = 1.0,
}) async {
  await showLobby(
    tester,
    LobbyViewpoint.owner,
    brightness: brightness,
    textScaleFactor: textScaleFactor,
  );
  await tester.tap(find.byTooltip('Table menu'));
  await tester.pumpAndSettle();
  await tester.tap(find.text('Move deal'));
  await tester.pumpAndSettle();
  expect(find.text('The dealer button moves to that seat'), findsOneWidget);
}

/// Picks Sam (seat 2) in the open picker, leaving the confirmation
/// dialog up. The lobby behind the sheet lists Sam too, so the sheet's
/// tile is the last match.
Future<void> _pickSam(WidgetTester tester) async {
  final tile = find.widgetWithText(ListTile, 'Sam').last;
  await tester.ensureVisible(tile);
  await tester.pumpAndSettle();
  await tester.tap(tile);
  await tester.pumpAndSettle();
  expect(find.text('Move deal to seat 2'), findsOneWidget);
}

/// Every semantics node's data, walked from the render view's root
/// (as in `a11y_choose_game_sheet_test.dart`): the picker's rows merge
/// their label onto a parent node, so assertions read the tree.
Future<List<SemanticsData>> _semantics(WidgetTester tester) async {
  final nodes = <SemanticsData>[];
  final handle = tester.ensureSemantics();
  try {
    await tester.pump();
    SemanticsNode? root;
    for (final renderView in tester.binding.renderViews) {
      root = renderView.owner?.semanticsOwner?.rootSemanticsNode;
      if (root != null) break;
    }
    void visit(SemanticsNode node) {
      nodes.add(node.getSemanticsData());
      node.visitChildren((child) {
        visit(child);
        return true;
      });
    }

    if (root != null) visit(root);
    return nodes;
  } finally {
    handle.dispose();
  }
}

/// The single node labelled exactly [label].
SemanticsData _byLabel(
  List<SemanticsData> nodes,
  String label,
) => nodes.singleWhere(
  (node) => node.label == label,
  orElse: () {
    fail(
      'no semantics node labelled "$label"; labels: '
      '${nodes.map((node) => node.label).where((l) => l.isNotEmpty).toList()}',
    );
  },
);

void main() {
  setUpAll(loadBundledFonts);

  group('move deal', () {
    for (final brightness in Brightness.values) {
      testWidgets('picker lists seated members (${brightness.name})', (
        tester,
      ) async {
        await _openPicker(tester, brightness: brightness);
        await checkA11yGuidelines(tester);

        final nodes = await _semantics(tester);
        // The sheet explains itself before the rows: what picking a
        // seat does, in words rather than by the dealer button's
        // position alone.
        _byLabel(nodes, 'The dealer button moves to that seat');
        // Each seated member is one enabled button target whose label
        // is their name (the viewer marked as such) and seat — the
        // avatar initials beside the name are decoration and must not
        // be announced as a gibberish prefix ("PR", "SA", …).
        for (final label in [
          'Priya (you)\nSeat 1',
          'Sam\nSeat 2',
          'Jo\nSeat 3',
          'Mia\nSeat 4',
        ]) {
          final row = _byLabel(nodes, label);
          expect(row.flagsCollection.isButton, isTrue, reason: label);
          expect(
            row.flagsCollection.isEnabled,
            ui.Tristate.isTrue,
            reason: label,
          );
          expect(row.hasAction(ui.SemanticsAction.tap), isTrue, reason: label);
        }
        // Close is the tooltip-labelled icon button the sheet focuses
        // on open, so a screen reader lands on the way out first.
        final close = nodes.singleWhere((node) => node.tooltip == 'Close');
        expect(close.flagsCollection.isButton, isTrue);
        expect(close.flagsCollection.isEnabled, ui.Tristate.isTrue);
        expect(close.flagsCollection.isFocused, ui.Tristate.isTrue);

        // Dismissing the picker returns to the lobby, deal unmoved.
        await tester.tap(find.byTooltip('Close'));
        await tester.pumpAndSettle();
        expect(find.text('The dealer button moves to that seat'), findsNothing);
        expect(find.text('Choose game'), findsOneWidget);
        expect(tester.takeException(), isNull);
      });

      testWidgets('confirmation dialog (${brightness.name})', (tester) async {
        await _openPicker(tester, brightness: brightness);
        await _pickSam(tester);
        expect(find.text('Seat 2 (Sam) deals the next hand.'), findsOneWidget);
        await checkA11yGuidelines(tester);

        final nodes = await _semantics(tester);
        // Title and body name the seat and member in words, so the
        // choice does not rest on the picker's row position.
        // The shared lobby confirm dialog's title is a heading, so a
        // screen reader user can jump to the question.
        expect(
          _byLabel(nodes, 'Move deal to seat 2').flagsCollection.isHeader,
          isTrue,
        );
        _byLabel(nodes, 'Seat 2 (Sam) deals the next hand.');
        // Both actions are labelled, enabled buttons; neither is a
        // bare icon.
        for (final label in ['Cancel', 'Move deal']) {
          final action = _byLabel(nodes, label);
          expect(action.flagsCollection.isButton, isTrue, reason: label);
          expect(
            action.flagsCollection.isEnabled,
            ui.Tristate.isTrue,
            reason: label,
          );
          expect(
            action.hasAction(ui.SemanticsAction.tap),
            isTrue,
            reason: label,
          );
        }

        // Cancelling closes the dialog and the picker with it,
        // returning to the lobby.
        await tester.tap(find.widgetWithText(TextButton, 'Cancel'));
        await tester.pumpAndSettle();
        expect(find.text('Move deal to seat 2'), findsNothing);
        expect(find.text('The dealer button moves to that seat'), findsNothing);
        expect(find.text('Choose game'), findsOneWidget);
        expect(tester.takeException(), isNull);
      });

      testWidgets('confirming returns to the lobby (${brightness.name})', (
        tester,
      ) async {
        await _openPicker(tester, brightness: brightness);
        await _pickSam(tester);
        await checkA11yGuidelines(tester);

        await tester.tap(find.widgetWithText(FilledButton, 'Move deal'));
        await tester.pumpAndSettle();
        expect(find.text('Move deal to seat 2'), findsNothing);
        expect(find.text('Choose game'), findsOneWidget);
        expect(tester.takeException(), isNull);
      });
    }

    testWidgets('picker and confirmation at 200% text', (tester) async {
      await _openPicker(
        tester,
        brightness: Brightness.light,
        textScaleFactor: 2.0,
      );
      await checkA11yGuidelines(tester);
      expect(find.byTooltip('Close').hitTestable(), findsOneWidget);

      await _pickSam(tester);
      await checkA11yGuidelines(tester);
      expect(
        find.widgetWithText(TextButton, 'Cancel').hitTestable(),
        findsOneWidget,
      );
      expect(
        find.widgetWithText(FilledButton, 'Move deal').hitTestable(),
        findsOneWidget,
      );
      expect(tester.takeException(), isNull);
    });
  });
}
