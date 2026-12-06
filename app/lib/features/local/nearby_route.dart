/// The production wiring for the Nearby join screen (#111).
///
/// Home shows **Join nearby** only where [nearbyJoinBuilder] is
/// non-null: Android and iOS, the platforms with a LAN browser, a
/// camera scanner and the pinned-TLS client. Everything else (web,
/// desktop, tests) gets null and no button.
library;

import 'package:flutter/foundation.dart';
import 'package:material_ui/material_ui.dart';

import '../../api/local_tls.dart';
import 'nearby_join_page.dart';
import 'pairing/local_join.dart';
import 'pairing/local_pairing_service.dart';
import 'pairing/secure_credential_store.dart';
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
/// pinned-TLS clients and secure credential storage.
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
  );
}
