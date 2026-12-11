/// Sign-in and guest-upgrade sheet (#88).
///
/// Opened from Home, History, a quiet prompt after a hand, or Settings
/// (`docs/user-flows.md`). Returns the player to the same screen when done
/// or cancelled, and opens [AccountCollisionScreen] if an existing account
/// already has a membership on one of the guest's tables.
library;

import 'package:dekki/core/core.dart';
import 'package:material_ui/material_ui.dart';

import 'account_auth.dart';
import 'account_collision_screen.dart';

/// Opens the sign-in flow and returns an [AccountFlowResult] once it
/// finishes or is cancelled, leaving the caller on the same screen.
Future<AccountFlowResult> showSignInFlow(
  BuildContext context, {
  required AccountController controller,
  required SignInEntryPoint entryPoint,
  ConflictDisplayResolver? conflictInfo,
  List<AccountProvider> providers = AccountProvider.values,
}) async {
  final step = await showDekkiBottomSheet<SignInStepResult>(
    context: context,
    title: controller.session.isGuest ? 'Sign in to Dekki' : 'Account',
    subtitle: entryPoint.subtitle,
    bodyBuilder: (sheetContext) => _SignInSheetBody(
      controller: controller,
      providers: providers,
      onDone: (result) => Navigator.of(sheetContext).pop(result),
    ),
  );
  if (step == null || !context.mounted) {
    return AccountFlowResult.cancelled;
  }
  switch (step) {
    case SignInStepCompleted(:final result):
      return result;
    case SignInStepCancelled():
      return AccountFlowResult.cancelled;
    case SignInStepError():
      return AccountFlowResult.cancelled;
    case SignInStepNeedsResolution():
      final resolved = await Navigator.of(context).push<AccountFlowResult>(
        MaterialPageRoute(
          builder: (_) => AccountCollisionScreen(
            controller: controller,
            conflictInfo: conflictInfo,
          ),
        ),
      );
      return resolved ?? AccountFlowResult.cancelled;
  }
}

class _SignInSheetBody extends StatefulWidget {
  const _SignInSheetBody({
    required this.controller,
    required this.providers,
    required this.onDone,
  });

  final AccountController controller;
  final List<AccountProvider> providers;
  final ValueChanged<SignInStepResult> onDone;

  @override
  State<_SignInSheetBody> createState() => _SignInSheetBodyState();
}

class _SignInSheetBodyState extends State<_SignInSheetBody> {
  AccountProvider? _busyProvider;
  String? _error;

  Future<void> _choose(AccountProvider provider) async {
    if (_busyProvider != null) return;
    setState(() {
      _busyProvider = provider;
      _error = null;
    });
    final step = await widget.controller.signInWith(provider);
    if (!mounted) return;
    switch (step) {
      case SignInStepCompleted():
      case SignInStepNeedsResolution():
      case SignInStepCancelled():
        widget.onDone(step);
      case SignInStepError(:final message):
        setState(() {
          _busyProvider = null;
          _error = message;
        });
    }
  }

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    return SingleChildScrollView(
      child: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          for (final provider in widget.providers) ...[
            FilledButton.tonalIcon(
              onPressed: _busyProvider != null ? null : () => _choose(provider),
              icon: Icon(
                provider == AccountProvider.apple
                    ? Icons.apple
                    : Icons.account_circle_outlined,
              ),
              label: Text(
                _busyProvider == provider
                    ? 'Signing in…'
                    : provider.buttonLabel,
              ),
            ),
            const SizedBox(height: 10),
          ],
          if (_error != null) ...[
            Padding(
              padding: const EdgeInsets.only(bottom: 10),
              // Live region: the error appears in place without moving
              // focus, so a screen reader must announce it (#115).
              child: Semantics(
                container: true,
                liveRegion: true,
                child: Text(
                  _error!,
                  style: theme.textTheme.bodySmall?.copyWith(
                    color: theme.colorScheme.error,
                  ),
                ),
              ),
            ),
          ],
          Text(
            'Upgrading from a guest keeps your current tables and seats.',
            style: theme.textTheme.bodySmall?.copyWith(
              color: theme.colorScheme.onSurfaceVariant,
            ),
          ),
          const SizedBox(height: 12),
          TextButton(
            onPressed: _busyProvider != null
                ? null
                : () => widget.onDone(const SignInStepCancelled()),
            child: const Text('Not now'),
          ),
        ],
      ),
    );
  }
}
