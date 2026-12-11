/// Accessibility coverage for the Share invite page (#115) as a
/// screen reader meets it: the invite code, the QR image, and the
/// copy/share feedback.
///
/// The guideline suite pumps the page and the prior share slice
/// (#642) excluded the host avatar initial, but nothing read the
/// invite itself. Probing the semantics tree showed the code
/// announced as one unspelled token ("Invite code K7QX-4MND"), which
/// a listener cannot reliably transcribe — screen readers read such
/// tokens as words or drop the grouping — and the QR image labelled
/// with the raw join URL, read out character soup with no image
/// flag. The code is now spelled group by group and the QR is a
/// named image; the SnackBar feedback was already a live region and
/// is pinned here as a guard.
library;

import 'package:dekki/features/join/invite_sharing.dart';
import 'package:dekki/features/join/share_invite_page.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../core/test_helpers.dart';
import 'a11y_test_helpers.dart';

/// A sharer that always fails, so the failure SnackBar shows.
class _FailingSharer implements InviteSharer {
  @override
  Future<void> shareInvite({
    required String tableTitle,
    required String canonicalCode,
    Uri? linkBase,
  }) async => throw Exception('sharing unavailable');
}

/// Every semantics node's data, walked from the render view's root
/// (as in `a11y_join_form_test.dart`), so duplicate labels can be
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

void main() {
  setUpAll(loadBundledFonts);

  Future<void> showShare(
    WidgetTester tester, {
    Brightness brightness = Brightness.light,
    double textScaleFactor = 1.0,
    InviteSharer sharer = const SystemInviteSharer(),
  }) async {
    setPhoneSize(tester);
    await tester.pumpWidget(
      buildDekkiTestApp(
        brightness: brightness,
        textScaleFactor: textScaleFactor,
        disableAnimations: true,
        child: ShareInvitePage(
          tableTitle: 'Friday cards',
          canonicalCode: 'K7QX-4MND',
          hostName: 'Priya',
          sharer: sharer,
        ),
      ),
    );
    await tester.pumpAndSettle();
  }

  for (final brightness in Brightness.values) {
    testWidgets('invite code is spelled out (${brightness.name})', (
      tester,
    ) async {
      await showShare(tester, brightness: brightness);
      expect(find.text('K7QX-4MND'), findsOneWidget);

      final nodes = await _semantics(tester);
      final code = _labelled(nodes, 'Invite code K 7 Q X, 4 M N D');
      expect(
        code,
        hasLength(1),
        reason:
            'code must be spelled group by group; labels: '
            '${_labels(nodes)}',
      );
      // The unspelled token is not announced anywhere.
      expect(
        nodes.any((node) => node.label.contains('K7QX-4MND')),
        isFalse,
        reason: _labels(nodes),
      );

      await checkA11yGuidelines(tester);
      expect(tester.takeException(), isNull);
    });
  }

  testWidgets('QR is a named image, not a raw URL', (tester) async {
    await showShare(tester);

    final nodes = await _semantics(tester);
    final qr = _labelled(nodes, 'QR code to join Friday cards');
    expect(qr, hasLength(1), reason: _labels(nodes));
    expect(
      qr.single.flagsCollection.isImage,
      isTrue,
      reason: 'QR must announce as an image; labels: ${_labels(nodes)}',
    );
    expect(
      nodes.any((node) => node.label.contains('https://')),
      isFalse,
      reason: 'join URL must not be read out; labels: ${_labels(nodes)}',
    );

    await checkA11yGuidelines(tester);
    expect(tester.takeException(), isNull);
  });

  testWidgets('copy feedback is announced as a live region', (tester) async {
    final messenger =
        TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger;
    messenger.setMockMethodCallHandler(SystemChannels.platform, (call) async {
      return null;
    });
    addTearDown(
      () => messenger.setMockMethodCallHandler(SystemChannels.platform, null),
    );
    await showShare(tester);

    await tester.tap(find.widgetWithText(FilledButton, 'Copy code'));
    await tester.pumpAndSettle();

    expect(find.text('Code copied'), findsOneWidget);
    final nodes = await _semantics(tester);
    final feedback = _labelled(nodes, 'Code copied');
    expect(feedback, hasLength(1), reason: _labels(nodes));
    expect(
      feedback.single.flagsCollection.isLiveRegion,
      isTrue,
      reason: 'copy feedback must announce; labels: ${_labels(nodes)}',
    );
    expect(tester.takeException(), isNull);
  });

  testWidgets('share failure is announced as a live region', (tester) async {
    await showShare(tester, sharer: _FailingSharer());

    await tester.tap(find.widgetWithText(FilledButton, 'Share link'));
    await tester.pumpAndSettle();

    const error = 'Couldn’t open sharing. Copy the code or try again.';
    expect(find.text(error), findsOneWidget);
    final nodes = await _semantics(tester);
    final feedback = _labelled(nodes, error);
    expect(feedback, hasLength(1), reason: _labels(nodes));
    expect(
      feedback.single.flagsCollection.isLiveRegion,
      isTrue,
      reason: 'share failure must announce; labels: ${_labels(nodes)}',
    );
    expect(tester.takeException(), isNull);
  });

  testWidgets('code and QR read at 200% text', (tester) async {
    await showShare(tester, textScaleFactor: 2.0);

    final nodes = await _semantics(tester);
    expect(
      _labelled(nodes, 'Invite code K 7 Q X, 4 M N D'),
      hasLength(1),
      reason: _labels(nodes),
    );
    expect(
      _labelled(nodes, 'QR code to join Friday cards'),
      hasLength(1),
      reason: _labels(nodes),
    );

    await checkA11yGuidelines(tester);
    expect(tester.takeException(), isNull);
  });
}
