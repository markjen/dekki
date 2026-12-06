/// Discovering local hosts on the LAN (#103).
///
/// A host advertises `_dekki._tcp` over mDNS/DNS-SD
/// (`crates/host/src/mdns.rs`) with three TXT records: `v` (the
/// protocol version), `code` (the local code, `ABCD-EFGH`) and `fp`
/// (the host fingerprint). A platform browser reports each service
/// instance it resolves as a [LocalServiceRecord]. This file turns
/// those records into [DiscoveredLocalHost]s and matches them to the
/// code the user typed.
///
/// Discovery only finds candidates. Anyone on the LAN can advertise
/// any code and fingerprint, so a discovered host is never trusted on
/// its advertisement: [DiscoveredLocalHost.pairing] starts a
/// [LocalPairingTrust.discovered] attempt, which pins the advertised
/// fingerprint and requires the user to confirm the short
/// authentication string on both screens before the code is sent.
///
/// The platform browser (Android NSD, iOS Bonjour) plugs in behind
/// [LocalHostBrowser]; it is not chosen here.
library;

import '../../join/invite_code.dart';
import 'local_pairing_service.dart';
import 'sas.dart';
import 'secure_credential_store.dart';

/// The DNS-SD service type local hosts advertise.
const localServiceType = '_dekki._tcp';

/// The TXT `v` value this client understands.
const localTxtVersion = '1';

/// One resolved `_dekki._tcp` service instance, as a platform browser
/// reports it: the instance name, the resolved address and port, and
/// the TXT records.
final class LocalServiceRecord {
  /// Creates a record.
  const LocalServiceRecord({
    required this.name,
    required this.host,
    required this.port,
    required this.txt,
  });

  /// The DNS-SD instance name.
  final String name;

  /// The resolved address: an IPv4 or IPv6 literal, or a host name.
  final String host;

  /// The resolved port.
  final int port;

  /// The TXT records, key to value.
  final Map<String, String> txt;
}

/// A platform mDNS browser for [localServiceType].
abstract interface class LocalHostBrowser {
  /// Resolved service instances, as they are found. The stream ends
  /// when browsing stops.
  Stream<LocalServiceRecord> browse();
}

/// A local host found by discovery: a candidate to pair with, never an
/// authenticated one.
final class DiscoveredLocalHost {
  const DiscoveredLocalHost._({
    required this.name,
    required this.host,
    required this.port,
    required this.fingerprint,
    required this.code,
  });

  /// Reads a host from [record], or returns `null` when the record is
  /// not a usable `_dekki._tcp` advertisement: an unknown `v`, a
  /// malformed `fp`, a `code` that does not parse, an empty address or
  /// a port out of range. Unknown TXT keys are ignored.
  static DiscoveredLocalHost? fromRecord(LocalServiceRecord record) {
    if (record.txt['v'] != localTxtVersion) return null;
    final fingerprint = record.txt['fp'];
    if (fingerprint == null || !isValidFingerprint(fingerprint)) return null;
    final rawCode = record.txt['code'];
    final code = rawCode == null ? null : normalizeInviteCode(rawCode);
    if (code == null) return null;
    final host = record.host.trim();
    if (host.isEmpty || record.port <= 0 || record.port > 65535) return null;
    return DiscoveredLocalHost._(
      name: record.name,
      host: host,
      port: record.port,
      fingerprint: fingerprint,
      code: code,
    );
  }

  /// The DNS-SD instance name, for display.
  final String name;

  /// The resolved address.
  final String host;

  /// The resolved port.
  final int port;

  /// The advertised fingerprint. Unverified until the SAS is confirmed.
  final String fingerprint;

  /// The advertised local code, normalized (`ABCD-EFGH`).
  final String code;

  /// The HTTPS endpoint. An IPv6 literal is bracketed.
  Uri get endpoint {
    final literal = host.contains(':') && !host.startsWith('[')
        ? '[$host]'
        : host;
    return Uri.parse('https://$literal:$port');
  }

  /// Whether the user's [typed] code is this host's advertised code,
  /// after the same normalization the host applies.
  bool matchesCode(String typed) => normalizeInviteCode(typed) == code;

  /// Starts a pairing attempt with this host on the discovery trust
  /// path: the advertised fingerprint is pinned, and the SAS must be
  /// confirmed before [LocalPairingService.pair] sends the code.
  LocalPairingService pairing({
    PinnedClientFactory? clientFactory,
    LocalCredentialStore? credentialStore,
  }) => LocalPairingService(
    endpoint: endpoint,
    fingerprint: fingerprint,
    trust: LocalPairingTrust.discovered,
    clientFactory: clientFactory,
    credentialStore: credentialStore,
  );

  @override
  bool operator ==(Object other) =>
      other is DiscoveredLocalHost &&
      other.host == host &&
      other.port == port &&
      other.fingerprint == fingerprint &&
      other.code == code;

  @override
  int get hashCode => Object.hash(host, port, fingerprint, code);
}

/// The discovered hosts advertising the code the user [typed], once
/// each, in the order first seen.
///
/// More than one match is possible (an impostor can advertise the same
/// code), so the caller shows every match and the SAS decides which
/// host is real. A code that does not parse matches nothing.
List<DiscoveredLocalHost> hostsForCode(
  Iterable<LocalServiceRecord> records,
  String typed,
) {
  if (normalizeInviteCode(typed) == null) return const [];
  final seen = <DiscoveredLocalHost>{};
  final matches = <DiscoveredLocalHost>[];
  for (final record in records) {
    final host = DiscoveredLocalHost.fromRecord(record);
    if (host == null || !host.matchesCode(typed)) continue;
    if (seen.add(host)) matches.add(host);
  }
  return matches;
}
