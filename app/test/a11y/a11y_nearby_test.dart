/// Accessibility guideline coverage for the Nearby join and share
/// screens (#115): `NearbyJoinPage` (host-code entry, searching, the
/// discovered-host list, pairing-code confirmation, and the
/// no-host / permission-denied / discovery-unavailable fallbacks) and
/// `NearbySharePage` (pairing QR with host/table codes, the
/// no-network state, and the address-loading state).
///
/// These screens previously had feature tests only
/// (`test/features/local/nearby_join_page_test.dart` and
/// `nearby_share_page_test.dart`), so their code fields, host rows,
/// scan/retry/copy controls and fallback text were never checked
/// against the tap-target, labelled-target and text-contrast
/// guidelines the rest of the app is held to in this suite.
library;

import 'dart:async';
import 'dart:convert';

import 'package:dekki/features/local/nearby_host.dart';
import 'package:dekki/features/local/nearby_join_page.dart';
import 'package:dekki/features/local/nearby_share_page.dart';
import 'package:dekki/features/local/pairing/discovery.dart';
import 'package:dekki/features/local/pairing/local_join.dart';
import 'package:dekki/features/local/pairing/local_pairing_service.dart';
import 'package:dekki/features/local/pairing/secure_credential_store.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:material_ui/material_ui.dart';

import '../core/test_helpers.dart';
import 'a11y_test_helpers.dart';

const _fp = '0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef';
const _impostor =
    'fedcba9876543210fedcba9876543210fedcba9876543210fedcba9876543210';

LocalServiceRecord _record({
  String name = 'Kitchen host',
  String host = '192.168.1.10',
  String fp = _fp,
}) => LocalServiceRecord(
  name: name,
  host: host,
  port: 8443,
  txt: {'v': '1', 'code': 'ABCD-EFGH', 'fp': fp},
);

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

/// Serves the pinned fingerprint so the confirm step shows its SAS.
http.Client _hostClient(String fingerprint) => MockClient((request) async {
  if (request.url.path == '/local/v1/info') {
    return http.Response(jsonEncode({'fingerprint': fingerprint}), 200);
  }
  return http.Response('not found', 404);
});

