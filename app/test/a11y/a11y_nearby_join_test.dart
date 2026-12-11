/// Accessibility coverage for the Nearby join page (#115) as a
/// screen reader meets it: the code-entry, searching, pairing
/// confirmation and fallback steps' own semantics.
///
/// The earlier Nearby slices ran guideline checks over these steps
/// (`a11y_nearby_test.dart`, #624), named the loading waits
/// (`a11y_nearby_loading_test.dart`, #649) and fixed the share page
/// (`a11y_nearby_share_test.dart`, #653), but nothing read the join
/// steps' semantics. Probing the tree showed the same gaps fixed
/// for the Create table (#650) and Join (#651) forms: the step
/// titles were plain text with no heading navigation, a rejected
/// host code and the QR/pairing failure messages appeared with no
/// live region while focus stayed put, the no-host fallback and
/// the permission fallback replaced the searching step silently,
/// and the busy pairing state only disabled the buttons. The codes
/// were also announced as bare tokens — "Looking for ABCD-EFGH…"
/// and the pairing code as one number — the pattern spelled out on
/// the Share invite (#652) and Nearby share (#653) pages, so a
/// listener could not transcribe either code by ear.
library;

import 'dart:async';
import 'dart:convert';
import 'dart:ui' as ui;

import 'package:dekki/features/local/nearby_join_page.dart';
import 'package:dekki/features/local/pairing/discovery.dart';
import 'package:dekki/features/local/pairing/local_join.dart';
import 'package:dekki/features/local/pairing/local_pairing_service.dart';
import 'package:dekki/features/local/pairing/qr_payload.dart';
import 'package:dekki/features/local/pairing/sas.dart';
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

