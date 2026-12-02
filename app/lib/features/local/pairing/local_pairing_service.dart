/// Pairing a client with a local host (#103).
///
/// One [LocalPairingService] is one pairing attempt with one host. The
/// trust path decides what authenticates the host before the code is
/// ever sent:
///
/// * [LocalPairingTrust.qr] — the fingerprint came from the QR the host
///   owner showed, transferred out of band. The pinned-TLS connection
///   itself authenticates the host; no SAS step is needed.
/// * [LocalPairingTrust.discovered] — the fingerprint came from an
///   mDNS advertisement, which anyone on the LAN can forge. The client
///   pins that fingerprint for TLS, fetches `/local/v1/info` to confirm
///   the service identity, and then the user compares the SAS on both
///   screens ([fetchSas], [confirmSas]). Pairing refuses until the SAS
///   is confirmed, and a mismatch aborts the session outright — no
///   code is sent to a host the user did not verify.
///
/// In both paths the local code is the pairing secret: it proves the
/// client to the host at `POST /local/v1/pair`, and it never
/// authenticates the host. A successful pair stores the local
/// principal and its reconnect credential in secure device storage
/// ([LocalCredentialStore]) keyed by the host fingerprint.
///
/// The service owns one pinned HTTP client for the attempt; callers
/// close it with [close] when they are done. Tests inject a fake
/// client through [clientFactory] and an in-memory store.
library;

import 'dart:convert';

import 'package:http/http.dart' as http;

import '../../../api/local_tls.dart';
import 'qr_payload.dart';
import 'sas.dart';
import 'secure_credential_store.dart';

/// Why pairing failed.
enum LocalPairingFailure {
  /// The host's `/local/v1/info` fingerprint is not the expected one.
  wrongFingerprint,

  /// The SAS was not confirmed (discovery path) or did not match.
  sasMismatch,

  /// The host refused the local code.
  wrongCode,

  /// Pairing is rate-limited on this host; try again later.
  locked,

  /// The session aborted (SAS mismatch) and cannot be reused.
  aborted,

  /// The host could not be reached.
  network,

  /// Anything else: an unexpected status or a malformed response.
  unexpected,
}

/// A pairing failure, with the [failure] kind for callers to branch on.
final class LocalPairingException implements Exception {
  /// Creates the failure, with an optional human-readable [message].
  const LocalPairingException(this.failure, [this.message]);

  /// What went wrong.
  final LocalPairingFailure failure;

  /// Human-readable detail, when available. Never carries a code or
  /// a credential.
  final String? message;

  @override
  String toString() =>
      'LocalPairingException($failure'
      '${message == null ? '' : ': $message'})';
}

/// How the session's fingerprint was established.
enum LocalPairingTrust {
  /// The fingerprint came from the host's QR, out of band.
  qr,

  /// The fingerprint came from an mDNS advertisement; the SAS must
  /// confirm it before pairing.
  discovered,
}

/// Builds the pinned HTTP client for one pairing attempt.
typedef PinnedClientFactory = http.Client Function({
  required Uri endpoint,
  required String fingerprint,
});

/// One pairing attempt with one local host.
final class LocalPairingService {
  /// Creates the attempt for [endpoint] pinned by [fingerprint].
  ///
  /// [trust] decides whether the SAS step is required before pairing.
  /// [clientFactory] and [credentialStore] are injection seams for
  /// tests; production uses the pinned-TLS client and secure storage.
  LocalPairingService({
    required this.endpoint,
    required this.fingerprint,
    required this.trust,
    PinnedClientFactory? clientFactory,
    LocalCredentialStore? credentialStore,
  }) : _clientFactory =
           clientFactory ??
           (({required endpoint, required fingerprint}) =>
               LocalTls.pinnedClient(fingerprint: fingerprint)),
       _credentialStore = credentialStore ?? LocalCredentialStore();

  /// The host endpoint (`https://<host:port>`).
  final Uri endpoint;

  /// The expected host fingerprint (lowercase hex).
  final String fingerprint;

  /// How the fingerprint was established.
  final LocalPairingTrust trust;

  final PinnedClientFactory _clientFactory;
  final LocalCredentialStore _credentialStore;

  http.Client? _client;
  bool _sasConfirmed = false;
  bool _aborted = false;

  /// Whether the SAS step has confirmed this host. Always true on the
  /// QR path, which needs no SAS.
  bool get sasConfirmed => trust == LocalPairingTrust.qr || _sasConfirmed;

  /// Whether the session aborted (SAS mismatch) and cannot be reused.
  bool get aborted => _aborted;

  http.Client _pinned() =>
      _client ??= _clientFactory(endpoint: endpoint, fingerprint: fingerprint);

  /// Fetches the SAS to show the user: the short authentication string
  /// for the fingerprint the host serves at `/local/v1/info`, over the
  /// pinned connection.
  ///
  /// Throws [LocalPairingException] with [LocalPairingFailure.network]
  /// when the host cannot be reached,
  /// [LocalPairingFailure.wrongFingerprint] when the pinned TLS
  /// connection is refused or the info endpoint serves a different
  /// fingerprint than the session expects.
  Future<String> fetchSas() async {
    _throwIfAborted();
    final response = await _getInfo();
    final body = _decodeJson(response);
    final served = body['fingerprint'];
    if (served is! String || served != fingerprint) {
      throw const LocalPairingException(
        LocalPairingFailure.wrongFingerprint,
        'the host serves a different fingerprint than expected',
      );
    }
    return shortAuthString(fingerprint);
  }

