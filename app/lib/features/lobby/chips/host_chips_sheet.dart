/// Host chips sheet: adjust stacks, set the default stack, and bulk
/// top-up with a review step (#100, over the #63 engine).
///
/// Renders the "Host: adjust chips" mockup (`docs/ui-mockups`, "Table &
/// chips") and `docs/user-flows.md` ("Stack setup and betting"): the
/// host sets the default for newly funded players and edits selected
/// members' stacks, every change shows the previous balance, the signed
/// change and the new balance, and every manual change needs a reason —
/// it becomes a ledger row players can see. Bulk changes (top up
/// everyone below a level) go through a review list first. During a
/// hand the sheet is editing-disabled, with a note on when chips become
/// available again — except Reset chips, which stays available
/// mid-hand (#286): it restores every funded member's stack to the
/// default stack, and members with no chip history stay at 0.
///
/// The sheet sends nothing itself: [onSubmit] hands the drafted
/// `ApplyCommandRequest` to the caller — the lobby's `_submit`, which
/// owns retry and conflict handling — exactly like the switch sheet's
/// `onConfirm` (#263). The caller pops the sheet after a commit; a
/// refused draft shows the refreshed lobby, never an error toast.
///
/// The lobby opens this sheet from its table menu (`LobbyScreen`,
/// #286).
library;

import 'package:fixnum/fixnum.dart';
import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../../api/gen/dekki/card/v1/commands.pb.dart';
import '../../../api/gen/dekki/card/v1/common.pb.dart' as wire;
import '../../../api/gen/dekki/card/v1/table.pb.dart';
import '../../../core/core.dart';
import '../lobby_view_model.dart';
import 'chip_adjustment.dart';

/// Presents the host chips sheet for one table.
///
/// Pumps directly in tests; [showHostChipsSheet] opens it as a modal
/// bottom sheet.
class HostChipsSheet extends StatefulWidget {
  const HostChipsSheet({
    required this.tableTitle,
    required this.members,
    required this.defaultStack,
    required this.viewerMemberId,
    required this.leaderMemberId,
    required this.handInProgress,
    this.chipLimits,
    this.onSubmit,
    this.onClose,
    super.key,
  });

  /// Table title, for the subtitle.
  final String tableTitle;

  /// Every member, in session order; stacks come from the session view.
  final List<MemberView> members;

  /// Current default stack for newly funded players (0 when unset).
  final int defaultStack;

  final String viewerMemberId;

  /// Current leader id from the projection's `leader_member_id`
  /// (#570); '' when the projection names no leader.
  final String leaderMemberId;

  /// True while a hand is in play: editing is disabled, with a note on
  /// when chips become available again. Reset chips stays enabled.
  final bool handInProgress;

  /// The table's chip limits from the session view (#100), so an
  /// over-limit draft is explained before it is sent. Null when the
  /// view carries none; the server's refusal is then the answer.
  final TableChipLimits? chipLimits;

  /// Called with the drafted command when the host applies a change.
  /// The caller submits it and pops the sheet after a commit.
  final ValueChanged<ApplyCommandRequest>? onSubmit;

  /// Called from the Close button. Defaults to popping the route.
  final VoidCallback? onClose;

  @override
  State<HostChipsSheet> createState() => _HostChipsSheetState();
}

class _HostChipsSheetState extends State<HostChipsSheet> {
  String? _selectedMemberId;
  var _kind = AdjustKind.ADJUST_KIND_GRANT;
  var _correctionNegative = false;
  var _reviewingBulk = false;
  List<ChipAdjustmentDraft>? _bulkDrafts;

  late final TextEditingController _amount;
  late final TextEditingController _reason;
  late final TextEditingController _defaultStack;
  late final TextEditingController _bulkThreshold;
  late final TextEditingController _bulkReason;

  bool get _viewerIsLeader =>
      widget.viewerMemberId.isNotEmpty &&
      widget.viewerMemberId == widget.leaderMemberId;

  bool get _editingDisabled => widget.handInProgress || !_viewerIsLeader;

