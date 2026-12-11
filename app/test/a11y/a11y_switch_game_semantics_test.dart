/// Switch-game sheet semantics (#115): the section titles are
/// headings a screen reader can jump between, and the bottom status
/// line — why confirming is unavailable — is a live region, so
/// picking a different target chip (or a live model update) that
/// changes the reason is announced without focus moving. Guideline
/// coverage for the sheet lives in `a11y_switch_game_test.dart`.
library;

import 'package:dekki/api/gen/dekki/card/v1/common.pb.dart' as wire;
import 'package:dekki/api/gen/dekki/card/v1/table.pb.dart';
import 'package:dekki/features/table/switch/switch_game_sheet.dart';
import 'package:dekki/features/table/switch/switch_preview.dart';
import 'package:flutter/semantics.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../core/test_helpers.dart';
import 'a11y_test_helpers.dart';

/// Every semantics node's data, walked from the render view's root
/// (as in `a11y_nearby_join_test.dart`), so duplicate labels can be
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

String _labels(List<SemanticsData> nodes) => nodes
    .map((node) => node.label)
    .where((l) => l.isNotEmpty)
    .toList()
    .join(' | ');

/// Asserts [label] is announced exactly once, as a live region.
void _expectLive(List<SemanticsData> nodes, String label) {
  final matches = _labelled(nodes, label);
  expect(matches, hasLength(1), reason: '$label; labels: ${_labels(nodes)}');
  expect(matches.single.flagsCollection.isLiveRegion, isTrue, reason: label);
}

/// Asserts [label] is a heading, reachable by heading navigation.
void _expectHeading(List<SemanticsData> nodes, String label) {
  final matches = _labelled(nodes, label);
  expect(matches, hasLength(1), reason: '$label; labels: ${_labels(nodes)}');
  expect(
    matches.single.flagsCollection.isHeader,
    isTrue,
    reason: '$label must be reachable by heading navigation',
  );
}

SwitchGameModel _model({
  String viewerId = 'priya',
  wire.Phase phase = wire.Phase.PHASE_BETWEEN_HANDS,
  int seated = 6,
}) {
  const names = ['Priya', 'Sam', 'Jo', 'Mia', 'Ana', 'Ben'];
  const ids = ['priya', 'sam', 'jo', 'mia', 'ana', 'ben'];
  return SwitchGameModel.fromSession(
    SessionView(
      sessionId: 'table',
      phase: phase,
      ownerMemberId: 'priya',
      viewerMemberId: viewerId,
      selectedRules: GameRules(game: wire.Game.GAME_TEXAS_HOLD_EM),
      members: [
        for (var i = 0; i < seated; i++)
          MemberView(
            memberId: ids[i],
            displayName: names[i],
            seatNumber: i + 1,
          ),
      ],
    ),
    seatCount: 6,
  );
}

Future<void> _pump(
  WidgetTester tester,
  SwitchGameModel model, {
  bool canConfirm = true,
}) async {
  setPhoneSize(tester);
  await tester.pumpWidget(
    buildDekkiTestApp(
      child: Scaffold(
        body: SwitchGameSheet(
          model: model,
          initialTarget: wire.Game.GAME_HEARTS,
          onConfirm: canConfirm ? (_) {} : null,
          onClose: () {},
        ),
      ),
    ),
  );
  await tester.pumpAndSettle();
}

void main() {
  setUpAll(loadBundledFonts);

  testWidgets('section titles are headings for the leader preview', (
    tester,
  ) async {
    await _pump(tester, _model());
    final nodes = await _semantics(tester);
    _expectHeading(nodes, 'Playing Hearts · 4 of 4');
    _expectHeading(nodes, 'On the rail');
    _expectHeading(nodes, 'Scores');
    _expectHeading(nodes, 'Chips');
    // The confirm path carries no live status line: the button is
    // the stop, and its caption stays plain text.
    expect(
      find.widgetWithText(FilledButton, 'Switch to Hearts'),
      findsOneWidget,
    );
    final caption = _labelled(nodes, 'Everyone returns to the lobby.');
    expect(caption, hasLength(1), reason: _labels(nodes));
    expect(caption.single.flagsCollection.isLiveRegion, isFalse);
  });

  testWidgets('read-only status is a live region', (tester) async {
    await _pump(tester, _model(viewerId: 'sam'), canConfirm: false);
    final nodes = await _semantics(tester);
    _expectHeading(nodes, 'Playing Hearts · 4 of 4');
    _expectLive(
      nodes,
      'Only Priya can confirm this switch. This preview is read-only.',
    );
  });

  testWidgets('mid-hand browse-only status is a live region', (tester) async {
    await _pump(tester, _model(phase: wire.Phase.PHASE_PLAYING));
    final nodes = await _semantics(tester);
    _expectLive(
      nodes,
      'Available when the hand ends — browse the games for now.',
    );
  });

  testWidgets('seat shortfall is a live region and follows the target', (
    tester,
  ) async {
    await _pump(tester, _model(seated: 3));
    var nodes = await _semantics(tester);
    _expectHeading(nodes, 'Playing Hearts · 3 of 4');
    _expectLive(nodes, 'Hearts needs 4 seated players — 1 seat open.');

    // Picking another target changes the reason confirming is
    // unavailable without moving focus; the live region must carry
    // the new line and drop the old one.
    await tester.tap(find.widgetWithText(ChoiceChip, 'Euchre'));
    await tester.pumpAndSettle();
    nodes = await _semantics(tester);
    _expectHeading(nodes, 'Playing Euchre · 3 of 4');
    _expectLive(nodes, 'Euchre needs 4 seated players — 1 seat open.');
    expect(
      _labelled(nodes, 'Hearts needs 4 seated players — 1 seat open.'),
      isEmpty,
      reason: _labels(nodes),
    );
  });
}
