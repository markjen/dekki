/// Accessibility coverage for the shared [DekkiSheetContainer] shell
/// (#115): every bottom sheet in the app is announced through this
/// container, whose route-scoping semantics node is labelled with the
/// sheet title (or a caller-supplied replacement label).
///
/// The sheets built on the container have their own guideline tests,
/// but the shell itself was only ever checked through them, and they
/// disclosed a leftover: the visible title [Text] also produced its
/// own semantics node, so a screen reader traversing a sheet met the
/// title twice — once as the route announcement and again as a plain
/// text node. Here the shell is checked directly: the title is
/// announced exactly once, a distinct semantic label replaces (rather
/// than repeats) the visible title, and the subtitle, body and
/// focused Close button stay reachable.
library;

import 'dart:ui' as ui;

import 'package:dekki/core/core.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../core/test_helpers.dart';
import 'a11y_test_helpers.dart';

const _title = 'Sheet title';
const _subtitle = 'Sheet subtitle';
const _body = 'Sheet body text.';

/// Pumps an opener button and opens a sheet through
/// [showDekkiBottomSheet], leaving the sheet up.
Future<void> _openSheet(
  WidgetTester tester, {
  required Brightness brightness,
  double textScaleFactor = 1.0,
  String? semanticLabel,
}) async {
  setPhoneSize(tester);
  await tester.pumpWidget(
    buildDekkiTestApp(
      brightness: brightness,
      textScaleFactor: textScaleFactor,
      child: Builder(
        builder: (context) => Center(
          child: FilledButton(
            onPressed: () => showDekkiBottomSheet<void>(
              context: context,
              title: _title,
              subtitle: _subtitle,
              semanticLabel: semanticLabel,
              bodyBuilder: (_) => const Text(_body),
            ),
            child: const Text('Open sheet'),
          ),
        ),
      ),
    ),
  );
  await tester.tap(find.text('Open sheet'));
  await tester.pumpAndSettle();
  expect(find.text(_body), findsOneWidget);
}

/// Every semantics node's data, walked from the render view's root
/// (as in `a11y_how_seating_works_test.dart`), so duplicate labels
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

  group('dekki sheet container', () {
    for (final brightness in Brightness.values) {
      testWidgets('title announced once (${brightness.name})', (tester) async {
        await _openSheet(tester, brightness: brightness);
        await checkA11yGuidelines(tester);

        final nodes = await _semantics(tester);
        // The visible title still renders for sighted users...
        expect(find.text(_title), findsOneWidget);
        // ...but a screen reader meets it exactly once: as the
        // route-scoping node that names the sheet as a place of its
        // own, not again as a plain text node while traversing.
        final titles = _labelled(nodes, _title);
        expect(
          titles,
          hasLength(1),
          reason:
              'labels: ${nodes.map((n) => n.label).where((l) => l.isNotEmpty).toList()}',
        );
        expect(titles.single.flagsCollection.scopesRoute, isTrue);
        expect(titles.single.flagsCollection.isButton, isFalse);
        // Subtitle and body are not part of the route label, so they
        // keep their own nodes.
        expect(_labelled(nodes, _subtitle), hasLength(1));
        expect(_labelled(nodes, _body), hasLength(1));
        // The barrier names what tapping outside does, and Close is
        // the focused way out.
        final barrier = _labelled(nodes, 'Dismiss $_title');
        expect(barrier, hasLength(1));
        expect(barrier.single.hasAction(ui.SemanticsAction.tap), isTrue);
        final close = nodes.singleWhere((node) => node.tooltip == 'Close');
        expect(close.flagsCollection.isButton, isTrue);
        expect(close.flagsCollection.isEnabled, ui.Tristate.isTrue);
        expect(close.flagsCollection.isFocused, ui.Tristate.isTrue);

        await tester.tap(find.byTooltip('Close'));
        await tester.pumpAndSettle();
        expect(find.text(_body), findsNothing);
        expect(tester.takeException(), isNull);
      });
    }

    testWidgets('distinct semantic label replaces the title', (tester) async {
      // The player-details sheet passes "$name details" as the route
      // label while the visible title is just the name; the name must
      // not then be announced a second time on its own.
      await _openSheet(
        tester,
        brightness: Brightness.light,
        semanticLabel: '$_title details',
      );
      await checkA11yGuidelines(tester);

      final nodes = await _semantics(tester);
      expect(find.text(_title), findsOneWidget);
      final routes = _labelled(nodes, '$_title details');
      expect(routes, hasLength(1));
      expect(routes.single.flagsCollection.scopesRoute, isTrue);
      expect(_labelled(nodes, _title), isEmpty);
      expect(_labelled(nodes, _subtitle), hasLength(1));
      expect(_labelled(nodes, _body), hasLength(1));

      await tester.tap(find.byTooltip('Close'));
      await tester.pumpAndSettle();
      expect(find.text(_body), findsNothing);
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
      final nodes = await _semantics(tester);
      expect(_labelled(nodes, _title), hasLength(1));

      await tester.tap(find.byTooltip('Close'));
      await tester.pumpAndSettle();
      expect(find.text(_body), findsNothing);
      expect(tester.takeException(), isNull);
    });
  });
}