  MemberView? get _selectedMember {
    final id = _selectedMemberId;
    if (id == null) return null;
    return widget.members.where((member) => member.memberId == id).firstOrNull;
  }

  @override
  void initState() {
    super.initState();
    _amount = TextEditingController();
    _reason = TextEditingController();
    _defaultStack = TextEditingController(
      text: widget.defaultStack > 0 ? '${widget.defaultStack}' : '',
    );
    _bulkThreshold = TextEditingController();
    _bulkReason = TextEditingController();
  }

  @override
  void dispose() {
    _amount.dispose();
    _reason.dispose();
    _defaultStack.dispose();
    _bulkThreshold.dispose();
    _bulkReason.dispose();
    super.dispose();
  }

  int _number(TextEditingController controller) =>
      int.tryParse(controller.text.trim()) ?? 0;

  ChipAdjustmentDraft? _draft() {
    final member = _selectedMember;
    if (member == null) return null;
    return ChipAdjustmentDraft.fromAmount(
      memberId: member.memberId,
      previousBalance: member.stack.toInt(),
      amount: _number(_amount),
      kind: _kind,
      reason: _reason.text,
      negative: _correctionNegative,
    );
  }

  /// Members below [threshold], for the bulk review count.
  int _topUpCount(int threshold) {
    return widget.members
        .where((member) => member.stack.toInt() < threshold)
        .length;
  }

  void _applySingle() {
    final draft = _draft();
    if (draft == null || draft.validate(limits: widget.chipLimits) != null) {
      return;
    }
    widget.onSubmit?.call(ApplyCommandRequest(adjustStack: draft.toCommand()));
    setState(() {
      _amount.clear();
      _reason.clear();
    });
  }

  void _applyDefaultStack() {
    final value = _number(_defaultStack);
    if (value <= 0 || widget.chipLimits?.defaultStackError(value) != null) {
      return;
    }
    widget.onSubmit?.call(ApplyCommandRequest(setDefaultStack: Int64(value)));
  }

  void _startBulkReview() {
    final threshold = _number(_bulkThreshold);
    final drafts = topUpBelow(
      members: widget.members,
      threshold: threshold,
      reason: _bulkReason.text,
    );
    final bulk = ChipBulkDraft(adjustments: drafts, reason: _bulkReason.text);
    if (bulk.validate(limits: widget.chipLimits) != null) return;
    setState(() {
      _bulkDrafts = drafts;
      _reviewingBulk = true;
    });
  }

  void _applyBulk() {
    final drafts = _bulkDrafts;
    if (drafts == null) return;
    final bulk = ChipBulkDraft(adjustments: drafts, reason: _bulkReason.text);
    if (bulk.validate(limits: widget.chipLimits) != null) return;
    widget.onSubmit?.call(
      ApplyCommandRequest(bulkAdjustStack: bulk.toCommand()),
    );
    setState(() {
      _reviewingBulk = false;
      _bulkDrafts = null;
      _bulkThreshold.clear();
      _bulkReason.clear();
    });
  }

  /// Asks for confirmation, then resets every funded member's stack to
  /// the default stack. Unlike adjustments, reset stays available
  /// during a hand (#286).
  Future<void> _confirmReset() async {
    final confirmed = await showDialog<bool>(
      context: context,
      builder: (dialogContext) => AlertDialog(
        title: Semantics(header: true, child: const Text('Reset all chips')),
        content: Text(
          'Every funded member’s stack returns to the default stack '
          '(${formatChips(widget.defaultStack)}). Members with no chip '
          'history stay at 0. This applies at once, even during a hand.',
        ),
        actions: [
          TextButton(
            onPressed: () => Navigator.of(dialogContext).pop(false),
            child: const Text('Cancel'),
          ),
          FilledButton(
            onPressed: () => Navigator.of(dialogContext).pop(true),
            child: const Text('Reset chips'),
          ),
        ],
      ),
    );
    if (confirmed != true) return;
    widget.onSubmit?.call(ApplyCommandRequest(resetChips: wire.Empty()));
  }

