/// Accessibility guideline coverage for the lobby Choose game sheet
/// (#115): the modal sheet a leader opens from the lobby game card to
/// pick the next game and edit its settings inline.
///
/// The lobby screen itself is covered in `a11y_guidelines_test.dart`,
/// but no a11y test opened this sheet, so its game radios, seats
/// segmented control, blinds/stack/target fields, validation-error
/// state (which disables Use) and dismiss control were never checked
/// against the tap-target, labelled-target and text-contrast
/// guidelines the rest of the app is held to in this suite.
library;

import 'dart:ui' as ui;

import 'package:dekki/features/lobby/game_settings.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../core/test_helpers.dart';
import 'a11y_test_helpers.dart';

/// Pumps the owner lobby (Hearts selected, viewer leads) and opens
/// Choose game, leaving the sheet up.
Future<void> _openSheet(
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
  await tester.tap(find.text('Choose game'));
  await tester.pumpAndSettle();
  expect(find.text('Friday cards · game settings'), findsOneWidget);
}

/// Selects [game] in the sheet's radio list.
Future<void> _selectGame(WidgetTester tester, LobbyGame game) async {
  final tile = find.widgetWithText(RadioListTile<LobbyGame>, game.label);
  await tester.ensureVisible(tile);
  await tester.pumpAndSettle();
  await tester.tap(tile);
  await tester.pumpAndSettle();
  expect(
    find.widgetWithText(FilledButton, 'Use ${game.label}'),
    findsOneWidget,
  );
}

