/// Share a Nearby table (#111): the pairing QR, the host code and the
/// table code, after Create → Nearby started the embedded host.
///
/// Nearby players open **Join nearby** and either scan the QR (which
/// pins this host) or type the host code to find it on the network.
/// Once paired they join with the table code, as online. When this
/// device has no LAN address (Wi-Fi off), the page says so instead of
/// showing a QR nobody can reach.
library;

import 'dart:async';

import 'package:material_ui/material_ui.dart';
import 'package:qr_flutter/qr_flutter.dart';

import '../join/invite_clipboard.dart';
import '../join/invite_code.dart';
import 'nearby_host.dart';

/// Lists this device's LAN addresses, most likely first.
typedef LocalAddressLister = Future<List<String>> Function();

/// The share screen for a Nearby table.
class NearbySharePage extends StatefulWidget {
  const NearbySharePage({
    required this.tableTitle,
    required this.joinCode,
    required this.host,
    required this.addresses,
    this.hostName,
    super.key,
  });

  final String tableTitle;

  /// The table's invite code, typed on the join screen after pairing.
  final String joinCode;

  /// The running host.
  final LocalHostInfo host;

  /// Lists this device's LAN addresses for the QR.
  final LocalAddressLister addresses;

  /// The creator's display name, shown as the host row.
  final String? hostName;

  @override
  State<NearbySharePage> createState() => _NearbySharePageState();
}

class _NearbySharePageState extends State<NearbySharePage> {
  late Future<List<String>> _addresses;

  @override
  void initState() {
    super.initState();
    _addresses = widget.addresses();
  }

  void _retry() {
    final next = widget.addresses();
    setState(() {
      _addresses = next;
    });
  }

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    return Scaffold(
      appBar: AppBar(title: Text(widget.tableTitle)),
      body: Align(
        alignment: Alignment.topCenter,
        child: ConstrainedBox(
          constraints: const BoxConstraints(maxWidth: 480),
          child: ListView(
            padding: const EdgeInsets.all(24),
            children: [
              const Text(
                'Nearby players tap Join nearby, then scan this code. '
                'Everyone needs to be on the same Wi-Fi.',
              ),
              const SizedBox(height: 16),
              FutureBuilder<List<String>>(
                future: _addresses,
                builder: (context, snapshot) {
                  if (snapshot.connectionState != ConnectionState.done) {
                    // Named live region, not a bare spinner, so a
                    // screen reader announces what is loading (#115),
                    // as the History and Home loading states do.
                    return Center(
                      child: Semantics(
                        container: true,
                        liveRegion: true,
                        label: 'Loading the pairing QR code',
                        excludeSemantics: true,
                        child: const CircularProgressIndicator(),
                      ),
                    );
                  }
                  final addresses = snapshot.data ?? const <String>[];
                  if (addresses.isEmpty) {
                    return Column(
                      key: const ValueKey('nearby-share-no-network'),
                      children: [
                        const Text(
                          'This device is not on a local network. Turn on '
                          'Wi-Fi so nearby players can find this table.',
                        ),
                        TextButton(
                          onPressed: _retry,
                          child: const Text('Check again'),
                        ),
                      ],
                    );
                  }
                  final payload = widget.host.qrFor(addresses.first).encode();
                  return Center(
                    // A named image, not the QR widget's bare
                    // "qr code" default with no image flag (#115);
                    // the instructions above and the codes below
                    // carry the pairing details. The payload stays
                    // on the node as its identifier — visible to
                    // automation, never announced — so tests can
                    // still pin which payload the QR encodes, as on
                    // the Share invite page (#652).
                    child: Semantics(
                      container: true,
                      image: true,
                      label: 'Pairing QR code for ${widget.tableTitle}',
                      identifier: payload,
                      child: ExcludeSemantics(
                        child: QrImageView(
                          key: const ValueKey('nearby-share-qr'),
                          data: payload,
                          size: 220,
                          backgroundColor: Colors.white,
                        ),
                      ),
                    ),
                  );
                },
              ),
              const SizedBox(height: 24),
              _CodeRow(
                label: 'Host code',
                help: 'To find this table without scanning',
                code: widget.host.localCode,
                valueKey: const ValueKey('nearby-share-host-code'),
              ),
              const SizedBox(height: 12),
              _CodeRow(
                label: 'Table code',
                help: 'To join once paired',
                code: widget.joinCode,
                valueKey: const ValueKey('nearby-share-table-code'),
              ),
              if (widget.hostName case final name?) ...[
                const SizedBox(height: 24),
                // A heading, so screen-reader heading navigation
                // can reach the section (#115), as in Home and
                // Settings.
                Semantics(
                  header: true,
                  child: Text('Players', style: theme.textTheme.titleSmall),
                ),
                ListTile(
                  leading: const Icon(Icons.person),
                  title: Text('$name (you)'),
                  subtitle: const Text('Host'),
                ),
              ],
            ],
          ),
        ),
      ),
    );
  }
}

class _CodeRow extends StatelessWidget {
  const _CodeRow({
    required this.label,
    required this.help,
    required this.code,
    required this.valueKey,
  });

  final String label;
  final String help;
  final String code;
  final Key valueKey;

  @override
  Widget build(BuildContext context) => ListTile(
    contentPadding: EdgeInsets.zero,
    title: Text(label),
    subtitle: Text(help),
    trailing: Row(
      mainAxisSize: MainAxisSize.min,
      children: [
        Text(
          code,
          key: valueKey,
          style: Theme.of(context).textTheme.titleMedium,
          // Spelled group by group inside the merged row stop: the
          // bare token is read as a word (or with the grouping
          // dropped), so a listener cannot transcribe it (#115),
          // as on the Share invite page (#652). The row title
          // already names which code this is.
          semanticsLabel: spelledInviteCode(code),
        ),
        IconButton(
          tooltip: 'Copy $label',
          icon: const Icon(Icons.copy),
          onPressed: () => unawaited(copyInviteCode(context, code)),
        ),
      ],
    ),
  );
}