  @override
  Widget build(BuildContext context) {
    return SingleChildScrollView(
      child: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          if (widget.handInProgress)
            const DekkiStatusBanner(
              message:
                  'Chip adjustments change between hands — available '
                  'when this hand ends.',
            ),
          if (!_viewerIsLeader)
            const DekkiStatusBanner(message: 'Only the host adjusts chips.'),
          if (_reviewingBulk)
            ..._bulkReview(context)
          else ...[
            _defaultStackSection(context),
            const SizedBox(height: 16),
            _stacksSection(context),
            if (_selectedMember != null) ...[
              const SizedBox(height: 16),
              _editSection(context),
            ],
            const SizedBox(height: 16),
            _bulkSection(context),
            if (_viewerIsLeader) ...[
              const SizedBox(height: 16),
              _resetSection(context),
            ],
          ],
        ],
      ),
    );
  }

  List<Widget> _bulkReview(BuildContext context) {
    final drafts = _bulkDrafts ?? const <ChipAdjustmentDraft>[];
    final names = {
      for (final member in widget.members) member.memberId: member.displayName,
    };
    final textTheme = Theme.of(context).textTheme;
    return [
      Text('Review ${drafts.length} changes', style: textTheme.titleSmall),
      const SizedBox(height: 4),
      Text('Reason: ${_bulkReason.text.trim()}', style: textTheme.bodySmall),
      const SizedBox(height: 8),
      for (final draft in drafts)
        ListTile(
          key: ValueKey('host-chips-review-${draft.memberId}'),
          contentPadding: EdgeInsets.zero,
          title: Text(names[draft.memberId] ?? draft.memberId),
          subtitle: Text(
            '${formatChips(draft.previousBalance)} → '
            '${formatChips(draft.newBalance)}',
          ),
          trailing: Text(
            draft.signedChange,
            style: DekkiTheme.tabular(
              textTheme.bodyMedium?.copyWith(fontWeight: FontWeight.w700),
            ),
          ),
        ),
      const SizedBox(height: 8),
      const Text(
        'The whole batch applies at once, or nothing does.',
        style: TextStyle(fontStyle: FontStyle.italic),
      ),
      const SizedBox(height: 16),
      FilledButton(
        key: const ValueKey('host-chips-bulk-apply'),
        onPressed: widget.handInProgress ? null : _applyBulk,
        child: Text('Apply ${drafts.length} changes'),
      ),
      const SizedBox(height: 8),
      TextButton(
        key: const ValueKey('host-chips-bulk-back'),
        onPressed: () => setState(() => _reviewingBulk = false),
        child: const Text('Back to edit'),
      ),
    ];
  }

  Widget _defaultStackSection(BuildContext context) {
    final textTheme = Theme.of(context).textTheme;
    final value = _number(_defaultStack);
    final error = _defaultStack.text.isEmpty
        ? null
        : value <= 0
        ? 'Enter a stack above 0'
        : widget.chipLimits?.defaultStackError(value);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Text('Default stack', style: textTheme.titleSmall),
        const SizedBox(height: 4),
        Text(
          widget.defaultStack > 0
              ? 'New players start with ${formatChips(widget.defaultStack)}.'
              : 'No default set yet — new players start with nothing until '
                    'the host grants chips.',
          style: textTheme.bodySmall,
        ),
        const SizedBox(height: 8),
        Row(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Expanded(
              child: TextField(
                key: const ValueKey('host-chips-default-stack'),
                controller: _defaultStack,
                decoration: InputDecoration(
                  labelText: 'Default stack for new players',
                  errorText: error,
                ),
                keyboardType: TextInputType.number,
                inputFormatters: [FilteringTextInputFormatter.digitsOnly],
                onChanged: (_) => setState(() {}),
                enabled: !_editingDisabled,
              ),
            ),
            const SizedBox(width: 8),
            FilledButton.tonal(
              key: const ValueKey('host-chips-set-default-stack'),
              onPressed: _editingDisabled || error != null
                  ? null
                  : _applyDefaultStack,
              child: const Text('Set default'),
            ),
          ],
        ),
      ],
    );
  }

  Widget _stacksSection(BuildContext context) {
    final textTheme = Theme.of(context).textTheme;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Text('Stacks', style: textTheme.titleSmall),
        const SizedBox(height: 8),
        for (final member in widget.members)
          ListTile(
            key: ValueKey('host-chips-member-${member.memberId}'),
            contentPadding: EdgeInsets.zero,
            // The initials are decoration beside the name; without
            // this they merge into the row's label as a gibberish
            // prefix ("LE\nLeo\nSeat 3") for screen readers (#115),
            // as in the lobby seat rows.
            leading: ExcludeSemantics(
              child: CircleAvatar(child: Text(_initials(member.displayName))),
            ),
            title: Text(
              member.memberId == widget.viewerMemberId
                  ? '${member.displayName} (you)'
                  : member.displayName,
            ),
            subtitle: Text(
              member.hasSeatNumber()
                  ? 'Seat ${member.seatNumber}'
                  : 'On the rail',
            ),
            trailing: Chip(label: Text(formatChips(member.stack.toInt()))),
            selected: member.memberId == _selectedMemberId,
            onTap: _editingDisabled
                ? null
                : () => setState(() {
                    _selectedMemberId = member.memberId;
                    _amount.clear();
                    _reason.clear();
                  }),
          ),
      ],
    );
  }

  Widget _editSection(BuildContext context) {
    final member = _selectedMember!;
    final draft = _draft();
    final error = draft?.validate(limits: widget.chipLimits);
    final textTheme = Theme.of(context).textTheme;
    final scheme = Theme.of(context).colorScheme;
    return Card(
      child: Padding(
        padding: const EdgeInsets.all(16),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Text('Adjust ${member.displayName}', style: textTheme.titleSmall),
            const SizedBox(height: 12),
            SegmentedButton<AdjustKind>(
              // Segments render 44px tall by default, below the 48px
              // tap-target minimum. 16px of vertical padding brings
              // them to 52px (#489). (minimumSize does not reach the
              // segments: SegmentedButton drops it when building the
              // per-segment style, and the padded tap-target size only
              // insets the painted border.)
              //
              // Padding alone is not enough: the tap-target guideline
              // measures the VISIBLE rect, and in the scrolled state
              // after typing an amount/reason the sheet's viewport
              // clips the top of the segments. The visible height is
              // capped by the distance from the segments to the reason
              // field (the scroll target), so the gaps below are kept
              // to 8px — with 12px gaps the visible height is 44px
              // even at a 54px layout height.
              style: SegmentedButton.styleFrom(
                padding: const EdgeInsets.symmetric(
                  horizontal: 12,
                  vertical: 16,
                ),
              ),
              segments: const [
                ButtonSegment(
                  value: AdjustKind.ADJUST_KIND_GRANT,
                  label: Text('Grant'),
                ),
                ButtonSegment(
                  value: AdjustKind.ADJUST_KIND_CORRECTION,
                  label: Text('Correction'),
                ),
                ButtonSegment(
                  value: AdjustKind.ADJUST_KIND_REMOVAL,
                  label: Text('Removal'),
                ),
              ],
              selected: {_kind},
              onSelectionChanged: _editingDisabled
                  ? null
                  : (next) {
                      if (next.isNotEmpty) {
                        setState(() => _kind = next.first);
                      }
                    },
            ),
            if (_kind == AdjustKind.ADJUST_KIND_CORRECTION) ...[
              const SizedBox(height: 8),
              SegmentedButton<bool>(
                // Same 48px tap-target minimum as the kind segments
                // above (#489).
                style: SegmentedButton.styleFrom(
                  padding: const EdgeInsets.symmetric(
                    horizontal: 12,
                    vertical: 16,
                  ),
                ),
                segments: const [
                  ButtonSegment(value: false, label: Text('Add')),
                  ButtonSegment(value: true, label: Text('Take away')),
                ],
                selected: {_correctionNegative},
                onSelectionChanged: _editingDisabled
                    ? null
                    : (next) {
                        if (next.isNotEmpty) {
                          setState(() => _correctionNegative = next.first);
                        }
                      },
              ),
            ],
            const SizedBox(height: 8),
            TextField(
              key: const ValueKey('host-chips-amount'),
              controller: _amount,
              decoration: const InputDecoration(labelText: 'Amount'),
              keyboardType: TextInputType.number,
              inputFormatters: [FilteringTextInputFormatter.digitsOnly],
              onChanged: (_) => setState(() {}),
              enabled: !_editingDisabled,
            ),
            // 8px, not 12px: see the SegmentedButton note above — the
            // visible tap-target height is capped by the distance from
            // the segments to the reason field (#489).
            const SizedBox(height: 8),
            _balanceRow(context, 'Before', formatChips(member.stack.toInt())),
            const SizedBox(height: 4),
            _balanceRow(
              context,
              'Change',
              draft == null ? '—' : draft.signedChange,
            ),
            const SizedBox(height: 4),
            _balanceRow(
              context,
              'After',
              draft == null ? '—' : formatChips(draft.newBalance),
            ),
            const SizedBox(height: 12),
            TextField(
              key: const ValueKey('host-chips-reason'),
              controller: _reason,
              decoration: const InputDecoration(
                labelText: 'Reason · required',
                helperText:
                    'Every manual chip change becomes a ledger row that '
                    'players can see, so each one carries a reason.',
              ),
              onChanged: (_) => setState(() {}),
              enabled: !_editingDisabled,
            ),
            if (error != null) ...[
              const SizedBox(height: 12),
              // The error appears (and Apply disables) without focus
              // moving, so a screen reader must announce it (#115).
              Semantics(
                container: true,
                liveRegion: true,
                child: Text(error, style: TextStyle(color: scheme.error)),
              ),
            ],
            const SizedBox(height: 16),
            FilledButton(
              key: const ValueKey('host-chips-apply'),
              onPressed: _editingDisabled || error != null
                  ? null
                  : _applySingle,
              child: const Text('Apply'),
            ),
          ],
        ),
      ),
    );
  }

  Widget _balanceRow(BuildContext context, String label, String value) {
    final textTheme = Theme.of(context).textTheme;
    final scheme = Theme.of(context).colorScheme;
    return Row(
      children: [
        Expanded(
          child: Text(
            label,
            style: textTheme.bodyMedium?.copyWith(
              color: scheme.onSurfaceVariant,
              fontWeight: FontWeight.w500,
            ),
          ),
        ),
        Text(
          value,
          textAlign: TextAlign.end,
          style: DekkiTheme.tabular(
            textTheme.bodyMedium?.copyWith(fontWeight: FontWeight.w700),
          ),
        ),
      ],
    );
  }

  Widget _bulkSection(BuildContext context) {
    final textTheme = Theme.of(context).textTheme;
    final threshold = _number(_bulkThreshold);
    final count = threshold > 0 ? _topUpCount(threshold) : 0;
    final reasonEmpty = _bulkReason.text.trim().isEmpty;
    // A batch past the table limits is explained here rather than
    // leaving Review to do nothing (#100).
    final bulkError = threshold > 0 && count > 0 && !reasonEmpty
        ? ChipBulkDraft(
            adjustments: topUpBelow(
              members: widget.members,
              threshold: threshold,
              reason: _bulkReason.text,
            ),
            reason: _bulkReason.text,
          ).validate(limits: widget.chipLimits)
        : null;
    final canReview =
        !_editingDisabled &&
        threshold > 0 &&
        count > 0 &&
        !reasonEmpty &&
        bulkError == null;
    final scheme = Theme.of(context).colorScheme;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Text('Top up everyone below', style: textTheme.titleSmall),
        const SizedBox(height: 4),
        const Text(
          'Grants every member below a level up to that level, after a '
          'review step.',
        ),
        const SizedBox(height: 8),
        Row(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Expanded(
              child: TextField(
                key: const ValueKey('host-chips-bulk-threshold'),
                controller: _bulkThreshold,
                decoration: const InputDecoration(labelText: 'Top up to'),
                keyboardType: TextInputType.number,
                inputFormatters: [FilteringTextInputFormatter.digitsOnly],
                onChanged: (_) => setState(() {}),
                enabled: !_editingDisabled,
              ),
            ),
            const SizedBox(width: 8),
            FilledButton.tonal(
              key: const ValueKey('host-chips-bulk-review'),
              onPressed: canReview ? _startBulkReview : null,
              child: Text('Review $count'),
            ),
          ],
        ),
        const SizedBox(height: 8),
        TextField(
          key: const ValueKey('host-chips-bulk-reason'),
          controller: _bulkReason,
          decoration: const InputDecoration(
            labelText: 'Reason · required',
            helperText: 'One reason for the whole batch.',
          ),
          onChanged: (_) => setState(() {}),
          enabled: !_editingDisabled,
        ),
        if (bulkError != null) ...[
          const SizedBox(height: 8),
          Semantics(
            container: true,
            liveRegion: true,
            child: Text(
              bulkError,
              key: const ValueKey('host-chips-bulk-error'),
              style: TextStyle(color: scheme.error),
            ),
          ),
        ],
      ],
    );
  }

  /// Reset chips (#286): leader only, and unlike adjustments it stays
  /// available during a hand. The server refuses the reset when no
  /// default stack is set, so the button stays disabled until one is.
  Widget _resetSection(BuildContext context) {
    final textTheme = Theme.of(context).textTheme;
    final hasDefault = widget.defaultStack > 0;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Text('Reset chips', style: textTheme.titleSmall),
        const SizedBox(height: 4),
        Text(
          hasDefault
              ? 'Restores every funded member’s stack to the default '
                    'stack (${formatChips(widget.defaultStack)}). Members '
                    'with no chip history stay at 0. Works during a hand, '
                    'too.'
              : 'Set a default stack first — reset restores every funded '
                    'member’s stack to it.',
          style: textTheme.bodySmall,
        ),
        const SizedBox(height: 8),
        OutlinedButton(
          key: const ValueKey('host-chips-reset'),
          onPressed: hasDefault ? _confirmReset : null,
          child: const Text('Reset all chips'),
        ),
      ],
    );
  }
}