/// Every semantics node's data, walked from the render view's root
/// (as in `a11y_keyboard_test.dart`): several controls here put their
/// label on a parent node while `getSemantics` on the visible text
/// returns an unlabelled focus child, so assertions read the tree.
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

  group('choose game sheet', () {
    for (final brightness in Brightness.values) {
      testWidgets('current game prefilled (${brightness.name})', (
        tester,
      ) async {
        await _openSheet(tester, brightness: brightness);
        // Hearts is the lobby's selected game, so it starts checked
        // with its target-score field and Use action.
        expect(find.text('Target score'), findsOneWidget);
        expect(find.text('Use Hearts'), findsOneWidget);
        await checkA11yGuidelines(tester);

        final nodes = await _semantics(tester);
        // Each game is one checked-state radio target whose label
        // carries the name and its seating/scoring requirement, with
        // only the current game checked, so a screen reader announces
        // the choice that Use will apply.
        for (final game in LobbyGame.values) {
          final node = _byLabel(nodes, '${game.label}\n${game.requirement}');
          expect(
            node.flagsCollection.isChecked,
            game == LobbyGame.hearts
                ? ui.CheckedState.isTrue
                : ui.CheckedState.isFalse,
            reason: game.label,
          );
          expect(
            node.flagsCollection.isEnabled,
            ui.Tristate.isTrue,
            reason: game.label,
          );
          expect(
            node.hasAction(ui.SemanticsAction.tap),
            isTrue,
            reason: game.label,
          );
        }
        // The target field is a labelled text field carrying its
        // prefilled value.
        final target = _byLabel(nodes, 'Target score');
        expect(target.value, '100');
        expect(target.flagsCollection.isTextField, isTrue);
        expect(target.flagsCollection.isEnabled, ui.Tristate.isTrue);
        // Use is a labelled, enabled button; Close is the tooltip-
        // labelled icon button the sheet focuses on open.
        final use = _byLabel(nodes, 'Use Hearts');
        expect(use.flagsCollection.isButton, isTrue);
        expect(use.flagsCollection.isEnabled, ui.Tristate.isTrue);
        final close = nodes.singleWhere((node) => node.tooltip == 'Close');
        expect(close.flagsCollection.isButton, isTrue);
        expect(close.flagsCollection.isEnabled, ui.Tristate.isTrue);
        expect(close.flagsCollection.isFocused, ui.Tristate.isTrue);
        expect(tester.takeException(), isNull);
      });

      testWidgets('Hold’em seats, blinds and stack (${brightness.name})', (
        tester,
      ) async {
        await _openSheet(tester, brightness: brightness);
        await _selectGame(tester, LobbyGame.texasHoldEm);
        expect(find.text('Blinds'), findsOneWidget);
        await checkA11yGuidelines(tester);

        final nodes = await _semantics(tester);
        // The checked state follows the selection.
        expect(
          _byLabel(
            nodes,
            'Hold’em\n${LobbyGame.texasHoldEm.requirement}',
          ).flagsCollection.isChecked,
          ui.CheckedState.isTrue,
        );
        expect(
          _byLabel(
            nodes,
            'Hearts\n${LobbyGame.hearts.requirement}',
          ).flagsCollection.isChecked,
          ui.CheckedState.isFalse,
        );
        // Seats are labelled, selectable segments with the default
        // 10-seat choice selected (a segment and its label child can
        // both carry the label, so assert on the selected state
        // across every node with that label).
        for (final seats in [6, 9, 10]) {
          final segments = nodes
              .where((node) => node.label == '$seats seats')
              .toList();
          expect(segments, isNotEmpty, reason: '$seats seats');
          expect(
            segments.any(
              (node) => node.flagsCollection.isSelected == ui.Tristate.isTrue,
            ),
            seats == 10,
            reason: '$seats seats selected',
          );
          expect(
            segments.any(
              (node) => node.flagsCollection.isEnabled == ui.Tristate.isTrue,
            ),
            isTrue,
            reason: '$seats seats enabled',
          );
        }
        // Each numeric field is a labelled text field with its value.
        for (final (label, value) in [
          ('Small blind', '10'),
          ('Big blind', '20'),
          ('Starting stack for new players', '1000'),
        ]) {
          final field = _byLabel(nodes, label);
          expect(field.value, value, reason: label);
          expect(field.flagsCollection.isTextField, isTrue, reason: label);
          expect(
            field.flagsCollection.isEnabled,
            ui.Tristate.isTrue,
            reason: label,
          );
        }
        expect(tester.takeException(), isNull);
      });

      testWidgets('Big Two and Euchre settings (${brightness.name})', (
        tester,
      ) async {
        await _openSheet(tester, brightness: brightness);

        await _selectGame(tester, LobbyGame.bigTwo);
        expect(find.textContaining('Pinned variant'), findsOneWidget);
        await checkA11yGuidelines(tester);

        await _selectGame(tester, LobbyGame.euchre);
        expect(find.text('Target score'), findsOneWidget);
        expect(find.textContaining('Opposite seats'), findsOneWidget);
        await checkA11yGuidelines(tester);

        final nodes = await _semantics(tester);
        expect(
          _byLabel(
            nodes,
            'Euchre\n${LobbyGame.euchre.requirement}',
          ).flagsCollection.isChecked,
          ui.CheckedState.isTrue,
        );
        final target = _byLabel(nodes, 'Target score');
        expect(target.value, '10');
        expect(target.flagsCollection.isTextField, isTrue);
        final use = _byLabel(nodes, 'Use Euchre');
        expect(use.flagsCollection.isButton, isTrue);
        expect(use.flagsCollection.isEnabled, ui.Tristate.isTrue);
        expect(tester.takeException(), isNull);
      });

      testWidgets('validation error is announced (${brightness.name})', (
        tester,
      ) async {
        await _openSheet(tester, brightness: brightness);
        await _selectGame(tester, LobbyGame.texasHoldEm);

        // Small blind equal to the big blind: the error appears and
        // Use disables without focus moving, so the error must be a
        // live region for a screen reader to announce why.
        await tester.enterText(find.byType(TextField).first, '20');
        await tester.pumpAndSettle();
        const error = 'The big blind must be larger than the small blind.';
        expect(find.text(error), findsOneWidget);
        final use = find.widgetWithText(FilledButton, 'Use Hold’em');
        expect(tester.widget<FilledButton>(use).onPressed, isNull);
        await checkA11yGuidelines(tester);

        final semantics = tester.ensureSemantics();
        try {
          expect(
            tester.getSemantics(find.bySemanticsLabel(error)),
            isSemantics(label: error, isLiveRegion: true),
          );
          expect(
            tester.getSemantics(find.text('Use Hold’em')),
            isSemantics(label: 'Use Hold’em', isButton: true, isEnabled: false),
          );
        } finally {
          semantics.dispose();
        }

        // Fixing the blinds clears the error and re-enables Use.
        await tester.enterText(find.byType(TextField).first, '10');
        await tester.pumpAndSettle();
        expect(find.text(error), findsNothing);
        expect(tester.widget<FilledButton>(use).onPressed, isNotNull);
        await checkA11yGuidelines(tester);
        expect(tester.takeException(), isNull);
      });
    }

    testWidgets('sheet at 200% text', (tester) async {
      await _openSheet(
        tester,
        brightness: Brightness.light,
        textScaleFactor: 2.0,
      );
      await checkA11yGuidelines(tester);
      final use = find.widgetWithText(FilledButton, 'Use Hearts');
      await tester.ensureVisible(use);
      await tester.pumpAndSettle();
      expect(use.hitTestable(), findsOneWidget);
      expect(find.byTooltip('Close').hitTestable(), findsOneWidget);
      expect(tester.takeException(), isNull);
    });
  });
}
