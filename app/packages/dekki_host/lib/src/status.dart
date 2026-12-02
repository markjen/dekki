/// The embedded host's status, and the error the plugin throws.
library;

/// An error from the embedded host: a failed start or stop, or an
/// unknown handle. [code] is the negative `DEKKI_HOST_ERR_*` code from
/// the C ABI when one applies.
final class DekkiHostException implements Exception {
  const DekkiHostException(this.message, {this.code});

  final String message;

  final int? code;

  @override
  String toString() => 'DekkiHostException: $message';
}

/// The host's lifecycle status, as reported through the status
/// callback. [started] fires once the HTTPS listener is bound;
/// [stopped] on a clean shutdown; [error] when serving fails, with the
/// reason in the event's message.
enum HostStatus {
  started(1),
  stopped(2),
  error(3);

  const HostStatus(this.code);

  final int code;

  static HostStatus fromCode(int code) {
    return values.firstWhere(
      (status) => status.code == code,
      orElse: () => error,
    );
  }
}

/// One status event for a running host.
final class HostStatusEvent {
  const HostStatusEvent({
    required this.handle,
    required this.status,
    this.message,
  });

  final int handle;

  final HostStatus status;

  /// The failure message for [HostStatus.error]; null otherwise.
  final String? message;
}
