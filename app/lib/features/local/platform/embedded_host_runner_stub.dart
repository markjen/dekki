/// The embedded host runner where there is no embedded host (web).
library;

import '../nearby_host.dart';

/// A runner that reports the host as unavailable.
final class EmbeddedHostRunner implements LocalHostRunner {
  /// Creates the runner.
  EmbeddedHostRunner();

  @override
  Future<LocalHostInfo> ensureStarted() =>
      Future.error(UnsupportedError('no embedded host on this platform'));
}

/// No LAN addresses without `dart:io`.
Future<List<String>> localNetworkAddresses() async => const [];
