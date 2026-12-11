/// Accessibility guideline coverage for the lobby variant settings
/// sheets (#115): the Euchre settings sheet (stick-the-dealer and
/// defend-alone, #42) and the Big Two settings sheet (3♦ opens every
/// hand and stop on first player out, #550) a leader opens from the
/// table menu between hands.
///
/// The lobby screen itself is covered in `a11y_guidelines_test.dart`
/// and the Choose game sheet (whose inline per-game settings are a
/// different surface) in `a11y_choose_game_sheet_test.dart`, but no
/// a11y test opened either variant sheet, so their switches were
/// never checked against the tap-target, labelled-target and
/// text-contrast guidelines the rest of the app is held to in this
/// suite. The sheets' command submission is covered by the lobby
/// feature tests; here each sheet is checked as a screen reader
/// meets it: every switch is one enabled, tappable target whose
/// label names the variant and explains both positions, with the
/// toggled state matching the table's current config.
library;

import 'dart:ui' as ui;

import 'package:dekki/api/gen/dekki/card/v1/big_two.pb.dart';
import 'package:dekki/api/gen/dekki/card/v1/common.pb.dart' as wire;
import 'package:dekki/api/gen/dekki/card/v1/euchre.pb.dart';
import 'package:dekki/api/gen/dekki/card/v1/table.pb.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../core/test_helpers.dart';
import 'a11y_test_helpers.dart';

/// Pumps the owner lobby with [rules] selected and opens the variant
/// settings sheet named [menuItem] from the table menu, leaving the
/// sheet up.
Future<void> _openSheet(
  WidgetTester tester, {
  required Brightness brightness,
  required GameRules rules,
  required String menuItem,
  double textScaleFactor = 1.0,
}) async {
  await showLobby(
    tester,
    LobbyViewpoint.owner,
    brightness: brightness,
    textScaleFactor: textScaleFactor,
    rules: rules,
  );
  await tester.tap(find.byTooltip('Table menu'));
  await tester.pumpAndSettle();
  await tester.tap(find.text(menuItem));
  await tester.pumpAndSettle();
  expect(find.text('Applies to the next hand'), findsOneWidget);
}

/// Every semantics node's data, walked from the render view's root
/// (as in `a11y_move_deal_test.dart`): a switch row merges its label
/// onto a parent node, so assertions read the tree.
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

/// The single switch node whose label is [title] followed by its
/// explanation of both positions, so the choice does not rest on the
/// switch's visual position alone.
SemanticsData _switchByTitle(
  List<SemanticsData> nodes,
  String title,
) => nodes.singleWhere(
  (node) =>
      node.label.startsWith('$title\n') &&
      node.flagsCollection.isToggled != ui.Tristate.none,
  orElse: () {
    fail(
      'no toggled semantics node titled "$title"; labels: '
      '${nodes.map((node) => node.label).where((l) => l.isNotEmpty).toList()}',
    );
  },
);

/// Asserts the switch titled [title] is one enabled, tappable target
/// toggled [on], and returns its node.
SemanticsData _expectSwitch(
  List<SemanticsData> nodes,
  String title, {
  required bool on,
}) {
  final node = _switchByTitle(nodes, title);
  expect(
    node.flagsCollection.isToggled,
    on ? ui.Tristate.isTrue : ui.Tristate.isFalse,
    reason: title,
  );
  expect(node.flagsCollection.isEnabled, ui.Tristate.isTrue, reason: title);
  expect(node.hasAction(ui.SemanticsAction.tap), isTrue, reason: title);
  return node;
}

