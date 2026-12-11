/// Lobby between-hands status semantics (#115): the main lobby screen
/// as a screen reader meets it, beyond the seat rows and sheets the
/// earlier lobby slices covered (#629-#634, #638).
///
/// Defects this pins, confirmed red first:
/// - The 'Seats' / 'On the rail' section titles were plain text, so
///   heading navigation could not jump between the sections (the gap
///   fixed for Settings, History, Home, Create, Join and the
///   switch-game sheet).
/// - The seats summary ('3 of 4 seated · 2 ready') changes under the
///   waiting leader as members seat and ready up, but was not a live
///   region, so the change was never announced.
/// - The Ready button carried no toggled state: only its filled/tonal
///   variant changed, so a screen reader could not tell whether the
///   viewer was already ready.
/// - The primary-bar help button's semantics node had no tap action
///   and no enabled flag (its InkWell is excluded from semantics), so
///   assistive tech could focus the explanation but not activate it.
library;

import 'dart:ui' as ui;

import 'package:dekki/core/core.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../core/test_helpers.dart';
import 'a11y_test_helpers.dart';

/// Every semantics node's data, walked from the render view's root
/// (as in `a11y_switch_game_semantics_test.dart`), so duplicate labels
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

String _labels(List<SemanticsData> nodes) => nodes
    .map((node) => node.label)
    .where((l) => l.isNotEmpty)
    .toList()
    .join(' | ');

/// The single node labelled exactly [label].
SemanticsData _byLabel(List<SemanticsData> nodes, String label) {
  final matches = _labelled(nodes, label);
  expect(matches, hasLength(1), reason: '$label; labels: ${_labels(nodes)}');
  return matches.single;
}

/// Asserts [label] is a heading, reachable by heading navigation.
void _expectHeading(List<SemanticsData> nodes, String label) {
  final node = _byLabel(nodes, label);
  expect(
    node.flagsCollection.isHeader,
    isTrue,
    reason: '$label must be reachable by heading navigation',
  );
}

/// Asserts [label] is announced exactly once, as a live region.
void _expectLive(List<SemanticsData> nodes, String label) {
  final node = _byLabel(nodes, label);
  expect(node.flagsCollection.isLiveRegion, isTrue, reason: label);
}

/// Asserts [label] is one enabled button target with a tap action, so
/// assistive tech can both focus and activate it.
void _expectButton(List<SemanticsData> nodes, String label) {
  final node = _byLabel(nodes, label);
  expect(node.flagsCollection.isButton, isTrue, reason: label);
  expect(node.flagsCollection.isEnabled, ui.Tristate.isTrue, reason: label);
  expect(node.hasAction(ui.SemanticsAction.tap), isTrue, reason: label);
}

void main() {
  setUpAll(loadBundledFonts);

  group('lobby status', () {
    for (final brightness in Brightness.values) {
      testWidgets('leader waiting on seats (${brightness.name})', (
        tester,
      ) async {
        // Sam leads, three seated, Ana on the rail, seat 4 open: the
        // start gate waits for seats to fill.
        await showLobby(
          tester,
          LobbyViewpoint.actingLeader,
          brightness: brightness,
        );
        await checkA11yGuidelines(tester);

        final nodes = await _semantics(tester);
        _expectHeading(nodes, 'Seats');
        _expectHeading(nodes, 'On the rail');
        // The summary the leader waits on announces its own changes.
        _expectLive(nodes, '3 of 4 seated · 2 ready');
        // Start is unavailable while seats fill, and says so as a
        // disabled button; the help beside it explains why and must
        // be activatable, not just focusable.
        final start = _byLabel(nodes, 'Start hand');
        expect(start.flagsCollection.isButton, isTrue);
        expect(start.flagsCollection.isEnabled, ui.Tristate.isFalse);
        _expectButton(nodes, 'Filling seats. Why the hand is waiting');
        expect(tester.takeException(), isNull);
      });

      testWidgets('member ready toggle (${brightness.name})', (tester) async {
        // Jo is seated and not ready; Priya leads.
        await showLobby(tester, LobbyViewpoint.member, brightness: brightness);
        await checkA11yGuidelines(tester);

        final nodes = await _semantics(tester);
        _expectHeading(nodes, 'Seats');
        _expectHeading(nodes, 'On the rail');
        _expectLive(nodes, '4 of 4 seated · 3 ready');
        // Ready is a toggle: untoggled while Jo is not ready, so the
        // state is announced instead of only changing the variant.
        _expectButton(nodes, 'Ready');
        expect(
          _byLabel(nodes, 'Ready').flagsCollection.isToggled,
          ui.Tristate.isFalse,
        );
        _expectButton(nodes, 'Priya starts the next hand. Who starts the hand');
        expect(tester.takeException(), isNull);
      });
    }

    testWidgets('ready toggle announces its on state', (tester) async {
      // No lobby viewpoint has a ready non-leader viewer, so the on
      // state is pinned on the action bar the lobby builds Ready in.
      var pressed = 0;
      await tester.pumpWidget(
        buildDekkiTestApp(
          child: Padding(
            padding: const EdgeInsets.all(16),
            child: DekkiActionBar(
              actions: [
                DekkiActionSpec(
                  label: 'Ready',
                  variant: DekkiActionVariant.tonal,
                  toggled: true,
                  onPressed: () => pressed++,
                ),
              ],
            ),
          ),
        ),
      );
      await tester.pumpAndSettle();

      final nodes = await _semantics(tester);
      _expectButton(nodes, 'Ready');
      expect(
        _byLabel(nodes, 'Ready').flagsCollection.isToggled,
        ui.Tristate.isTrue,
      );
      // One stop only: the visible button is excluded, so no second
      // stateless 'Ready' node is announced beside the toggle.
      await tester.tap(find.text('Ready'));
      expect(pressed, 1);
      expect(tester.takeException(), isNull);
    });

    testWidgets('member lobby at 200% text', (tester) async {
      await showLobby(tester, LobbyViewpoint.member, textScaleFactor: 2.0);

      final nodes = await _semantics(tester);
      _expectHeading(nodes, 'Seats');
      _expectLive(nodes, '4 of 4 seated · 3 ready');
      expect(
        _byLabel(nodes, 'Ready').flagsCollection.isToggled,
        ui.Tristate.isFalse,
      );
      expect(tester.takeException(), isNull);
    });
  });
}
