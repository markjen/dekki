# Running a local Dekki host

`dekki-host` is the local host daemon (#95): one authority for local
tables on your LAN, following the authority model in
[architecture.md](architecture.md). A phone or desktop runs it, nearby
clients discover it over mDNS and pair with its local code, and it
serves the same table service as the cloud host over HTTPS.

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
line with the host fingerprint, address, local code and data directory:

```json
{"event":"host_started","fingerprint":"…","address":"0.0.0.0:8443","local_code":"ABCD-EFGH","data_dir":"…"}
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

## Health

```sh
curl -k https://127.0.0.1:8443/health
```

Both `/health` and `/healthz` answer `{"status":"ok"}` without
authentication. The certificate is the host's own key, so `curl`
needs `-k` (clients pin the fingerprint instead).

## Data and identity

The data directory holds two files, both owner-only (`0600` on Unix):

- `host-key.der` — the long-lived host key pair; its SHA-256 is the
  host fingerprint. A corrupt key file is a startup error, not a
  silent re-key.
- `host.json` — the local code. Deleting it generates a fresh code on
  the next start.

Back up the data directory if the host's identity matters: there is
no recovery for a lost key.

## Current limits

- The store is in-memory until #72 lands serde for the service state
  types: tables do not survive a daemon restart. The kill/restart
  resume test stays `#[ignore]`d until the binary switches stores.
- Joining by invite and game actions are not wired yet (#60, #73).
  Today the daemon runs the lobby prelude — create, select a game,
  fund the table, ready up, start a hand, read the event log — and a
  second client can pair but cannot join until those slices land.