String _initials(String displayName) {
  final trimmed = displayName.trim();
  if (trimmed.isEmpty) return '?';
  return trimmed.characters.take(2).join().toUpperCase();
}

/// Opens the host chips sheet as a modal bottom sheet.
///
/// [onSubmit] receives each drafted command; the caller submits it
/// through `TableCommandSync` and pops the sheet after a commit.
Future<void> showHostChipsSheet({
  required BuildContext context,
  required String tableTitle,
  required List<MemberView> members,
  required int defaultStack,
  required String viewerMemberId,
  required String leaderMemberId,
  required bool handInProgress,
  required ValueChanged<ApplyCommandRequest> onSubmit,
  TableChipLimits? chipLimits,
}) {
  return showDekkiBottomSheet<void>(
    context: context,
    title: 'Chips',
    subtitle: handInProgress
        ? '$tableTitle · hand in progress'
        : '$tableTitle · between hands',
    bodyBuilder: (sheetContext) => Flexible(
      // The shell's Column gives the scroll view the space left after
      // laying out the header and insets, so the form never floors
      // below the modal's height (#489).
      child: HostChipsSheet(
        tableTitle: tableTitle,
        members: members,
        defaultStack: defaultStack,
        viewerMemberId: viewerMemberId,
        leaderMemberId: leaderMemberId,
        handInProgress: handInProgress,
        chipLimits: chipLimits,
        onSubmit: (request) {
          onSubmit(request);
          Navigator.of(sheetContext).pop();
        },
      ),
    ),
  );
}
