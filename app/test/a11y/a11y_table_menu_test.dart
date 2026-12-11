/// Accessibility guideline coverage for the lobby Table menu in its
/// open state (#115): the [PopupMenuButton] in the lobby app bar and
/// the menu route it opens.
///
/// Existing tests open the menu only to tap through it (Move deal,
/// Chips, the variant settings sheets and the confirmation dialogs
/// each have their own a11y files), so the open menu itself was never
/// checked against the tap-target, labelled-target and text-contrast
/// guidelines the rest of the app is held to in this suite, nor read
/// as a screen reader meets it: one route-scoping node naming the
/// menu, a labelled dismiss barrier, and each owner item as a single
/// enabled, labelled, tappable button. The items' own flows are
/// covered by their feature and a11y tests; here the menu is checked
/// while open, then dismissed back to the lobby.
library;

import 'dart:ui' as ui;

import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../core/test_helpers.dart';
import 'a11y_test_helpers.dart';

/// The items the owner of a between-hands Hearts table with four
/// seated members is offered, in menu order.
const _ownerItems = [
  'Chips',
  'Move deal',
  'Rotate invite',
  'Archive table',
  'Leave table',
];

/// Pumps the owner lobby and opens the Table menu, leaving it up.
Future<void> _openMenu(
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
  for (final item in _ownerItems) {
    expect(find.text(item), findsOneWidget, reason: item);
  }
}

/// Every semantics node's data, walked from the render view's root
/// (as in `a11y_move_deal_test.dart`), so duplicate labels can be
/// counted rather than merged by a finder.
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

  group('lobby table menu', () {
    for (final brightness in Brightness.values) {
      testWidgets('open menu items (${brightness.name})', (tester) async {
        await _openMenu(tester, brightness: brightness);
        await checkA11yGuidelines(tester);

        final nodes = await _semantics(tester);
        // The menu is a place of its own: one route-scoping node
        // names it, and the barrier behind it says what tapping
        // outside does. The lobby behind the menu contributes no
        // nodes while the menu is open, so nothing there can be
        // reached or announced until the menu is dismissed.
        final routes = _labelled(nodes, 'Popup menu');
        expect(routes, hasLength(1));
        expect(routes.single.flagsCollection.scopesRoute, isTrue);
        final barrier = _labelled(nodes, 'Dismiss menu');
        expect(barrier, hasLength(1));
        expect(barrier.single.hasAction(ui.SemanticsAction.tap), isTrue);
        expect(_labelled(nodes, 'Choose game'), isEmpty);

        // Each item is exactly one enabled, labelled, tappable
        // button — no separate text node repeating the label, and
        // no item left disabled or unlabelled.
        for (final item in _ownerItems) {
          final matches = _labelled(nodes, item);
          expect(matches, hasLength(1), reason: item);
          final node = matches.single;
          expect(node.flagsCollection.isButton, isTrue, reason: item);
          expect(
            node.flagsCollection.isEnabled,
            ui.Tristate.isTrue,
            reason: item,
          );
          expect(node.hasAction(ui.SemanticsAction.tap), isTrue, reason: item);
        }

        // Dismissing by tapping outside returns to the lobby with
        // the menu button reachable again; no item was chosen, so
        // no sheet or dialog follows.
        await tester.tapAt(const Offset(20, 800));
        await tester.pumpAndSettle();
        for (final item in _ownerItems) {
          expect(find.text(item), findsNothing, reason: item);
        }
        expect(find.text('Choose game'), findsOneWidget);
        expect(find.byTooltip('Table menu'), findsOneWidget);
        expect(tester.takeException(), isNull);
      });
    }

    testWidgets('open menu at 200% text', (tester) async {
      await _openMenu(
        tester,
        brightness: Brightness.light,
        textScaleFactor: 2.0,
      );
      await checkA11yGuidelines(tester);
      // Every item stays on screen and hit-testable at 200% text:
      // the menu grows rather than clipping its last item.
      for (final item in _ownerItems) {
        expect(find.text(item).hitTestable(), findsOneWidget, reason: item);
      }
      final nodes = await _semantics(tester);
      for (final item in _ownerItems) {
        expect(_labelled(nodes, item), hasLength(1), reason: item);
      }

      await tester.tapAt(const Offset(20, 800));
      await tester.pumpAndSettle();
      expect(find.text('Leave table'), findsNothing);
      expect(find.byTooltip('Table menu'), findsOneWidget);
      expect(tester.takeException(), isNull);
    });
  });
}
