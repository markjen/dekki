/// Quiet post-hand sign-in prompt for guests (`docs/user-flows.md`, #88).
///
/// Shown between hands on the table or result view without blocking the
/// next hand. Guests can tap Sign in (returning to the same table) or
/// dismiss the prompt quietly.
library;

import 'package:material_ui/material_ui.dart';

class PostHandSignInPrompt extends StatelessWidget {
  const PostHandSignInPrompt({
    required this.onSignIn,
    required this.onDismiss,
    super.key,
  });

  final VoidCallback onSignIn;
  final VoidCallback onDismiss;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final colors = theme.colorScheme;
    return Semantics(
      container: true,
      // Announce the prompt when it appears between hands: it is
      // inserted without moving focus (quiet by design), so without a
      // live region a screen-reader guest would never learn it is
      // there. The container label merges with the message text into
      // the announced node; the actions stay separate nodes.
      liveRegion: true,
      label: 'Optional sign in prompt',
      child: Material(
        color: colors.surfaceContainerLow,
        shape: RoundedRectangleBorder(
          borderRadius: BorderRadius.circular(12),
          side: BorderSide(color: colors.outlineVariant),
        ),
        child: Padding(
          padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 10),
          child: Row(
            children: [
              Icon(
                Icons.cloud_done_outlined,
                color: colors.onSurfaceVariant,
                size: 20,
              ),
              const SizedBox(width: 10),
              Expanded(
                child: Text(
                  'Save your tables and history across devices.',
                  style: theme.textTheme.bodySmall,
                ),
              ),
              const SizedBox(width: 8),
              FilledButton.tonal(
                onPressed: onSignIn,
                child: const Text('Sign in'),
              ),
              IconButton(
                tooltip: 'Dismiss',
                icon: const Icon(Icons.close, size: 18),
                onPressed: onDismiss,
              ),
            ],
          ),
        ),
      ),
    );
  }
}
