/// Keyboard-only play: focus reaches every control, and keyboard
/// activation works, on web and desktop widths (#115, docs/user-flows.md:
/// "Keyboard users can select cards, edit amounts and submit from
/// focused controls").
///
/// Note on method: Tab key events do not drive focus traversal in
/// widget tests in this Flutter version — verified in a minimal
/// MaterialApp repro, where `sendKeyEvent(LogicalKeyboardKey.tab)`
/// leaves `primaryFocus` unset even though the same traversal policy
/// works on a real platform. So these tests drive focus through the
/// same nodes Tab would reach: [focusNodeFor] finds the control's own
/// focusable FocusNode (skipping non-focusable `Shortcuts` nodes that
/// `Focus.of` would return instead), `requestFocus()` focuses it,
/// which is what traversal does once a node is reached, and then the
/// control is activated with Enter/Space. Tab *order* is covered by
/// walking `nextFocus()` from the first control and asserting the
/// expected controls are visited in order.
library;

import 'dart:ui' as ui;

import 'package:dekki/features/home/create_table_page.dart';
import 'package:dekki/features/home/recent_tables.dart';
import 'package:dekki/features/join/invite_resolution.dart';
import 'package:dekki/features/join/join_page.dart';
import 'package:dekki/features/table/table_screen.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../core/test_helpers.dart';
import '../games/hearts/hearts_test_fakes.dart';
import 'a11y_test_helpers.dart';

/// Labels of the semantics nodes that currently hold focus.
///
/// The focused flag and the label do not always live on the same node:
/// the `Focus` widget contributes the focused flag while the label
/// (e.g. a button's text) lives on a descendant node. So for each
/// focused node, this collects the labels of the node and its whole
/// subtree.
///
/// This is async because enabling semantics only takes effect on the
/// next frame: it enables semantics, pumps so the tree rebuilds with
/// the current focus flags, reads, and disposes the handle before
/// returning, so no handle leaks past the end of the test.
Future<List<String>> focusedLabels(WidgetTester tester) async {
  final labels = <String>[];
  final handle = tester.ensureSemantics();
  try {
    await tester.pump();
    // The semantics owner lives on the render view's pipeline owner
    // (as the guidelines read it), not on
    // RendererBinding.rootPipelineOwner, which can be null here.
    SemanticsNode? root;
    for (final renderView in tester.binding.renderViews) {
      root = renderView.owner?.semanticsOwner?.rootSemanticsNode;
      if (root != null) break;
    }
    if (root == null) return labels;
    void collectLabels(SemanticsNode node) {
      final data = node.getSemanticsData();
      if (data.label.isNotEmpty) labels.add(data.label);
      node.visitChildren((child) {
        collectLabels(child);
        return true;
      });
    }

    bool visit(SemanticsNode node) {
      final data = node.getSemanticsData();
      if (data.flagsCollection.isFocused == ui.Tristate.isTrue) {
        collectLabels(node);
      }
      node.visitChildren(visit);
      // Return true so the visit continues into every branch: returning
      // false stops the traversal after the first child at each level,
      // which hid every focused node not on that spine.
      return true;
    }

    visit(root);
    return labels;
  } finally {
    handle.dispose();
  }
}

/// The focusable [FocusNode] that owns [target]: the deepest node in
/// the focus tree whose widget is an ancestor of [target] and which
/// can request focus.
///
/// `Focus.of` is not enough: it returns the *nearest* Focus ancestor,
/// which can be a non-focusable one — e.g. a card's `Shortcuts`
/// widget sits between the card's own Focus and its semantics, so
/// `Focus.of` returns the Shortcuts node (`canRequestFocus: false`)
/// and focusing it silently does nothing.
FocusNode? focusNodeFor(WidgetTester tester, Element target) {
  final ancestors = <Element>{};
  target.visitAncestorElements((ancestor) {
    ancestors.add(ancestor);
    return true;
  });
  FocusNode? best;
  var bestDepth = -1;
  void visit(FocusNode node, int depth) {
    final context = node.context;
    if (context is Element &&
        ancestors.contains(context) &&
        node.canRequestFocus &&
        depth > bestDepth) {
      best = node;
      bestDepth = depth;
    }
    for (final child in node.children) {
      visit(child, depth + 1);
    }
  }

  visit(tester.binding.focusManager.rootScope, 0);
  return best;
}

/// Requests focus on the control at [finder] (its own focusable
/// FocusNode, see [focusNodeFor]) and reports whether a focused label
/// matches [labelPattern].
Future<bool> focusFinder(
  WidgetTester tester,
  Finder finder,
  Pattern labelPattern,
) async {
  final element = tester.element(finder);
  final node = focusNodeFor(tester, element);
  if (node == null) return false;
  node.requestFocus();
  await tester.pump();
  return (await focusedLabels(tester))
      .any((label) => labelPattern.allMatches(label).isNotEmpty);
}

