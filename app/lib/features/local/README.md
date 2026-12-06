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
  **Scan QR code** pairs over the QR trust path instead (no SAS: the
  QR pins the host key); camera denial falls back to the typed code.
- `local_table_read_transport.dart` — table reads over a paired host
  for `TableReadSync` (`GetSession`, `ReadEvents`, head from
  `GetSession`) with the pairing credential; an unreachable host maps
  to `hostUnavailable`, which shows "Waiting for host".
- `local_invite_services.dart` — the join screen's resolver and
  joiner over a paired host.

Platform glue lives in `platform/`: the mDNS browser
(`dekki_local_discovery`) and the camera scanner (`mobile_scanner`,
unbundled ML Kit on Android).

- `nearby_route.dart` — production wiring: Home's **Join nearby**
  (Android and iOS only) opens the page over the platform browser,
  camera scanner, pinned-TLS clients and secure credential storage.

- `nearby_host.dart` — Create → Nearby: `NearbyTableCreator` starts
  the embedded host once per app run (`platform/embedded_host_runner`,
  data in the app support directory), pairs this device with it over
  loopback with the host's own code and pin, and creates the table as
  the paired principal. `nearby_share_page.dart` then shows the pairing
  QR for this device's LAN address, the host code and the table code.

Not here yet: the lobby over the local host (a local read transport), "Waiting for host", offline Resume and peek defaults.
