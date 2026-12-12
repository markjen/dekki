/// Focused account-match collision resolution screen (#88).
///
/// Opened when signing in with an existing account finds one or more tables
/// where both the guest and the existing account are members (#66). Shows
/// both member names, their stacks and history impact, respects owner-lock
/// (`required_choice`) and mid-hand deferral (`can_resolve == false`), and
/// leaves the current hand and both memberships intact if cancelled.
library;

import 'package:dekki/api/gen/dekki/card/v1/account.pb.dart';
import 'package:material_ui/material_ui.dart';

import 'account_auth.dart';

/// Full-screen resolution flow for conflicting memberships across one or
/// more tables.
class AccountCollisionScreen extends StatefulWidget {
  const AccountCollisionScreen({
    required this.controller,
    this.conflictInfo,
    super.key,
  });

  final AccountController controller;
  final ConflictDisplayResolver? conflictInfo;

  @override
  State<AccountCollisionScreen> createState() => _AccountCollisionScreenState();
}

class _AccountCollisionScreenState extends State<AccountCollisionScreen> {
  KeepAccountLinkMembership? _selected;
  String? _selectedForKey;
  bool _submitting = false;
  String? _error;

  String _conflictKey(AccountLinkConflict conflict) =>
      '${conflict.sessionId}:${conflict.guestMemberId}:'
      '${conflict.accountMemberId}';

  KeepAccountLinkMembership? _effectiveSelection(AccountLinkConflict conflict) {
    if (conflict.hasRequiredChoice() &&
        conflict.requiredChoice !=
            KeepAccountLinkMembership
                .KEEP_ACCOUNT_LINK_MEMBERSHIP_UNSPECIFIED) {
      return conflict.requiredChoice;
    }
    final key = _conflictKey(conflict);
    if (_selectedForKey != key) {
      return null;
    }
    return _selected;
  }

  void _select(AccountLinkConflict conflict, KeepAccountLinkMembership choice) {
    if (_submitting) return;
    if (conflict.hasRequiredChoice() &&
        conflict.requiredChoice !=
            KeepAccountLinkMembership
                .KEEP_ACCOUNT_LINK_MEMBERSHIP_UNSPECIFIED &&
        conflict.requiredChoice != choice) {
      return;
    }
    setState(() {
      _selectedForKey = _conflictKey(conflict);
      _selected = choice;
      _error = null;
    });
  }

  Future<void> _confirm(AccountLinkConflict conflict) async {
    final choice = _effectiveSelection(conflict);
    if (choice == null || _submitting || !conflict.canResolve) return;
    setState(() {
      _submitting = true;
      _error = null;
    });
    final step = await widget.controller.resolveConflict(
      conflict: conflict,
      keep: choice,
    );
    if (!mounted) return;
    switch (step) {
      case SignInStepCompleted(:final result):
        Navigator.of(context).pop(result);
      case SignInStepNeedsResolution():
        setState(() {
          _submitting = false;
          _selected = null;
          _selectedForKey = null;
        });
      case SignInStepCancelled():
        Navigator.of(context).pop(AccountFlowResult.cancelled);
      case SignInStepError(:final message):
        setState(() {
          _submitting = false;
          _error = message;
        });
    }
  }

  Future<void> _refresh() async {
    if (_submitting) return;
    setState(() {
      _submitting = true;
      _error = null;
    });
    final step = await widget.controller.refreshPendingLink();
    if (!mounted) return;
    switch (step) {
      case SignInStepCompleted(:final result):
        Navigator.of(context).pop(result);
      case SignInStepNeedsResolution():
        setState(() {
          _submitting = false;
        });
      case SignInStepCancelled():
        Navigator.of(context).pop(AccountFlowResult.cancelled);
      case SignInStepError(:final message):
        setState(() {
          _submitting = false;
          _error = message;
        });
    }
  }

