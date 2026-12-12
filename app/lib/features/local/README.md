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
  If no host advertising the typed code appears within the search
  wait (client isolation, another network, wrong code), the screen
  explains that, offers the QR path and a retry, and keeps browsing
  so a late host still lists. Leaving the search — Back, Change
  code, a QR outcome, or pairing — stops browsing; closing the
  scanner does not, so a late host still lists behind the fallback.
  Cancelling while the pairing code loads returns to the host list
  (browsing continues) and the abandoned attempt's late answer or
  failure is ignored, so a hung host cannot trap the player.
- `local_table_read_transport.dart` — table reads and commands over a
  paired host for `TableReadSync`/`TableCommandSync` (`GetSession`,
  `ReadEvents`, head from `GetSession`, `ApplyCommand`) with the
  pairing credential; an unreachable host maps to `hostUnavailable`,
  which shows "Waiting for host".
- `local_live_table.dart` — the lobby/table page over the paired host
  (#575): Create → Nearby and Join nearby land there (marked Nearby,
  so hold-to-peek applies), with the Nearby share screen behind the
  creator's Share invite.
- `local_invite_services.dart` — the join screen's resolver and
  joiner over a paired host.
- `local_resume.dart` — offline Resume (#576): when Home's cloud
  Recent tables list is unavailable, Home lists this device's hosted
  tables (`ListMySessions` against the embedded host, as the paired
  principal) and Resume reopens one in the lobby over the local
  transport, starting the host first if needed.

Platform glue lives in `platform/`: the mDNS browser
(`dekki_local_discovery`) and the camera scanner (`mobile_scanner`,
unbundled ML Kit on Android).

- `nearby_route.dart` — production wiring: Home's **Join nearby**
  (Android and iOS only) opens the page over the platform browser,
  camera scanner, pinned-TLS clients and secure credential storage;
  `nearbyFlows()` builds Create → Nearby and offline Resume over the
  app run's one embedded-host runner.

- `nearby_host.dart` — Create → Nearby: `NearbyTableCreator` starts
  the embedded host once per app run (`platform/embedded_host_runner`,
  data in the app support directory), pairs this device with it over
  loopback with the host's own code and pin, and creates the table as
  the paired principal. The creator lands in the lobby over the host;
  `nearby_share_page.dart` (pairing QR for this device's LAN address,
  host code, table code) is behind the lobby's Share invite.