void main() {
  setUpAll(loadBundledFonts);

  group('nearby join', () {
    late _Browser browser;

    setUp(() {
      browser = _Browser();
      final opened = browser;
      // Not awaited: an unlistened controller's close never completes.
      addTearDown(() => unawaited(opened.controller.close()));
    });

    Future<void> showJoin(
      WidgetTester tester, {
      required Brightness brightness,
      LocalHostBrowser? using,
      Duration searchTimeout = const Duration(seconds: 15),
    }) async {
      setPhoneSize(tester);
      final store = LocalCredentialStore(store: _MemoryStore());
      await tester.pumpWidget(
        buildDekkiTestApp(
          brightness: brightness,
          disableAnimations: true,
          child: NearbyJoinPage(
            browser: using ?? browser,
            pairingFor: (host) => host.pairing(
              clientFactory: ({required endpoint, required fingerprint}) =>
                  _hostClient(fingerprint),
              credentialStore: store,
            ),
            joinFor: (host) => LocalJoinService(
              endpoint: host.endpoint,
              fingerprint: host.fingerprint,
              client: _hostClient(host.fingerprint),
              credentialStore: store,
            ),
            onPaired: (_) {},
            searchTimeout: searchTimeout,
            qr: NearbyQrPath(
              scan: (_) async => null,
              pairingFor: (payload) =>
                  pairingFromQr(payload, credentialStore: store),
              joinFor: (payload) => LocalJoinService(
                endpoint: payload.endpoint,
                fingerprint: payload.fingerprint,
                client: _hostClient(payload.fingerprint),
                credentialStore: store,
              ),
            ),
          ),
        ),
      );
      await tester.pumpAndSettle();
      expect(find.text('Join a nearby table'), findsOneWidget);
    }

    Future<void> search(WidgetTester tester, String code) async {
      await tester.enterText(find.byKey(const ValueKey('nearby-code')), code);
      await tester.tap(find.text('Find table'));
      await tester.pump();
    }

    for (final brightness in Brightness.values) {
      testWidgets('code entry and format error (${brightness.name})', (
        tester,
      ) async {
        await showJoin(tester, brightness: brightness);
        expect(find.text('Scan QR code'), findsOneWidget);
        await checkA11yGuidelines(tester);

        await search(tester, 'nope');
        await tester.pumpAndSettle();
        expect(find.text('Enter the 8-character code'), findsOneWidget);
        await checkA11yGuidelines(tester);
        expect(tester.takeException(), isNull);
      });

      testWidgets('searching, then no-host fallback (${brightness.name})', (
        tester,
      ) async {
        await showJoin(
          tester,
          brightness: brightness,
          searchTimeout: const Duration(seconds: 5),
        );
        await search(tester, 'ABCD-EFGH');
        expect(
          find.text('Looking for ABCD-EFGH on this network…'),
          findsOneWidget,
        );
        expect(find.byType(CircularProgressIndicator), findsOneWidget);
        await checkA11yGuidelines(tester);

        await tester.pump(const Duration(seconds: 5));
        await tester.pumpAndSettle();
        expect(find.byKey(const ValueKey('nearby-no-host')), findsOneWidget);
        expect(find.byKey(const ValueKey('nearby-scan')), findsOneWidget);
        expect(find.byKey(const ValueKey('nearby-retry')), findsOneWidget);
        await checkA11yGuidelines(tester);
        expect(tester.takeException(), isNull);
      });

      testWidgets('host list and pairing confirm (${brightness.name})', (
        tester,
      ) async {
        await showJoin(tester, brightness: brightness);
        await search(tester, 'ABCD-EFGH');
        browser.controller.add(_record());
        await tester.pump();
        browser.controller.add(
          _record(name: 'Impostor', host: '192.168.1.66', fp: _impostor),
        );
        await tester.pumpAndSettle();
        expect(find.textContaining('More than one device'), findsOneWidget);
        expect(find.text('Kitchen host'), findsOneWidget);
        await checkA11yGuidelines(tester);

        // Each host row is one labelled tap target carrying the host
        // name and endpoint, not separate text fragments.
        final hostRow = tester.getSemantics(find.text('Kitchen host'));
        expect(hostRow.label, contains('Kitchen host'));
        expect(hostRow.label, contains('192.168.1.10:8443'));

        await tester.tap(find.text('Kitchen host'));
        await tester.pumpAndSettle();
        expect(find.byKey(const ValueKey('nearby-sas')), findsOneWidget);
        expect(find.text('Code on the host'), findsOneWidget);
        await checkA11yGuidelines(tester);
        expect(tester.takeException(), isNull);
      });

      testWidgets('permission denied fallback (${brightness.name})', (
        tester,
      ) async {
        await showJoin(tester, brightness: brightness);
        await search(tester, 'ABCD-EFGH');
        browser.controller.addError(const LocalDiscoveryDenied());
        await tester.pumpAndSettle();
        expect(find.textContaining('needs permission'), findsOneWidget);
        expect(find.text('Scan QR code'), findsOneWidget);
        await checkA11yGuidelines(tester);
        expect(tester.takeException(), isNull);
      });

      testWidgets('discovery unavailable fallback (${brightness.name})', (
        tester,
      ) async {
        await showJoin(
          tester,
          brightness: brightness,
          using: const UnavailableLocalHostBrowser(),
        );
        await search(tester, 'ABCD-EFGH');
        await tester.pumpAndSettle();
        expect(
          find.text('This device cannot look for nearby tables.'),
          findsOneWidget,
        );
        expect(find.text('Scan QR code'), findsOneWidget);
        await checkA11yGuidelines(tester);
        expect(tester.takeException(), isNull);
      });
    }
  });

  group('nearby share', () {
    Future<void> showShare(
      WidgetTester tester, {
      required Brightness brightness,
      required Future<List<String>> Function() addresses,
    }) async {
      setPhoneSize(tester);
      await tester.pumpWidget(
        buildDekkiTestApp(
          brightness: brightness,
          disableAnimations: true,
          child: NearbySharePage(
            tableTitle: 'Friday',
            joinCode: 'K7QX-4MND',
            host: const LocalHostInfo(
              port: 8443,
              fingerprint: _fp,
              localCode: 'ABCD-EFGH',
            ),
            addresses: addresses,
            hostName: 'Ada',
          ),
        ),
      );
    }

    for (final brightness in Brightness.values) {
      testWidgets('QR, codes and host row (${brightness.name})', (
        tester,
      ) async {
        await showShare(
          tester,
          brightness: brightness,
          addresses: () async => ['192.168.1.10'],
        );
        await tester.pumpAndSettle();
        expect(find.byKey(const ValueKey('nearby-share-qr')), findsOneWidget);
        expect(find.text('ABCD-EFGH'), findsOneWidget);
        expect(find.text('K7QX-4MND'), findsOneWidget);
        await checkA11yGuidelines(tester);

        await tester.scrollUntilVisible(find.text('Ada (you)'), 200);
        await tester.pumpAndSettle();
        expect(find.text('Ada (you)'), findsOneWidget);
        await checkA11yGuidelines(tester);
        expect(tester.takeException(), isNull);
      });

      testWidgets('no-network state (${brightness.name})', (tester) async {
        await showShare(
          tester,
          brightness: brightness,
          addresses: () async => const <String>[],
        );
        await tester.pumpAndSettle();
        expect(
          find.byKey(const ValueKey('nearby-share-no-network')),
          findsOneWidget,
        );
        expect(find.text('Check again'), findsOneWidget);
        await checkA11yGuidelines(tester);
        expect(tester.takeException(), isNull);
      });

      testWidgets('address loading state (${brightness.name})', (tester) async {
        final pending = Completer<List<String>>();
        await showShare(
          tester,
          brightness: brightness,
          addresses: () => pending.future,
        );
        await tester.pump();
        expect(find.byType(CircularProgressIndicator), findsOneWidget);
        await checkA11yGuidelines(tester);

        pending.complete(['192.168.1.10']);
        await tester.pumpAndSettle();
        expect(find.byKey(const ValueKey('nearby-share-qr')), findsOneWidget);
        expect(tester.takeException(), isNull);
      });
    }
  });
}