  void _cancel() {
    // While a resolve/refresh is in flight its outcome decides the
    // flow; cancelling now would report a cancellation (and drop
    // the pending link) while the server may already have applied
    // the choice. The buttons are disabled while submitting; this
    // also covers the system back gesture via PopScope (#88).
    if (_submitting) return;
    widget.controller.cancelPendingLink();
    Navigator.of(context).pop(AccountFlowResult.cancelled);
  }

  @override
  Widget build(BuildContext context) {
    return PopScope(
      canPop: false,
      onPopInvokedWithResult: (didPop, _) {
        if (!didPop) _cancel();
      },
      child: Scaffold(
        appBar: AppBar(
          leading: IconButton(
            tooltip: 'Cancel',
            icon: const Icon(Icons.close),
            onPressed: _submitting ? null : _cancel,
          ),
          title: const Text('Choose which seat to keep'),
        ),
        body: ListenableBuilder(
          listenable: widget.controller,
          builder: (context, _) {
            final pending = widget.controller.pendingLink;
            final theme = Theme.of(context);
            if (pending == null) {
              return const Center(
                child: Padding(
                  padding: EdgeInsets.all(24),
                  child: Text('No membership conflicts need your choice.'),
                ),
              );
            }
            if (pending.status.conflicts.isEmpty) {
              return Align(
                alignment: Alignment.topCenter,
                child: ConstrainedBox(
                  constraints: const BoxConstraints(maxWidth: 640),
                  child: ListView(
                    padding: const EdgeInsets.all(16),
                    children: [
                      Text(
                        'Finishing account link',
                        style: theme.textTheme.headlineSmall,
                      ),
                      const SizedBox(height: 8),
                      Text(
                        'Your tables are being linked. Check again in a moment, or cancel to return to your table.',
                        style: theme.textTheme.bodyMedium,
                      ),
                      if (_error != null) ...[
                        const SizedBox(height: 12),
                        Text(
                          _error!,
                          style: theme.textTheme.bodySmall?.copyWith(
                            color: theme.colorScheme.error,
                          ),
                        ),
                      ],
                      const SizedBox(height: 20),
                      FilledButton.tonal(
                        onPressed: _submitting ? null : _refresh,
                        child: Text(_submitting ? 'Checking…' : 'Check again'),
                      ),
                      const SizedBox(height: 8),
                      OutlinedButton(
                        onPressed: _submitting ? null : _cancel,
                        child: const Text('Cancel and return to table'),
                      ),
                    ],
                  ),
                ),
              );
            }
            final conflicts = pending.status.conflicts;
            final conflict = conflicts.first;
            final info = widget.conflictInfo?.call(conflict);
            final tableTitle = (info?.tableTitle.isNotEmpty ?? false)
                ? info!.tableTitle
                : 'This table';
            final guestName = (info?.guestMemberName.isNotEmpty ?? false)
                ? info!.guestMemberName
                : 'Guest seat';
            final accountName = (info?.accountMemberName.isNotEmpty ?? false)
                ? info!.accountMemberName
                : 'Account seat';
            final selection = _effectiveSelection(conflict);
            final requiredChoice =
                conflict.hasRequiredChoice() &&
                    conflict.requiredChoice !=
                        KeepAccountLinkMembership
                            .KEEP_ACCOUNT_LINK_MEMBERSHIP_UNSPECIFIED
                ? conflict.requiredChoice
                : null;
            final warningColor = theme.colorScheme.tertiary;

            return Align(
              alignment: Alignment.topCenter,
              child: ConstrainedBox(
                constraints: const BoxConstraints(maxWidth: 640),
                child: ListView(
                  padding: const EdgeInsets.all(16),
                  children: [
                    if (conflicts.length > 1)
                      Padding(
                        padding: const EdgeInsets.only(bottom: 8),
                        child: Text(
                          '1 of ${conflicts.length} tables with two memberships',
                          style: theme.textTheme.labelMedium?.copyWith(
                            color: theme.colorScheme.primary,
                          ),
                        ),
                      ),
                    Text(tableTitle, style: theme.textTheme.headlineSmall),
                    const SizedBox(height: 8),
                    Text(
                      'Both this phone’s guest and your ${pending.targetSession.provider?.label ?? 'existing'} account are members of this table. Pick which membership to keep.',
                      style: theme.textTheme.bodyMedium,
                    ),
                    const SizedBox(height: 12),
                    Text(
                      'The other membership is retired when you confirm. Past hands stay in table history, and both memberships stay untouched until you confirm.',
                      style: theme.textTheme.bodySmall?.copyWith(
                        color: theme.colorScheme.onSurfaceVariant,
                      ),
                    ),
                    if (!conflict.canResolve) ...[
                      const SizedBox(height: 16),
                      Container(
                        padding: const EdgeInsets.all(12),
                        decoration: BoxDecoration(
                          color: warningColor.withValues(alpha: 0.14),
                          borderRadius: BorderRadius.circular(12),
                          border: Border.all(color: warningColor),
                        ),
                        child: Row(
                          crossAxisAlignment: CrossAxisAlignment.start,
                          children: [
                            Icon(Icons.hourglass_top, color: warningColor),
                            const SizedBox(width: 12),
                            Expanded(
                              child: Column(
                                crossAxisAlignment: CrossAxisAlignment.start,
                                children: [
                                  Text(
                                    'Hand in progress',
                                    style: theme.textTheme.titleSmall,
                                  ),
                                  const SizedBox(height: 4),
                                  Text(
                                    'Finish the current hand before choosing. Your hand and both memberships stay intact until this resolves.',
                                    style: theme.textTheme.bodySmall,
                                  ),
                                ],
                              ),
                            ),
                          ],
                        ),
                      ),
                    ],
                    const SizedBox(height: 16),
                    _MembershipOptionCard(
                      badge: 'Guest on this phone',
                      memberName: guestName,
                      stack: info?.guestStack,
                      handsPlayed: info?.guestHandsPlayed,
                      selected:
                          selection ==
                          KeepAccountLinkMembership
                              .KEEP_ACCOUNT_LINK_MEMBERSHIP_GUEST,
                      lockedOut:
                          requiredChoice ==
                          KeepAccountLinkMembership
                              .KEEP_ACCOUNT_LINK_MEMBERSHIP_ACCOUNT,
                      requiredNote:
                          requiredChoice ==
                              KeepAccountLinkMembership
                                  .KEEP_ACCOUNT_LINK_MEMBERSHIP_GUEST
                          ? 'Table owner must be kept.'
                          : null,
                      onTap: () => _select(
                        conflict,
                        KeepAccountLinkMembership
                            .KEEP_ACCOUNT_LINK_MEMBERSHIP_GUEST,
                      ),
                    ),
                    const SizedBox(height: 12),
                    _MembershipOptionCard(
                      badge:
                          'Existing ${pending.targetSession.provider?.label ?? 'account'}',
                      memberName: accountName,
                      stack: info?.accountStack,
                      handsPlayed: info?.accountHandsPlayed,
                      selected:
                          selection ==
                          KeepAccountLinkMembership
                              .KEEP_ACCOUNT_LINK_MEMBERSHIP_ACCOUNT,
                      lockedOut:
                          requiredChoice ==
                          KeepAccountLinkMembership
                              .KEEP_ACCOUNT_LINK_MEMBERSHIP_GUEST,
                      requiredNote:
                          requiredChoice ==
                              KeepAccountLinkMembership
                                  .KEEP_ACCOUNT_LINK_MEMBERSHIP_ACCOUNT
                          ? 'Table owner must be kept.'
                          : null,
                      onTap: () => _select(
                        conflict,
                        KeepAccountLinkMembership
                            .KEEP_ACCOUNT_LINK_MEMBERSHIP_ACCOUNT,
                      ),
                    ),
                    if (_error != null) ...[
                      const SizedBox(height: 12),
                      Text(
                        _error!,
                        style: theme.textTheme.bodySmall?.copyWith(
                          color: theme.colorScheme.error,
                        ),
                      ),
                    ],
                    const SizedBox(height: 20),
                    if (!conflict.canResolve)
                      FilledButton.tonal(
                        onPressed: _submitting ? null : _refresh,
                        child: Text(_submitting ? 'Checking…' : 'Check again'),
                      )
                    else
                      FilledButton(
                        onPressed: (selection == null || _submitting)
                            ? null
                            : () => _confirm(conflict),
                        child: Text(
                          _submitting
                              ? 'Saving choice…'
                              : 'Keep selected membership',
                        ),
                      ),
                    const SizedBox(height: 8),
                    OutlinedButton(
                      onPressed: _submitting ? null : _cancel,
                      child: const Text('Cancel and return to table'),
                    ),
                  ],
                ),
              ),
            );
          },
        ),
      ),
    );
  }
}

