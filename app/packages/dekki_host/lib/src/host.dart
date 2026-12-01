/// The embedded host, as the app uses it: start a host in this app's
/// process, read its port, fingerprint, and pairing code, and stop it
/// again.
///
/// On Android the host runs under a foreground service
/// (`DekkiHostService`), so the OS keeps it alive while the app is in
/// the foreground and for a while after it leaves it; the service is
/// stopped when the session stops. On iOS there is no foreground
/// service: the host serves while the app is in the foreground and
/// iOS suspends it when the app backgrounds (see the package README).
/// The host key and local code persist in [dataDir], so restarting
/// with the same directory keeps the host fingerprint.
library;

import 'dart:async';
import 'dart:io' show Platform;

import 'package:flutter/foundation.dart' show kIsWeb;
import 'package:flutter/services.dart' show MethodChannel;

import 'bindings.dart';
import 'status.dart';

/// One running embedded host.
final class HostSession {
  HostSession._({
    required this.handle,
    required this.port,
    required this.fingerprint,
    required this.localCode,
    required this._bindings,
    required this._controller,
    required this._terminal,
  }) : status = _controller.stream;

  final int handle;

  /// The port the host's HTTPS listener is bound to.
  final int port;

  /// The host fingerprint (SHA-256 of the host public key). Clients
  /// pin the endpoint to this value.
  final String fingerprint;

  /// The local pairing code, for the host UI to show guests. It is
  /// the host owner's own pairing secret and is never served over the
  /// network.
  final String localCode;

  /// Status events for this host, starting with [HostStatus.started].
  /// Single-subscription: subscribe once and keep the subscription
  /// for the session's lifetime. Events are buffered until the first
  /// listener subscribes, so a late subscriber still sees [started].
  final Stream<HostStatusEvent> status;

  final DekkiHostBindings _bindings;

  final StreamController<HostStatusEvent> _controller;

  final Future<void> _terminal;

  bool _stopped = false;

  /// Stop the host and close [status]. Waits briefly for the terminal
  /// status event so listeners see the stop; the stop itself has
  /// already succeeded if this returns without throwing.
  Future<void> stop() async {
    if (_stopped) {
      return;
    }
    _stopped = true;
    // `Platform.isAndroid`, not `defaultTargetPlatform`: in
    // `flutter test` the latter reports Android on any host OS, which
    // would reach for a MethodChannel with no binding initialised.
    if (!kIsWeb && Platform.isAndroid) {
      await _channel.invokeMethod<void>('stopForeground');
    }
    _bindings.stop(handle);
    await _terminal.timeout(const Duration(seconds: 2), onTimeout: () {});
    // Do not await the close: a single-subscription controller's
    // close future only completes once a listener has consumed the
    // buffered events, so a session nobody subscribed to would hang
    // here forever. Listeners still see the buffered events and then
    // done; unlistened events are dropped.
    unawaited(_controller.close());
  }

  static const MethodChannel _channel = MethodChannel('dekki_host');
}

/// Starts and stops the embedded host in this app's process.
final class DekkiHost {
  DekkiHost({DekkiHostBindings? bindings})
    : _bindings = bindings ?? DekkiHostBindings.open();

  final DekkiHostBindings _bindings;

  static const MethodChannel _channel = MethodChannel('dekki_host');

  /// Start the host over [dataDir] (created when missing) and bind its
  /// HTTPS listener on [address] (`0.0.0.0:0` when null: all
  /// interfaces, OS-assigned port). Throws [DekkiHostException] when
  /// the native start fails, and [UnsupportedError] on web.
  Future<HostSession> start({required String dataDir, String? address}) async {
    // Single-subscription: events buffer until the session's first
    // listener subscribes, so the STARTED event posted during start is
    // not lost to a subscriber that attaches afterwards.
    final controller = StreamController<HostStatusEvent>();
    final terminal = Completer<void>();
    void onStatus(HostStatusEvent event) {
      controller.add(event);
      if ((event.status == HostStatus.stopped ||
              event.status == HostStatus.error) &&
          !terminal.isCompleted) {
        terminal.complete();
      }
    }

    final handle = _bindings.start(
      dataDir: dataDir,
      address: address,
      onStatus: onStatus,
    );
    final session = HostSession._(
      bindings: _bindings,
      handle: handle,
      port: _bindings.port(handle),
      fingerprint: _bindings.fingerprint(handle),
      localCode: _bindings.localCode(handle),
      controller: controller,
      terminal: terminal.future,
    );
    if (!kIsWeb && Platform.isAndroid) {
      try {
        await _channel.invokeMethod<void>('startForeground');
      } on Exception catch (error) {
        // The host is already serving, but without the foreground
        // service the OS may stop it as soon as the app backgrounds.
        // Do not leave a half-started host behind.
        _bindings.stop(handle);
        await controller.close();
        throw DekkiHostException(
          'Failed to start the foreground service: $error',
        );
      }
    }
    return session;
  }
}
