/// Accessibility coverage for the Settings page controls (#115): the
/// Appearance and Hold-to-peek segmented controls, the section
/// headings, and the About rows that leave the app for the info site.
///
/// The guidelines file pumps this page only for tap-target, labelled
/// target and contrast checks, so the controls were never read as a
/// screen reader meets them. Two gaps surfaced: the section labels
/// were plain text, so heading navigation could not jump between
/// sections, and the About rows announced as plain buttons even
/// though they open the external browser (the open-in-new icon that
/// says so visually had no spoken equivalent).
///
/// Known leftover, disclosed rather than fixed here: each
/// [SegmentedButton] segment produces two semantics nodes with the
/// same label — the outer node carries the selected state, the inner
/// button node does not. That duplication is inside the framework
/// widget (excluding the label text empties both nodes), so fixing it
/// means replacing the control, which is out of scope for this slice.
/// The tests below pin the selected-state node, which is the one that
/// tells the user the current choice.
library;

import 'dart:ui' as ui;

import 'package:dekki/app_config.dart';
import 'package:dekki/features/settings/settings.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../core/test_helpers.dart';
import 'a11y_test_helpers.dart';

const _sections = [
  'Appearance',
  'Hold to peek at my cards',
  'Account',
  'About',
];
const _aboutLinks = [
  'How to play',
  'Privacy policy',
  'Terms of service',
  'Licenses',
  'Support',
];

/// Pumps the Settings page as a guest, recording opened links.
Future<SettingsController> _pumpSettings(
  WidgetTester tester, {
  required Brightness brightness,
  double textScaleFactor = 1.0,
  List<Uri>? openedLinks,
}) async {
  setPhoneSize(tester);
  final controller = SettingsController(InMemorySettingsStore());
  await tester.pumpWidget(
    buildDekkiTestApp(
      brightness: brightness,
      textScaleFactor: textScaleFactor,
      child: SettingsPage(
        controller: controller,
        config: AppConfig.forFlavor(AppFlavor.prod),
        onAccountTap: () {},
        loadAppVersion: () async => '1.0.0+1',
        openLink: (url) async => openedLinks?.add(url),
      ),
    ),
  );
  await tester.pumpAndSettle();
  expect(find.text('Appearance'), findsOneWidget);
  return controller;
}

/// Every semantics node's data, walked from the render view's root
/// (as in `a11y_sheet_container_test.dart`), so duplicate labels can
/// be counted rather than merged by a finder.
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

/// The one node per segment label that carries the selected state.
SemanticsData _segment(List<SemanticsData> nodes, String label) {
  final carrying = _labelled(
    nodes,
    label,
  ).where((node) => node.flagsCollection.isSelected != ui.Tristate.none);
  expect(carrying, hasLength(1), reason: label);
  return carrying.single;
}

void main() {
  setUpAll(loadBundledFonts);

  group('settings controls', () {
    for (final brightness in Brightness.values) {
      testWidgets('headings, segments and links (${brightness.name})', (
        tester,
      ) async {
        await _pumpSettings(tester, brightness: brightness);
        await checkA11yGuidelines(tester);

        final nodes = await _semantics(tester);
        // Section labels are headings, announced once each, so
        // heading navigation can jump between sections.
        for (final section in _sections) {
          final matches = _labelled(nodes, section);
          expect(matches, hasLength(1), reason: section);
          expect(
            matches.single.flagsCollection.isHeader,
            isTrue,
            reason: section,
          );
        }
        // Defaults: Auto appearance, Nearby only hold-to-peek. The
        // selected segment says so; its neighbours say not selected.
        expect(
          _segment(nodes, 'Auto').flagsCollection.isSelected,
          ui.Tristate.isTrue,
        );
        for (final label in ['Light', 'Dark', 'Always', 'Never']) {
          final segment = _segment(nodes, label);
          expect(
            segment.flagsCollection.isSelected,
            ui.Tristate.isFalse,
            reason: label,
          );
          expect(segment.flagsCollection.isButton, isTrue, reason: label);
          expect(
            segment.flagsCollection.isEnabled,
            ui.Tristate.isTrue,
            reason: label,
          );
          expect(
            segment.hasAction(ui.SemanticsAction.tap),
            isTrue,
            reason: label,
          );
        }
        expect(
          _segment(nodes, 'Nearby only').flagsCollection.isSelected,
          ui.Tristate.isTrue,
        );
        // About rows leave the app: each is one link node whose hint
        // says it opens in the browser, matching the visual icon.
        for (final link in _aboutLinks) {
          final matches = _labelled(nodes, link);
          expect(matches, hasLength(1), reason: link);
          final node = matches.single;
          expect(node.flagsCollection.isLink, isTrue, reason: link);
          expect(node.hint, contains('browser'), reason: link);
          expect(node.hasAction(ui.SemanticsAction.tap), isTrue, reason: link);
        }
        expect(tester.takeException(), isNull);
      });
    }

    testWidgets('choosing a segment moves the selected announcement', (
      tester,
    ) async {
      final controller = await _pumpSettings(
        tester,
        brightness: Brightness.light,
      );
      await tester.tap(find.text('Dark'));
      await tester.pumpAndSettle();
      await tester.tap(find.text('Never'));
      await tester.pumpAndSettle();

      final nodes = await _semantics(tester);
      expect(
        _segment(nodes, 'Dark').flagsCollection.isSelected,
        ui.Tristate.isTrue,
      );
      expect(
        _segment(nodes, 'Auto').flagsCollection.isSelected,
        ui.Tristate.isFalse,
      );
      expect(
        _segment(nodes, 'Never').flagsCollection.isSelected,
        ui.Tristate.isTrue,
      );
      expect(
        _segment(nodes, 'Nearby only').flagsCollection.isSelected,
        ui.Tristate.isFalse,
      );
      expect(controller.preferences.appearance.name, 'dark');
      expect(tester.takeException(), isNull);
    });

    testWidgets('about link opens the info site', (tester) async {
      final opened = <Uri>[];
      await _pumpSettings(
        tester,
        brightness: Brightness.light,
        openedLinks: opened,
      );
      await tester.ensureVisible(find.text('Privacy policy'));
      await tester.pumpAndSettle();
      await tester.tap(find.text('Privacy policy'));
      await tester.pumpAndSettle();
      expect(opened, [Uri.parse('https://dekki.games/privacy')]);
      expect(tester.takeException(), isNull);
    });

    testWidgets('settings at 200% text', (tester) async {
      await _pumpSettings(
        tester,
        brightness: Brightness.light,
        textScaleFactor: 2.0,
      );
      await checkA11yGuidelines(tester);
      // The last About row and the version stay reachable by
      // scrolling at 200% text.
      await tester.scrollUntilVisible(find.text('Version'), 200);
      await tester.pumpAndSettle();
      expect(find.text('Version').hitTestable(), findsOneWidget);
      final nodes = await _semantics(tester);
      expect(
        nodes.where(
          (node) =>
              node.label.startsWith('Version') &&
              node.label.contains('1.0.0+1'),
        ),
        hasLength(1),
      );
      expect(tester.takeException(), isNull);
    });
  });
}