  /// Compares [shownOnHost] — the SAS the user reads off the host
  /// screen — with this host's SAS. A match confirms the session for
  /// pairing; a mismatch aborts it outright, and the session cannot
  /// be reused.
  bool confirmSas(String shownOnHost) {
    _throwIfAborted();
    if (sasMatches(fingerprint, shownOnHost)) {
      _sasConfirmed = true;
      return true;
    }
    _aborted = true;
    return false;
  }

  /// Pairs with the host using [code]: presents the code at
  /// `POST /local/v1/pair` and stores the host-minted subject and
  /// its reconnect credential in secure storage. Returns the
  /// credential. The client never chooses the subject (#295): the
  /// host mints a fresh random subject per pairing, so one client
  /// cannot claim another principal's identity.
  ///
  /// Throws [LocalPairingException] with [LocalPairingFailure.aborted]
  /// after a SAS mismatch, [LocalPairingFailure.sasMismatch] when the
  /// discovery path never confirmed the SAS,
  /// [LocalPairingFailure.wrongCode] for a refused code,
  /// [LocalPairingFailure.locked] when the host rate-limits pairing,
  /// or [LocalPairingFailure.network] when the host cannot be reached.
  Future<String> pair({required String code}) async {
    _throwIfAborted();
    if (!sasConfirmed) {
      throw const LocalPairingException(
        LocalPairingFailure.sasMismatch,
        'confirm the short authentication string before pairing',
      );
    }
    final response = await _postPair(code: code);
    return _handlePairResponse(response);
  }

  /// Closes the pinned client, releasing its connections. A later
  /// call reopens a fresh pinned client for the same host.
  void close() {
    _client?.close();
    _client = null;
  }

  void _throwIfAborted() {
    if (_aborted) {
      throw const LocalPairingException(
        LocalPairingFailure.aborted,
        'the session aborted after a SAS mismatch',
      );
    }
  }

  Future<http.Response> _getInfo() async {
    try {
      return await _pinned().get(endpoint.resolve('/local/v1/info'));
    } on LocalTlsRejected catch (error) {
      throw LocalPairingException(
        LocalPairingFailure.wrongFingerprint,
        error.message,
      );
    } on http.ClientException catch (error) {
      throw LocalPairingException(LocalPairingFailure.network, error.message);
    }
  }

  Future<http.Response> _postPair({required String code}) async {
    try {
      return await _pinned().post(
        endpoint.resolve('/local/v1/pair'),
        headers: {'Content-Type': 'application/json'},
        body: jsonEncode({'code': code}),
      );
    } on LocalTlsRejected catch (error) {
      throw LocalPairingException(
        LocalPairingFailure.wrongFingerprint,
        error.message,
      );
    } on http.ClientException catch (error) {
      throw LocalPairingException(LocalPairingFailure.network, error.message);
    }
  }

  Map<String, Object?> _decodeJson(http.Response response) {
    if (response.statusCode != 200) {
      throw LocalPairingException(
        LocalPairingFailure.unexpected,
        'unexpected status ${response.statusCode}',
      );
    }
    final body = jsonDecode(utf8.decode(response.bodyBytes));
    if (body is! Map<String, Object?>) {
      throw const LocalPairingException(
        LocalPairingFailure.unexpected,
        'the host response is not a JSON object',
      );
    }
    return body;
  }

  Future<String> _handlePairResponse(http.Response response) async {
    switch (response.statusCode) {
      case 200:
        final body = _decodeJson(response);
        final credential = body['credential'];
        if (credential is! String || credential.isEmpty) {
          throw const LocalPairingException(
            LocalPairingFailure.unexpected,
            'the host returned no credential',
          );
        }
        final subject = body['subject'];
        if (subject is! String || subject.isEmpty) {
          throw const LocalPairingException(
            LocalPairingFailure.unexpected,
            'the host returned no subject',
          );
        }
        await _credentialStore.save(
          fingerprint: fingerprint,
          subject: subject,
          credential: credential,
        );
        return credential;
      case 401:
        throw const LocalPairingException(
          LocalPairingFailure.wrongCode,
          'the host refused the local code',
        );
      case 429:
        throw const LocalPairingException(
          LocalPairingFailure.locked,
          'pairing is locked on this host; try again later',
        );
      default:
        throw LocalPairingException(
          LocalPairingFailure.unexpected,
          'unexpected status ${response.statusCode}',
        );
    }
  }
}

/// Builds a pairing attempt from a scanned QR payload: the QR trust
/// path, so no SAS step is needed before pairing.
LocalPairingService pairingFromQr(
  LocalPairQrPayload payload, {
  PinnedClientFactory? clientFactory,
  LocalCredentialStore? credentialStore,
}) => LocalPairingService(
  endpoint: payload.endpoint,
  fingerprint: payload.fingerprint,
  trust: LocalPairingTrust.qr,
  clientFactory: clientFactory,
  credentialStore: credentialStore,
);
