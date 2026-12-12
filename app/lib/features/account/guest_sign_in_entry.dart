/// Quiet guest sign-in entry point for Home and History (#88).
///
/// Shown only while the player is a guest and at least one provider
/// is enabled and configured for the build (the same gating as the
/// Settings account row); the app decides visibility and what
/// [onSignIn] opens, so this widget never offers a sign-in that
/// cannot complete. Unlike the post-hand prompt it is a persistent
/// entry point, not an inserted announcement, so it carries no live
/// region and no dismiss action.
library;

import 'package:material_ui/material_ui.dart';

class GuestSignInEntry extends StatelessWidget {
  const GuestSignInEntry({required this.onSignIn, super.key});

  final VoidCallback onSignIn;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final colors = theme.colorScheme;
    return Material(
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
                'Playing as a guest. Sign in to keep your tables '
                'and history across devices.',
                style: theme.textTheme.bodySmall,
              ),
            ),
            const SizedBox(width: 8),
            FilledButton.tonal(
              onPressed: onSignIn,
              child: const Text('Sign in'),
            ),
          ],
        ),
      ),
    );
  }
}