final class _DeniedBrowser implements LocalHostBrowser {
  @override
  Stream<LocalServiceRecord> browse() =>
      Stream.error(const LocalDiscoveryDenied());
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

void main() {
  setUpAll(loadBundledFonts);

  late _Browser browser;

  setUp(() {
    browser = _Browser();
    final opened = browser;
    // Not awaited: an unlistened controller's close never completes.
    addTearDown(() => unawaited(opened.controller.close()));
  });

  /// Serves the pinned fingerprint so the confirm step shows its
  /// SAS; [pairResponse] answers the pairing POST when given.
  http.Client hostClient({Future<http.Response>? pairResponse}) =>
      MockClient((request) async {
        if (request.url.path == '/local/v1/info') {
          return http.Response(jsonEncode({'fingerprint': _fp}), 200);
        }
        if (request.url.path == '/local/v1/pair' && pairResponse != null) {
          return pairResponse;
        }
        return http.Response('not found', 404);
      });

  Future<void> showJoin(
    WidgetTester tester, {
    Brightness brightness = Brightness.light,
    double textScaleFactor = 1.0,
    LocalHostBrowser? using,
    http.Client? client,
    Duration searchTimeout = const Duration(seconds: 15),
    LocalQrScan? scan,
  }) async {
    setPhoneSize(tester);
    final store = LocalCredentialStore(store: _MemoryStore());
    final host = client ?? hostClient();
    await tester.pumpWidget(
      buildDekkiTestApp(
        brightness: brightness,
        textScaleFactor: textScaleFactor,
        disableAnimations: true,
        child: NearbyJoinPage(
          browser: using ?? browser,
          pairingFor: (discovered) => discovered.pairing(
            clientFactory: ({required endpoint, required fingerprint}) => host,
            credentialStore: store,
          ),
          joinFor: (discovered) => LocalJoinService(
            endpoint: discovered.endpoint,
            fingerprint: discovered.fingerprint,
            client: host,
            credentialStore: store,
          ),
          onPaired: (_) {},
          searchTimeout: searchTimeout,
          qr: NearbyQrPath(
            scan: scan ?? (_) async => null,
            pairingFor: (payload) => pairingFromQr(
              payload,
              clientFactory: ({required endpoint, required fingerprint}) =>
                  host,
              credentialStore: store,
            ),
            joinFor: (payload) => LocalJoinService(
              endpoint: payload.endpoint,
              fingerprint: payload.fingerprint,
              client: host,
              credentialStore: store,
            ),
          ),
        ),
      ),
    );
    await tester.pumpAndSettle();
  }

  Future<void> search(WidgetTester tester, String code) async {
    await tester.enterText(find.byKey(const ValueKey('nearby-code')), code);
    await tester.tap(find.text('Find table'));
    await tester.pump();
  }

  /// Searches, lists the kitchen host, and opens its confirm step.
  Future<void> openConfirm(WidgetTester tester) async {
    await search(tester, 'ABCD-EFGH');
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
    await tester.pumpAndSettle();
    expect(find.byKey(const ValueKey('nearby-sas')), findsOneWidget);
  }

  for (final brightness in Brightness.values) {
    testWidgets('code step title is a heading, format error announces '
        '(${brightness.name})', (tester) async {
      await showJoin(tester, brightness: brightness);
      _expectHeading(
        await _semantics(tester),
        'Enter the code shown on the host device.',
      );

      await search(tester, 'nope');
      await tester.pumpAndSettle();
      const error = 'Enter the 8-character code';
      expect(find.text(error), findsOneWidget);
      final nodes = await _semantics(tester);
      // The field node itself is the live region while it carries
      // the error, as on the Join form (#651).
      final field = nodes.where(
        (node) => node.label == 'Host code' && node.flagsCollection.isTextField,
      );
      expect(field, hasLength(1), reason: _labels(nodes));
      expect(field.single.hint, contains(error));
      expect(
        field.single.flagsCollection.isLiveRegion,
        isTrue,
        reason: 'rejected host code must announce; labels: ${_labels(nodes)}',
      );

      await checkA11yGuidelines(tester);
      expect(tester.takeException(), isNull);
    });
  }

  testWidgets('a non-Dekki QR code message is a live region', (tester) async {
    await showJoin(tester, scan: (_) async => 'https://example.com/nope');
    await tester.tap(find.text('Scan QR code'));
    await tester.pumpAndSettle();

    _expectLive(
      await _semantics(tester),
      'That QR code is not a Dekki table code. Scan the code on the host.',
    );
    await checkA11yGuidelines(tester);
    expect(tester.takeException(), isNull);
  });

  testWidgets('QR pairing announces Pairing while busy', (tester) async {
    final pending = Completer<http.Response>();
    final payload = LocalPairQrPayload(
      host: '192.168.1.10:8443',
      fingerprint: _fp,
      code: 'ABCD-EFGH',
    );
    await showJoin(
      tester,
      client: hostClient(pairResponse: pending.future),
      scan: (_) async => payload.encode(),
    );
    expect(_labelled(await _semantics(tester), 'Pairing…'), isEmpty);

    await tester.tap(find.text('Scan QR code'));
    await tester.pumpAndSettle();

    final nodes = await _semantics(tester);
    _expectLive(nodes, 'Pairing…');
    final findTable = _labelled(nodes, 'Find table');
    expect(findTable, hasLength(1), reason: _labels(nodes));
    expect(findTable.single.flagsCollection.isEnabled, ui.Tristate.isFalse);
    await checkA11yGuidelines(tester);

    pending.complete(http.Response('no', 404));
    await tester.pumpAndSettle();
    expect(tester.takeException(), isNull);
  });

  testWidgets('searching spells the code, no-host fallback announces', (
    tester,
  ) async {
    await showJoin(tester, searchTimeout: const Duration(seconds: 5));
    await search(tester, 'ABCD-EFGH');

    // The visible line keeps the bare code; the announcement spells
    // it group by group, exactly once.
    expect(find.text('Looking for ABCD-EFGH on this network…'), findsOneWidget);
    final searching = await _semantics(tester);
    _expectLive(searching, 'Looking for A B C D, E F G H on this network…');
    expect(
      _labelled(searching, 'Looking for ABCD-EFGH on this network…'),
      isEmpty,
      reason: _labels(searching),
    );

    await tester.pump(const Duration(seconds: 5));
    await tester.pumpAndSettle();
    expect(find.byKey(const ValueKey('nearby-no-host')), findsOneWidget);
    // The fallback replaces the spinner without moving focus, so it
    // must announce itself.
    _expectLive(
      await _semantics(tester),
      'No nearby table is showing this code. Check the code on '
      'the host, and that both devices are on the same Wi-Fi — '
      'some networks keep devices apart (client isolation), so '
      'nearby tables cannot see each other.',
    );
    await checkA11yGuidelines(tester);
    expect(tester.takeException(), isNull);
  });

  testWidgets('confirm step: host heading and spelled pairing code', (
    tester,
  ) async {
    await showJoin(tester);
    await openConfirm(tester);

    final sas = shortAuthString(_fp);
    final spelled = sas
        .split('-')
        .map((group) => group.split('').join(' '))
        .join(', ');
    final nodes = await _semantics(tester);
    _expectHeading(nodes, 'Kitchen host');
    // Visible code unchanged; announced digit by digit, never as
    // one bare number a listener cannot compare group by group.
    expect(find.text(sas), findsOneWidget);
    expect(_labelled(nodes, spelled), hasLength(1), reason: _labels(nodes));
    expect(_labelled(nodes, sas), isEmpty, reason: _labels(nodes));

    await checkA11yGuidelines(tester);
    expect(tester.takeException(), isNull);
  });

  testWidgets('a pairing-code mismatch message is a live region', (
    tester,
  ) async {
    await showJoin(tester);
    await openConfirm(tester);

    final wrong = shortAuthString(_fp) == '000-000' ? '111-111' : '000-000';
    await tester.enterText(
      find.byKey(const ValueKey('nearby-sas-input')),
      wrong,
    );
    await tester.tap(find.text('Pair'));
    await tester.pumpAndSettle();

    // Back on the searching step, the failure must announce: focus
    // was on the Pair button that no longer exists.
    _expectLive(
      await _semantics(tester),
      'The pairing codes do not match. Pairing with this host stopped.',
    );
    await checkA11yGuidelines(tester);
    expect(tester.takeException(), isNull);
  });

  testWidgets('confirm pairing announces Pairing while busy', (tester) async {
    final pending = Completer<http.Response>();
    await showJoin(tester, client: hostClient(pairResponse: pending.future));
    await openConfirm(tester);
    expect(_labelled(await _semantics(tester), 'Pairing…'), isEmpty);

    await tester.enterText(
      find.byKey(const ValueKey('nearby-sas-input')),
      shortAuthString(_fp),
    );
    await tester.tap(find.text('Pair'));
    await tester.pumpAndSettle();

    final nodes = await _semantics(tester);
    _expectLive(nodes, 'Pairing…');
    final pair = _labelled(nodes, 'Pair');
    expect(pair, hasLength(1), reason: _labels(nodes));
    expect(pair.single.flagsCollection.isEnabled, ui.Tristate.isFalse);
    await checkA11yGuidelines(tester);

    pending.complete(http.Response('no', 404));
    await tester.pumpAndSettle();
    expect(tester.takeException(), isNull);
  });

  testWidgets('permission-denied fallback is a live heading', (tester) async {
    await showJoin(tester, using: _DeniedBrowser());
    await search(tester, 'ABCD-EFGH');
    await tester.pumpAndSettle();

    const message =
        'Dekki needs permission to find devices on your local network. '
        'Allow it in Settings, then try again.';
    expect(find.text(message), findsOneWidget);
    final nodes = await _semantics(tester);
    _expectHeading(nodes, message);
    _expectLive(nodes, message);
    await checkA11yGuidelines(tester);
    expect(tester.takeException(), isNull);
  });

  testWidgets('confirm step at 200% text', (tester) async {
    await showJoin(tester, textScaleFactor: 2.0);
    await openConfirm(tester);

    _expectHeading(await _semantics(tester), 'Kitchen host');
    await checkA11yGuidelines(tester);
    expect(tester.takeException(), isNull);
  });
}
