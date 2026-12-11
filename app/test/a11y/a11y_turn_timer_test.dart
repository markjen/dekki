/// Accessibility coverage for the turn timer (#115):
/// `turn_timer.dart` as a screen reader meets it.
///
/// The countdown had no a11y coverage. Two gaps: it was a bare text
/// node ("0:59 left") with nothing saying it is the time left to act
/// on this turn, and expiry ("Time's up") was never announced — the
/// label simply changed in place. While ticking it must NOT be a live
/// region (a per-second announcement would talk over everything
/// else); the expiry transition is the one moment that announces.
library;

import 'package:dekki/features/table/turn_timer.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../core/test_helpers.dart';
import 'a11y_test_helpers.dart';

/// Every semantics node's data, walked from the render view's root
/// (as in `a11y_hand_replay_test.dart`), so duplicate labels can be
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

String _allLabels(List<SemanticsData> nodes) => nodes
    .map((node) => node.label)
    .where((l) => l.isNotEmpty)
    .toList()
    .join(' | ');

/// Asserts the countdown announces [label] exactly once, as a live
/// region only when [live] (expiry), and that the bare visible
/// countdown text is not also announced.
void _expectTimer(
  List<SemanticsData> nodes, {
  required String label,
  required String visible,
  required bool live,
}) {
  final matches = _labelled(nodes, label);
  expect(matches, hasLength(1), reason: '$label; labels: ${_allLabels(nodes)}');
  expect(matches.single.flagsCollection.isLiveRegion, live, reason: label);
  if (visible != label) {
    expect(
      _labelled(nodes, visible),
      isEmpty,
      reason:
          'bare countdown "$visible" also announced: '
          '${_allLabels(nodes)}',
    );
  }
}

void main() {
  setUpAll(loadBundledFonts);

  group('turn timer', () {
    for (final brightness in Brightness.values) {
      testWidgets('countdown names the time left to act '
          '(${brightness.name})', (tester) async {
        setPhoneSize(tester);
        final now = DateTime(2026, 6, 1, 12);
        await tester.pumpWidget(
          buildDekkiTestApp(
            brightness: brightness,
            disableAnimations: true,
            child: Scaffold(
              body: TurnTimer(
                deadline: now.add(const Duration(seconds: 90)),
                clock: () => now,
              ),
            ),
          ),
        );
        await tester.pump();
        await checkA11yGuidelines(tester);

        expect(find.text('1:30 left'), findsOneWidget);
        _expectTimer(
          await _semantics(tester),
          label: 'Time left to act: 1 minute 30 seconds',
          visible: '1:30 left',
          live: false,
        );
        expect(tester.takeException(), isNull);
      });
    }

    testWidgets('seconds, singular, and hours spell out', (tester) async {
      setPhoneSize(tester);
      var now = DateTime(2026, 6, 1, 12);
      Future<void> show(Duration remaining) async {
        await tester.pumpWidget(
          buildDekkiTestApp(
            disableAnimations: true,
            child: Scaffold(
              body: TurnTimer(deadline: now.add(remaining), clock: () => now),
            ),
          ),
        );
        await tester.pump();
      }

      await show(const Duration(seconds: 59));
      _expectTimer(
        await _semantics(tester),
        label: 'Time left to act: 59 seconds',
        visible: '0:59 left',
        live: false,
      );

      await show(const Duration(seconds: 1));
      _expectTimer(
        await _semantics(tester),
        label: 'Time left to act: 1 second',
        visible: '0:01 left',
        live: false,
      );

      await show(const Duration(minutes: 1));
      _expectTimer(
        await _semantics(tester),
        label: 'Time left to act: 1 minute',
        visible: '1:00 left',
        live: false,
      );

      await show(const Duration(hours: 1, minutes: 2, seconds: 3));
      _expectTimer(
        await _semantics(tester),
        label: 'Time left to act: 1 hour 2 minutes 3 seconds',
        visible: '1:02:03 left',
        live: false,
      );
      now = now.add(const Duration(seconds: 1));
      expect(tester.takeException(), isNull);
    });

    testWidgets('expiry announces once as a live region', (tester) async {
      setPhoneSize(tester);
      var now = DateTime(2026, 6, 1, 12);
      final deadline = now.add(const Duration(seconds: 5));
      await tester.pumpWidget(
        buildDekkiTestApp(
          disableAnimations: true,
          child: Scaffold(
            body: TurnTimer(deadline: deadline, clock: () => now),
          ),
        ),
      );
      await tester.pump();
      _expectTimer(
        await _semantics(tester),
        label: 'Time left to act: 5 seconds',
        visible: '0:05 left',
        live: false,
      );

      // Tick past the deadline: the same node becomes the live
      // "Time's up" announcement.
      now = now.add(const Duration(seconds: 5));
      await tester.pump(const Duration(seconds: 5));
      expect(find.text("Time's up"), findsOneWidget);
      _expectTimer(
        await _semantics(tester),
        label: "Time's up",
        visible: "Time's up",
        live: true,
      );
      expect(tester.takeException(), isNull);
    });

    testWidgets('already expired on arrival is a live region', (tester) async {
      setPhoneSize(tester);
      final now = DateTime(2026, 6, 1, 12);
      await tester.pumpWidget(
        buildDekkiTestApp(
          disableAnimations: true,
          textScaleFactor: 2.0,
          child: Scaffold(
            body: TurnTimer(
              deadline: now.subtract(const Duration(seconds: 1)),
              clock: () => now,
            ),
          ),
        ),
      );
      await tester.pump();
      await checkA11yGuidelines(tester);
      _expectTimer(
        await _semantics(tester),
        label: "Time's up",
        visible: "Time's up",
        live: true,
      );
      expect(tester.takeException(), isNull);
    });
  });
}
