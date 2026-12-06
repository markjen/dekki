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
    : _newHost = host ?? DekkiHost.new;

  final DekkiHost Function() _newHost;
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
/// first (Wi-Fi style private ranges before others). Empty when the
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
  int rank(String address) => address.startsWith('192.168.')
      ? 0
      : address.startsWith('10.')
      ? 1
      : address.startsWith('172.')
      ? 2
      : 3;
  addresses.sort((a, b) => rank(a).compareTo(rank(b)));
  return addresses;
}
