import 'dart:convert';
import 'dart:io';
import 'dart:typed_data';

import 'package:dekki/api/local_tls.dart';
import 'package:flutter_test/flutter_test.dart';

/// The pinned-TLS client against a real loopback TLS server: a wrong
/// fingerprint is rejected, the right one connects.
///
/// The live server uses a self-signed P-256 certificate: Dart's TLS
/// client offers `ecdsa_secp256r1_sha256` in its ClientHello, so the
/// handshake succeeds, and the test proves the pinning mechanics end
/// to end. The daemon serves the same kind of P-256 certificate since
/// the #103 identity-key switch (it was Ed25519 before, which a Dart
/// client could not handshake with at all — its ClientHello never
/// offers Ed25519 (0x0807)). The Ed25519 fixture below stays as an
/// offline check that the DER walk is key-type agnostic: the same walk
/// over the Ed25519 fixture certificate, whose fingerprint is the
/// SHA-256 of its 32-byte key. See `fixtures/README.md` and #103.
void main() {
  // SHA-256 of the raw public key in `localhost-p256-cert.pem` (the
  // 65-byte uncompressed P-256 point).
  const fixtureFingerprint =
      '76deffa049ca284ffbe53b4460476ba382c9b0c4b103957a850f9bcd6907e241';
  // SHA-256 of the raw 32-byte Ed25519 public key in
  // `localhost-ed25519-cert.pem`.
  const ed25519Fingerprint =
      '830edd1e4b0d39d6538edc97c63359974ec5273bd8be448ab5ad720ec58a147f';
  const wrongFingerprint =
      '0000000000000000000000000000000000000000000000000000000000000000';

  late HttpServer server;
  late Uri base;

  setUp(() async {
    final context = SecurityContext()
      ..useCertificateChainBytes(
        await File('test/api/fixtures/localhost-p256-cert.pem').readAsBytes(),
      )
      ..usePrivateKeyBytes(
        await File('test/api/fixtures/localhost-p256-key.pem').readAsBytes(),
      );
    server = await HttpServer.bindSecure(
      InternetAddress.loopbackIPv4,
      0,
      context,
    );
    base = Uri.parse('https://127.0.0.1:${server.port}');
    server.listen((request) {
      request.response
        ..statusCode = HttpStatus.ok
        ..write('ok')
        ..close();
    });
  });

  tearDown(() async {
    await server.close(force: true);
  });

  test(
    'fingerprintOfCertificate reads the key from the presented cert',
    () async {
      final presented = await _capturePresentedCert(base);
      expect(LocalTls.fingerprintOfCertificate(presented), fixtureFingerprint);
    },
  );

  test(
    'fingerprintOfCertificateDer reads an Ed25519 certificate offline',
    () async {
      final pem = await File('test/api/fixtures/localhost-ed25519-cert.pem')
          .readAsString();
      final der = _pemToDer(pem);
      expect(LocalTls.fingerprintOfCertificateDer(der), ed25519Fingerprint);
      expect(
        () => LocalTls.fingerprintOfCertificateDer(
          Uint8List.fromList([0x30, 0x03, 0x02, 0x01, 0x00]),
        ),
        throwsFormatException,
      );
    },
  );

  test('the pinned client connects with the right fingerprint', () async {
    final client = LocalTls.pinnedClient(fingerprint: fixtureFingerprint);
    addTearDown(client.close);
    final response = await client.get(base);
    expect(response.statusCode, HttpStatus.ok);
    expect(response.body, 'ok');
  });

  test('a wrong fingerprint is rejected', () async {
    final client = LocalTls.pinnedClient(fingerprint: wrongFingerprint);
    addTearDown(client.close);
    await expectLater(
      client.get(base),
      throwsA(
        isA<LocalTlsRejected>().having(
          (error) => error.message,
          'message',
          contains('certificate was rejected'),
        ),
      ),
    );
  });

  test(
    'certificateMatches accepts the fixture key and rejects others',
    () async {
      final presented = await _capturePresentedCert(base);
      expect(
        LocalTls.certificateMatches(presented, fixtureFingerprint),
        isTrue,
      );
      expect(LocalTls.certificateMatches(presented, wrongFingerprint), isFalse);
      expect(
        LocalTls.certificateMatches(presented, 'not a fingerprint'),
        isFalse,
      );
    },
  );

  test('pinnedClient refuses a malformed fingerprint up front', () {
    expect(
      () => LocalTls.pinnedClient(fingerprint: 'not a fingerprint'),
      throwsArgumentError,
    );
    expect(
      () => LocalTls.pinnedClient(fingerprint: 'A' * 64),
      throwsArgumentError,
    );
  });

  test('an http client can be built from the pinned client', () async {
    // The pairing service builds on this client; the type is the
    // `package:http` client the transport layer already uses.
    final client = LocalTls.pinnedClient(fingerprint: fixtureFingerprint);
    addTearDown(client.close);
    expect((await client.get(base)).statusCode, HttpStatus.ok);
  });
}

/// Connects to [base] with a permissive client and returns the
/// certificate the server presented.
Future<X509Certificate> _capturePresentedCert(Uri base) async {
  X509Certificate? presented;
  final probe = HttpClient();
  probe.badCertificateCallback = (certificate, host, port) {
    presented = certificate;
    return true;
  };
  try {
    final request = await probe.getUrl(base);
    final response = await request.close();
    await response.drain<void>();
  } finally {
    probe.close();
  }
  return presented!;
}

/// Decodes a PEM certificate to its DER bytes.
Uint8List _pemToDer(String pem) {
  final lines = pem
      .split('\n')
      .where((line) => line.isNotEmpty && !line.startsWith('-----'));
  return base64Decode(lines.join());
}
