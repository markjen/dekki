/// The Block / Unblock player entry shared by the player details
/// sheets (#71): the table screen's seat sheet while a hand runs and
/// the lobby's member sheet between hands.
///
/// Blocking is per-account, not per-table: it hides the member from
/// the viewer's Recent tables and refuses shared new tables in either
/// direction, never removes anyone already seated, and the blocked
/// member is not told. The entry's label comes from
/// `MemberView.blockedByViewer`, so only the viewer's own blocks are
/// ever shown.
library;

import 'package:material_ui/material_ui.dart';

import '../../api/gen/dekki/card/v1/table.pb.dart';

/// Blocks ([blocked] true) or unblocks ([blocked] false) another
/// player for the viewer. The live table page passes
/// `BlockMemberSubmitter.call` (see `block_member_submitter.dart`).
typedef BlockPlayerHandler = Future<void> Function({
  required String sessionId,
  required String memberId,
  required bool blocked,
});

/// The "Block player" / "Unblock player" button for [member]'s
/// details sheet, or null when the host did not wire a block handler
/// or [member] is the viewer: players do not block themselves.
///
/// Tapping pops the sheet, asks for confirmation (blocking changes
/// what the viewer sees and who they can share new tables with), then
/// files through [onBlockPlayer] and reports the outcome in a snack
/// bar on [context], which must be the screen behind the sheet so it
/// outlives the pop.
Widget? blockMemberAction({
  required BuildContext context,
  required String sessionId,
  required String viewerMemberId,
  required MemberView member,
  required BlockPlayerHandler? onBlockPlayer,
}) {
  if (onBlockPlayer == null) return null;
  if (member.memberId == viewerMemberId) return null;
  final blocked = member.blockedByViewer;
  return OutlinedButton(
    onPressed: () async {
      Navigator.of(context).pop();
      final confirmed = await showDialog<bool>(
        context: context,
        builder: (context) => AlertDialog(
          title: Semantics(
            header: true,
            child: Text(
              blocked
                  ? 'Unblock ${member.displayName}?'
                  : 'Block ${member.displayName}?',
            ),
          ),
          content: Text(
            blocked
                ? 'You will see tables with ${member.displayName} in '
                      'your Recent tables again, and you can share new '
                      'tables.'
                : '${member.displayName} will be hidden from your '
                      'Recent tables, and neither of you can join a new '
                      'table where the other is already a member. '
                      'Nobody is removed from this table, and '
                      '${member.displayName} is not told.',
          ),
          actions: [
            TextButton(
              onPressed: () => Navigator.of(context).pop(false),
              child: const Text('Cancel'),
            ),
            FilledButton(
              onPressed: () => Navigator.of(context).pop(true),
              child: Text(blocked ? 'Unblock' : 'Block'),
            ),
          ],
        ),
      );
      if (confirmed != true || !context.mounted) return;
      try {
        await onBlockPlayer(
          sessionId: sessionId,
          memberId: member.memberId,
          blocked: !blocked,
        );
      } catch (_) {
        if (!context.mounted) return;
        ScaffoldMessenger.of(context).showSnackBar(
          SnackBar(
            content: Text(
              blocked
                  ? 'Couldn’t unblock ${member.displayName}. Try again.'
                  : 'Couldn’t block ${member.displayName}. Try again.',
            ),
          ),
        );
        return;
      }
      if (!context.mounted) return;
      ScaffoldMessenger.of(context).showSnackBar(
        SnackBar(
          content: Text(
            blocked
                ? '${member.displayName} unblocked.'
                : '${member.displayName} blocked.',
          ),
        ),
      );
    },
    child: Text(blocked ? 'Unblock player' : 'Block player'),
  );
}
