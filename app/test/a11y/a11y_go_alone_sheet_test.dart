/// Accessibility guideline coverage for the Euchre "Go alone this
/// hand?" confirmation sheet (#115): the sheet the go-alone switch
/// beside the trump call opens before arming the choice, naming the
/// partner who sits out and the scoring difference.
///
/// The Euchre table's behaviour around this sheet is covered in
/// `euchre_table_adapter_test.dart`, but no a11y test opened it, so
/// its opener, title, body and choice buttons were never checked
/// against the tap-target, labelled-target and text-contrast
/// guidelines the rest of the app is held to in this suite. Here the
/// sheet is checked as a screen reader meets it: the switch is one
/// labelled, untoggled control, the sheet scopes its own route under
/// its title, the scoring explanation is announced as one text node,
/// both choices are labelled enabled buttons, and every way out
/// other than confirming (Close, the barrier, "Play with Sam")
/// declines without submitting anything.
library;

import 'dart:ui' as ui;

import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../core/test_helpers.dart';
import '../games/euchre/euchre_test_fakes.dart';
import 'a11y_test_helpers.dart';

const _title = 'Go alone this hand?';

const _body =
    'Sam sits out. Take all 5 tricks alone for 4 points; '
    '3 or 4 tricks still score 1; fewer than 3 and '
    'Priya + Jo score 2.';

/// Pumps the round-one Euchre table (Rowan to call trump, Sam the
/// partner) and opens the confirmation sheet from the go-alone
/// switch, leaving the sheet up. Returns the fake server so tests
/// can assert nothing was submitted.
Future<EuchreFakeServer> _openSheet(
  WidgetTester tester, {
  required Brightness brightness,
  double textScaleFactor = 1.0,
}) async {
  final scenario = euchreRoundOneScenario();
  final server = EuchreFakeServer(
    session: scenario.session,
    euchre: scenario.view,
  );
  await showEuchreTable(
    tester,
    server,
    brightness: brightness,
    textScaleFactor: textScaleFactor,
  );
  final opener = find.byType(Switch);
  await tester.ensureVisible(opener);
  await tester.pumpAndSettle();
  await tester.tap(opener);
  await tester.pumpAndSettle();
  expect(find.text(_body), findsOneWidget);
  return server;
}

