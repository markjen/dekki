# dekki_host

Embeds the Dekki local host in the Flutter app, so a phone can host a
local table. The Rust host (`crates/host`) is exposed over a narrow C
ABI (`crates/ffi`) and driven from Dart with `dart:ffi`; there is no
host UI in this package — the app decides when to start and stop a
host and what to show.

## Usage

```dart
import 'package:dekki_host/dekki_host.dart';

final session = await DekkiHost().start(dataDir: dataDir);
print('hosting on port ${session.port}');
print('fingerprint: ${session.fingerprint}');
print('local code: ${session.localCode}'); // show guests to join
// ...
await session.stop();
```

`DekkiHost.start` binds the HTTPS listener before it returns, so
`session.port` is the real port. The host key and local code persist
in `dataDir`, so restarting with the same directory keeps the host
fingerprint. `HostSession.status` is a single-subscription stream of
`started` / `stopped` / `error` events.

The C ABI is `dekki_host_start` / `stop` / `port` / `fingerprint` /
`local_code` (see `crates/ffi/include/dekki_ffi.h`); the Dart
bindings load `libdekki_ffi.so` on Android and the process image on
iOS (`DynamicLibrary.process()`). On web every call throws
`UnsupportedError`, so the app still builds for web.

## Permissions

Android (merged from the plugin manifest, no app change needed):

- `INTERNET`, `ACCESS_NETWORK_STATE` — serve HTTPS on the LAN.
- `FOREGROUND_SERVICE`, `FOREGROUND_SERVICE_DATA_SYNC` — the
  foreground service below.

iOS (in the app's `Info.plist`, #104):

- `NSLocalNetworkUsageDescription` — the prompt shown when the host
  first uses the local network.
- `NSBonjourServices` with `_dekki._tcp.` — mDNS advertisement.

mDNS uses raw UDP, so no nearby-devices permission is needed on
either platform.

## Foreground service and background behaviour

Android: starting a host also starts `DekkiHostService`, a foreground
service (`dataSync` type) with a low-importance notification ("Dekki
host running"). It keeps the host alive while the app is in the
foreground and for a while after it leaves it; stopping the session
stops the service. If starting the service fails, the host is torn
down rather than left half-started.

iOS: there is no foreground service. The host serves while the app is
in the foreground and iOS suspends it when the app backgrounds — a
hosted table pauses when the host's phone backgrounds, and resumes
when it returns (same `HostCrash` / `HostRecover` rule as the daemon;
see `docs/architecture.md`).

## Building the native libraries

The `.so` / `.xcframework` are build artifacts, never committed:

- Android: `scripts/build-android-ffi.sh` — needs the Android NDK
  (`ANDROID_NDK_HOME`) and `cargo-ndk`; copies the arm64-v8a and
  x86_64 `.so` files into `android/src/main/jniLibs/`.
- iOS: `scripts/build-ios-ffi.sh` — macOS only; builds the device and
  simulator slices and assembles `ios/dekki_host/DekkiFfi.xcframework`.
  The plugin's `Package.swift` vendors it as a binary target only when
  the file exists, so the plain iOS build stays green without a Rust
  toolchain (after building the framework for the first time locally,
  clean the build folder so Xcode re-resolves the package).

CI (`mobile-native`) builds both, runs the plugin tests against the
host `cdylib`, and runs the on-device integration test
(`app/integration_test/embedded_host_test.dart`) on an emulator and a
simulator.

## Size impact

Measured in CI by the `mobile-native` workflow (debug APK with the
plugin vs the same APK from the base revision; iOS `Runner.app` and
the xcframework). Numbers from the mobile-native run on this PR's
head `afa2e50` (run 46795634018):

| Artifact | Size |
| --- | ---: |
| `libdekki_ffi.so` (arm64-v8a) | 13 MB |
| `libdekki_ffi.so` (x86_64) | 14 MB |
| APK size delta (debug, with plugin vs without) | 25.7 MB (25,739,662 bytes) |
| `DekkiFfi.xcframework` | 33 MB |
| `libdekki_ffi.dylib` (device arm64) | 11 MB |
| `libdekki_ffi.dylib` (simulator universal) | 22 MB |
| `Runner.app` (with plugin) | 29.8 MB |

The APK size delta comes from a later mobile-native run, 47681347726
on head `3006d0e`. The workflow builds the same revision's debug APK a
second time without the `dekki_host` dependency (nothing under `lib/`
imports the plugin) and prints both sizes and the delta to the job
log: 198,856,961 bytes with the plugin and 173,117,299 without. The
build without the plugin starts from `flutter clean`. Without the
clean, the second build reused the first one's merged native
libraries and measured a 206-byte delta. Both APKs' `lib/` listings
are logged, and the job fails if `libdekki_ffi.so` is missing from the
first APK or still present in the second. The packaged libraries are
11,991,256 bytes (arm64-v8a) and 13,739,288 bytes (x86_64), so the
delta is almost entirely the two ABIs' copies of the library. A
release app bundle split per ABI ships one copy. The base revision
would be no comparison, since it has carried the plugin since #283.
The `Runner.app` figure is the size Flutter reported when building it
in run 46795634018.

## Tests

- Unit: `flutter test` in this package, with `DEKKI_FFI_LIB` pointing
  at a built Linux `libdekki_ffi.so` (`cargo build --release -p
  dekki-ffi`).
- Integration: `app/integration_test/embedded_host_test.dart` starts
  a host through this plugin and plays the lobby script against it
  (a second client pairs but is refused as a non-member until
  JoinSession over HTTP lands — #60/#175).
