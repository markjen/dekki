/// Thrown when a local host's TLS certificate is rejected by the pin
/// (#103).
///
/// The pinned client refuses any certificate whose public key does not
/// match the expected fingerprint — wrong key, unparsable certificate —
/// and reports it as this failure rather than a bare handshake error,
/// so callers can tell a host that presented the wrong key from a host
/// that could not be reached at all. The message never carries a code
/// or a credential.
library;

/// A TLS certificate refused by the fingerprint pin.
final class LocalTlsRejected implements Exception {
  /// Creates the failure with a human-readable [message].
  const LocalTlsRejected(this.message);

  /// What the TLS layer reported.
  final String message;

  @override
  String toString() => 'LocalTlsRejected: $message';
}
