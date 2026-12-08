/// The embedded host runner: the FFI host on Android and iOS, and a
/// stub elsewhere (web), where Nearby tables are not offered.
library;

export 'embedded_host_runner_stub.dart'
    if (dart.library.io) 'embedded_host_runner_io.dart';
