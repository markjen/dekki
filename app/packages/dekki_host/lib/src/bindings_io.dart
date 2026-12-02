/// `dart:ffi` bindings for the embedded host (`crates/ffi`).
///
/// The native library is resolved per platform:
/// - Android: `libdekki_ffi.so` from the plugin's `jniLibs` (built by
///   `scripts/build-android-ffi.sh`).
/// - iOS: the linked `DekkiFfi` framework (built by
///   `scripts/build-ios-ffi.sh`); the symbols are in the process image.
/// - Anything else (Linux/macOS host tests): the path in
///   `DEKKI_FFI_LIB`, set by the caller (CI builds the Linux `cdylib`
///   first).
library;

import 'dart:ffi' as ffi;
import 'dart:io' show Platform;

import 'package:ffi/ffi.dart';

import 'status.dart';

/// The native status callback: `void (*)(int64_t, int32_t, const char *)`.
typedef _StatusCallbackNative = ffi.Void Function(
  ffi.Int64 handle,
  ffi.Int32 status,
  ffi.Pointer<Utf8> message,
);

typedef _StartNative = ffi.Int64 Function(
  ffi.Pointer<Utf8> dataDir,
  ffi.Pointer<Utf8> addr,
  ffi.Pointer<ffi.NativeFunction<_StatusCallbackNative>> callback,
  ffi.Pointer<Utf8> errBuf,
  ffi.Size errLen,
);

typedef _StartDart = int Function(
  ffi.Pointer<Utf8> dataDir,
  ffi.Pointer<Utf8> addr,
  ffi.Pointer<ffi.NativeFunction<_StatusCallbackNative>> callback,
  ffi.Pointer<Utf8> errBuf,
  int errLen,
);

typedef _HandleFnNative = ffi.Int32 Function(ffi.Int64 handle);

typedef _HandleFnDart = int Function(int handle);

typedef _StringOutNative = ffi.Int32 Function(
  ffi.Int64 handle,
  ffi.Pointer<Utf8> buf,
  ffi.Size len,
);

typedef _StringOutDart = int Function(
  int handle,
  ffi.Pointer<Utf8> buf,
  int len,
);

/// Thin Dart wrapper over the `dekki_host_*` C ABI. Every method
/// throws [DekkiHostException] on a native failure.
final class DekkiHostBindings {
  DekkiHostBindings._(ffi.DynamicLibrary library)
    : _start = library.lookupFunction<_StartNative, _StartDart>(
        'dekki_host_start',
      ),
      _stop = library.lookupFunction<_HandleFnNative, _HandleFnDart>(
        'dekki_host_stop',
      ),
      _port = library.lookupFunction<_HandleFnNative, _HandleFnDart>(
        'dekki_host_port',
      ),
      _fingerprint = library.lookupFunction<_StringOutNative, _StringOutDart>(
        'dekki_host_fingerprint',
      ),
      _localCode = library.lookupFunction<_StringOutNative, _StringOutDart>(
        'dekki_host_local_code',
      );

  factory DekkiHostBindings.open() {
    if (Platform.isAndroid) {
      return DekkiHostBindings._(ffi.DynamicLibrary.open('libdekki_ffi.so'));
    }
    if (Platform.isIOS) {
      return DekkiHostBindings._(ffi.DynamicLibrary.process());
    }
    final path = Platform.environment['DEKKI_FFI_LIB'];
    if (path == null || path.isEmpty) {
      throw const DekkiHostException(
        'DEKKI_FFI_LIB is not set; build the native library first '
        '(see the package README).',
      );
    }
    return DekkiHostBindings.openFromPath(path);
  }

  factory DekkiHostBindings.openFromPath(String path) {
    return DekkiHostBindings._(ffi.DynamicLibrary.open(path));
  }

  final _StartDart _start;

  final _HandleFnDart _stop;

  final _HandleFnDart _port;

  final _StringOutDart _fingerprint;

  final _StringOutDart _localCode;

