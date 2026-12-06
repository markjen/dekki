Local LAN host pairing and Nearby play UI (owned by #111).

Pairing protocol implementation lives in `pairing/` (#103): the QR
payload, the short authentication string, the pinned-TLS client
(`lib/api/local_tls.dart`), the pairing service with secure
credential storage, discovery record parsing and code matching, and
the join client for a paired host.

Screens:

- `nearby_join_page.dart` — join a nearby table: type the host's
  local code, pick from the hosts advertising it, compare the pairing
  code (SAS) with the host screen, pair, then join with the table's
  invite code on the existing join screen. Discovery denial and
  devices without discovery fall back to the QR path.
- `local_invite_services.dart` — the join screen's resolver and
  joiner over a paired host.

Not here yet: the platform mDNS browser behind `LocalHostBrowser`,
the QR scanner, the route into this page, Create → Nearby with the
embedded host, "Waiting for host", offline Resume and peek defaults.