/// Every semantics node's data, walked from the render view's root
/// (as in `a11y_how_seating_works_test.dart`): the sheet's route
/// node and title share a label, so assertions read the tree and
/// tell them apart by their flags.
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

  group('go alone confirmation sheet', () {
    for (final brightness in Brightness.values) {
      testWidgets('opener and sheet (${brightness.name})', (tester) async {
        final scenario = euchreRoundOneScenario();
        final server = EuchreFakeServer(
          session: scenario.session,
          euchre: scenario.view,
        );
        await showEuchreTable(tester, server, brightness: brightness);
        // The opener is one merged, enabled, untoggled switch whose
        // label names the choice and what it means for the partner —
        // not a bare switch a screen reader can only call "off".
        var nodes = await _semantics(tester);
        final opener = nodes.singleWhere(
          (node) =>
              node.label.contains('Go alone') &&
              node.label.contains('Sam sits out'),
          orElse: () {
            fail(
              'no merged go-alone switch node; labels: '
              '${nodes.map((node) => node.label).where((l) => l.isNotEmpty).toList()}',
            );
          },
        );
        expect(opener.flagsCollection.isToggled, ui.Tristate.isFalse);
        expect(opener.flagsCollection.isEnabled, ui.Tristate.isTrue);
        expect(opener.hasAction(ui.SemanticsAction.tap), isTrue);

        final switchFinder = find.byType(Switch);
        await tester.ensureVisible(switchFinder);
        await tester.pumpAndSettle();
        await tester.tap(switchFinder);
        await tester.pumpAndSettle();
        expect(find.text(_body), findsOneWidget);
        await checkA11yGuidelines(tester);

        nodes = await _semantics(tester);
        // The sheet scopes its own route under its title, so a
        // screen reader announces the confirmation as a place of
        // its own rather than as more table content.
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
        // The scoring explanation is announced whole, as one text
        // node: who sits out and what each trick count scores do
        // not rest on the switch caption's visual layout.
        final body = _byLabel(nodes, _body);
        expect(body.flagsCollection.isButton, isFalse);
        expect(body.hasAction(ui.SemanticsAction.tap), isFalse);
        // Both choices are labelled, enabled, tappable buttons, and
        // the declining choice names the partner it keeps.
        for (final label in ['Play with Sam', 'Go alone']) {
          final button = _byLabel(nodes, label);
          expect(button.flagsCollection.isButton, isTrue, reason: label);
          expect(
            button.flagsCollection.isEnabled,
            ui.Tristate.isTrue,
            reason: label,
          );
          expect(
            button.hasAction(ui.SemanticsAction.tap),
            isTrue,
            reason: label,
          );
        }
        // Close is the tooltip-labelled icon button the sheet
        // focuses on open, so a screen reader lands on the safe
        // way out (decline) first, not on confirming.
        final close = nodes.singleWhere((node) => node.tooltip == 'Close');
        expect(close.flagsCollection.isButton, isTrue);
        expect(close.flagsCollection.isEnabled, ui.Tristate.isTrue);
        expect(close.flagsCollection.isFocused, ui.Tristate.isTrue);

        // Declining returns to the table with the switch still off
        // and nothing submitted.
        await tester.tap(find.widgetWithText(OutlinedButton, 'Play with Sam'));
        await tester.pumpAndSettle();
        expect(find.text(_body), findsNothing);
        expect(tester.widget<Switch>(find.byType(Switch)).value, isFalse);
        expect(server.requests, isEmpty);
        expect(tester.takeException(), isNull);
      });
    }

    testWidgets('tapping the barrier declines', (tester) async {
      final server = await _openSheet(tester, brightness: Brightness.light);
      await checkA11yGuidelines(tester);

      // The barrier above the sheet is the "Dismiss Go alone this
      // hand?" target asserted in the semantics tree above; using
      // it must not arm the choice.
      await tester.tapAt(const Offset(20, 20));
      await tester.pumpAndSettle();
      expect(find.text(_body), findsNothing);
      expect(tester.widget<Switch>(find.byType(Switch)).value, isFalse);
      expect(server.requests, isEmpty);
      expect(tester.takeException(), isNull);
    });

    testWidgets('confirming arms the switch, submits nothing yet', (
      tester,
    ) async {
      final server = await _openSheet(tester, brightness: Brightness.light);
      await checkA11yGuidelines(tester);

      await tester.tap(find.widgetWithText(FilledButton, 'Go alone'));
      await tester.pumpAndSettle();
      expect(find.text(_body), findsNothing);
      expect(tester.widget<Switch>(find.byType(Switch)).value, isTrue);
      expect(server.requests, isEmpty);
      expect(tester.takeException(), isNull);
    });

    testWidgets('sheet at 200% text', (tester) async {
      final server = await _openSheet(
        tester,
        brightness: Brightness.light,
        textScaleFactor: 2.0,
      );
      await checkA11yGuidelines(tester);
      expect(find.byTooltip('Close').hitTestable(), findsOneWidget);
      expect(find.text(_body).hitTestable(), findsOneWidget);
      expect(
        find.widgetWithText(OutlinedButton, 'Play with Sam').hitTestable(),
        findsOneWidget,
      );
      expect(
        find.widgetWithText(FilledButton, 'Go alone').hitTestable(),
        findsOneWidget,
      );

      await tester.tap(find.byTooltip('Close'));
      await tester.pumpAndSettle();
      expect(find.text(_body), findsNothing);
      expect(tester.widget<Switch>(find.byType(Switch)).value, isFalse);
      expect(server.requests, isEmpty);
      expect(tester.takeException(), isNull);
    });
  });
}
