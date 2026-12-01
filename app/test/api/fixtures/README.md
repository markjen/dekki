# TLS test fixtures

Two self-signed certificates for `localhost` / `127.0.0.1`, used only
by `test/api/local_tls_test.dart`:

* `localhost-p256-*` — ECDSA P-256, the **live** loopback server. Dart's
  TLS client offers `ecdsa_secp256r1_sha256`, so the handshake
  succeeds and the test proves the pinning mechanics end to end.
* `localhost-ed25519-*` — Ed25519, the same shape the daemon serves
  (`crates/host/src/tls.rs`). A Dart client cannot handshake with an
  Ed25519 server at all — its ClientHello never offers Ed25519
  (0x0807) — so this certificate is only read offline: the DER walk
  over it must produce the SHA-256 of its 32-byte key, exactly the
  fingerprint the daemon's clients pin.

Generated with:

```sh
openssl req -x509 -newkey ed25519 -keyout localhost-ed25519-key.pem \
  -out localhost-ed25519-cert.pem -days 3650 -nodes -subj "/CN=localhost" \
  -addext "subjectAltName=DNS:localhost,IP:127.0.0.1"
openssl req -x509 -newkey ec -pkeyopt ec_paramgen_curve:P-256 \
  -keyout localhost-p256-key.pem -out localhost-p256-cert.pem \
  -days 3650 -nodes -subj "/CN=localhost" \
  -addext "subjectAltName=DNS:localhost,IP:127.0.0.1"
```

The private keys are test-only: they secure nothing but a loopback
server inside a unit test. Never copy them into a real host or client.

Each pinned fingerprint is the SHA-256 of the raw public key in the
certificate — the 32-byte Ed25519 key, or the 65-byte uncompressed
P-256 point (the SPKI DER ends with the key, so take the tail):

```sh
# Ed25519: last 32 bytes of the SPKI DER -> 830edd1e…
openssl x509 -in localhost-ed25519-cert.pem -pubkey -noout |
  openssl pkey -pubin -inform PEM -outform DER |
  python3 -c "import sys, hashlib; print(hashlib.sha256(sys.stdin.buffer.read()[-32:]).hexdigest())"

# P-256: last 65 bytes of the SPKI DER -> 76deffa0…
openssl x509 -in localhost-p256-cert.pem -pubkey -noout |
  openssl pkey -pubin -inform PEM -outform DER |
  python3 -c "import sys, hashlib; print(hashlib.sha256(sys.stdin.buffer.read()[-65:]).hexdigest())"
```

The tail lengths differ because the keys differ: Ed25519's raw key is
32 bytes, P-256's uncompressed point is 65 bytes. Taking the last 32
bytes of the P-256 SPKI gives `c2d07fe4…`, which is not the pinned
fingerprint.
