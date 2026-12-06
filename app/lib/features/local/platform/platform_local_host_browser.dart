/// The platform [LocalHostBrowser] (#562): `NsdManager` on Android and
/// `NWBrowser` on iOS, through the `dekki_local_discovery` plugin.
///
/// Platform errors map to what the nearby join screen understands: a
/// refused local-network permission becomes [LocalDiscoveryDenied] (the
/// screen explains the permission), anything else stays an error (the
/// screen falls back to the QR path).
library;

import 'package:dekki_local_discovery/dekki_local_discovery.dart';
import 'package:flutter/foundation.dart';

import '../nearby_join_page.dart';
import '../pairing/discovery.dart';

/// Browses `_dekki._tcp` with the platform's service discovery.
final class PlatformLocalHostBrowser implements LocalHostBrowser {
  /// Creates the browser. [services] defaults to the plugin; tests
  /// pass a fake stream.
  const PlatformLocalHostBrowser({
    Stream<DiscoveredService> Function(String serviceType)? services,
  }) : _services = services ?? browseServices;

  final Stream<DiscoveredService> Function(String serviceType) _services;

  @override
  Stream<LocalServiceRecord> browse() =>
      _services(localServiceType)
          .handleError((Object error, StackTrace stack) {
            if (error is LocalNetworkPermissionDenied) {
              Error.throwWithStackTrace(const LocalDiscoveryDenied(), stack);
            }
            Error.throwWithStackTrace(error, stack);
          })
          .map(
            (service) => LocalServiceRecord(
              name: service.name,
              host: service.host,
              port: service.port,
              txt: service.txt,
            ),
          );
}

/// The browser for this device: the platform browser on Android and
/// iOS, and [UnavailableLocalHostBrowser] elsewhere (web, desktop),
/// where local play is not offered.
LocalHostBrowser defaultLocalHostBrowser() =>
    !kIsWeb &&
        (defaultTargetPlatform == TargetPlatform.android ||
            defaultTargetPlatform == TargetPlatform.iOS)
    ? const PlatformLocalHostBrowser()
    : const UnavailableLocalHostBrowser();