  /// Status handlers by native handle. A handler is removed when its
  /// host reports a terminal status (stopped or error), so a finished
  /// host cannot keep a Dart object alive.
  static final Map<int, void Function(HostStatusEvent event)> _handlers = {};

  /// One process-wide trampoline for the native status callback: the
  /// C ABI has no userdata, so the trampoline dispatches by handle.
  /// It is created once and never closed — a serve thread can still
  /// report after the last Dart session ends, and closing it under a
  /// live native call would be unsafe.
  static ffi.NativeCallable<_StatusCallbackNative>? _statusCallable;

  static ffi.Pointer<ffi.NativeFunction<_StatusCallbackNative>>
  _statusCallback() {
    final callable = _statusCallable ??=
        ffi.NativeCallable<_StatusCallbackNative>.listener(_onNativeStatus);
    return callable.nativeFunction;
  }

  static void _onNativeStatus(
    int handle,
    int status,
    ffi.Pointer<Utf8> message,
  ) {
    final handler = _handlers[handle];
    if (handler == null) {
      return;
    }
    final event = HostStatusEvent(
      handle: handle,
      status: HostStatus.fromCode(status),
      message: message == ffi.nullptr ? null : message.toDartString(),
    );
    handler(event);
    if (event.status == HostStatus.stopped ||
        event.status == HostStatus.error) {
      _handlers.remove(handle);
    }
  }

  /// Start the host over [dataDir] and bind its HTTPS listener on
  /// [address] (`0.0.0.0:0` when null: all interfaces, OS-assigned
  /// port). Returns the native handle. [onStatus] receives every
  /// status event for this host until it stops.
  int start({
    required String dataDir,
    required void Function(HostStatusEvent event) onStatus,
    String? address,
  }) {
    final dataDirPtr = dataDir.toNativeUtf8();
    final addrPtr = (address ?? '').toNativeUtf8();
    final errPtr = calloc<ffi.Uint8>(512).cast<Utf8>();
    try {
      final handle = _start(
        dataDirPtr,
        addrPtr,
        _statusCallback(),
        errPtr,
        512,
      );
      if (handle < 0) {
        throw DekkiHostException(
          'Failed to start the embedded host (code $handle): '
          '${errPtr.toDartString()}',
          code: handle,
        );
      }
      // The STARTED event is posted to the Dart event loop, so it can
      // only be delivered after this synchronous call returns — the
      // handler is registered in time.
      _handlers[handle] = onStatus;
      return handle;
    } finally {
      calloc.free(dataDirPtr);
      calloc.free(addrPtr);
      calloc.free(errPtr);
    }
  }

  /// Stop the host for [handle]. The terminal status event still
  /// arrives through the registered handler.
  void stop(int handle) {
    final result = _stop(handle);
    if (result != 0) {
      _handlers.remove(handle);
      throw DekkiHostException(
        'Failed to stop the embedded host (code $result).',
        code: result,
      );
    }
  }

  /// The port the host for [handle] is bound to.
  int port(int handle) {
    final port = _port(handle);
    if (port < 0) {
      throw DekkiHostException(
        'Unknown embedded host handle: $handle.',
        code: port,
      );
    }
    return port;
  }

  /// The host fingerprint (SHA-256 of the host public key) for [handle].
  String fingerprint(int handle) {
    return _readString(handle, _fingerprint, 'fingerprint');
  }

  /// The local pairing code for [handle].
  String localCode(int handle) {
    return _readString(handle, _localCode, 'local code');
  }

  String _readString(int handle, _StringOutDart read, String what) {
    final buffer = calloc<ffi.Uint8>(256).cast<Utf8>();
    try {
      final written = read(handle, buffer, 256);
      if (written == -1) {
        throw DekkiHostException(
          'Unknown embedded host handle: $handle.',
          code: written,
        );
      }
      if (written < 0) {
        throw DekkiHostException(
          'The $what did not fit the buffer.',
          code: written,
        );
      }
      return buffer.toDartString(length: written);
    } finally {
      calloc.free(buffer);
    }
  }
}
