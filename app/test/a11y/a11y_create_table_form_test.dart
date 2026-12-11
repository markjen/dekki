/// Accessibility coverage for the Create table form (#115) as a
/// screen reader meets it: the "Where" section label, the
/// Online/Nearby mode choice, field-name errors, and the busy
/// "Creating…" state.
///
/// The guideline suite pumps this form and its failure/nearby notes
/// but never reads the form's own semantics. Probing the semantics
/// tree showed three gaps: "Where" was plain text with no heading
/// navigation (the gap fixed for Settings, History and Home), a
/// rejected name appeared under its field with no live region so
/// nothing announced it while focus stayed on the button, and the
/// busy state only swapped the disabled button's label to
/// "Creating…" with no announcement. Busy is announced by a
/// live-region status node that exists only while busy, not an
/// explicit announcement: Android has deprecated announcement
/// events and TalkBack may ignore them, so a channel message would
/// not prove anything is spoken there. The mode
/// segments already expose their selected state; that is pinned
/// here as a guard.
library;

import 'dart:async';
import 'dart:ui' as ui;

import 'package:dekki/features/home/create_table_page.dart';
import 'package:dekki/features/join/invite_resolution.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../core/test_helpers.dart';
import 'a11y_test_helpers.dart';

/// A creator that never answers, so the form stays busy.
class _PendingCreator implements TableCreator {
  final completer = Completer<CreatedTable>();

  @override
  Future<CreatedTable> createTable({
    required String title,
    required TableMode mode,
    required String displayName,
    String? requestId,
  }) => completer.future;
}

/// Every semantics node's data, walked from the render view's root
/// (as in `a11y_nearby_loading_test.dart`), so duplicate labels can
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

String _labels(List<SemanticsData> nodes) => nodes
    .map((node) => node.label)
    .where((l) => l.isNotEmpty)
    .toList()
    .join(' | ');

