import 'package:material_ui/material_ui.dart';

/// The explicit confirmation before an account is deleted (#97).
///
/// The copy states what deletion does (privacy-data.md §3): it retires
/// the membership on every table, replaces the name with "Deleted
/// player" in other players' history, and deletes the sign-in
/// credentials after the last table retires. A hand in progress
/// finishes first. Returns true when the user confirms, false otherwise.
///
/// The title is a heading so a screen reader user can jump to the
/// question before the consequences are read.
class DeleteAccountDialog extends StatelessWidget {
  const DeleteAccountDialog({super.key});

  @override
  Widget build(BuildContext context) {
    return AlertDialog(
      title: Semantics(header: true, child: const Text('Delete your account?')),
      content: const Text(
        'This retires your membership on every table and replaces your '
        'name with "Deleted player" in other players\u2019 history. Your '
        'sign-in credentials are deleted after the last table retires. '
        'A hand in progress finishes first. This can\u2019t be undone.',
      ),
      actions: [
        TextButton(
          onPressed: () => Navigator.of(context).pop(false),
          child: const Text('Cancel'),
        ),
        TextButton(
          onPressed: () => Navigator.of(context).pop(true),
          style: TextButton.styleFrom(
            foregroundColor: Theme.of(context).colorScheme.error,
          ),
          child: const Text('Delete my account'),
        ),
      ],
    );
  }
}

/// Show [DeleteAccountDialog]; true when the user confirms.
Future<bool> showDeleteAccountDialog(BuildContext context) async {
  final confirmed = await showDialog<bool>(
    context: context,
    builder: (context) => const DeleteAccountDialog(),
  );
  return confirmed ?? false;
}

/// The explicit confirmation before guest data is cleared from this
/// device (#97, privacy-data.md §5). Returns true when the user
/// confirms, false otherwise.
class ClearGuestDataDialog extends StatelessWidget {
  const ClearGuestDataDialog({super.key});

  @override
  Widget build(BuildContext context) {
    return AlertDialog(
      title: Semantics(header: true, child: const Text('Clear guest data?')),
      content: const Text(
        'This removes the guest data stored on this phone. Tables hosted '
        'on this phone keep their history. This can\u2019t be undone.',
      ),
      actions: [
        TextButton(
          onPressed: () => Navigator.of(context).pop(false),
          child: const Text('Cancel'),
        ),
        TextButton(
          onPressed: () => Navigator.of(context).pop(true),
          style: TextButton.styleFrom(
            foregroundColor: Theme.of(context).colorScheme.error,
          ),
          child: const Text('Clear guest data'),
        ),
      ],
    );
  }
}

/// Show [ClearGuestDataDialog]; true when the user confirms.
Future<bool> showClearGuestDataDialog(BuildContext context) async {
  final confirmed = await showDialog<bool>(
    context: context,
    builder: (context) => const ClearGuestDataDialog(),
  );
  return confirmed ?? false;
}
