/// The production wiring for Nearby play (#111): Join nearby and
/// Create → Nearby, both landing in the lobby over the local host
/// (#575).
///
/// Home shows **Join nearby** only where [nearbyJoinBuilder] is
/// non-null: Android and iOS, the platforms with a LAN browser, a
/// camera scanner and the pinned-TLS client. Everything else (web,
/// desktop, tests) gets null and no button.
library;

import 'package:flutter/foundation.dart';
import 'package:material_ui/material_ui.dart';

import '../../api/local_tls.dart';
import '../home/create_table_page.dart';
import 'local_live_table.dart';
import 'nearby_host.dart';
import 'nearby_join_page.dart';
import 'nearby_share_page.dart';
import 'pairing/local_join.dart';
import 'pairing/local_pairing_service.dart';
import 'pairing/secure_credential_store.dart';
import 'platform/embedded_host_runner.dart';
import 'platform/platform_local_host_browser.dart';
import 'platform/platform_qr_scan.dart';

/// The builder Home uses for **Join nearby**, or null where nearby play
/// is not offered on [platform] (defaults to this device).
WidgetBuilder? nearbyJoinBuilder({TargetPlatform? platform, bool? isWeb}) {
  final target = platform ?? defaultTargetPlatform;
  if (isWeb ?? kIsWeb) return null;
  return switch (target) {
    TargetPlatform.android || TargetPlatform.iOS => buildNearbyJoinPage,
    _ => null,
  };
}

/// The Nearby join screen over the platform browser, camera scanner,
/// pinned-TLS clients and secure credential storage. A successful
/// join lands in the lobby over the paired host (#575).
Widget buildNearbyJoinPage(BuildContext context) {
  final store = LocalCredentialStore();
  LocalJoinService join(Uri endpoint, String fingerprint) => LocalJoinService(
    endpoint: endpoint,
    fingerprint: fingerprint,
    client: LocalTls.pinnedClient(fingerprint: fingerprint),
    credentialStore: store,
  );
  return NearbyJoinPage(
    browser: defaultLocalHostBrowser(),
    pairingFor: (host) => host.pairing(credentialStore: store),
    joinFor: (host) => join(host.endpoint, host.fingerprint),
    qr: NearbyQrPath(
      scan: scanLocalPairQr,
      pairingFor: (payload) => pairingFromQr(payload, credentialStore: store),
      joinFor: (payload) => join(payload.endpoint, payload.fingerprint),
    ),
    liveTableBuilderFor: (join) => localLiveTableBuilder(
      endpoint: join.endpoint,
      fingerprint: join.fingerprint,
      credentialStore: store,
    ),
  );
}

/// Create → Nearby for Home, or null where nearby play is not offered
/// on [platform] (defaults to this device).
NearbyCreateFlow? nearbyCreateFlow({TargetPlatform? platform, bool? isWeb}) {
  if (nearbyJoinBuilder(platform: platform, isWeb: isWeb) == null) {
    return null;
  }
  final store = LocalCredentialStore();
  return buildNearbyCreateFlow(
    NearbyTableCreator(runner: EmbeddedHostRunner(), credentialStore: store),
    credentialStore: store,
  );
}

/// The Create → Nearby flow over [creator]: create on this device's
/// host, then land in the lobby over it (#575), with the Nearby share
/// screen (pairing QR, host code, table code) behind Share invite.
///
/// [credentialStore] must be the store [creator] paired into, so the
/// lobby reads as the same paired principal; [clientFactory] is the
/// pinned-client seam for tests.
NearbyCreateFlow buildNearbyCreateFlow(
  NearbyTableCreator creator, {
  LocalAddressLister addresses = localNetworkAddresses,
  LocalCredentialStore? credentialStore,
  PinnedClientFactory? clientFactory,
}) => NearbyCreateFlow(
  creator: creator,
  shareBuilder: (context, table, hostName) => NearbySharePage(
    tableTitle: table.title,
    joinCode: table.joinCode,
    // Set by the create that just succeeded.
    host: creator.host!,
    addresses: addresses,
    hostName: hostName,
  ),
  liveTableBuilder: (table, hostName) => localLiveTableBuilder(
    // Set by the create that just succeeded; this device reads its
    // own host over loopback.
    endpoint: creator.host!.loopback,
    fingerprint: creator.host!.fingerprint,
    credentialStore: credentialStore,
    clientFactory: clientFactory,
    sharePageBuilder: (context) => NearbySharePage(
      tableTitle: table.title,
      joinCode: table.joinCode,
      host: creator.host!,
      addresses: addresses,
      hostName: hostName,
    ),
  ),
);
