import 'dart:async';

import 'package:dekki/features/local/nearby_join_page.dart';
import 'package:dekki/features/local/pairing/discovery.dart';
import 'package:dekki/features/local/platform/platform_local_host_browser.dart';
import 'package:dekki_local_discovery/dekki_local_discovery.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';

/// The platform browser adapter and the plugin's event decoding. The
/// native browsers themselves run only on devices.
void main() {
  const fp = '0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef';

  group('decodeServiceEvents', () {
    test('decodes resolved services and drops malformed events', () async {
      final services = await decodeServiceEvents(
        Stream<Object?>.fromIterable([
          {
            'name': 'Kitchen host',
            'host': '192.168.1.10',
            'port': 8443,
            'txt': {'v': '1', 'code': 'ABCD-EFGH', 'fp': fp, 'n': 3},
          },
          {'name': 'no port', 'host': '192.168.1.11'},
          'not a map',
          {'name': 'no txt', 'host': '192.168.1.12', 'port': 9000},
        ]),
      ).toList();
      expect(services.map((s) => s.name), ['Kitchen host', 'no txt']);
      expect(services.first.txt, {'v': '1', 'code': 'ABCD-EFGH', 'fp': fp});
      expect(services.last.txt, isEmpty);
    });

    test('maps a permission refusal and other platform errors', () async {
      await expectLater(
        decodeServiceEvents(
          Stream<Object?>.error(
            PlatformException(code: permissionDeniedCode, message: 'denied'),
          ),
        ),
        emitsError(isA<LocalNetworkPermissionDenied>()),
      );
      await expectLater(
        decodeServiceEvents(
          Stream<Object?>.error(PlatformException(code: 'DISCOVERY_FAILED')),
        ),
        emitsError(
          isA<LocalDiscoveryFailed>().having(
            (e) => e.code,
            'code',
            'DISCOVERY_FAILED',
          ),
        ),
      );
    });
  });

  group('PlatformLocalHostBrowser', () {
    test('browses the Dekki service type and maps records', () async {
      String? browsed;
      final browser = PlatformLocalHostBrowser(
        services: (type) {
          browsed = type;
          return Stream.value(
            const DiscoveredService(
              name: 'Kitchen host',
              host: '192.168.1.10',
              port: 8443,
              txt: {'v': '1', 'code': 'ABCD-EFGH', 'fp': fp},
            ),
          );
        },
      );
      final records = await browser.browse().toList();
      expect(browsed, localServiceType);
      expect(records.single.host, '192.168.1.10');
      expect(hostsForCode(records, 'ABCD-EFGH'), hasLength(1));
    });

    test('a permission refusal reaches the screen as LocalDiscoveryDenied', () {
      final browser = PlatformLocalHostBrowser(
        services: (_) => Stream.error(const LocalNetworkPermissionDenied()),
      );
      expect(browser.browse(), emitsError(isA<LocalDiscoveryDenied>()));
    });

    test('other failures stay errors for the QR fallback', () {
      final browser = PlatformLocalHostBrowser(
        services: (_) => Stream.error(const LocalDiscoveryFailed('X')),
      );
      expect(browser.browse(), emitsError(isA<LocalDiscoveryFailed>()));
    });
  });

  test('the plugin listens with the service type', () async {
    TestWidgetsFlutterBinding.ensureInitialized();
    Object? arguments;
    TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger
        .setMockStreamHandler(
          const EventChannel(discoveryChannelName),
          MockStreamHandler.inline(
            onListen: (args, sink) {
              arguments = args;
              sink.success({
                'name': 'Kitchen host',
                'host': '192.168.1.10',
                'port': 8443,
                'txt': {'v': '1'},
              });
              sink.endOfStream();
            },
          ),
        );
    final services = await browseServices('_dekki._tcp').toList();
    expect(arguments, {'serviceType': '_dekki._tcp'});
    expect(services.single.port, 8443);
  });
}
