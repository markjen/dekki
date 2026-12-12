import 'dart:async';
import 'dart:convert';

import 'package:dekki/api/local_tls_error.dart';
import 'package:dekki/features/local/nearby_join_page.dart';
import 'package:dekki/features/local/pairing/discovery.dart';
import 'package:dekki/features/local/pairing/local_join.dart';
import 'package:dekki/features/local/pairing/local_pairing_service.dart';
import 'package:dekki/features/local/pairing/sas.dart';
import 'package:dekki/features/local/pairing/secure_credential_store.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:material_ui/material_ui.dart';

const _fp = '0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef';
const _qr = 'dekki://pair?v=1&host=192.168.1.10:8443&fp=$_fp&code=ABCD-EFGH';
const _impostor =
    'fedcba9876543210fedcba9876543210fedcba9876543210fedcba9876543210';

LocalServiceRecord _record({
  String name = 'Kitchen host',
  String host = '192.168.1.10',
  String fp = _fp,
  String code = 'ABCD-EFGH',
}) => LocalServiceRecord(
  name: name,
  host: host,
  port: 8443,
  txt: {'v': '1', 'code': code, 'fp': fp},
);

class _Browser implements LocalHostBrowser {
  // Closed in tearDown.
  // ignore: close_sinks
  final controller = StreamController<LocalServiceRecord>.broadcast();

  @override
  Stream<LocalServiceRecord> browse() => controller.stream;
}

/// A host that serves its own fingerprint and accepts `ABCD-EFGH`.
class _Host {
  final requests = <String>[];

  /// The fingerprint `/local/v1/info` serves; defaults to the pinned one.
  String? served;

  /// While set, `/local/v1/info` waits for it, then fails when
  /// [infoFails] — a host that hangs, then drops.
  Completer<void>? infoGate;
  bool infoFails = false;

  MockClient client(String fingerprint) => MockClient((request) async {
    requests.add(request.url.path);
    if (request.url.path == '/local/v1/info') {
      final gate = infoGate;
      if (gate != null) {
        await gate.future;
        if (infoFails) throw http.ClientException('host dropped');
      }
      return http.Response(
        jsonEncode({'fingerprint': served ?? fingerprint}),
        200,
      );
    }
    if (request.url.path == '/local/v1/pair') {
      final body = jsonDecode(request.body) as Map<String, Object?>;
      if (body['code'] != 'ABCD-EFGH') {
        return http.Response(
          jsonEncode({'code': 'unauthenticated', 'message': 'wrong code'}),
          401,
        );
      }
      return http.Response(
        jsonEncode({
          'subject': 'lp-0123456789abcdef0123456789abcdef',
          'credential': 'local-jwt',
          'expires_in_s': 2592000,
        }),
        200,
      );
    }
    return http.Response('not found', 404);
  });
}

