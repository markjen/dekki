/// Embedded Dekki local host: the Rust host core over `dart:ffi`.
library;

export 'src/bindings.dart' show DekkiHostBindings;
export 'src/host.dart' show DekkiHost, HostSession;
export 'src/status.dart' show DekkiHostException, HostStatus, HostStatusEvent;
