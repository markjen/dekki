/// Accessibility coverage for the join-preview and share-invite
/// avatar rows (#115): the preview card in `join_page.dart` and the
/// host row in `share_invite_page.dart`.
///
/// The guidelines file pumps both pages only for tap-target, labelled
/// target and contrast checks, so the rows were never read as a
/// screen reader meets them. Both leading avatars carry a decorative
/// initial (the table title's or host name's first letter) that was
/// exposed to semantics, so the row announced a gibberish letter
/// before the name it duplicates — the defect fixed for lobby rows
/// in #631, Home rows in #640 and History rows in #641. The initial
/// must stay visual-only; the title/name and subtitle carry the row.
library;

import 'package:dekki/features/join/invite_resolution.dart';
import 'package:dekki/features/join/join_page.dart';
import 'package:dekki/features/join/share_invite_page.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../core/test_helpers.dart';
import 'a11y_test_helpers.dart';

/// Every semantics node's label, walked from the render view's root
/// (as in `a11y_history_table_rows_test.dart`), so a decorative
/// initial merged into a row label is caught as well as a standalone
/// one.
Future<List<String>> _labels(WidgetTester tester) async {
  final labels = <String>[];
  final handle = tester.ensureSemantics();
  try {
    await tester.pump();
    SemanticsNode? root;
    for (final renderView in tester.binding.renderViews) {
      root = renderView.owner?.semanticsOwner?.rootSemanticsNode;
      if (root != null) break;
    }
    void visit(SemanticsNode node) {
      final label = node.getSemanticsData().label;
      if (label.isNotEmpty) labels.add(label);
      node.visitChildren((child) {
        visit(child);
        return true;
      });
    }

    if (root != null) visit(root);
    return labels;
  } finally {
    handle.dispose();
  }
}

/// Asserts no semantics label is, or starts with, the decorative
/// avatar [initial], and that [expected] text is announced.
void _expectNoAvatarInitial(
  List<String> labels, {
  required String initial,
  required List<String> expected,
}) {
  for (final label in labels) {
    expect(
      label == initial || label.startsWith('$initial\n'),
      isFalse,
      reason:
          'avatar initial "$initial" in label "$label"; '
          'labels: ${labels.join(' | ')}',
    );
  }
  for (final text in expected) {
    expect(
      labels.any((label) => label.contains(text)),
      isTrue,
      reason: '"$text" not announced; labels: ${labels.join(' | ')}',
    );
  }
}

void main() {
  setUpAll(loadBundledFonts);

  group('join preview avatar', () {
    for (final brightness in Brightness.values) {
      testWidgets('preview card (${brightness.name})', (tester) async {
        setPhoneSize(tester);
        await tester.pumpWidget(
          buildDekkiTestApp(
            brightness: brightness,
            child: const JoinPage(
              initialCode: FakeInviteServices.mockupCode,
              inviteResolver: FakeInviteServices(),
              tableJoiner: FakeInviteServices(),
            ),
          ),
        );
        await tester.pumpAndSettle();
        expect(find.text('Friday cards'), findsOneWidget);
        await checkA11yGuidelines(tester);
        _expectNoAvatarInitial(
          await _labels(tester),
          initial: 'F',
          expected: [
            'Friday cards',
            'Hosted by Priya · Hold\'em · 5 of 6 seated',
          ],
        );
        expect(tester.takeException(), isNull);
      });
    }
  });

  group('share invite avatar', () {
    for (final brightness in Brightness.values) {
      testWidgets('host row (${brightness.name})', (tester) async {
        setPhoneSize(tester);
        await tester.pumpWidget(
          buildDekkiTestApp(
            brightness: brightness,
            child: const ShareInvitePage(
              tableTitle: 'Friday cards',
              canonicalCode: FakeInviteServices.mockupCode,
              hostName: 'Priya',
            ),
          ),
        );
        await tester.pumpAndSettle();
        expect(find.text('Priya (you)'), findsOneWidget);
        await checkA11yGuidelines(tester);
        _expectNoAvatarInitial(
          await _labels(tester),
          initial: 'P',
          expected: ['Priya (you)', 'Host'],
        );
        expect(tester.takeException(), isNull);
      });
    }
  });
}