void main() {
  late _Browser browser;
  late _Host host;
  late _MemoryStore memory;
  LocalJoinService? paired;

  setUp(() {
    browser = _Browser();
    final opened = browser;
    // Not awaited: an unlistened controller's close never completes.
    addTearDown(() => unawaited(opened.controller.close()));
    host = _Host();
    memory = _MemoryStore();
    paired = null;
  });

  Future<void> pump(
    WidgetTester tester, {
    LocalHostBrowser? using,
    LocalQrScan? scan,
    bool tlsRejects = false,
    Duration searchTimeout = const Duration(seconds: 15),
  }) async {
    final store = LocalCredentialStore(store: memory);
    http.Client qrClient(String fingerprint) => tlsRejects
        ? MockClient((_) async => throw const LocalTlsRejected('bad cert'))
        : host.client(fingerprint);
    await tester.pumpWidget(
      MaterialApp(
        home: NearbyJoinPage(
          browser: using ?? browser,
          pairingFor: (h) => h.pairing(
            clientFactory: ({required endpoint, required fingerprint}) =>
                host.client(fingerprint),
            credentialStore: store,
          ),
          joinFor: (h) => LocalJoinService(
            endpoint: h.endpoint,
            fingerprint: h.fingerprint,
            client: host.client(h.fingerprint),
            credentialStore: store,
          ),
          onPaired: (join) => paired = join,
          searchTimeout: searchTimeout,
          qr: scan == null
              ? null
              : NearbyQrPath(
                  scan: scan,
                  pairingFor: (payload) => pairingFromQr(
                    payload,
                    clientFactory: ({
                      required endpoint,
                      required fingerprint,
                    }) => qrClient(fingerprint),
                    credentialStore: store,
                  ),
                  joinFor: (payload) => LocalJoinService(
                    endpoint: payload.endpoint,
                    fingerprint: payload.fingerprint,
                    client: host.client(payload.fingerprint),
                    credentialStore: store,
                  ),
                ),
        ),
      ),
    );
  }

  Future<void> search(WidgetTester tester, String code) async {
    await tester.enterText(find.byKey(const ValueKey('nearby-code')), code);
    await tester.tap(find.text('Find table'));
    await tester.pump();
  }

  Future<void> announce(WidgetTester tester, LocalServiceRecord record) async {
    browser.controller.add(record);
    await tester.pump();
  }

  testWidgets('a malformed code shows an error and does not browse', (
    tester,
  ) async {
    await pump(tester);
    await search(tester, 'nope');
    expect(find.text('Enter the 8-character code'), findsOneWidget);
    expect(browser.controller.hasListener, isFalse);
  });

  testWidgets('lists only hosts advertising the typed code', (tester) async {
    await pump(tester);
    await search(tester, 'abcd efgh');
    expect(find.text('Looking for ABCD-EFGH on this network…'), findsOneWidget);

    await announce(tester, _record(name: 'Other table', code: 'WXYZ-2345'));
    expect(find.text('Other table'), findsNothing);

    await announce(tester, _record());
    expect(find.text('Kitchen host'), findsOneWidget);
    expect(find.textContaining('More than one device'), findsNothing);
  });

  testWidgets('warns when more than one host shows the code', (tester) async {
    await pump(tester);
    await search(tester, 'ABCD-EFGH');
    await announce(tester, _record());
    await announce(
      tester,
      _record(name: 'Impostor', host: '192.168.1.66', fp: _impostor),
    );
    expect(find.text('Kitchen host'), findsOneWidget);
    expect(find.text('Impostor'), findsOneWidget);
    expect(find.textContaining('More than one device'), findsOneWidget);
  });

  testWidgets('a matching pairing code pairs and hands over the join client', (
    tester,
  ) async {
    await pump(tester);
    await search(tester, 'ABCD-EFGH');
    await announce(tester, _record());
    await tester.tap(find.text('Kitchen host'));
    await tester.pumpAndSettle();

    final sas = shortAuthString(_fp);
    expect(find.text(sas), findsOneWidget);

    await tester.enterText(find.byKey(const ValueKey('nearby-sas-input')), sas);
    await tester.tap(find.text('Pair'));
    await tester.pumpAndSettle();

    expect(paired, isNotNull);
    expect(paired!.fingerprint, _fp);
    expect(await paired!.isPaired, isTrue);
    expect(host.requests, ['/local/v1/info', '/local/v1/pair']);
    // Pairing ends the search: discovery must not keep running
    // behind the join screen.
    expect(browser.controller.hasListener, isFalse);
  });

  testWidgets(
    'a different pairing code stops pairing without sending the code',
    (tester) async {
      await pump(tester);
      await search(tester, 'ABCD-EFGH');
      await announce(tester, _record());
      await tester.tap(find.text('Kitchen host'));
      await tester.pumpAndSettle();

      await tester.enterText(
        find.byKey(const ValueKey('nearby-sas-input')),
        '000-000',
      );
      await tester.tap(find.text('Pair'));
      await tester.pumpAndSettle();

      expect(
        find.text(
          'The pairing codes do not match. Pairing with this host stopped.',
        ),
        findsOneWidget,
      );
      expect(paired, isNull);
      expect(host.requests, isNot(contains('/local/v1/pair')));
      expect(memory.values, isEmpty);
    },
  );

  testWidgets('a host serving another key is refused before the SAS', (
    tester,
  ) async {
    // The advertisement names _fp, but the host behind it serves another.
    host.served = _impostor;
    await pump(tester);
    await search(tester, 'ABCD-EFGH');
    await announce(tester, _record());
    await tester.tap(find.text('Kitchen host'));
    await tester.pumpAndSettle();

    expect(
      find.text('This host could not prove who it is. Pairing stopped.'),
      findsOneWidget,
    );
    expect(find.byKey(const ValueKey('nearby-sas')), findsNothing);
    expect(host.requests, ['/local/v1/info']);
  });

  testWidgets('cancelling while the pairing code loads returns to the '
      'list and a late failure cannot yank it', (tester) async {
    // The host hangs on /local/v1/info: the confirm step is a bare
    // spinner with no timeout behind it, so it must offer a way
    // back to the list instead of trapping the player there.
    host.infoGate = Completer<void>();
    host.infoFails = true;
    await pump(tester);
    await search(tester, 'ABCD-EFGH');
    await announce(tester, _record());
    await tester.tap(find.text('Kitchen host'));
    await tester.pump();
    expect(find.byKey(const ValueKey('nearby-sas')), findsNothing);

    await tester.tap(find.text('Cancel'));
    await tester.pump();
    expect(find.text('Pairing cancelled.'), findsOneWidget);
    expect(find.text('Kitchen host'), findsOneWidget);
    // Cancelling the pairing attempt is not leaving the search:
    // browsing continues behind the list.
    expect(browser.controller.hasListener, isTrue);

    // The abandoned attempt now fails late: it must not replace
    // the cancellation or yank the player off the list.
    host.infoGate!.complete();
    host.infoGate = null;
    host.infoFails = false;
    await tester.pump();
    await tester.pump();
    expect(find.text('Pairing cancelled.'), findsOneWidget);
    expect(find.textContaining('Could not reach the host'), findsNothing);
    expect(find.text('Kitchen host'), findsOneWidget);

    // Choosing the host again starts a fresh attempt that loads.
    await tester.tap(find.text('Kitchen host'));
    await tester.pumpAndSettle();
    expect(find.text(shortAuthString(_fp)), findsOneWidget);
  });

  testWidgets('a permission denial explains it and offers the QR path', (
    tester,
  ) async {
    await pump(tester, scan: (_) async => _qr);
    await search(tester, 'ABCD-EFGH');
    browser.controller.addError(const LocalDiscoveryDenied());
    await tester.pump();
    expect(find.textContaining('needs permission'), findsOneWidget);
    expect(find.textContaining('scanning the QR code'), findsOneWidget);
  });

  testWidgets('a device without discovery offers the QR path', (tester) async {
    await pump(
      tester,
      using: const UnavailableLocalHostBrowser(),
      scan: (_) async => _qr,
    );
    await search(tester, 'ABCD-EFGH');
    await tester.pump();
    expect(
      find.text('This device cannot look for nearby tables.'),
      findsOneWidget,
    );
    expect(find.textContaining('scanning the QR code'), findsOneWidget);
  });

  testWidgets('no host found shows the client-isolation fallback', (
    tester,
  ) async {
    await pump(
      tester,
      scan: (_) async => _qr,
      searchTimeout: const Duration(seconds: 5),
    );
    await search(tester, 'ABCD-EFGH');
    expect(find.byKey(const ValueKey('nearby-no-host')), findsNothing);

    await tester.pump(const Duration(seconds: 5));
    expect(find.byKey(const ValueKey('nearby-no-host')), findsOneWidget);
    expect(find.textContaining('client isolation'), findsOneWidget);
    expect(find.textContaining('same Wi-Fi'), findsOneWidget);
    expect(find.byType(CircularProgressIndicator), findsNothing);
    // The QR path and a retry are both offered from the fallback.
    expect(find.byKey(const ValueKey('nearby-scan')), findsOneWidget);
    expect(find.byKey(const ValueKey('nearby-retry')), findsOneWidget);
  });

  testWidgets('a host appearing after the fallback still lists', (
    tester,
  ) async {
    await pump(tester, searchTimeout: const Duration(seconds: 5));
    await search(tester, 'ABCD-EFGH');
    await tester.pump(const Duration(seconds: 5));
    expect(find.byKey(const ValueKey('nearby-no-host')), findsOneWidget);
    // No scanner on this device: the fallback must not promise one.
    expect(find.byKey(const ValueKey('nearby-scan')), findsNothing);

    await announce(tester, _record(name: 'Other table', code: 'WXYZ-2345'));
    expect(find.byKey(const ValueKey('nearby-no-host')), findsOneWidget);

    await announce(tester, _record());
    // A second pump: the broadcast record lands after the first frame.
    await tester.pump();
    expect(find.text('Kitchen host'), findsOneWidget);
    expect(find.byKey(const ValueKey('nearby-no-host')), findsNothing);
  });

  testWidgets('try again restarts the search', (tester) async {
    await pump(tester, searchTimeout: const Duration(seconds: 5));
    await search(tester, 'ABCD-EFGH');
    await tester.pump(const Duration(seconds: 5));
    expect(find.byKey(const ValueKey('nearby-no-host')), findsOneWidget);

    await tester.tap(find.byKey(const ValueKey('nearby-retry')));
    await tester.pump();
    expect(find.byKey(const ValueKey('nearby-no-host')), findsNothing);
    expect(find.byType(CircularProgressIndicator), findsOneWidget);

    await announce(tester, _record());
    expect(find.text('Kitchen host'), findsOneWidget);
  });

  testWidgets('back from a permission denial stops browsing and retry can find '
      'the host', (tester) async {
    await pump(tester);
    await search(tester, 'ABCD-EFGH');
    browser.controller.addError(const LocalDiscoveryDenied());
    await tester.pump();
    expect(find.textContaining('needs permission'), findsOneWidget);

    // The fallback says to allow permission in Settings, then try
    // again: Back returns to the code step with the code kept, and
    // the stopped browse must not yank the player back to the
    // fallback when a late error from it arrives.
    await tester.tap(find.text('Back'));
    await tester.pump();
    expect(find.byKey(const ValueKey('nearby-code')), findsOneWidget);
    expect(browser.controller.hasListener, isFalse);
    browser.controller.addError(const LocalDiscoveryDenied());
    await tester.pump();
    expect(find.byKey(const ValueKey('nearby-code')), findsOneWidget);
    expect(find.textContaining('needs permission'), findsNothing);

    // Trying again browses afresh and can now find the host.
    await tester.tap(find.text('Find table'));
    await tester.pump();
    await announce(tester, _record());
    expect(find.text('Kitchen host'), findsOneWidget);
  });

  testWidgets('permission denial without a scanner promises no QR', (
    tester,
  ) async {
    await pump(tester);
    await search(tester, 'ABCD-EFGH');
    browser.controller.addError(const LocalDiscoveryDenied());
    await tester.pump();
    expect(find.textContaining('needs permission'), findsOneWidget);
    expect(find.textContaining('scanning the QR code'), findsNothing);
  });

  group('QR path', () {
    Future<void> scanWith(
      WidgetTester tester,
      LocalQrScan scan, {
      bool tlsRejects = false,
    }) async {
      await pump(tester, scan: scan, tlsRejects: tlsRejects);
      await tester.tap(find.byKey(const ValueKey('nearby-scan')));
      await tester.pumpAndSettle();
    }

    testWidgets('no scanner means no scan button', (tester) async {
      await pump(tester);
      expect(find.byKey(const ValueKey('nearby-scan')), findsNothing);
    });

    testWidgets('a scanned host pairs without the SAS and hands over join', (
      tester,
    ) async {
      await scanWith(tester, (_) async => _qr);
      expect(host.requests, ['/local/v1/pair']);
      expect(find.byKey(const ValueKey('nearby-sas')), findsNothing);
      expect(paired?.fingerprint, _fp);
      expect(paired?.endpoint, Uri.parse('https://192.168.1.10:8443'));
      expect(await paired!.isPaired, isTrue);
    });

    testWidgets('a host that cannot prove the pinned key is refused', (
      tester,
    ) async {
      await scanWith(tester, (_) async => _qr, tlsRejects: true);
      expect(paired, isNull);
      expect(find.textContaining('could not prove'), findsOneWidget);
      expect(memory.values, isEmpty);
    });

    testWidgets('a code the host refuses explains it', (tester) async {
      await scanWith(
        tester,
        (_) async => _qr.replaceFirst('ABCD-EFGH', 'WXYZ-WXYZ'),
      );
      expect(paired, isNull);
      expect(find.textContaining('did not accept'), findsOneWidget);
    });

    testWidgets('a QR that is not a Dekki code is refused', (tester) async {
      await scanWith(tester, (_) async => 'https://example.com');
      expect(host.requests, isEmpty);
      expect(find.textContaining('not a Dekki table code'), findsOneWidget);
    });

    testWidgets('camera denial falls back to the typed code', (tester) async {
      await scanWith(tester, (_) async => throw const LocalQrCameraDenied());
      expect(find.textContaining('camera access'), findsOneWidget);
      expect(find.byKey(const ValueKey('nearby-code')), findsOneWidget);
    });

    testWidgets('a scanner failure falls back to the typed code', (
      tester,
    ) async {
      await scanWith(tester, (_) async => throw StateError('no camera'));
      expect(find.textContaining('cannot scan codes'), findsOneWidget);
    });

    testWidgets('closing the scanner changes nothing', (tester) async {
      await scanWith(tester, (_) async => null);
      expect(host.requests, isEmpty);
      expect(find.byKey(const ValueKey('nearby-message')), findsNothing);
      expect(paired, isNull);
    });

    testWidgets('discovery denial offers the scan button', (tester) async {
      await pump(tester, scan: (_) async => _qr);
      await search(tester, 'ABCD-EFGH');
      browser.controller.addError(const LocalDiscoveryDenied());
      await tester.pump();
      await tester.tap(find.byKey(const ValueKey('nearby-scan')));
      await tester.pumpAndSettle();
      expect(paired?.fingerprint, _fp);
    });

    testWidgets('a failed QR scan from the no-host fallback stops browsing', (
      tester,
    ) async {
      await pump(
        tester,
        scan: (_) async => throw const LocalQrCameraDenied(),
        searchTimeout: const Duration(seconds: 5),
      );
      await search(tester, 'ABCD-EFGH');
      await tester.pump(const Duration(seconds: 5));
      expect(find.byKey(const ValueKey('nearby-no-host')), findsOneWidget);
      expect(browser.controller.hasListener, isTrue);

      // The camera refusal lands back on the code step: browsing
      // must stop there, as Back and Change code already stop it,
      // instead of platform discovery running on unseen.
      await tester.tap(find.byKey(const ValueKey('nearby-scan')));
      await tester.pumpAndSettle();
      expect(find.textContaining('camera access'), findsOneWidget);
      expect(find.byKey(const ValueKey('nearby-code')), findsOneWidget);
      expect(browser.controller.hasListener, isFalse);

      // A late error from the abandoned browse cannot yank the
      // player off the code step, and searching again browses
      // afresh and can find the host.
      browser.controller.addError(const LocalDiscoveryDenied());
      await tester.pump();
      expect(find.byKey(const ValueKey('nearby-code')), findsOneWidget);
      await tester.tap(find.text('Find table'));
      await tester.pump();
      await announce(tester, _record());
      expect(find.text('Kitchen host'), findsOneWidget);
    });

    testWidgets('pairing by QR from the no-host fallback stops browsing', (
      tester,
    ) async {
      await pump(
        tester,
        scan: (_) async => _qr,
        searchTimeout: const Duration(seconds: 5),
      );
      await search(tester, 'ABCD-EFGH');
      await tester.pump(const Duration(seconds: 5));
      expect(find.byKey(const ValueKey('nearby-no-host')), findsOneWidget);
      expect(browser.controller.hasListener, isTrue);

      await tester.tap(find.byKey(const ValueKey('nearby-scan')));
      await tester.pumpAndSettle();
      expect(paired?.fingerprint, _fp);
      // Discovery has done its job once paired; it must not keep
      // running behind the join screen.
      expect(browser.controller.hasListener, isFalse);
    });

    testWidgets('closing the scanner from the fallback keeps browsing', (
      tester,
    ) async {
      await pump(
        tester,
        scan: (_) async => null,
        searchTimeout: const Duration(seconds: 5),
      );
      await search(tester, 'ABCD-EFGH');
      await tester.pump(const Duration(seconds: 5));
      expect(find.byKey(const ValueKey('nearby-no-host')), findsOneWidget);

      await tester.tap(find.byKey(const ValueKey('nearby-scan')));
      await tester.pumpAndSettle();
      // Still on the fallback, still browsing: a late host lists.
      expect(find.byKey(const ValueKey('nearby-no-host')), findsOneWidget);
      expect(browser.controller.hasListener, isTrue);
      await announce(tester, _record());
      await tester.pump();
      expect(find.text('Kitchen host'), findsOneWidget);
    });
  });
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
