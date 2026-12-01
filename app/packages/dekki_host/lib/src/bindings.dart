/// Platform bindings for the embedded host: `dart:ffi` where available,
/// a stub that throws [UnsupportedError] on web.
library;

export 'bindings_stub.dart' if (dart.library.ffi) 'bindings_io.dart';
