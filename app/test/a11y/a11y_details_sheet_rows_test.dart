/// Accessibility coverage for tappable rows in the shared player
/// details sheet (#115): `showDekkiDetailsSheet` in
/// `dekki_sheets.dart`.
///
/// The only tappable row in production is the lobby Stack row, which
/// opens the chip ledger. It was a bare [InkWell] with a chevron and
/// no semantics wrapper, so a screen reader met the label and the
/// value as separate plain-text nodes and nothing announced the row
/// as a button that does something — existing guideline coverage
/// pumps only a non-tappable row. Here the sheet is checked as a
/// screen reader meets it: the tappable row is one enabled button
/// node carrying label and value together, with a tap action, while
/// each non-tappable row is one plain node carrying its label and
/// value together (the row's [InkWell] semantics node merges the
/// two texts), with no button role and no tap action.
library;

import 'dart:ui' as ui;

import 'package:dekki/core/core.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../core/test_helpers.dart';
import 'a11y_test_helpers.dart';

/// Pumps an opener button and opens the player details sheet with
/// the lobby's row shape — Seat and Ready plain, Stack tappable —
/// leaving the sheet up.
Future<void> _openSheet(
  WidgetTester tester, {
  required Brightness brightness,
  required VoidCallback onStackTap,
  double textScaleFactor = 1.0,
}) async {
  setPhoneSize(tester);
  await tester.pumpWidget(
    buildDekkiTestApp(
      brightness: brightness,
      textScaleFactor: textScaleFactor,
      child: Builder(
        builder: (context) => Center(
          child: FilledButton(
            onPressed: () => showDekkiDetailsSheet(
              context: context,
              playerName: 'Ana',
              initials: 'AN',
              statusSummary: 'Owner',
              rows: [
                const DekkiDetailRow(label: 'Seat', value: 'Seat 2'),
                DekkiDetailRow(label: 'Stack', value: '760', onTap: onStackTap),
                const DekkiDetailRow(label: 'Ready', value: 'Not ready'),
              ],
            ),
            child: const Text('Open details'),
          ),
        ),
      ),
    ),
  );
  await tester.tap(find.text('Open details'));
  await tester.pumpAndSettle();
  expect(find.text('Stack'), findsOneWidget);
}

/// Every semantics node's data, walked from the render view's root
/// (as in `a11y_sheet_container_test.dart`), so duplicate labels
/// can be counted rather than merged by a finder.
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

List<SemanticsData> _labelled(List<SemanticsData> nodes, String label) =>
    nodes.where((node) => node.label == label).toList();

void main() {
  setUpAll(loadBundledFonts);

  group('details sheet rows', () {
    for (final brightness in Brightness.values) {
      testWidgets('row is one button (${brightness.name})', (tester) async {
        var stackTaps = 0;
        await _openSheet(
          tester,
          brightness: brightness,
          onStackTap: () => stackTaps++,
        );
        await checkA11yGuidelines(tester);

        final nodes = await _semantics(tester);
        // The tappable Stack row is a single enabled button node
        // carrying label and value together, so a screen reader
        // announces what the row shows and that it can be activated,
        // instead of meeting two unrelated text nodes.
        final stack = _labelled(nodes, 'Stack\n760');
        expect(
          stack,
          hasLength(1),
          reason:
              'labels: ${nodes.map((n) => n.label).where((l) => l.isNotEmpty).toList()}',
        );
        expect(stack.single.flagsCollection.isButton, isTrue);
        expect(stack.single.flagsCollection.isEnabled, ui.Tristate.isTrue);
        expect(stack.single.hasAction(ui.SemanticsAction.tap), isTrue);
        // Neither half of the row is left behind as its own node.
        expect(_labelled(nodes, 'Stack'), isEmpty);
        expect(_labelled(nodes, '760'), isEmpty);
        // The plain rows stay plain: each is one node carrying
        // label and value together (merged by the row's InkWell
        // semantics node), with no button role and no tap action,
        // and neither half left behind as its own node.
        for (final half in ['Seat', 'Seat 2', 'Ready', 'Not ready']) {
          expect(_labelled(nodes, half), isEmpty, reason: half);
        }
        for (final label in ['Seat\nSeat 2', 'Ready\nNot ready']) {
          final row = _labelled(nodes, label);
          expect(
            row,
            hasLength(1),
            reason:
                '$label in ${nodes.map((n) => n.label).where((l) => l.isNotEmpty).toList()}',
          );
          expect(row.single.flagsCollection.isButton, isFalse, reason: label);
          expect(
            row.single.hasAction(ui.SemanticsAction.tap),
            isFalse,
            reason: label,
          );
        }

        await tester.tap(find.text('Stack'));
        await tester.pumpAndSettle();
        expect(stackTaps, 1);

        await tester.tap(find.byTooltip('Close'));
        await tester.pumpAndSettle();
        expect(find.text('Stack'), findsNothing);
        expect(tester.takeException(), isNull);
      });
    }

    testWidgets('details rows at 200% text', (tester) async {
      var stackTaps = 0;
      await _openSheet(
        tester,
        brightness: Brightness.light,
        onStackTap: () => stackTaps++,
        textScaleFactor: 2.0,
      );
      await checkA11yGuidelines(tester);
      expect(find.text('Stack').hitTestable(), findsOneWidget);
      final nodes = await _semantics(tester);
      final stack = _labelled(nodes, 'Stack\n760');
      expect(stack, hasLength(1));
      expect(stack.single.flagsCollection.isButton, isTrue);
      expect(stack.single.hasAction(ui.SemanticsAction.tap), isTrue);

      await tester.tap(find.text('Stack'));
      await tester.pumpAndSettle();
      expect(stackTaps, 1);
      expect(tester.takeException(), isNull);
    });
  });
}
