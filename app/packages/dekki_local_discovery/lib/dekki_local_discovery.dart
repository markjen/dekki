/// Browses the local network for DNS-SD services with the platform's
/// own service discovery (#562): `NsdManager` on Android (holding a
/// multicast lock while browsing), `NWBrowser` on iOS.
///
/// Each resolved instance arrives as a [DiscoveredService]: the
/// instance name, a resolved address and port, and the TXT records.
/// A refused local-network permission ends the stream with
/// [LocalNetworkPermissionDenied]; any other platform failure ends it
/// with [LocalDiscoveryFailed].
library;

import 'package:flutter/services.dart';

/// The event channel the platform side serves.
const discoveryChannelName = 'dekki_local_discovery/browse';

/// The platform error code for a refused local-network permission.
const permissionDeniedCode = 'PERMISSION_DENIED';

/// One resolved service instance.
final class DiscoveredService {
  /// Creates a service.
  const DiscoveredService({
    required this.name,
    required this.host,
    required this.port,
    required this.txt,
  });

  /// Decodes a platform event, or returns `null` when it is malformed.
  static DiscoveredService? fromEvent(Object? event) {
    if (event is! Map) return null;
    final name = event['name'];
    final host = event['host'];
    final port = event['port'];
    final txt = event['txt'];
    if (name is! String || host is! String || port is! int) return null;
    final records = <String, String>{};
    if (txt is Map) {
      for (final MapEntry(:key, :value) in txt.entries) {
        if (key is String && value is String) records[key] = value;
      }
    }
    return DiscoveredService(name: name, host: host, port: port, txt: records);
  }

  /// The DNS-SD instance name.
  final String name;

  /// A resolved address (IPv4 or IPv6 literal).
  final String host;

  /// The resolved port.
  final int port;

  /// The TXT records, key to value. Values that are not valid UTF-8
  /// are dropped by the platform side.
  final Map<String, String> txt;
}

/// The platform refused local-network access.
final class LocalNetworkPermissionDenied implements Exception {
  /// Creates the error.
  const LocalNetworkPermissionDenied([this.message]);

  /// The platform's explanation, when it gave one.
  final String? message;

  @override
  String toString() => 'LocalNetworkPermissionDenied($message)';
}

/// Browsing failed for a reason other than permission.
final class LocalDiscoveryFailed implements Exception {
  /// Creates the error.
  const LocalDiscoveryFailed(this.code, [this.message]);

  /// The platform error code.
  final String code;

  /// The platform's explanation, when it gave one.
  final String? message;

  @override
  String toString() => 'LocalDiscoveryFailed($code, $message)';
}

/// Browses for [serviceType] (for example `_dekki._tcp`) until the
/// subscription is cancelled, which stops the platform browser.
Stream<DiscoveredService> browseServices(
  String serviceType, {
  EventChannel channel = const EventChannel(discoveryChannelName),
}) => decodeServiceEvents(
  channel.receiveBroadcastStream(<String, Object?>{'serviceType': serviceType}),
);

/// Decodes raw platform events: drops malformed ones and maps platform
/// errors to [LocalNetworkPermissionDenied] or [LocalDiscoveryFailed].
Stream<DiscoveredService> decodeServiceEvents(Stream<Object?> events) => events
    .handleError((Object error, StackTrace stack) {
      if (error is PlatformException) {
        if (error.code == permissionDeniedCode) {
          Error.throwWithStackTrace(
            LocalNetworkPermissionDenied(error.message),
            stack,
          );
        }
        Error.throwWithStackTrace(
          LocalDiscoveryFailed(error.code, error.message),
          stack,
        );
      }
      Error.throwWithStackTrace(error, stack);
    })
    .map(DiscoveredService.fromEvent)
    .where((service) => service != null)
    .cast<DiscoveredService>();
