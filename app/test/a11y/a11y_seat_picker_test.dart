/// Accessibility guideline coverage for the lobby seat rows and the
/// Seat-a-member picker (#115): the seated/open/rail rows a leader
/// sees between hands, plus both picker entry points — the
/// "Seat a member" button (member sheet, then open-seat sheet) and
/// tapping an open seat row (straight to the member sheet for that
/// seat).
///
/// The lobby screen itself is covered in `a11y_guidelines_test.dart`
/// and the Move deal picker in `a11y_move_deal_test.dart`, but no
/// a11y test asserted how the seat rows or this picker read to a
/// screen reader, so their avatar initials were never checked against
/// the tap-target, labelled-target and text-contrast guidelines the
/// rest of the app is held to in this suite. The flow's command
/// submission is covered by the lobby feature tests; here the rows
/// and sheets are checked as a screen reader meets them.
library;

import 'dart:ui' as ui;

import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../core/test_helpers.dart';
import 'a11y_test_helpers.dart';

/// Pumps the acting-leader lobby (Sam leads while Priya owns, three
/// seated, Ana on the rail, seat 4 open), leaving the lobby up.
Future<void> _showLobby(
  WidgetTester tester, {
  required Brightness brightness,
  double textScaleFactor = 1.0,
}) => showLobby(
  tester,
  LobbyViewpoint.actingLeader,
  brightness: brightness,
  textScaleFactor: textScaleFactor,
);

/// Opens the Seat-a-member picker from its lobby button, leaving the
/// rail-member sheet up.
Future<void> _openPickerFromButton(
  WidgetTester tester, {
  required Brightness brightness,
  double textScaleFactor = 1.0,
}) async {
  await _showLobby(
    tester,
    brightness: brightness,
    textScaleFactor: textScaleFactor,
  );
  final button = find.text('Seat a member');
  await tester.ensureVisible(button);
  await tester.pumpAndSettle();
  await tester.tap(button);
  await tester.pumpAndSettle();
  expect(find.text('On the rail'), findsWidgets);
}

/// Picks Ana in the open member sheet. The lobby behind the sheet
/// lists Ana on the rail too, so the sheet's tile is the last match.
Future<void> _pickAna(WidgetTester tester) async {
  final tile = find.widgetWithText(ListTile, 'Ana').last;
  await tester.ensureVisible(tile);
  await tester.pumpAndSettle();
  await tester.tap(tile);
  await tester.pumpAndSettle();
}

/// Every semantics node's data, walked from the render view's root
/// (as in `a11y_move_deal_test.dart`): the rows merge their label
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

/// Asserts some node is labelled exactly [label], for sheet titles
/// and subtitles where uniqueness does not hold: the sheet container
/// carries the title as its semantic label beside the title text, and
/// "Seat a member" / "On the rail" also label the lobby behind it.
void _expectLabelPresent(List<SemanticsData> nodes, String label) {
  expect(nodes.where((node) => node.label == label), isNotEmpty, reason: label);
}

/// Asserts [label] is one enabled button target with a tap action.
void _expectButton(List<SemanticsData> nodes, String label) {
  final row = _byLabel(nodes, label);
  expect(row.flagsCollection.isButton, isTrue, reason: label);
  expect(row.flagsCollection.isEnabled, ui.Tristate.isTrue, reason: label);
  expect(row.hasAction(ui.SemanticsAction.tap), isTrue, reason: label);
}

/// Asserts the sheet's Close button is the tooltip-labelled, enabled
/// button the sheet focuses on open.
void _expectCloseFocused(List<SemanticsData> nodes) {
  final close = nodes.singleWhere((node) => node.tooltip == 'Close');
  expect(close.flagsCollection.isButton, isTrue);
  expect(close.flagsCollection.isEnabled, ui.Tristate.isTrue);
  expect(close.flagsCollection.isFocused, ui.Tristate.isTrue);
}

