/// The production [LocalHostRunner] on Android and iOS: the embedded Rust host over FFI
/// (`dekki_host`), with its data in the app support directory so
/// tables survive an app restart (#111).
library;

import 'dart:async';
import 'dart:io';

import 'package:dekki_host/dekki_host.dart';
import 'package:path_provider/path_provider.dart';

import '../nearby_host.dart';

/// Starts the embedded host once per app run and keeps it running.
final class EmbeddedHostRunner implements LocalHostRunner {
  /// Creates the runner.
  ///
  /// The FFI library loads on the first [ensureStarted], not here, so
  /// building the app never touches native code until a Nearby table
  /// is created.
  EmbeddedHostRunner({DekkiHost Function()? host})
    : _newHost = host ?? DekkiHost.new,
      _platformHost = host == null;

  final DekkiHost Function() _newHost;

  /// Whether [_newHost] is the platform FFI host, which exists only
  /// on Android and iOS. An injected host is a test seam and runs
  /// anywhere.
  final bool _platformHost;
  Future<LocalHostInfo>? _started;

  @override
  Future<LocalHostInfo> ensureStarted() {
    final started = _started ??= _start();
    // A failed start may be retried: forget it so the next call tries
    // again instead of replaying the failure.
    unawaited(
      started.then<void>(
        (_) {},
        onError: (Object _) {
          if (identical(_started, started)) _started = null;
        },
      ),
    );
    return started;
  }

  Future<LocalHostInfo> _start() async {
    // The FFI host ships only on Android and iOS; elsewhere (desktop,
    // and widget tests, where the target platform defaults to Android
    // on a desktop host) report unavailable at once, like the web
    // stub, instead of hanging on platform channels that never answer
    // (#576: offline Home auto-starts the host, so a hang there left
    // its loading state up forever).
    if (_platformHost && !Platform.isAndroid && !Platform.isIOS) {
      throw UnsupportedError('no embedded host on this platform');
    }
    final support = await getApplicationSupportDirectory();
    final dir = Directory('${support.path}/local-host');
    await dir.create(recursive: true);
    final session = await _newHost().start(dataDir: dir.path);
    return LocalHostInfo(
      port: session.port,
      fingerprint: session.fingerprint,
      localCode: session.localCode,
    );
  }
}

/// This device's IPv4 addresses on the local network, most likely
/// first (private ranges before others). Empty when the
/// device has no LAN address, e.g. Wi-Fi is off.
Future<List<String>> localNetworkAddresses() async {
  final interfaces = await NetworkInterface.list(
    type: InternetAddressType.IPv4,
  );
  final addresses = [
    for (final interface in interfaces)
      for (final address in interface.addresses)
        if (!address.isLoopback && !address.isLinkLocal) address.address,
  ];
  int rank(String address) {
    if (address.startsWith('192.168.')) return 0;
    if (address.startsWith('10.')) return 1;
    // Only 172.16.0.0/12 is private; 172.0-15.x are public addresses.
    final octets = address.split('.');
    final second = octets.length > 1 ? int.tryParse(octets[1]) : null;
    if (octets.first == '172' &&
        second != null &&
        second >= 16 &&
        second <= 31) {
      return 2;
    }
    return 3;
  }

  addresses.sort((a, b) => rank(a).compareTo(rank(b)));
  return addresses;
}
