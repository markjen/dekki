/// Share invite: system share sheet, copy code and QR (#81).
///
/// Follows the mockup in `docs/ui-design.md` ("Share invite") and
/// `docs/user-flows.md`: the share sheet sends the table name, an HTTPS
/// link and the manual code; the QR encodes the same link and works for
/// Nearby tables too. The share sheet stays visible until seats fill
/// (that is the lobby's job, #87); this page shows one invite.
library;

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';
import 'package:qr_flutter/qr_flutter.dart';

import 'invite_code.dart';
import 'invite_sharing.dart';

/// Shows the invite for a table the user hosts.
///
/// [canonicalCode] is the `XXXX-XXXX` code from `CreateSession`.
/// [hostName] renders the "you" row when known.
class ShareInvitePage extends StatelessWidget {
  const ShareInvitePage({
    required this.tableTitle,
    required this.canonicalCode,
    this.hostName,
    this.sharer = const SystemInviteSharer(),
    this.linkBase,
    super.key,
  });

  final String tableTitle;
  final String canonicalCode;
  final String? hostName;
  final InviteSharer sharer;
  final Uri? linkBase;

  @override
  Widget build(BuildContext context) {
    final link = joinLinkForCode(canonicalCode, base: linkBase);
    return Scaffold(
      appBar: AppBar(title: Text(tableTitle)),
      body: Align(
        alignment: Alignment.topCenter,
        child: ConstrainedBox(
          constraints: const BoxConstraints(maxWidth: 480),
          child: ListView(
            padding: const EdgeInsets.all(24),
            shrinkWrap: true,
            children: [
              Center(
                child: Text(
                  canonicalCode,
                  style: Theme.of(context).textTheme.headlineMedium
                      ?.copyWith(letterSpacing: 2),
                  semanticsLabel: 'Invite code $canonicalCode',
                ),
              ),
              const SizedBox(height: 16),
              Row(
                children: [
                  Expanded(
                    child: FilledButton(
                      onPressed: () => sharer.shareInvite(
                        tableTitle: tableTitle,
                        canonicalCode: canonicalCode,
                        linkBase: linkBase,
                      ),
                      child: const Text('Share link'),
                    ),
                  ),
                  const SizedBox(width: 8),
                  Expanded(
                    child: FilledButton.tonal(
                      onPressed: () async {
                        await Clipboard.setData(
                          ClipboardData(text: canonicalCode),
                        );
                        if (!context.mounted) return;
                        ScaffoldMessenger.of(context).showSnackBar(
                          const SnackBar(content: Text('Code copied')),
                        );
                      },
                      child: const Text('Copy code'),
                    ),
                  ),
                ],
              ),
              const SizedBox(height: 24),
              Center(
                child: QrImageView(
                  data: link.toString(),
                  size: 200,
                  semanticsLabel: 'QR code for $link',
                ),
              ),
              const SizedBox(height: 8),
              const Center(
                child: Text('Scan to join · works for Nearby tables too'),
              ),
              if (hostName != null) ...[
                const SizedBox(height: 24),
                Card(
                  child: ListTile(
                    leading: CircleAvatar(
                      child: Text(
                        hostName!.isEmpty ? '?' : hostName!.characters.first,
                      ),
                    ),
                    title: Text('$hostName (you)'),
                    subtitle: const Text('Host'),
                  ),
                ),
              ],
            ],
          ),
        ),
      ),
    );
  }
}