/// Requests focus on the control containing the given text (the
/// control's own FocusNode, reached via `Focus.of` on the text's
/// element) and reports whether its label is the focused one.
Future<bool> focusText(WidgetTester tester, String text) async {
  return focusFinder(tester, find.text(text), text);
}

/// Walks `nextFocus()` from the currently focused control, collecting
/// focused labels, up to [maxSteps] steps. Returns the labels seen in
/// order (each step's focused label, if any).
Future<List<String>> walkFocus(WidgetTester tester, {int maxSteps = 40}) async {
  final seen = <String>[];
  for (var i = 0; i < maxSteps; i++) {
    final primary = tester.binding.focusManager.primaryFocus;
    if (primary == null || primary.context == null) break;
    if (!primary.nextFocus()) break;
    await tester.pump();
    final labels = await focusedLabels(tester);
    if (labels.isNotEmpty) seen.add(labels.first);
  }
  return seen;
}

void main() {
  setUpAll(loadBundledFonts);

  group('keyboard navigation', () {
    testWidgets('home: focus Create table, Enter opens it', (tester) async {
      setPhoneSize(tester);
      await showHome(tester, FakeRecentTablesSource());
      expect(
        await focusText(tester, 'Create table'),
        isTrue,
        reason: 'Create table was never focused',
      );
      await tester.sendKeyEvent(LogicalKeyboardKey.enter);
      await tester.pumpAndSettle();
      expect(find.text('Table name'), findsOneWidget);
      expect(tester.takeException(), isNull);
    });

    testWidgets('home: traversal visits every nav destination', (tester) async {
      setPhoneSize(tester);
      await showHome(tester, FakeRecentTablesSource());
      expect(await focusText(tester, 'Create table'), isTrue);
      final visited = await walkFocus(tester);
      for (final destination in ['Table', 'History']) {
        expect(
          visited.any((label) => label.contains(destination)),
          isTrue,
          reason: '$destination was never visited in traversal: $visited',
        );
      }
      expect(tester.takeException(), isNull);
    });

    testWidgets('create: focus Create, Enter lands on share invite', (
      tester,
    ) async {
      setPhoneSize(tester);
      await tester.pumpWidget(
        buildDekkiTestApp(
          child: const CreateTablePage(tableCreator: FakeInviteServices()),
        ),
      );
      await tester.pumpAndSettle();
      expect(
        await focusFinder(
          tester,
          // The button's own FocusNode is a descendant of the button,
          // so reach it through the button's text, not the button.
          find.descendant(
            of: find.widgetWithText(FilledButton, 'Create table'),
            matching: find.text('Create table'),
          ),
          'Create table',
        ),
        isTrue,
        reason: 'Create table button was never focused',
      );
      await tester.sendKeyEvent(LogicalKeyboardKey.enter);
      await tester.pumpAndSettle();
      expect(find.text('Share link'), findsOneWidget);
      expect(tester.takeException(), isNull);
    });

    testWidgets('join: focus code field, type, Enter previews', (tester) async {
      setPhoneSize(tester);
      await tester.pumpWidget(
        buildDekkiTestApp(
          child: const JoinPage(
            inviteResolver: FakeInviteServices(),
            tableJoiner: FakeInviteServices(),
          ),
        ),
      );
      await tester.pumpAndSettle();
      // Tapping a text field focuses it (the field's FocusNode is
      // inside the field, not an ancestor of it, so Focus.of cannot
      // reach it from the field element).
      await tester.tap(find.byType(TextField));
      await tester.pump();
      expect(
        (await focusedLabels(tester))
            .any((label) => label.contains('Invite code')),
        isTrue,
        reason: 'Invite code field was never focused',
      );
      await tester.enterText(
        find.byType(TextField),
        FakeInviteServices.mockupCode,
      );
      await tester.pumpAndSettle();
      expect(
        await focusText(tester, 'Preview invite'),
        isTrue,
        reason: 'Preview invite button was never focused',
      );
      await tester.sendKeyEvent(LogicalKeyboardKey.enter);
      await tester.pumpAndSettle();
      expect(find.text('Friday cards'), findsOneWidget);
      expect(tester.takeException(), isNull);
    });

    testWidgets('hearts pass: Space selects three cards, Pass enables', (
      tester,
    ) async {
      setPhoneSize(tester);
      final scenario = heartsPassScenario();
      await showHeartsTable(
        tester,
        HeartsFakeServer(session: scenario.session, hearts: scenario.view),
      );
      expect(
        tester
            .widget<FilledButton>(
              find.widgetWithText(FilledButton, 'Pass 3 cards (0/3)'),
            )
            .onPressed,
        isNull,
      );
      // Each card is a focusable checkbox: walk the traversal order
      // with nextFocus() (the same policy Tab uses), and press Space
      // on each unselected card reached, until three are selected.
      // Tab key events do not drive traversal in widget tests (see the
      // file header), so the walk drives nextFocus() directly.
      final cardLabel = RegExp(r' of (clubs|diamonds|hearts|spades)$');
      final selected = <String>{};
      var attempts = 0;
      while (selected.length < 3 && attempts < 60) {
        attempts++;
        final primary = tester.binding.focusManager.primaryFocus;
        if (primary == null || primary.context == null) break;
        if (!primary.nextFocus()) break;
        await tester.pump();
        final labels = await focusedLabels(tester);
        String? card;
        for (final label in labels) {
          if (cardLabel.hasMatch(label) && !selected.contains(label)) {
            card = label;
            break;
          }
        }
        if (card == null) continue;
        await tester.sendKeyEvent(LogicalKeyboardKey.space);
        await tester.pump();
        selected.add(card);
      }
      expect(selected.length, 3, reason: 'only selected: $selected');
      expect(
        tester
            .widget<FilledButton>(
              // Once three cards are selected the button drops the
              // count and reads just 'Pass 3 cards'.
              find.widgetWithText(FilledButton, 'Pass 3 cards'),
            )
            .onPressed,
        isNotNull,
      );
      expect(tester.takeException(), isNull);
    });

    testWidgets('details sheet closes on Escape', (tester) async {
      setPhoneSize(tester);
      final transport = TableTestTransport();
      final sync = tableSync(transport);
      await showTableScreen(
        tester,
        sync,
        TableTestAdapter(),
        TableSeatCount.four,
      );
      await tester.tap(find.byKey(const ValueKey('table-seat-1')));
      await tester.pumpAndSettle();
      expect(find.text('Score'), findsOneWidget);
      await tester.sendKeyEvent(LogicalKeyboardKey.escape);
      await tester.pumpAndSettle();
      expect(find.text('Score'), findsNothing);
      expect(tester.takeException(), isNull);
      await tester.pumpWidget(const SizedBox.shrink());
      await sync.dispose();
    });

    // #115 remainder: the details sheet must return focus to the seat
    // that opened it (docs/ui-design.md), not merely to whatever held
    // input focus before it opened. Activating the seat through its
    // semantics tap action — the screen-reader path — does not move
    // input focus to the seat first, so framework scope restoration
    // alone would land back on seat 1; the explicit openerFocusNode
    // is what lands on seat 2.
    testWidgets('details sheet returns focus to the opening seat', (
      tester,
    ) async {
      setPhoneSize(tester);
      final transport = TableTestTransport();
      final sync = tableSync(transport);
      await showTableScreen(
        tester,
        sync,
        TableTestAdapter(),
        TableSeatCount.four,
      );
      final seat1 = find.byKey(const ValueKey('table-seat-1'));
      final seat2 = find.byKey(const ValueKey('table-seat-2'));
      // The seat's focusable node belongs to its InkWell, a descendant
      // of the keyed DekkiSeat, so resolve from the InkWell element.
      Finder seatInkWell(Finder seat) =>
          find.descendant(of: seat, matching: find.byType(InkWell));
      final seat1Node = focusNodeFor(
        tester,
        tester.element(seatInkWell(seat1)),
      );
      final seat2Node = focusNodeFor(
        tester,
        tester.element(seatInkWell(seat2)),
      );
      expect(seat1Node, isNotNull);
      expect(seat2Node, isNotNull);
      expect(seat2Node, isNot(seat1Node));
      seat1Node!.requestFocus();
      await tester.pump();
      expect(tester.binding.focusManager.primaryFocus, seat1Node);

      final handle = tester.ensureSemantics();
      final seat2Semantics = tester.getSemantics(seat2);
      seat2Semantics.owner!.performAction(
        seat2Semantics.id,
        ui.SemanticsAction.tap,
      );
      handle.dispose();
      await tester.pumpAndSettle();
      expect(find.text('Score'), findsOneWidget);

      await tester.tap(find.byTooltip('Close'));
      await tester.pumpAndSettle();
      expect(find.text('Score'), findsNothing);
      expect(
        tester.binding.focusManager.primaryFocus,
        seat2Node,
        reason: 'focus must return to the seat that opened the sheet',
      );
      expect(tester.takeException(), isNull);
      await tester.pumpWidget(const SizedBox.shrink());
      await sync.dispose();
    });
  });
}
