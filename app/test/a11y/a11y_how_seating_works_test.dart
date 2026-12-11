/// Accessibility guideline coverage for the lobby "How seating works"
/// sheet (#115): the informational sheet a rail member opens from the
/// rail bar while a hand is in progress, explaining how open seats
/// fill between hands.
///
/// The lobby screen itself is covered in `a11y_guidelines_test.dart`
/// and its Choose game, Move deal, seat picker, host chips and
/// variant settings sheets have their own files, but no a11y test
/// opened this sheet, so its opener, title and body were never
/// checked against the tap-target, labelled-target and text-contrast
/// guidelines the rest of the app is held to in this suite. Here the
/// sheet is checked as a screen reader meets it: the opener is one
/// labelled, enabled button, the sheet scopes its own route under
/// its title, the explanation is announced as one text node, and
/// Close is the focused way out.
library;

import 'dart:ui' as ui;

import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../core/test_helpers.dart';
import 'a11y_test_helpers.dart';

const _title = 'How seating works';

const _body =
    'Between hands, open seats fill from the rail. The '
    'current leader can also move a member into an open '
    'seat. A member with no activity for a minute is '
    'marked Away until they are active again.';

/// Pumps the rail lobby (Ana watching a Hearts hand in progress) and
/// opens the "How seating works" sheet from the rail bar, leaving the
/// sheet up.
Future<void> _openSheet(
  WidgetTester tester, {
  required Brightness brightness,
  double textScaleFactor = 1.0,
}) async {
  await showLobby(
    tester,
    LobbyViewpoint.rail,
    brightness: brightness,
    textScaleFactor: textScaleFactor,
  );
  expect(find.text('Watching from the rail'), findsOneWidget);
  final opener = find.widgetWithText(TextButton, _title);
  await tester.ensureVisible(opener);
  await tester.pumpAndSettle();
  await tester.tap(opener);
  await tester.pumpAndSettle();
  expect(find.text(_body), findsOneWidget);
}

/// Every semantics node's data, walked from the render view's root
/// (as in `a11y_variant_settings_test.dart`): the sheet's route node
/// and title share a label, so assertions read the tree and tell them
/// apart by their flags.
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

  group('how seating works sheet', () {
    for (final brightness in Brightness.values) {
      testWidgets('opener and sheet (${brightness.name})', (tester) async {
        await showLobby(tester, LobbyViewpoint.rail, brightness: brightness);
        // The rail bar names the viewer's state in words, and the
        // opener is one enabled, tappable button labelled with the
        // sheet it opens — not a bare icon or an unlabelled target.
        var nodes = await _semantics(tester);
        _byLabel(nodes, 'Watching from the rail');
        final opener = _byLabel(nodes, _title);
        expect(opener.flagsCollection.isButton, isTrue);
        expect(opener.flagsCollection.isEnabled, ui.Tristate.isTrue);
        expect(opener.hasAction(ui.SemanticsAction.tap), isTrue);

        final openerFinder = find.widgetWithText(TextButton, _title);
        await tester.ensureVisible(openerFinder);
        await tester.pumpAndSettle();
        await tester.tap(openerFinder);
        await tester.pumpAndSettle();
        expect(find.text(_body), findsOneWidget);
        await checkA11yGuidelines(tester);

        nodes = await _semantics(tester);
        // The sheet scopes its own route under its title, so a screen
        // reader announces the sheet as a place of its own rather
        // than as more lobby content.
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
        // The lobby behind the sheet is out of the semantics tree
        // while the sheet is up, and the barrier names what tapping
        // outside does.
        expect(
          nodes.where((node) => node.label == 'Watching from the rail'),
          isEmpty,
        );
        final barrier = _byLabel(nodes, 'Dismiss $_title');
        expect(barrier.hasAction(ui.SemanticsAction.tap), isTrue);
        // The explanation is announced whole, as one text node: how
        // seats fill, who can move a member, and what Away means do
        // not rest on the seat rows' visual layout.
        final body = _byLabel(nodes, _body);
        expect(body.flagsCollection.isButton, isFalse);
        expect(body.hasAction(ui.SemanticsAction.tap), isFalse);
        // Close is the tooltip-labelled icon button the sheet focuses
        // on open, so a screen reader lands on the way out first.
        final close = nodes.singleWhere((node) => node.tooltip == 'Close');
        expect(close.flagsCollection.isButton, isTrue);
        expect(close.flagsCollection.isEnabled, ui.Tristate.isTrue);
        expect(close.flagsCollection.isFocused, ui.Tristate.isTrue);

        // Dismissing the sheet returns to the rail lobby.
        await tester.tap(find.byTooltip('Close'));
        await tester.pumpAndSettle();
        expect(find.text(_body), findsNothing);
        expect(find.text('Watching from the rail'), findsOneWidget);
        expect(tester.takeException(), isNull);
      });
    }

    testWidgets('tapping the barrier dismisses the sheet', (tester) async {
      await _openSheet(tester, brightness: Brightness.light);
      await checkA11yGuidelines(tester);

      // The barrier above the sheet is the "Dismiss How seating
      // works" target asserted in the semantics tree above.
      await tester.tapAt(const Offset(20, 20));
      await tester.pumpAndSettle();
      expect(find.text(_body), findsNothing);
      expect(find.text('Watching from the rail'), findsOneWidget);
      expect(tester.takeException(), isNull);
    });

    testWidgets('sheet at 200% text', (tester) async {
      await _openSheet(
        tester,
        brightness: Brightness.light,
        textScaleFactor: 2.0,
      );
      await checkA11yGuidelines(tester);
      expect(find.byTooltip('Close').hitTestable(), findsOneWidget);
      expect(find.text(_body).hitTestable(), findsOneWidget);

      await tester.tap(find.byTooltip('Close'));
      await tester.pumpAndSettle();
      expect(find.text(_body), findsNothing);
      expect(find.text('Watching from the rail'), findsOneWidget);
      expect(tester.takeException(), isNull);
    });
  });
}
