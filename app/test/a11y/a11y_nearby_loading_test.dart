/// Accessibility coverage for the Nearby loading/waiting states
/// (#115): the join page searching for a host, the join page waiting
/// for the host's pairing code, and the share page loading this
/// device's network address for the pairing QR.
///
/// The earlier Nearby slice (`a11y_nearby_test.dart`) ran the
/// guideline checks over these screens but never read the loading
/// states as semantics: all three spinners were bare and unlabelled,
/// unlike the named live-region loading states on History, the chip
/// ledger and Home. The pairing-code wait has no visible text at
/// all, so a screen reader heard only the host name; the searching
/// step's "Looking for …" line was plain text, never announced when
/// the step replaced the code entry.
library;

import 'dart:async';
import 'dart:convert';

import 'package:dekki/features/local/nearby_host.dart';
import 'package:dekki/features/local/nearby_join_page.dart';
import 'package:dekki/features/local/nearby_share_page.dart';
import 'package:dekki/features/local/pairing/discovery.dart';
import 'package:dekki/features/local/pairing/local_join.dart';
import 'package:dekki/features/local/pairing/secure_credential_store.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:material_ui/material_ui.dart';

import '../core/test_helpers.dart';
import 'a11y_test_helpers.dart';

const _fp = '0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef';

class _Browser implements LocalHostBrowser {
  // Closed in tearDown.
  // ignore: close_sinks
  final controller = StreamController<LocalServiceRecord>.broadcast();

  @override
  Stream<LocalServiceRecord> browse() => controller.stream;
}

final class _MemoryStore implements SecureValueStore {
  final values = <String, String>{};

  @override
  Future<String?> read(String key) async => values[key];

  @override
  Future<void> write(String key, String value) async {
    values[key] = value;
  }

  @override
  Future<void> delete(String key) async {
    values.remove(key);
  }
}

/// Every semantics node's data, walked from the render view's root
/// (as in `a11y_home_loading_test.dart`), so duplicate labels can be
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

/// Asserts [label] is announced exactly once, as a live region.
void _expectLive(List<SemanticsData> nodes, String label) {
  final matches = nodes.where((node) => node.label == label).toList();
  expect(
    matches,
    hasLength(1),
    reason:
        '$label; labels: '
        '${nodes.map((node) => node.label).where((l) => l.isNotEmpty).toList()}',
  );
  expect(matches.single.flagsCollection.isLiveRegion, isTrue, reason: label);
}

void main() {
  setUpAll(loadBundledFonts);

  group('nearby join loading', () {
    late _Browser browser;

    setUp(() {
      browser = _Browser();
      final opened = browser;
      // Not awaited: an unlistened controller's close never completes.
      addTearDown(() => unawaited(opened.controller.close()));
    });

    Future<void> showJoin(
      WidgetTester tester, {
      required http.Client hostClient,
    }) async {
      setPhoneSize(tester);
      final store = LocalCredentialStore(store: _MemoryStore());
      await tester.pumpWidget(
        buildDekkiTestApp(
          disableAnimations: true,
          child: NearbyJoinPage(
            browser: browser,
            pairingFor: (host) => host.pairing(
              clientFactory: ({required endpoint, required fingerprint}) =>
                  hostClient,
              credentialStore: store,
            ),
            joinFor: (host) => LocalJoinService(
              endpoint: host.endpoint,
              fingerprint: host.fingerprint,
              client: hostClient,
              credentialStore: store,
            ),
            onPaired: (_) {},
          ),
        ),
      );
      await tester.pumpAndSettle();
    }

    Future<void> search(WidgetTester tester) async {
      await tester.enterText(
        find.byKey(const ValueKey('nearby-code')),
        'ABCD-EFGH',
      );
      await tester.tap(find.text('Find table'));
      await tester.pump();
    }

    testWidgets('searching announces what it is looking for', (tester) async {
      await showJoin(
        tester,
        hostClient: MockClient((_) async => http.Response('no', 404)),
      );
      await search(tester);
      expect(find.byType(CircularProgressIndicator), findsOneWidget);

      // The visible line is the announcement, exactly once, with
      // the code spelled group by group (#115).
      _expectLive(
        await _semantics(tester),
        'Looking for A B C D, E F G H on this network…',
      );
      await checkA11yGuidelines(tester);
      expect(tester.takeException(), isNull);
    });

    testWidgets('pairing-code wait is named while the host is silent', (
      tester,
    ) async {
      // The host never answers /local/v1/info, so the confirm step
      // sits on its spinner with no visible text.
      final pending = Completer<http.Response>();
      await showJoin(tester, hostClient: MockClient((_) => pending.future));
      await search(tester);
      browser.controller.add(
        const LocalServiceRecord(
          name: 'Kitchen host',
          host: '192.168.1.10',
          port: 8443,
          txt: {'v': '1', 'code': 'ABCD-EFGH', 'fp': _fp},
        ),
      );
      await tester.pumpAndSettle();
      await tester.tap(find.text('Kitchen host'));
      await tester.pump();
      expect(find.byType(CircularProgressIndicator), findsOneWidget);
      expect(find.byKey(const ValueKey('nearby-sas')), findsNothing);

      _expectLive(
        await _semantics(tester),
        'Waiting for the pairing code from Kitchen host',
      );
      await checkA11yGuidelines(tester);

      pending.complete(http.Response(jsonEncode({'fingerprint': _fp}), 200));
      await tester.pumpAndSettle();
      expect(find.byKey(const ValueKey('nearby-sas')), findsOneWidget);
      expect(tester.takeException(), isNull);
    });
  });

  testWidgets('share page names the pairing QR while it loads', (tester) async {
    final pending = Completer<List<String>>();
    setPhoneSize(tester);
    await tester.pumpWidget(
      buildDekkiTestApp(
        disableAnimations: true,
        child: NearbySharePage(
          tableTitle: 'Friday',
          joinCode: 'K7QX-4MND',
          host: const LocalHostInfo(
            port: 8443,
            fingerprint: _fp,
            localCode: 'ABCD-EFGH',
          ),
          addresses: () => pending.future,
          hostName: 'Ada',
        ),
      ),
    );
    await tester.pump();
    expect(find.byType(CircularProgressIndicator), findsOneWidget);

    _expectLive(await _semantics(tester), 'Loading the pairing QR code');
    await checkA11yGuidelines(tester);

    pending.complete(['192.168.1.10']);
    await tester.pumpAndSettle();
    expect(find.byKey(const ValueKey('nearby-share-qr')), findsOneWidget);
    expect(tester.takeException(), isNull);
  });
}
