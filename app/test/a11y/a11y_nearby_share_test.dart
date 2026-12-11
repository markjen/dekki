/// Accessibility coverage for the Nearby share page's loaded state
/// (#115) as a screen reader meets it: the pairing QR, the host and
/// table codes, and the players section.
///
/// The guideline suite pumps the page and the loading slice
/// (`a11y_nearby_loading_test.dart`) named the address-loading
/// spinner, but nothing read the loaded page. Probing the semantics
/// tree showed the same unspelled-code pattern fixed on the Share
/// invite page (#652): each code row merged into one stop ending in
/// the bare token ("Host code / To find this table without scanning
/// / ABCD-EFGH"), which a listener cannot reliably transcribe; the
/// pairing QR announced only as "qr code" with no image flag and no
/// hint of what scanning it does; and the "Players" section title
/// was plain text, unreachable by heading navigation. The codes are
/// now spelled group by group inside their rows, the QR is a named
/// image, and "Players" is a heading; the copy-button tooltips and
/// the copy-feedback SnackBar were already correct and are pinned
/// here as guards.
library;

import 'package:dekki/features/local/nearby_host.dart';
import 'package:dekki/features/local/nearby_share_page.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';

import '../core/test_helpers.dart';
import 'a11y_test_helpers.dart';

const _fp = '0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef';

/// Every semantics node's data, walked from the render view's root
/// (as in `a11y_share_invite_test.dart`), so duplicate labels can be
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
  }) async {
    setPhoneSize(tester);
    await tester.pumpWidget(
      buildDekkiTestApp(
        brightness: brightness,
        textScaleFactor: textScaleFactor,
        disableAnimations: true,
        child: NearbySharePage(
          tableTitle: 'Friday cards',
          joinCode: 'K7QX-4MND',
          host: const LocalHostInfo(
            port: 8443,
            fingerprint: _fp,
            localCode: 'ABCD-EFGH',
          ),
          addresses: () async => ['192.168.1.10'],
          hostName: 'Ada',
        ),
      ),
    );
    await tester.pumpAndSettle();
  }

  for (final brightness in Brightness.values) {
    testWidgets('codes are spelled out in their rows (${brightness.name})', (
      tester,
    ) async {
      await showShare(tester, brightness: brightness);
      expect(find.text('ABCD-EFGH'), findsOneWidget);
      expect(find.text('K7QX-4MND'), findsOneWidget);

      final nodes = await _semantics(tester);
      expect(
        _labelled(
          nodes,
          'Host code\nTo find this table without scanning\n'
          'A B C D, E F G H',
        ),
        hasLength(1),
        reason:
            'host code must be spelled group by group; labels: '
            '${_labels(nodes)}',
      );
      expect(
        _labelled(nodes, 'Table code\nTo join once paired\nK 7 Q X, 4 M N D'),
        hasLength(1),
        reason:
            'table code must be spelled group by group; labels: '
            '${_labels(nodes)}',
      );
      // The unspelled tokens are not announced anywhere.
      expect(
        nodes.any(
          (node) =>
              node.label.contains('ABCD-EFGH') ||
              node.label.contains('K7QX-4MND'),
        ),
        isFalse,
        reason: _labels(nodes),
      );

      await checkA11yGuidelines(tester);
      expect(tester.takeException(), isNull);
    });
  }

  testWidgets('pairing QR is a named image', (tester) async {
    await showShare(tester);

    final nodes = await _semantics(tester);
    final qr = _labelled(nodes, 'Pairing QR code for Friday cards');
    expect(qr, hasLength(1), reason: _labels(nodes));
    expect(
      qr.single.flagsCollection.isImage,
      isTrue,
      reason: 'QR must announce as an image; labels: ${_labels(nodes)}',
    );
    expect(
      _labelled(nodes, 'qr code'),
      isEmpty,
      reason:
          'bare default QR label must not remain; labels: '
          '${_labels(nodes)}',
    );

    await checkA11yGuidelines(tester);
    expect(tester.takeException(), isNull);
  });

  testWidgets('Players is a heading', (tester) async {
    await showShare(tester);

    final nodes = await _semantics(tester);
    final heading = _labelled(nodes, 'Players');
    expect(heading, hasLength(1), reason: _labels(nodes));
    expect(
      heading.single.flagsCollection.isHeader,
      isTrue,
      reason:
          'Players must be reachable by heading navigation; '
          'labels: ${_labels(nodes)}',
    );

    await checkA11yGuidelines(tester);
    expect(tester.takeException(), isNull);
  });

  testWidgets('copy buttons are named and feedback is announced', (
    tester,
  ) async {
    final messenger =
        TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger;
    messenger.setMockMethodCallHandler(SystemChannels.platform, (call) async {
      return null;
    });
    addTearDown(
      () => messenger.setMockMethodCallHandler(SystemChannels.platform, null),
    );
    await showShare(tester);

    var nodes = await _semantics(tester);
    for (final tooltip in ['Copy Host code', 'Copy Table code']) {
      final buttons = nodes
          .where(
            (node) => node.tooltip == tooltip && node.flagsCollection.isButton,
          )
          .toList();
      expect(buttons, hasLength(1), reason: '$tooltip; ${_labels(nodes)}');
    }

    await tester.tap(find.byTooltip('Copy Host code'));
    await tester.pumpAndSettle();

    expect(find.text('Code copied'), findsOneWidget);
    nodes = await _semantics(tester);
    final feedback = _labelled(nodes, 'Code copied');
    expect(feedback, hasLength(1), reason: _labels(nodes));
    expect(
      feedback.single.flagsCollection.isLiveRegion,
      isTrue,
      reason: 'copy feedback must announce; labels: ${_labels(nodes)}',
    );
    expect(tester.takeException(), isNull);
  });

  testWidgets('codes and QR read at 200% text', (tester) async {
    await showShare(tester, textScaleFactor: 2.0);

    final nodes = await _semantics(tester);
    expect(
      _labelled(
        nodes,
        'Host code\nTo find this table without scanning\nA B C D, E F G H',
      ),
      hasLength(1),
      reason: _labels(nodes),
    );
    expect(
      _labelled(nodes, 'Pairing QR code for Friday cards'),
      hasLength(1),
      reason: _labels(nodes),
    );

    await checkA11yGuidelines(tester);
    expect(tester.takeException(), isNull);
  });
}
