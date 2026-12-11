/// Accessibility coverage for the Join page form (#115) as a screen
/// reader meets it: the step titles, field errors, and the busy
/// "Checking…"/"Joining…" states.
///
/// The guideline suite pumps every step and the prior Join slice
/// (#642) excluded the preview avatar initial, but nothing read the
/// form's own semantics. Probing the semantics tree showed the same
/// gaps fixed for the Create table form (#650): "Enter the invite
/// code" and "You're at the table" were plain text with no heading
/// navigation, a rejected code/name appeared under its field with no
/// live region so nothing announced it while focus stayed on the
/// button, and the busy states only swapped the disabled button's
/// label with no announcement; the step Columns also merged
/// title, field and footnote into a single semantics stop, so the
/// heading/field wrappers are containers. Busy is announced by a live-region
/// status node that exists only while busy, not an explicit
/// announcement: Android has deprecated announcement events and
/// TalkBack may ignore them. The failure banner was already a live
/// region; that is pinned in the guideline suite.
library;

import 'dart:async';
import 'dart:ui' as ui;

import 'package:dekki/features/join/invite_resolution.dart';
import 'package:dekki/features/join/join_page.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../core/test_helpers.dart';
import 'a11y_test_helpers.dart';

/// A resolver that never answers, so the code step stays busy.
class _PendingResolver implements InviteResolver {
  final completer = Completer<InviteResolution>();

  @override
  Future<InviteResolution> resolveInvite(String canonicalCode) =>
      completer.future;
}

/// A joiner that never answers, so the preview step stays busy.
class _PendingJoiner implements TableJoiner {
  final completer = Completer<JoinedTable>();

  @override
  Future<JoinedTable> joinTable({
    required String canonicalCode,
    required String displayName,
    String? requestId,
  }) => completer.future;
}

/// Every semantics node's data, walked from the render view's root
/// (as in `a11y_create_table_form_test.dart`), so duplicate labels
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

