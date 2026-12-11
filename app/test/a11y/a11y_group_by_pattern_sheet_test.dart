/// Accessibility guideline coverage for the Big Two "Group by
/// pattern" sheet (#115): the sheet the table's "Group by pattern ·
/// 5 groups" action opens, listing the hand's rank-pattern groups
/// with a Group / Grouped ✓ chip per row.
///
/// The Big Two table's behaviour around this sheet is covered in
/// `bigtwo_table_adapter_test.dart`, but no a11y test opened it.
/// Probing the semantics tree found the defect this file regresses:
/// every chip announced as the same bare "Group" button (and
/// "Grouped ✓" once set), with no toggled state, so a screen-reader
/// user could not tell which pattern a chip would group. The chips
/// now name their group ("Group Pair of 3s" / "Ungroup Pair of 3s")
/// and carry the toggled flag, and the "N groups set" summary is a
/// live region. Here the sheet is checked as a screen reader meets
/// it: the opener names the group count, the sheet scopes its own
/// route under its title, each row's name, cards and chip are
/// distinct labelled nodes, toggling flips only that chip's state,
/// and closing submits nothing (grouping is only a view).
library;

import 'dart:ui' as ui;

import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../core/test_helpers.dart';
import '../games/bigtwo/bigtwo_test_fakes.dart';
import 'a11y_test_helpers.dart';

const _title = 'Group by pattern';
const _opener = 'Group by pattern · 5 groups';
const _subtitle = 'Groups by rank pattern in your 13 · 5 groups';
const _explainer =
    'Grouping is only a view — nothing is played until you tap Play.';

/// The mockup hand's five pattern groups, in sheet order.
const _groups = [
  'Pair of 3s',
  'Pair of 8s',
  'Straight · 8–Q',
  'Straight · 9–K',
  'Straight · 10–A',
];

/// Pumps the mockup Big Two table and opens the sheet from its
/// action-bar opener, leaving the sheet up. Returns the fake server
/// so tests can assert nothing was submitted.
Future<BigTwoFakeServer> _openSheet(
  WidgetTester tester, {
  required Brightness brightness,
  double textScaleFactor = 1.0,
}) async {
  final scenario = bigtwoHandScenario();
  final server = BigTwoFakeServer(
    session: scenario.session,
    bigtwo: scenario.view,
  );
  await showBigTwoTable(
    tester,
    server,
    brightness: brightness,
    textScaleFactor: textScaleFactor,
  );
  await tester.tap(find.widgetWithText(FilledButton, _opener));
  await tester.pumpAndSettle();
  expect(find.text(_subtitle), findsOneWidget);
  return server;
}