class _MembershipOptionCard extends StatelessWidget {
  const _MembershipOptionCard({
    required this.badge,
    required this.memberName,
    required this.selected,
    required this.lockedOut,
    required this.onTap,
    this.stack,
    this.handsPlayed,
    this.requiredNote,
  });

  final String badge;
  final String memberName;
  final int? stack;
  final int? handsPlayed;
  final bool selected;
  final bool lockedOut;
  final String? requiredNote;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final colors = theme.colorScheme;
    final borderColor = selected ? colors.primary : colors.outlineVariant;
    final stackText = stack != null
        ? '${_formatStack(stack!)} chips'
        : 'Score-only table';
    final historyText = switch (handsPlayed) {
      null => 'Past hands stay in table history',
      0 => 'No hands played yet',
      1 => '1 hand in table history',
      final count => '$count hands in table history',
    };

    return Semantics(
      selected: selected,
      enabled: !lockedOut,
      button: true,
      child: Material(
        color: selected
            ? colors.primaryContainer.withValues(alpha: 0.35)
            : colors.surfaceContainerLow,
        shape: RoundedRectangleBorder(
          borderRadius: BorderRadius.circular(14),
          side: BorderSide(color: borderColor, width: selected ? 2 : 1),
        ),
        child: InkWell(
          borderRadius: BorderRadius.circular(14),
          onTap: lockedOut ? null : onTap,
          child: Opacity(
            opacity: lockedOut ? 0.55 : 1,
            child: Padding(
              padding: const EdgeInsets.all(16),
              child: Row(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Icon(
                    selected
                        ? Icons.radio_button_checked
                        : Icons.radio_button_unchecked,
                    color: selected ? colors.primary : colors.onSurfaceVariant,
                  ),
                  const SizedBox(width: 12),
                  Expanded(
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        Text(
                          badge,
                          style: theme.textTheme.labelMedium?.copyWith(
                            color: colors.onSurfaceVariant,
                          ),
                        ),
                        const SizedBox(height: 2),
                        Text(memberName, style: theme.textTheme.titleMedium),
                        const SizedBox(height: 6),
                        Text(
                          '$stackText · $historyText',
                          style: theme.textTheme.bodySmall,
                        ),
                        if (requiredNote != null) ...[
                          const SizedBox(height: 6),
                          Text(
                            requiredNote!,
                            style: theme.textTheme.labelSmall?.copyWith(
                              color: colors.primary,
                            ),
                          ),
                        ],
                      ],
                    ),
                  ),
                ],
              ),
            ),
          ),
        ),
      ),
    );
  }
}

String _formatStack(int amount) {
  final sign = amount < 0 ? '-' : '';
  final digits = amount.abs().toString();
  final buffer = StringBuffer(sign);
  for (var i = 0; i < digits.length; i++) {
    if (i > 0 && (digits.length - i) % 3 == 0) {
      buffer.write(',');
    }
    buffer.write(digits[i]);
  }
  return buffer.toString();
}
