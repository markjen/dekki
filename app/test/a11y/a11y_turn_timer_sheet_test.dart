/// Accessibility guideline coverage for the host Turn timer settings
/// sheet (#115): the sheet a leader or owner opens from the table
/// menu between hands to set the per-turn time limit (#581).
///
/// `a11y_turn_timer_test.dart` covers the in-hand countdown, not
/// this sheet, so its radio options and Save button were never
/// checked against the tap-target, labelled-target and
/// text-contrast guidelines the rest of the app is held to in this
/// suite. The sheet's command submission is covered by the lobby
/// feature tests; here it is checked as a screen reader meets it:
/// every option is one enabled, tappable radio target whose checked
/// state matches the table's current setting, and Save announces
/// itself disabled until the selection actually changes.
library;

import 'dart:ui' as ui;

import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../core/test_helpers.dart';
import 'a11y_test_helpers.dart';

/// Pumps the owner lobby (no turn timer set, so Off is current) and
/// opens the Turn timer sheet from the table menu, leaving it up.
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
  await tester.tap(find.byTooltip('Table menu'));
  await tester.pumpAndSettle();
  await tester.tap(find.text('Turn timer'));
  await tester.pumpAndSettle();
  expect(find.text('Applies to the next hand'), findsOneWidget);
}

/// Every semantics node's data, walked from the render view's root
/// (as in `a11y_variant_settings_test.dart`): a radio row merges its
/// label onto a parent node, so assertions read the tree.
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

/// Asserts the radio option labelled [label] is one enabled,
/// tappable, mutually exclusive target, checked exactly when
/// [checked].
void _expectOption(
  List<SemanticsData> nodes,
  String label, {
  required bool checked,
}) {
  final node = _byLabel(nodes, label);
  expect(
    node.flagsCollection.isChecked,
    checked ? ui.CheckedState.isTrue : ui.CheckedState.isFalse,
    reason: label,
  );
  expect(
    node.flagsCollection.isInMutuallyExclusiveGroup,
    isTrue,
    reason: label,
  );
  expect(node.flagsCollection.isEnabled, ui.Tristate.isTrue, reason: label);
  expect(node.hasAction(ui.SemanticsAction.tap), isTrue, reason: label);
}

/// Asserts Save is a labelled button, enabled exactly when
/// [enabled] — disabled, with no tap action, while the selection
/// still matches the table's current setting.
void _expectSave(List<SemanticsData> nodes, {required bool enabled}) {
  final save = _byLabel(nodes, 'Save turn timer');
  expect(save.flagsCollection.isButton, isTrue);
  expect(
    save.flagsCollection.isEnabled,
    enabled ? ui.Tristate.isTrue : ui.Tristate.isFalse,
  );
  expect(save.hasAction(ui.SemanticsAction.tap), enabled);
}

void main() {
  setUpAll(loadBundledFonts);

  group('turn timer sheet', () {
    for (final brightness in Brightness.values) {
      testWidgets('radio options and Save (${brightness.name})', (
        tester,
      ) async {
        await _openSheet(tester, brightness: brightness);
        await checkA11yGuidelines(tester);

        var nodes = await _semantics(tester);
        // The sheet names itself once and says when a change takes
        // effect before the options.
        _byLabel(nodes, 'Turn timer');
        _byLabel(nodes, 'Applies to the next hand');
        // Off is the table's current setting, so it starts checked
        // with its explanation; every duration is unchecked. Exactly
        // one option is checked, so the current limit does not rest
        // on the radios' visual position alone.
        _expectOption(
          nodes,
          'Off\nNo per-turn time limit (default).',
          checked: true,
        );
        for (final seconds in [15, 30, 60, 120]) {
          _expectOption(nodes, '$seconds seconds', checked: false);
        }
        // Nothing changed yet: Save is disabled. Close is the
        // tooltip-labelled icon button the sheet focuses on open.
        _expectSave(nodes, enabled: false);
        final close = nodes.singleWhere((node) => node.tooltip == 'Close');
        expect(close.flagsCollection.isButton, isTrue);
        expect(close.flagsCollection.isEnabled, ui.Tristate.isTrue);
        expect(close.flagsCollection.isFocused, ui.Tristate.isTrue);

        // Picking a duration moves the checked state and enables
        // Save before anything is submitted.
        await tester.tap(
          find.widgetWithText(RadioListTile<int?>, '30 seconds'),
        );
        await tester.pumpAndSettle();
        await checkA11yGuidelines(tester);
        nodes = await _semantics(tester);
        _expectOption(
          nodes,
          'Off\nNo per-turn time limit (default).',
          checked: false,
        );
        _expectOption(nodes, '30 seconds', checked: true);
        _expectSave(nodes, enabled: true);

        // Returning to the current setting disables Save again.
        await tester.tap(find.widgetWithText(RadioListTile<int?>, 'Off'));
        await tester.pumpAndSettle();
        nodes = await _semantics(tester);
        _expectOption(
          nodes,
          'Off\nNo per-turn time limit (default).',
          checked: true,
        );
        _expectSave(nodes, enabled: false);

        // Saving a changed selection returns to the lobby.
        await tester.tap(
          find.widgetWithText(RadioListTile<int?>, '60 seconds'),
        );
        await tester.pumpAndSettle();
        await tester.tap(find.widgetWithText(FilledButton, 'Save turn timer'));
        await tester.pumpAndSettle();
        expect(find.text('Applies to the next hand'), findsNothing);
        expect(find.text('Choose game'), findsOneWidget);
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
      expect(find.byTooltip('Close').hitTestable(), findsOneWidget);

      // The last option and Save stay reachable by scrolling, with
      // no overflow at 200% text.
      final last = find.widgetWithText(RadioListTile<int?>, '120 seconds');
      await tester.ensureVisible(last);
      await tester.pumpAndSettle();
      expect(last.hitTestable(), findsOneWidget);
      await tester.tap(last);
      await tester.pumpAndSettle();
      await checkA11yGuidelines(tester);
      _expectOption(await _semantics(tester), '120 seconds', checked: true);

      final save = find.widgetWithText(FilledButton, 'Save turn timer');
      await tester.ensureVisible(save);
      await tester.pumpAndSettle();
      expect(save.hitTestable(), findsOneWidget);
      await tester.tap(save);
      await tester.pumpAndSettle();
      expect(find.text('Applies to the next hand'), findsNothing);
      expect(tester.takeException(), isNull);
    });
  });
}
