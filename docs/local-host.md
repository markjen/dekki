# Running a local Dekki host

`dekki-host` is the local host daemon (#95): one authority for local
tables on your LAN, following the authority model in
[architecture.md](architecture.md) (see also
`spec/LocalAuthority.tla`, #43). A phone or desktop runs it, nearby
clients discover it over mDNS and pair with its local code, and it
serves the same table service as the cloud host over HTTPS. It issues
local principals through the pairing endpoint and delivers turn
deadlines with an in-process timer loop; the pairing protocol is
documented below (#103).

Releases are built by [release-host.yml](../.github/workflows/release-host.yml)
on `host/v*` tags: binaries for Linux (x86_64), macOS (arm64) and
Windows (x86_64), plus the Linux container image
`ghcr.io/markjen/dekki-host` (see [Dockerfile.host](../Dockerfile.host)).

## Run the binary

Download the archive for your platform from the
[dekki-host releases](https://github.com/markjen/dekki/releases) and
unpack it, then start the daemon:

```sh
dekki-host
```

The first start creates the data directory and prints one startup
line with the host fingerprint, address, local code, SAS and QR
payload, and data directory:

```json
{
  "event": "host_started",
  "fingerprint": "<64 hex>",
  "address": "0.0.0.0:8443",
  "local_code": "ABCD-EFGH",
  "sas": "123-456",
  "pairing_qr": "dekki://pair?v=1&host=192.168.1.10:8443&fp=<64 hex>&code=ABCD-EFGH",
  "data_dir": "/home/you/.local/share/dekki-host"
}
```

| Flag / environment | Default | Meaning |
| --- | --- | --- |
| `--data-dir DIR` / `DEKKI_HOST_DATA_DIR` | See below | Where the host key and local code live. |
| `--addr ADDR` / `DEKKI_HOST_ADDR` | `0.0.0.0:8443` | HTTPS bind address. |
| `--origin ORIGIN` / `DEKKI_HOST_ORIGIN` | `http://localhost:8081` | The one allowed browser origin for CORS. |

Default data directory:

- macOS: `~/Library/Application Support/dekki-host`
- Linux: `$XDG_DATA_HOME/dekki-host`, or `~/.local/share/dekki-host`
- Windows: `%LOCALAPPDATA%\.local\share\dekki-host` (`$HOME\.local\share\dekki-host` when `HOME` is set, e.g. under Git Bash; `$XDG_DATA_HOME` wins when set)

Stop the daemon with Ctrl-C (or SIGTERM on Unix); it drains the
listener for up to five seconds.

## Run the container image

```sh
docker volume create dekki-host-data
docker run -d --name dekki-host -p 8443:8443 \
  -v dekki-host-data:/var/lib/dekki-host \
  ghcr.io/markjen/dekki-host:v1.2.3
docker logs dekki-host
```

The image runs as the `dekki` user (uid 1000) with the data directory
at `/var/lib/dekki-host`. Back that directory with a volume: losing it
creates a new host identity (new key and new local code). A bind mount
must be writable by uid 1000; a named volume is the simplest choice.

mDNS discovery is best-effort: in a container without multicast the
daemon still serves, but clients must connect by address and local
code instead of discovering it. Use `--network host` when you want
discovery from the container:

```sh
docker run -d --name dekki-host --network host \
  -v dekki-host-data:/var/lib/dekki-host \
  ghcr.io/markjen/dekki-host:v1.2.3
```

## Daemon commands

```sh
dekki-host [run] [--data-dir DIR] [--addr ADDR] [--origin ORIGIN]
dekki-host issue-credential --subject SUBJECT [--ttl-secs SECONDS]
dekki-host pairing-qr [--data-dir DIR] [--addr ADDR]
```

`pairing-qr` reprints the payload and the SAS without restarting, for
an operator who needs them again later.

## Data and identity

The data directory holds three files, all created owner-only (0600 on
Unix) except the public certificate:

- `host-key.der` — the long-lived ECDSA P-256 host key pair (PKCS#8 DER);
  its SHA-256 is the host fingerprint.
- `host.json` — the local code (`{"code": "ABCD-EFGH"}`). Deleting it
  generates a fresh code on the next start.
- `host-cert.pem` — the self-signed TLS certificate for the host key.

A corrupt key or code file is a startup error, not a silent re-key:
the daemon never silently replaces an identity, because every paired
client pins the old fingerprint. A key file from before the P-256
switch holds an Ed25519 key and is refused with an explicit error
naming the retired format: delete `host-key.der` to generate a fresh
P-256 identity on the next start, then re-pair clients (nothing is
deployed yet, so the blast radius is dev machines).

Back up the data directory if the host's identity matters: there is
no recovery for a lost key.

## Identities

* **Host key.** One long-lived ECDSA P-256 key pair per host. Its
  fingerprint is the SHA-256 of the raw 65-byte public key (the
  uncompressed point), lowercase hex (`dekki_auth::host_fingerprint`).
* **Fingerprint.** The host identity clients pin. It is public: it is
  served by `GET /local/v1/info`, carried in the mDNS TXT records,
  and printed at startup. It is never a secret, and it never
  authenticates the *client*.
* **Local code.** One stable eight-character Crockford code
  (`ABCD-EFGH`, the same format as invite codes), generated once and
  persisted in `host.json`. It is the pairing secret: it proves the
  *client* to the host at `POST /local/v1/pair`. It never
  authenticates the host, and it is never served by any endpoint.
* **Local principal.** The client's identity on the host, issued as an
  ES256 JWT (`iss = dekki-host:<fingerprint>`, `aud = dekki-local`,
  30-day TTL) and presented as a bearer token on reconnect. The
  subject is minted by the host at pairing — a fresh random 128-bit
  value (`lp-<32 hex>`) per pairing, returned in the pair response —
  so a client can never claim another principal's subject (#295).
  The client keeps the principal and its credential in secure device
  storage (Keychain on iOS, Keystore on Android), never in plain
  preferences or a file.

  There is no revocation for a paired credential short of rotating
  the host key: a leaked 30-day credential stays valid until it
  expires, or until the operator deletes `host-key.der` and restarts
  the daemon (which creates a new host identity, so every client
  must re-pair) — see [Data and identity](#data-and-identity).

## Pairing

Clients discover the host as a `_dekki._tcp` mDNS advertisement
carrying the local code and fingerprint, or connect directly by
address. The local code is the eight-character code in the startup
line and in `host.json` in the data directory; it gates the pairing
endpoint that issues reconnect credentials. Clients pin the host
fingerprint, so the code alone never authenticates the host.

The operator can mint a reconnect credential without the pairing
flow (the operator holds the data directory):

```sh
dekki-host issue-credential --subject <subject> [--ttl-secs 2592000]
```

The default TTL is 30 days.

## Discovery

The daemon advertises `_dekki._tcp.local.` with the instance name
`dekki-host-<fingerprint-8>` and TXT records:

```text
v=1
code=ABCD-EFGH
fp=<64 hex>
```

A client matches a discovered host to the code its owner shows. The
advertisement is unauthenticated — anyone on the LAN can forge one —
so a discovered fingerprint is only a *candidate* until the SAS step
below confirms it. The mDNS host name (`dekki-host-<fp8>.local`) is
covered by the TLS certificate's SANs, as is the shorter
`dekki-<fp8>.local`.

## Pairing protocol

Two trust paths, one pair call. Both end at `POST /local/v1/pair`;
they differ only in how the client learns to trust the host's key.

### Path A: QR

The host shows a QR carrying the endpoint and the fingerprint, with
the local code alongside. The fingerprint arrives out of band
(the user scans it off the host's screen), so the pinned-TLS
connection itself authenticates the host and no SAS step is needed.

The payload format (`crates/host/src/pairing/qr.rs`,
`app/lib/features/local/pairing/qr_payload.dart`):

```text
dekki://pair?v=1&host=192.168.1.10:8443&fp=<64 hex>&code=ABCD-EFGH
```

* `v` is the payload version, `1` today. A client that does not know
  the version refuses the payload rather than guessing.
* `host` is `host:port` — an IPv4 address, a `.local` name, or a
  bracketed IPv6 address with a port. The endpoint is always
  `https://<host>`: local hosts never serve plain HTTP. A daemon bound
  to `0.0.0.0` advertises its LAN address, never `0.0.0.0`.
* `fp` is the host fingerprint (lowercase hex).
* `code` is the local code.
* Values are percent-encoded on write (everything but the unreserved
  set) and decoded on read. Parameters must appear exactly once, and
  unknown parameters are refused: a payload carrying a parameter this
  version does not understand may mean something the client must not
  ignore.

### Path B: discovery + short authentication string

1. The client discovers the host over mDNS and matches it by local
   code.
2. The client opens a TLS connection pinned to the advertised
   fingerprint and fetches `GET /local/v1/info`. If the info endpoint
   serves a different fingerprint, the client aborts: the host is not
   the one it meant to pair with.
3. Both screens show the short authentication string (SAS), derived
   from the fingerprint (below). The user compares them. A match
   confirms the host; a mismatch aborts the session outright, and no
   code is sent to a host the user did not verify.
4. The client pairs (below).

### The short authentication string

Both sides derive the SAS from the fingerprint — the same input, the
same string:

```text
sas = first-6-decimal-digits( SHA-256("dekki-sas-v1:" || fingerprint-hex) )
```

The digest's first four bytes are read big-endian and reduced modulo
1,000,000, then rendered as two groups of three digits (`123-456`).
Implementations: `crates/host/src/pairing/sas.rs`,
`app/lib/features/local/pairing/sas.dart`. They share the test vector
fingerprint `01234567…abcdef` → SAS `055-050`.

Six digits are about 20 bits — ZRTP-style SAS practice. The SAS is a
human-comparable check value, not a secret, and it only authenticates
the exchange if the user actually compares the two screens. It
catches a casual man in the middle and a misdirected pairing; it does
not stop a LAN attacker who can read the host screen and grind
~2^20 keys to match the displayed SAS. The QR path, whose fingerprint
arrives out of band, is the stronger option when the screens are not
both visible to the user. The local code stays the pairing secret in
either path.

### The pair call

```http
POST /local/v1/pair
Content-Type: application/json

{"code": "ABCD-EFGH"}
```

The code is compared constant-time after normalization (case,
whitespace, hyphens and Crockford aliases, the same as invite codes).
On success the host issues the reconnect credential for a subject it
mints — a fresh random 128-bit value per pairing, so two pairings
never share a subject and a client can never claim another
principal's subject (#295). A `subject` field in the request, if sent
by an old client, is ignored.

```json
{"subject": "lp-0123456789abcdef0123456789abcdef", "credential": "<ES256 JWT>", "expires_in_s": 2592000}
```

Failures: wrong code is `401 unauthenticated`. Pairing is throttled
per source (the peer IP): ten failures from one source in a rolling
hour lock pairing for that source for an hour (`429
resource_exhausted`); a hundred failures across all sources in a
rolling hour lock pairing globally for an hour. One noisy device can
lock itself out but not everyone else. The limits are per-process and
reset on restart. The operator CLI (`dekki-host issue-credential`)
still takes a subject: the operator holds the data directory, so
that path is trusted.

`GET /local/v1/info` answers `{"fingerprint": "<64 hex>",
"service": "dekki-host"}`. It never serves the code.

## Pinned TLS in the Dart client

`app/lib/api/local_tls.dart` (`LocalTls.pinnedClient`) returns a
`package:http` client that only talks TLS to the host pinned by the
given fingerprint. It is `dart:io`-only; web builds get a stub that
refuses every call, because local play is native-only.

The pin is on the **public key**, not the certificate: the daemon
regenerates its certificate on every start (same key, different
bytes), so pinning the whole certificate would break across restarts.
The client extracts the raw public key from the presented
certificate's `subjectPublicKeyInfo` (a minimal DER walk:
`tbsCertificate` → sixth element → `BIT STRING` minus the leading
unused-bits byte), hashes it with SHA-256, and compares it to the
expected fingerprint. A certificate that does not parse, or whose key
does not match, refuses the connection — even if a CA signed it — and
the refusal surfaces as `LocalTlsRejected`, distinct from an
unreachable host. That "even if a CA signed it" holds because the
client builds its `HttpClient` on a `SecurityContext` with no trusted
roots: `dart:io` calls the pin callback only when chain validation
fails, so with the platform trust store a certificate chaining to a
trusted root would skip the pin entirely (#296). The host name is not
checked separately: the caller dials the endpoint it was given, and
the pinned key is what identifies the host.

### Identity key: ECDSA P-256 (decision, Dec 1, 2026)

The host identity key is ECDSA P-256. It was Ed25519 until this
decision, and no `dart:io` client could handshake with the daemon:
Dart's TLS client never offers Ed25519 (0x0807) in its ClientHello
`signature_algorithms` (verified by capturing the ClientHello: it
offers RSA-PSS, RSA-PKCS#1 and ECDSA P-256/P-384, but no Ed25519), so
the server had no mutually supported signature scheme for its
CertificateVerify and the handshake failed before any certificate was
validated. An OpenSSL client negotiates TLS 1.3 with the same daemon
without trouble, and a Dart client handshakes fine with an RSA or
P-256 server, so the failure was specific to Dart clients against
Ed25519 server keys.

Mark chose P-256 over the alternatives (a second, Dart-compatible TLS
key bound to the host key; a different TLS stack on the client). The
switch is Rust-only — the host key, the reconnect-credential JWTs
(EdDSA → ES256) and the TLS certificate — and the Dart client needed
no code changes: it pins the fingerprint, which is key-type agnostic.
The one-key design is preserved (the certificate's public key is the
host key, the QR fingerprint is the TLS fingerprint).

Migration: a `host-key.der` from before the switch holds an Ed25519
key and is refused at startup with an explicit error naming the
retired format. Delete it to generate a fresh P-256 identity, then
re-pair clients. Nothing is deployed yet, so the blast radius is dev
machines.

The pairing flow itself is `app/lib/features/local/pairing/`:
`LocalPairingService` (QR vs discovery trust paths, the SAS gate, the
pair call), `LocalCredentialStore` (secure storage keyed by
fingerprint: `dekki.local.<fp>.subject` /
`dekki.local.<fp>.credential`), plus the `sas` and `qr_payload`
derivations above.

### Discovery and joining

`discovery.dart` turns each resolved `_dekki._tcp` instance into a
`DiscoveredLocalHost`, dropping records with an unknown `v`, a
malformed `fp`, a `code` that does not parse, or a bad address or
port. `hostsForCode` returns every distinct host advertising the code
the user typed. A match is only a candidate: anyone on the LAN can
advertise any code and fingerprint, so the UI shows every match and
each one pairs on the discovery trust path, where the SAS check
decides which host is real before the code is sent.

`local_join.dart` (`LocalJoinService`) joins a table on a paired host:
it presents the stored reconnect credential as the bearer token and
calls `ResolveInvite` / `JoinSession` over the pinned client, the same
RPCs the cloud service serves. Without a stored credential it refuses
before any request.

## Health

```sh
curl -k https://127.0.0.1:8443/health
```

Both `/health` and `/healthz` answer `{"status":"ok"}` without
authentication on the LAN host. Use `/health` for anything that also
probes the cloud service: Cloud Run reserves `/healthz` and answers it
with its own 404. The certificate is the host's own key, so `curl`
needs `-k` (clients pin the fingerprint instead).

## Current limits

- The store is in-memory until #72 lands serde for the service state
  types: tables do not survive a daemon restart. The kill/restart
  resume test stays `#[ignore]`d until the binary switches stores.
- A second client joins with the table's invite code: the daemon
  serves `ResolveInvite` / `JoinSession` with the same handlers as the
  cloud service, and the client side is `LocalJoinService` (above).
  There is no local play UI yet (#111).

## What is not here yet

* **The platform mDNS browser.** Record parsing and code matching
  are in `app/lib/features/local/pairing/discovery.dart` (below); the
  Android NSD / iOS Bonjour browser behind `LocalHostBrowser` belongs
  with the local play UI (#111).
* **QR scanning UI.** The payload format and decoder land here; the
  camera scanner that feeds them belongs with the local play UI
  (#111).
* **Embedded mobile host.** A phone hosting a table is #104, not this
  daemon.
