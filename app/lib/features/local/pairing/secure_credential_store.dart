/// Secure storage for local pairing credentials (#103).
///
/// The local principal and its reconnect credential go into secure
/// device storage — Keychain on iOS, Keystore on Android — never into
/// `shared_preferences` or a plain file. Keys are namespaced by host
/// fingerprint, so credentials for different hosts never collide and
/// forgetting one host deletes only its pair.
///
/// The [SecureValueStore] seam keeps this testable without the
/// platform plugin: tests use an in-memory store, production uses
/// [FlutterSecureValueStore].
library;

import 'package:flutter_secure_storage/flutter_secure_storage.dart';

/// A minimal key-value store for secrets.
abstract interface class SecureValueStore {
  /// Reads [key], or `null` when it was never written.
  Future<String?> read(String key);

  /// Writes [value] under [key].
  Future<void> write(String key, String value);

  /// Deletes [key] when present.
  Future<void> delete(String key);
}

/// [SecureValueStore] backed by `flutter_secure_storage` (Keychain on
/// iOS, Keystore on Android).
final class FlutterSecureValueStore implements SecureValueStore {
  /// Creates the store, defaulting to the process-wide secure storage.
  const FlutterSecureValueStore({FlutterSecureStorage? storage})
    : _storage = storage ?? const FlutterSecureStorage();

  final FlutterSecureStorage _storage;

  @override
  Future<String?> read(String key) => _storage.read(key: key);

  @override
  Future<void> write(String key, String value) =>
      _storage.write(key: key, value: value);

  @override
  Future<void> delete(String key) => _storage.delete(key: key);
}

/// The local principal and reconnect credential for one paired host.
typedef LocalCredential = ({String subject, String credential});

/// Stores [LocalCredential]s keyed by host fingerprint.
final class LocalCredentialStore {
  /// Creates the store over [store], defaulting to secure storage.
  LocalCredentialStore({SecureValueStore? store})
    : _store = store ?? const FlutterSecureValueStore();

  final SecureValueStore _store;

  /// The storage key for [name] (`subject` or `credential`) on the
  /// host pinned by [fingerprint].
  static String keyFor(String fingerprint, String name) =>
      'dekki.local.$fingerprint.$name';

  /// Saves [subject] and [credential] for the host pinned by
  /// [fingerprint], replacing any earlier pair for that host.
  Future<void> save({
    required String fingerprint,
    required String subject,
    required String credential,
  }) async {
    await _store.write(keyFor(fingerprint, 'subject'), subject);
    await _store.write(keyFor(fingerprint, 'credential'), credential);
  }

  /// Reads the stored pair for [fingerprint], or `null` when either
  /// half is missing (a half-written pair is treated as absent).
  Future<LocalCredential?> read(String fingerprint) async {
    final subject = await _store.read(keyFor(fingerprint, 'subject'));
    final credential = await _store.read(keyFor(fingerprint, 'credential'));
    if (subject == null || credential == null) return null;
    return (subject: subject, credential: credential);
  }

  /// Forgets the stored pair for [fingerprint].
  Future<void> delete(String fingerprint) async {
    await _store.delete(keyFor(fingerprint, 'subject'));
    await _store.delete(keyFor(fingerprint, 'credential'));
  }
}
