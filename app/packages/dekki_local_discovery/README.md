# dekki_local_discovery

Browses the local network for Dekki hosts (`_dekki._tcp`) with the
platform's own service discovery (#562):

- **Android:** `NsdManager`, holding a Wi-Fi multicast lock while
  browsing. It needs the install-time permissions `INTERNET`,
  `ACCESS_WIFI_STATE` and `CHANGE_WIFI_MULTICAST_STATE`, which are
  declared in this plugin's manifest.
- **iOS:** `NWBrowser` with TXT records. The app's `Info.plist` must
  list `_dekki._tcp` under `NSBonjourServices` and carry
  `NSLocalNetworkUsageDescription`. A refused local-network permission
  ends the stream with `LocalNetworkPermissionDenied`.

`browseServices('_dekki._tcp')` streams `DiscoveredService`s (name,
address, port and TXT records) until the subscription is cancelled.
The app adapts them to its `LocalHostBrowser` seam in
`app/lib/features/local/platform/`.

No third-party dependency: pure-Dart `multicast_dns` needs the
restricted multicast entitlement on iOS, and the wrappers on pub.dev
add unreviewed native code for what is about 150 lines per platform.

Binary-size impact: negligible (estimated) — no new dependencies or
assets, about 150 lines of native code per platform, adding only a few
kilobytes of compiled code to each platform binary.
