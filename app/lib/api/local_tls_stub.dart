/// Pinned-TLS client for local hosts (#103), web stub.
///
/// Web has no `dart:io`, and local play is native-only (see
/// `docs/architecture.md`), so every call refuses: a local host cannot
/// be pinned from a browser tab.
library;

import 'package:http/http.dart' as http;

/// Pinned TLS for local hosts: unavailable on web.
final class LocalTls {
  const LocalTls._();

  /// Always throws: local hosts cannot be pinned on web.
  static http.Client pinnedClient({required String fingerprint}) {
    throw UnsupportedError(
      'Local pairing needs dart:io and is unavailable on web.',
    );
  }
}