void main() {
  setUpAll(loadBundledFonts);

  Future<void> showForm(
    WidgetTester tester, {
    Brightness brightness = Brightness.light,
    double textScaleFactor = 1.0,
    TableCreator tableCreator = const FakeInviteServices(),
  }) async {
    setPhoneSize(tester);
    await tester.pumpWidget(
      buildDekkiTestApp(
        brightness: brightness,
        textScaleFactor: textScaleFactor,
        disableAnimations: true,
        child: CreateTablePage(tableCreator: tableCreator),
      ),
    );
    await tester.pumpAndSettle();
  }

  for (final brightness in Brightness.values) {
    testWidgets('Where is a heading and the mode choice exposes selection '
        '(${brightness.name})', (tester) async {
      await showForm(tester, brightness: brightness);

      final nodes = await _semantics(tester);
      final where = _labelled(nodes, 'Where');
      expect(where, hasLength(1), reason: _labels(nodes));
      expect(
        where.single.flagsCollection.isHeader,
        isTrue,
        reason: 'Where must be reachable by heading navigation',
      );

      // Guard: the segments already carry selected state; exactly
      // one segment node per mode is selected-aware, Online first.
      bool selected(String label) => _labelled(
        nodes,
        label,
      ).any((node) => node.flagsCollection.isSelected == ui.Tristate.isTrue);
      bool unselected(String label) => _labelled(
        nodes,
        label,
      ).any((node) => node.flagsCollection.isSelected == ui.Tristate.isFalse);
      expect(selected('Online'), isTrue, reason: _labels(nodes));
      expect(unselected('Nearby'), isTrue, reason: _labels(nodes));

      await tester.tap(find.text('Nearby'));
      await tester.pumpAndSettle();
      final after = await _semantics(tester);
      bool selectedAfter(String label) => _labelled(
        after,
        label,
      ).any((node) => node.flagsCollection.isSelected == ui.Tristate.isTrue);
      expect(selectedAfter('Nearby'), isTrue, reason: _labels(after));
      expect(selectedAfter('Online'), isFalse, reason: _labels(after));

      await checkA11yGuidelines(tester);
      expect(tester.takeException(), isNull);
    });
  }

  testWidgets('a rejected table name is announced as a live region', (
    tester,
  ) async {
    await showForm(tester);
    await tester.enterText(find.byType(TextField).first, 'Dekki night');
    await tester.tap(find.widgetWithText(FilledButton, 'Create table'));
    await tester.pumpAndSettle();

    const error = 'That name looks like Dekki or support — pick another.';
    expect(find.text(error), findsOneWidget);
    final nodes = await _semantics(tester);
    // The field node itself is the live region while it carries the
    // error, and its hint still names the rejection, so the
    // announcement and later navigation both carry it.
    final field = nodes.where(
      (node) => node.label == 'Table name' && node.flagsCollection.isTextField,
    );
    expect(field, hasLength(1), reason: _labels(nodes));
    expect(field.single.hint, contains(error));
    expect(
      field.single.flagsCollection.isLiveRegion,
      isTrue,
      reason: 'rejected name must announce; labels: ${_labels(nodes)}',
    );

    await checkA11yGuidelines(tester);
    expect(tester.takeException(), isNull);
  });

  testWidgets('a rejected host name is announced as a live region', (
    tester,
  ) async {
    await showForm(tester);
    await tester.enterText(find.byType(TextField).last, 'Dekki');
    await tester.tap(find.widgetWithText(FilledButton, 'Create table'));
    await tester.pumpAndSettle();

    const error = 'That name looks like Dekki or support — pick another.';
    expect(find.text(error), findsOneWidget);
    final nodes = await _semantics(tester);
    // As with the table name, the host-name field node itself is
    // the live region while it carries the error, so a future edit
    // to either field's wrapper stays pinned.
    final field = nodes.where(
      (node) =>
          node.label == 'Your name at this table' &&
          node.flagsCollection.isTextField,
    );
    expect(field, hasLength(1), reason: _labels(nodes));
    expect(field.single.hint, contains(error));
    expect(
      field.single.flagsCollection.isLiveRegion,
      isTrue,
      reason: 'rejected host name must announce; labels: ${_labels(nodes)}',
    );

    await checkA11yGuidelines(tester);
    expect(tester.takeException(), isNull);
  });

  testWidgets('entering the busy state announces Creating', (tester) async {
    // Capture accessibility announcements: entering busy must NOT
    // rely on an explicit announcement, which Android/TalkBack may
    // ignore; the live-region status node below is the mechanism.
    final announcements = <Object?>[];
    tester.binding.defaultBinaryMessenger.setMockMessageHandler(
      'flutter/accessibility',
      (message) async {
        final event = const StandardMessageCodec().decodeMessage(message);
        if (event is Map && event['type'] == 'announce') {
          announcements.add((event['data'] as Map)['message']);
        }
        return null;
      },
    );
    addTearDown(
      () => tester.binding.defaultBinaryMessenger.setMockMessageHandler(
        'flutter/accessibility',
        null,
      ),
    );

    final creator = _PendingCreator();
    await showForm(tester, tableCreator: creator);
    // No busy status before the attempt starts.
    expect(_labelled(await _semantics(tester), 'Creating…'), isEmpty);
    await tester.tap(find.widgetWithText(FilledButton, 'Create table'));
    // Let the button's disabled-state colour animation finish so the
    // contrast check reads the settled disabled colours.
    await tester.pumpAndSettle();

    expect(find.text('Creating…'), findsOneWidget);
    expect(
      announcements,
      isEmpty,
      reason: 'busy must announce via live region, not the channel',
    );
    final nodes = await _semantics(tester);
    final creating = _labelled(nodes, 'Creating…');
    // A live-region status node exists only while busy; its
    // insertion is what TalkBack/VoiceOver announce.
    final status = creating.where(
      (node) =>
          node.flagsCollection.isLiveRegion && !node.flagsCollection.isButton,
    );
    expect(
      status,
      hasLength(1),
      reason: 'busy live-region status missing; labels: ${_labels(nodes)}',
    );
    // Still one disabled button, not a second tappable stop.
    expect(
      creating.where((node) => node.flagsCollection.isButton),
      hasLength(1),
      reason: _labels(nodes),
    );
    expect(
      creating
          .singleWhere((node) => node.flagsCollection.isButton)
          .flagsCollection
          .isEnabled,
      ui.Tristate.isFalse,
    );

    await checkA11yGuidelines(tester);
    expect(tester.takeException(), isNull);
  });

  testWidgets('form holds at 200% text', (tester) async {
    await showForm(tester, textScaleFactor: 2.0);
    final nodes = await _semantics(tester);
    final where = _labelled(nodes, 'Where');
    expect(where, hasLength(1), reason: _labels(nodes));
    expect(where.single.flagsCollection.isHeader, isTrue);
    await checkA11yGuidelines(tester);
    expect(tester.takeException(), isNull);
  });
}
