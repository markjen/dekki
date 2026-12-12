/// Share invite: system share sheet, copy code and QR (#81).
///
/// Follows the mockup in `docs/ui-design.md` ("Share invite") and
/// `docs/user-flows.md`: the share sheet sends the table name, an HTTPS
/// link and the manual code; the QR encodes the same link and works for
/// Nearby tables too. The share sheet stays visible until seats fill
/// (that is the lobby's job, #87); this page shows one invite.
library;

import 'package:material_ui/material_ui.dart';
import 'package:qr_flutter/qr_flutter.dart';

import 'invite_clipboard.dart';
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

  Future<void> _shareLink(BuildContext context) async {
    try {
      await sharer.shareInvite(
        tableTitle: tableTitle,
        canonicalCode: canonicalCode,
        linkBase: linkBase,
      );
    } on Exception {
      if (!context.mounted) return;
      ScaffoldMessenger.of(context).showSnackBar(
        const SnackBar(
          content: Text('Couldn’t open sharing. Copy the code or try again.'),
        ),
      );
    }
  }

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
                  // Spelled group by group: the bare token is read
                  // as a word (or with the grouping dropped), so a
                  // listener cannot transcribe it (#115).
                  semanticsLabel:
                      'Invite code ${spelledInviteCode(canonicalCode)}',
                ),
              ),
              const SizedBox(height: 16),
              Row(
                children: [
                  Expanded(
                    child: FilledButton(
                      onPressed: () => _shareLink(context),
                      child: const Text('Share link'),
                    ),
                  ),
                  const SizedBox(width: 8),
                  Expanded(
                    child: FilledButton.tonal(
                      onPressed: () => copyInviteCode(context, canonicalCode),
                      child: const Text('Copy code'),
                    ),
                  ),
                ],
              ),
              const SizedBox(height: 24),
              Center(
                // A named image, not the raw join URL read out as
                // character soup (#115); the code above and the
                // caption below carry the join details. The link
                // stays on the node as its identifier — visible to
                // automation, never announced — so tests can still
                // pin which link the QR encodes (#540).
                child: Semantics(
                  container: true,
                  image: true,
                  label: 'QR code to join $tableTitle',
                  identifier: link.toString(),
                  child: ExcludeSemantics(
                    // White background, as on the Nearby pairing QR:
                    // without it the dark modules sit on the dark
                    // theme background and the code is invisible
                    // and unscannable (#731).
                    child: QrImageView(
                      data: link.toString(),
                      size: 200,
                      backgroundColor: Colors.white,
                    ),
                  ),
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
                    // The avatar initial is decoration; left in
                    // semantics it merges into the row label as a
                    // gibberish prefix ("P\nPriya (you)\nHost") for
                    // screen readers (#115), as in the lobby, Home
                    // and History rows.
                    leading: ExcludeSemantics(
                      child: CircleAvatar(
                        child: Text(
                          hostName!.isEmpty ? '?' : hostName!.characters.first,
                        ),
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
