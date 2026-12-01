/// Pinned-TLS client for local hosts (#103).
///
/// The `dart:io` implementation lives in `local_tls_io.dart`; web
/// builds get the stub in `local_tls_stub.dart`, which refuses every
/// call — local play is native-only (see `docs/architecture.md`).
library;

export 'local_tls_error.dart';
export 'local_tls_io.dart' if (dart.library.js_interop) 'local_tls_stub.dart';