/// Every semantics node's data, walked from the render view's root
/// (as in `a11y_go_alone_sheet_test.dart`): the sheet's route node
/// and title share a label, so assertions read the tree and tell
/// them apart by their flags.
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

  group('group by pattern sheet', () {
    for (final brightness in Brightness.values) {
      testWidgets('opener and sheet (${brightness.name})', (tester) async {
        final scenario = bigtwoHandScenario();
        final server = BigTwoFakeServer(
          session: scenario.session,
          bigtwo: scenario.view,
        );
        await showBigTwoTable(tester, server, brightness: brightness);
        // The opener is one labelled, enabled button naming how
        // many pattern groups the sheet will list.
        var nodes = await _semantics(tester);
        final opener = _byLabel(nodes, _opener);
        expect(opener.flagsCollection.isButton, isTrue);
        expect(opener.flagsCollection.isEnabled, ui.Tristate.isTrue);
        expect(opener.hasAction(ui.SemanticsAction.tap), isTrue);

        await tester.tap(find.widgetWithText(FilledButton, _opener));
        await tester.pumpAndSettle();
        expect(find.text(_subtitle), findsOneWidget);
        await checkA11yGuidelines(tester);

        nodes = await _semantics(tester);
        // The sheet scopes its own route under its title, so a
        // screen reader announces it as a place of its own rather
        // than as more table content.
        final route = nodes.singleWhere(
          (node) => node.label == _title && node.flagsCollection.scopesRoute,
          orElse: () {
            fail(
              'no route-scoping semantics node labelled "$_title"; '
              'labels: '
              '${nodes.map((node) => node.label).where((l) => l.isNotEmpty).toList()}',
            );
          },
        );
        expect(route.flagsCollection.isButton, isFalse);
        // The barrier names what tapping outside does.
        final barrier = _byLabel(nodes, 'Dismiss $_title');
        expect(barrier.hasAction(ui.SemanticsAction.tap), isTrue);
        // Subtitle and explainer are announced whole, as text.
        for (final label in [_subtitle, _explainer]) {
          final text = _byLabel(nodes, label);
          expect(text.flagsCollection.isButton, isFalse, reason: label);
          expect(
            text.hasAction(ui.SemanticsAction.tap),
            isFalse,
            reason: label,
          );
        }
        // Close is the tooltip-labelled icon button the sheet
        // focuses on open.
        final close = nodes.singleWhere((node) => node.tooltip == 'Close');
        expect(close.flagsCollection.isButton, isTrue);
        expect(close.flagsCollection.isEnabled, ui.Tristate.isTrue);
        expect(close.flagsCollection.isFocused, ui.Tristate.isTrue);

        // Regression: no chip announces as a bare "Group" /
        // "Grouped ✓"; each names its pattern, is an enabled
        // tappable button, and starts untoggled. The row's name
        // and cards stay readable text beside it.
        expect(nodes.where((node) => node.label == 'Group'), isEmpty);
        expect(nodes.where((node) => node.label == 'Grouped ✓'), isEmpty);
        for (final group in _groups) {
          final name = _byLabel(nodes, group);
          expect(name.flagsCollection.isButton, isFalse, reason: group);
          final chip = _byLabel(nodes, 'Group $group');
          expect(chip.flagsCollection.isButton, isTrue, reason: group);
          expect(
            chip.flagsCollection.isEnabled,
            ui.Tristate.isTrue,
            reason: group,
          );
          expect(chip.flagsCollection.isToggled, ui.Tristate.isFalse);
          expect(chip.hasAction(ui.SemanticsAction.tap), isTrue, reason: group);
        }
        // The multi-option straight names its choice of 8.
        _byLabel(nodes, '8♥ or 8♠ · 9♦ 10♥ J♦ Q♣');

        // Toggling the pair of 3s flips only its chip to the
        // toggled "Ungroup …" state, and the summary naming the
        // set is a live region, so the change is announced away
        // from the focused chip.
        await tester.tap(find.bySemanticsLabel('Group Pair of 3s'));
        await tester.pumpAndSettle();
        await checkA11yGuidelines(tester);
        nodes = await _semantics(tester);
        final grouped = _byLabel(nodes, 'Ungroup Pair of 3s');
        expect(grouped.flagsCollection.isButton, isTrue);
        expect(grouped.flagsCollection.isToggled, ui.Tristate.isTrue);
        for (final group in _groups.skip(1)) {
          final chip = _byLabel(nodes, 'Group $group');
          expect(chip.flagsCollection.isToggled, ui.Tristate.isFalse);
        }
        final summary = _byLabel(nodes, '1 group set: Pair of 3s');
        expect(summary.flagsCollection.isLiveRegion, isTrue);

        // Toggling it back off restores the untoggled chip and
        // drops the summary; nothing is ever submitted, grouping
        // is only a view.
        await tester.tap(find.bySemanticsLabel('Ungroup Pair of 3s'));
        await tester.pumpAndSettle();
        nodes = await _semantics(tester);
        final restored = _byLabel(nodes, 'Group Pair of 3s');
        expect(restored.flagsCollection.isToggled, ui.Tristate.isFalse);
        expect(
          nodes.where((node) => node.label.startsWith('1 group set')),
          isEmpty,
        );
        expect(server.requests, isEmpty);
        expect(tester.takeException(), isNull);
      });
    }

    testWidgets('closing keeps the grouping, submits nothing', (tester) async {
      final server = await _openSheet(tester, brightness: Brightness.light);
      await checkA11yGuidelines(tester);

      await tester.tap(find.bySemanticsLabel('Group Pair of 3s'));
      await tester.pumpAndSettle();
      await tester.tap(find.byTooltip('Close'));
      await tester.pumpAndSettle();
      expect(find.text(_subtitle), findsNothing);
      // The grouped pair is the pending play, named on Play;
      // grouping itself submitted nothing.
      expect(
        find.widgetWithText(FilledButton, 'Play pair of 3s'),
        findsOneWidget,
      );
      expect(server.requests, isEmpty);
      expect(tester.takeException(), isNull);
    });

    testWidgets('tapping the barrier closes without grouping', (tester) async {
      final server = await _openSheet(tester, brightness: Brightness.light);
      await checkA11yGuidelines(tester);

      await tester.tapAt(const Offset(20, 20));
      await tester.pumpAndSettle();
      expect(find.text(_subtitle), findsNothing);
      expect(server.requests, isEmpty);
      expect(tester.takeException(), isNull);
    });

    testWidgets('sheet at 200% text', (tester) async {
      // Phone height: the five-row sheet needs it at 200% text.
      setPhoneSize(tester);
      final server = await _openSheet(
        tester,
        brightness: Brightness.light,
        textScaleFactor: 2.0,
      );
      await checkA11yGuidelines(tester);
      expect(find.byTooltip('Close').hitTestable(), findsOneWidget);
      expect(find.text(_explainer).hitTestable(), findsOneWidget);
      final firstChip = find.bySemanticsLabel('Group Pair of 3s');
      await tester.ensureVisible(firstChip);
      await tester.pumpAndSettle();
      expect(firstChip.hitTestable(), findsOneWidget);

      await tester.tap(find.byTooltip('Close'));
      await tester.pumpAndSettle();
      expect(find.text(_subtitle), findsNothing);
      expect(server.requests, isEmpty);
      expect(tester.takeException(), isNull);
    });
  });
}
