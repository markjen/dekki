/// Web stub for the embedded host: `dart:ffi` is unavailable on web,
/// so every call throws [UnsupportedError]. The app never starts a
/// host on web; this file exists only so the app still compiles for
/// web with the plugin as a dependency.
library;

import 'status.dart';

/// Thin Dart wrapper over the `dekki_host_*` C ABI. Every method
/// throws [UnsupportedError] on web.
final class DekkiHostBindings {
  factory DekkiHostBindings.open() {
    throw UnsupportedError('The embedded host is not supported on web.');
  }

  factory DekkiHostBindings.openFromPath(String path) {
    throw UnsupportedError('The embedded host is not supported on web.');
  }

  /// Start the host over [dataDir] and bind its HTTPS listener on
  /// [address]. Always throws on web.
  int start({
    required String dataDir,
    required void Function(HostStatusEvent event) onStatus,
    String? address,
  }) {
    throw UnsupportedError('The embedded host is not supported on web.');
  }

  /// Stop the host for [handle]. Always throws on web.
  void stop(int handle) {
    throw UnsupportedError('The embedded host is not supported on web.');
  }

  /// The port the host for [handle] is bound to. Always throws on web.
  int port(int handle) {
    throw UnsupportedError('The embedded host is not supported on web.');
  }

  /// The host fingerprint for [handle]. Always throws on web.
  String fingerprint(int handle) {
    throw UnsupportedError('The embedded host is not supported on web.');
  }

  /// The local pairing code for [handle]. Always throws on web.
  String localCode(int handle) {
    throw UnsupportedError('The embedded host is not supported on web.');
  }
}