void main() {
  setUpAll(loadBundledFonts);

  group('seat picker', () {
    for (final brightness in Brightness.values) {
      testWidgets('lobby seat and rail rows (${brightness.name})', (
        tester,
      ) async {
        await _showLobby(tester, brightness: brightness);
        await checkA11yGuidelines(tester);

        final nodes = await _semantics(tester);
        // Each seated member is one enabled button target whose label
        // is their name (the viewer marked as such, the leader marked
        // in words), role, seat and readiness — the avatar initials
        // beside the name are decoration and must not be announced as
        // a gibberish prefix ("PR", "SA", …). The stack chip beside
        // each row is its own labelled node.
        for (final label in [
          'Priya\nOwner · seat 1 · Ready',
          'Sam (you)\nLeader\nActing leader · seat 2 · Ready',
          'Jo\nMember · seat 3',
          // The open seat is a button for the leader (it opens the
          // picker for that seat); its placeholder dot is decoration.
          'Seat 4 open\nOpen seat',
          // Ana waits on the rail, labelled the same way.
          'Ana\nOn the rail',
        ]) {
          _expectButton(nodes, label);
        }
        for (final stack in ['1,000', '1,050', '1,100', '760']) {
          _byLabel(nodes, stack);
        }
        // The way into the picker is a labelled, enabled button.
        _expectButton(nodes, 'Seat a member');
        expect(tester.takeException(), isNull);
      });

      testWidgets('picker from the Seat a member button '
          '(${brightness.name})', (tester) async {
        await _openPickerFromButton(tester, brightness: brightness);
        await checkA11yGuidelines(tester);

        var nodes = await _semantics(tester);
        // The sheet names itself and where its members wait, in words.
        _expectLabelPresent(nodes, 'Seat a member');
        _expectLabelPresent(nodes, 'On the rail');
        // Ana is one enabled button target labelled name and stack —
        // again without her avatar initials as a prefix.
        _expectButton(nodes, 'Ana\nStack 760');
        _expectCloseFocused(nodes);

        // Picking Ana asks which open seat, naming her in the title.
        await _pickAna(tester);
        expect(find.text('Seat Ana'), findsOneWidget);
        expect(find.text('Open seats'), findsOneWidget);
        await checkA11yGuidelines(tester);

        nodes = await _semantics(tester);
        _expectLabelPresent(nodes, 'Seat Ana');
        _byLabel(nodes, 'Open seats');
        _expectButton(nodes, 'Seat 4\nOpen seat');
        _expectCloseFocused(nodes);

        // Dismissing returns to the lobby, nobody seated.
        await tester.tap(find.byTooltip('Close'));
        await tester.pumpAndSettle();
        expect(find.text('Seat Ana'), findsNothing);
        expect(find.text('Seat a member'), findsOneWidget);
        expect(tester.takeException(), isNull);
      });

      testWidgets('picker from an open seat row (${brightness.name})', (
        tester,
      ) async {
        await _showLobby(tester, brightness: brightness);
        final openSeat = find.byKey(const ValueKey('lobby-seat-4'));
        await tester.ensureVisible(openSeat);
        await tester.pumpAndSettle();
        await tester.tap(openSeat);
        await tester.pumpAndSettle();
        expect(find.text('Seat in seat 4'), findsOneWidget);
        await checkA11yGuidelines(tester);

        final nodes = await _semantics(tester);
        // The title names the seat being filled, so the choice does
        // not rest on the tapped row's position alone.
        _expectLabelPresent(nodes, 'Seat in seat 4');
        _expectLabelPresent(nodes, 'On the rail');
        _expectButton(nodes, 'Ana\nStack 760');
        _expectCloseFocused(nodes);

        // Picking Ana seats her there and returns to the lobby (the
        // command itself is covered by the lobby feature tests).
        await _pickAna(tester);
        expect(find.text('Seat in seat 4'), findsNothing);
        expect(find.text('Seat a member'), findsOneWidget);
        expect(tester.takeException(), isNull);
      });
    }

    testWidgets('picker at 200% text', (tester) async {
      await _openPickerFromButton(
        tester,
        brightness: Brightness.light,
        textScaleFactor: 2.0,
      );
      await checkA11yGuidelines(tester);
      expect(find.byTooltip('Close').hitTestable(), findsOneWidget);
      expect(
        find.widgetWithText(ListTile, 'Ana').last.hitTestable(),
        findsOneWidget,
      );

      await _pickAna(tester);
      expect(find.text('Seat Ana'), findsOneWidget);
      await checkA11yGuidelines(tester);
      expect(find.byTooltip('Close').hitTestable(), findsOneWidget);
      expect(
        find.widgetWithText(ListTile, 'Seat 4').hitTestable(),
        findsOneWidget,
      );
      expect(tester.takeException(), isNull);
    });
  });
}