void main() {
  setUpAll(loadBundledFonts);

  Future<void> showJoin(
    WidgetTester tester, {
    Brightness brightness = Brightness.light,
    double textScaleFactor = 1.0,
    String? initialCode,
    InviteResolver inviteResolver = const FakeInviteServices(),
    TableJoiner tableJoiner = const FakeInviteServices(),
  }) async {
    setPhoneSize(tester);
    await tester.pumpWidget(
      buildDekkiTestApp(
        brightness: brightness,
        textScaleFactor: textScaleFactor,
        disableAnimations: true,
        child: JoinPage(
          initialCode: initialCode,
          inviteResolver: inviteResolver,
          tableJoiner: tableJoiner,
        ),
      ),
    );
    await tester.pumpAndSettle();
  }

  Future<void> expectBusyStatus(WidgetTester tester, String label) async {
    final nodes = await _semantics(tester);
    final busy = _labelled(nodes, label);
    // A live-region status node exists only while busy; its
    // insertion is what TalkBack/VoiceOver announce.
    final status = busy.where(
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
      busy.where((node) => node.flagsCollection.isButton),
      hasLength(1),
      reason: _labels(nodes),
    );
    expect(
      busy
          .singleWhere((node) => node.flagsCollection.isButton)
          .flagsCollection
          .isEnabled,
      ui.Tristate.isFalse,
    );
  }

  for (final brightness in Brightness.values) {
    testWidgets('code step title is a heading (${brightness.name})', (
      tester,
    ) async {
      await showJoin(tester, brightness: brightness);

      final nodes = await _semantics(tester);
      final title = _labelled(nodes, 'Enter the invite code');
      expect(title, hasLength(1), reason: _labels(nodes));
      expect(
        title.single.flagsCollection.isHeader,
        isTrue,
        reason: 'step title must be reachable by heading navigation',
      );

      await checkA11yGuidelines(tester);
      expect(tester.takeException(), isNull);
    });
  }

  testWidgets('a malformed code is announced as a live region', (tester) async {
    await showJoin(tester);
    await tester.enterText(find.byType(TextField), 'BAD');
    await tester.tap(find.widgetWithText(FilledButton, 'Preview invite'));
    await tester.pumpAndSettle();

    const error = 'Enter an 8-character invite code.';
    expect(find.text(error), findsOneWidget);
    final nodes = await _semantics(tester);
    // The field node itself is the live region while it carries the
    // error, and its hint still names the rejection, so the
    // announcement and later navigation both carry it.
    final field = nodes.where(
      (node) => node.label == 'Invite code' && node.flagsCollection.isTextField,
    );
    expect(field, hasLength(1), reason: _labels(nodes));
    expect(field.single.hint, contains(error));
    expect(
      field.single.flagsCollection.isLiveRegion,
      isTrue,
      reason: 'malformed code must announce; labels: ${_labels(nodes)}',
    );

    await checkA11yGuidelines(tester);
    expect(tester.takeException(), isNull);
  });

  testWidgets('entering the checking state announces Checking', (tester) async {
    await showJoin(tester, inviteResolver: _PendingResolver());
    expect(_labelled(await _semantics(tester), 'Checking…'), isEmpty);
    await tester.enterText(
      find.byType(TextField),
      FakeInviteServices.mockupCode,
    );
    await tester.tap(find.widgetWithText(FilledButton, 'Preview invite'));
    await tester.pumpAndSettle();

    expect(find.text('Checking…'), findsOneWidget);
    await expectBusyStatus(tester, 'Checking…');

    await checkA11yGuidelines(tester);
    expect(tester.takeException(), isNull);
  });

  testWidgets('a rejected display name is announced as a live region', (
    tester,
  ) async {
    await showJoin(tester, initialCode: FakeInviteServices.mockupCode);
    expect(find.text('Friday cards'), findsOneWidget);
    await tester.enterText(find.byType(TextField), 'Dekki');
    await tester.tap(find.widgetWithText(FilledButton, 'Join table'));
    await tester.pumpAndSettle();

    const error = 'That name looks like Dekki or support — pick another.';
    expect(find.text(error), findsOneWidget);
    final nodes = await _semantics(tester);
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
      reason: 'rejected name must announce; labels: ${_labels(nodes)}',
    );

    await checkA11yGuidelines(tester);
    expect(tester.takeException(), isNull);
  });

  testWidgets('entering the joining state announces Joining', (tester) async {
    await showJoin(
      tester,
      initialCode: FakeInviteServices.mockupCode,
      tableJoiner: _PendingJoiner(),
    );
    expect(find.text('Friday cards'), findsOneWidget);
    expect(_labelled(await _semantics(tester), 'Joining…'), isEmpty);
    await tester.enterText(find.byType(TextField), 'Jordan');
    await tester.tap(find.widgetWithText(FilledButton, 'Join table'));
    await tester.pumpAndSettle();

    expect(find.text('Joining…'), findsOneWidget);
    await expectBusyStatus(tester, 'Joining…');

    await checkA11yGuidelines(tester);
    expect(tester.takeException(), isNull);
  });

  testWidgets('joined step title is a heading at 200% text', (tester) async {
    await showJoin(
      tester,
      textScaleFactor: 2.0,
      initialCode: FakeInviteServices.mockupCode,
    );
    await tester.enterText(find.byType(TextField), 'Jordan');
    await tester.tap(find.widgetWithText(FilledButton, 'Join table'));
    await tester.pumpAndSettle();

    final nodes = await _semantics(tester);
    final title = _labelled(nodes, 'You’re at the table');
    expect(title, hasLength(1), reason: _labels(nodes));
    expect(
      title.single.flagsCollection.isHeader,
      isTrue,
      reason: 'joined title must be reachable by heading navigation',
    );

    await checkA11yGuidelines(tester);
    expect(tester.takeException(), isNull);
  });
}