void main() {
  setUpAll(loadBundledFonts);

  group('euchre settings sheet', () {
    for (final brightness in Brightness.values) {
      testWidgets('variant switches (${brightness.name})', (tester) async {
        // The official defaults: stick-the-dealer on, defending alone
        // off.
        await _openSheet(
          tester,
          brightness: brightness,
          rules: GameRules(
            game: wire.Game.GAME_EUCHRE,
            rulesVersion: '1',
            euchre: EuchreRules(targetScore: 10, stickTheDealer: true),
          ),
          menuItem: 'Euchre settings',
        );
        await checkA11yGuidelines(tester);

        final nodes = await _semantics(tester);
        // The sheet says when the flips take effect before the rows.
        _byLabel(nodes, 'Applies to the next hand');
        final stick = _expectSwitch(nodes, 'Stick the dealer', on: true);
        expect(stick.label, contains('dealer must name trump'));
        expect(stick.label, contains('the hand is redealt'));
        final defend = _expectSwitch(nodes, 'Defend alone', on: false);
        expect(defend.label, contains('defend alone'));
        expect(defend.label, contains('scores 4'));
        // Save is a labelled, enabled button; Close is the tooltip-
        // labelled icon button the sheet focuses on open.
        final save = _byLabel(nodes, 'Save Euchre settings');
        expect(save.flagsCollection.isButton, isTrue);
        expect(save.flagsCollection.isEnabled, ui.Tristate.isTrue);
        final close = nodes.singleWhere((node) => node.tooltip == 'Close');
        expect(close.flagsCollection.isButton, isTrue);
        expect(close.flagsCollection.isEnabled, ui.Tristate.isTrue);
        expect(close.flagsCollection.isFocused, ui.Tristate.isTrue);

        // Flipping a switch updates its announced toggled state
        // before anything is saved.
        await tester.tap(find.widgetWithText(SwitchListTile, 'Defend alone'));
        await tester.pumpAndSettle();
        await checkA11yGuidelines(tester);
        _expectSwitch(await _semantics(tester), 'Defend alone', on: true);

        // Saving returns to the lobby.
        await tester.tap(
          find.widgetWithText(FilledButton, 'Save Euchre settings'),
        );
        await tester.pumpAndSettle();
        expect(find.text('Applies to the next hand'), findsNothing);
        expect(find.text('Choose game'), findsOneWidget);
        expect(tester.takeException(), isNull);
      });
    }
  });

  group('big two settings sheet', () {
    for (final brightness in Brightness.values) {
      testWidgets('variant switches (${brightness.name})', (tester) async {
        // Both variants on, so the sheet opens with both switches
        // toggled on rather than at their defaults.
        await _openSheet(
          tester,
          brightness: brightness,
          rules: GameRules(
            game: wire.Game.GAME_BIG_TWO,
            rulesVersion: '1',
            bigTwo: BigTwoRules(
              threeDiamondsEveryHand: true,
              stopOnFirstOut: true,
            ),
          ),
          menuItem: 'Big Two settings',
        );
        await checkA11yGuidelines(tester);

        final nodes = await _semantics(tester);
        _byLabel(nodes, 'Applies to the next hand');
        final opens = _expectSwitch(nodes, '3♦ opens every hand', on: true);
        expect(opens.label, contains('winner leads hands 2 and later'));
        final stop = _expectSwitch(nodes, 'Stop on first player out', on: true);
        expect(stop.label, contains('full finishing order'));
        expect(stop.label, contains('rank by cards left'));
        final save = _byLabel(nodes, 'Save Big Two settings');
        expect(save.flagsCollection.isButton, isTrue);
        expect(save.flagsCollection.isEnabled, ui.Tristate.isTrue);
        final close = nodes.singleWhere((node) => node.tooltip == 'Close');
        expect(close.flagsCollection.isButton, isTrue);
        expect(close.flagsCollection.isEnabled, ui.Tristate.isTrue);
        expect(close.flagsCollection.isFocused, ui.Tristate.isTrue);

        // Dismissing the sheet returns to the lobby, config unmoved.
        await tester.tap(find.byTooltip('Close'));
        await tester.pumpAndSettle();
        expect(find.text('Applies to the next hand'), findsNothing);
        expect(find.text('Choose game'), findsOneWidget);
        expect(tester.takeException(), isNull);
      });
    }
  });

  testWidgets('both sheets at 200% text', (tester) async {
    await _openSheet(
      tester,
      brightness: Brightness.light,
      textScaleFactor: 2.0,
      rules: GameRules(
        game: wire.Game.GAME_EUCHRE,
        rulesVersion: '1',
        euchre: EuchreRules(targetScore: 10, stickTheDealer: true),
      ),
      menuItem: 'Euchre settings',
    );
    await checkA11yGuidelines(tester);
    expect(find.byTooltip('Close').hitTestable(), findsOneWidget);
    final save = find.widgetWithText(FilledButton, 'Save Euchre settings');
    await tester.ensureVisible(save);
    await tester.pumpAndSettle();
    expect(save.hitTestable(), findsOneWidget);
    await tester.tap(save);
    await tester.pumpAndSettle();
    expect(find.text('Applies to the next hand'), findsNothing);

    await _openSheet(
      tester,
      brightness: Brightness.light,
      textScaleFactor: 2.0,
      rules: GameRules(
        game: wire.Game.GAME_BIG_TWO,
        rulesVersion: '1',
        bigTwo: BigTwoRules(),
      ),
      menuItem: 'Big Two settings',
    );
    await checkA11yGuidelines(tester);
    expect(find.byTooltip('Close').hitTestable(), findsOneWidget);
    final bigTwoSave = find.widgetWithText(
      FilledButton,
      'Save Big Two settings',
    );
    await tester.ensureVisible(bigTwoSave);
    await tester.pumpAndSettle();
    expect(bigTwoSave.hitTestable(), findsOneWidget);
    await tester.tap(bigTwoSave);
    await tester.pumpAndSettle();
    expect(find.text('Applies to the next hand'), findsNothing);
    expect(tester.takeException(), isNull);
  });
}
