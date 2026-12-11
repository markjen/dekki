/// Switch-game sheet: the read-only preview every member sees before a
/// switch is confirmed, and the confirm control for the leader
/// (`docs/user-flows.md`, "Lobby, game selection and switching", step 5,
/// and the Switch game mockup in `docs/ui-design.md`).
///
/// The sheet browses: the viewer picks any game but the one in play and
/// sees who would play it, who goes to the rail, what happens to scores
/// and chips. The leader confirms between hands; everyone else sees a
/// read-only preview. During a hand the sheet is browsing only, with a
/// note that switching is available when the hand ends.
///
/// The sheet sends nothing itself: confirming closes the sheet and
/// hands the preview to [onConfirm]; the caller submits the
/// `selectGame` command, which the service commits through #84's
/// switch path (#614), and everyone returns to the lobby on the new
/// snapshot. Without a callback the sheet is browse-only.
library;

import 'dart:math' as math;

import 'package:flutter/foundation.dart';
import 'package:material_ui/material_ui.dart';

import '../../../api/gen/dekki/card/v1/common.pb.dart' as wire;
import '../../../api/gen/dekki/card/v1/table.pb.dart';
import '../../../core/core.dart';
import 'switch_preview.dart';

/// Presents the switch preview for one table.
///
/// Pumps directly in tests; [showSwitchGameSheet] opens it as a modal
/// bottom sheet.
class SwitchGameSheet extends StatefulWidget {
  const SwitchGameSheet({
    required this.model,
    this.initialTarget,
    this.onConfirm,
    this.onClose,
    this.bodyMaxHeight,
    super.key,
  });

  final SwitchGameModel model;

  /// The target shown first. Defaults to the first available target.
  final wire.Game? initialTarget;

  /// Called with the preview when the leader confirms the switch. The
  /// caller submits the command and returns everyone to the lobby.
  /// Without a callback, the sheet is browse-only for every viewer.
  final ValueChanged<SwitchPreview>? onConfirm;

  /// Called from the Close button. Defaults to popping the route.
  final VoidCallback? onClose;

  /// Bounds the scrollable preview body. The modal sheet shell lays the
  /// body out with unbounded height, so the modal opener passes the
  /// bound derived from the modal's current constraints (its height
  /// less the handle, header and padding, about 160px, as in the chip
  /// sheets) and a taller live preview scrolls instead of overflowing
  /// (#461: a switch to Hearts retargets the sheet to Hold'em's six
  /// seats). The bound is re-derived on every build, so a resize
  /// re-bounds the body instead of leaving a stale pre-open cap — a
  /// fixed floor would overflow a short landscape viewport. Null
  /// leaves the body unbounded, so direct pumps — widget tests and
  /// goldens — render the whole preview.
  final double? bodyMaxHeight;

  @override
  State<SwitchGameSheet> createState() => _SwitchGameSheetState();
}

class _SwitchGameSheetState extends State<SwitchGameSheet> {
  late wire.Game _target;

  @override
  void initState() {
    super.initState();
    final available = widget.model.availableTargets;
    _target =
        widget.initialTarget != null && available.contains(widget.initialTarget)
        ? widget.initialTarget!
        : available.first;
  }

  @override
  void didUpdateWidget(covariant SwitchGameSheet oldWidget) {
    super.didUpdateWidget(oldWidget);
    final available = widget.model.availableTargets;
    if (!available.contains(_target)) _target = available.first;
  }

  @override
  Widget build(BuildContext context) {
    final model = widget.model;
    final preview = model.previewFor(_target);
    final targetLabel = switchGameLabel(_target);
    final textTheme = Theme.of(context).textTheme;
    final scheme = Theme.of(context).colorScheme;
    return DekkiSheetContainer(
      title: 'Switch game',
      subtitle:
          'From ${model.currentGameName} · ${model.currentSeatCount} seats',
      onClose: widget.onClose ?? () => Navigator.of(context).maybePop(),
      body: ConstrainedBox(
        constraints: BoxConstraints(
          maxHeight: widget.bodyMaxHeight ?? double.infinity,
        ),
        child: SingleChildScrollView(
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            mainAxisSize: MainAxisSize.min,
            children: [
              Wrap(
                spacing: 8,
                runSpacing: 8,
                children: [
                  for (final target in model.availableTargets)
                    ChoiceChip(
                      key: ValueKey('switch-target-${target.name}'),
                      label: Text(switchGameLabel(target)),
                      selected: target == _target,
                      onSelected: (selected) {
                        if (selected) setState(() => _target = target);
                      },
                    ),
                ],
              ),
              const SizedBox(height: 16),
              _sectionHeading(
                'Playing $targetLabel · ${preview.playing.length} of '
                '${preview.targetSeatCount}',
                textTheme.titleSmall,
              ),
              const SizedBox(height: 8),
              for (var i = 0; i < preview.seats.length; i++)
                _seatRow(model, preview.seats[i], i + 1),
              const SizedBox(height: 16),
              _sectionHeading('On the rail', textTheme.titleSmall),
              const SizedBox(height: 8),
              if (preview.rail.isEmpty)
                const Text('Nobody on the rail')
              else
                for (final member in preview.rail)
                  Text(_memberLine(model, member)),
              const SizedBox(height: 16),
              _sectionHeading('Scores', textTheme.titleSmall),
              const SizedBox(height: 8),
              Text(
                '${model.currentGameName} scores are kept: '
                '${_scoreSummary(model, model.liveScores)}',
              ),
              const SizedBox(height: 4),
              Text(_keptLine(model, _target)),
              const SizedBox(height: 4),
              Text('The new $targetLabel run starts at zero.'),
              const SizedBox(height: 16),
              _sectionHeading('Chips', textTheme.titleSmall),
              const SizedBox(height: 8),
              const Text(
                'Stacks are unchanged by the switch — no buy-in, no cash-out.',
              ),
              const SizedBox(height: 16),
              ..._status(context, model, preview, targetLabel, scheme),
            ],
          ),
        ),
      ),
    );
  }

  /// A section title as a heading, so screen-reader heading
  /// navigation can jump between Playing / On the rail / Scores /
  /// Chips instead of swiping every seat and score line (#115).
  Widget _sectionHeading(String text, TextStyle? style) {
    return Semantics(
      container: true,
      header: true,
      child: Text(text, style: style),
    );
  }

  /// The bottom status line as a live region (#115): picking a
  /// different target chip, or a live model update while the sheet
  /// is open, can change why confirming is unavailable (shortfall,
  /// read-only, mid-hand) without moving focus, so a screen reader
  /// otherwise never hears the new reason.
  Widget _statusLine(String text, TextTheme textTheme, ColorScheme scheme) {
    return Semantics(
      container: true,
      liveRegion: true,
      child: Text(
        text,
        style: textTheme.bodyMedium?.copyWith(color: scheme.onSurfaceVariant),
      ),
    );
  }

  Widget _seatRow(SwitchGameModel model, MemberView? member, int number) {
    if (member == null) {
      return Padding(
        padding: const EdgeInsets.symmetric(vertical: 2),
        child: Text('Seat $number · Open seat'),
      );
    }
    final stack = model.stacks[member.memberId] ?? 0;
    return Padding(
      padding: const EdgeInsets.symmetric(vertical: 2),
      child: Text(
        'Seat $number · ${_memberLine(model, member)} · '
        '${formatSwitchChips(stack)} chips',
      ),
    );
  }

  String _memberLine(SwitchGameModel model, MemberView member) {
    final buffer = StringBuffer(member.displayName);
    if (member.memberId == model.session.viewerMemberId) {
      buffer.write(' (you)');
    }
    if (member.memberId == model.leaderMemberId) buffer.write(' · leader');
    return buffer.toString();
  }

  String _scoreSummary(SwitchGameModel model, Map<String, int> scores) {
    if (scores.isEmpty) return 'no points yet';
    final parts = <String>[];
    for (final entry in scores.entries) {
      parts.add('${model.nameOf(entry.key)} ${entry.value}');
    }
    return parts.join(' · ');
  }

  String _keptLine(SwitchGameModel model, wire.Game target) {
    final label = switchGameLabel(target);
    if (!model.hasSavedScores) {
      return 'Saved scores for $label are unavailable.';
    }
    final kept = model.keptScores(target);
    if (kept.isEmpty) return '$label has no saved scores on this table.';
    return '$label scores kept: ${_scoreSummary(model, kept)}';
  }

  List<Widget> _status(
    BuildContext context,
    SwitchGameModel model,
    SwitchPreview preview,
    String targetLabel,
    ColorScheme scheme,
  ) {
    final textTheme = Theme.of(context).textTheme;
    if (model.isPlaying) {
      return [
        _statusLine(
          'Available when the hand ends — browse the games for now.',
          textTheme,
          scheme,
        ),
      ];
    }
    if (!preview.isComplete) {
      return [
        _statusLine(
          '$targetLabel needs ${preview.targetSeatCount} seated players — '
          '${preview.shortfall} seat${preview.shortfall == 1 ? '' : 's'} '
          'open.',
          textTheme,
          scheme,
        ),
      ];
    }
    if (!model.viewerIsLeader) {
      return [
        _statusLine(
          'Only ${model.leaderName} can confirm this switch. '
          'This preview is read-only.',
          textTheme,
          scheme,
        ),
      ];
    }
    // The model's own gate also requires being between hands, so an
    // archived or unspecified phase never renders a live button.
    if (!model.canConfirm(preview)) {
      return [
        _statusLine('Switching is available between hands.', textTheme, scheme),
      ];
    }
    final onConfirm = widget.onConfirm;
    if (onConfirm == null) {
      return [
        _statusLine(
          'Switching is unavailable here. You can still browse games.',
          textTheme,
          scheme,
        ),
      ];
    }
    return [
      FilledButton(
        onPressed: () {
          // Close first, from the sheet's own context: the caller
          // submits asynchronously and its context may be gone by
          // the time the commit lands (the table screen unmounts
          // when the phase returns everyone to the lobby).
          Navigator.of(context).maybePop();
          onConfirm(preview);
        },
        child: Text('Switch to $targetLabel'),
      ),
      const SizedBox(height: 8),
      Text(
        'Everyone returns to the lobby.',
        style: textTheme.bodySmall?.copyWith(color: scheme.onSurfaceVariant),
      ),
    ];
  }
}

/// Opens the switch preview as a modal bottom sheet.
///
/// Pass [modelListenable] to keep the sheet live: every replacement
/// model rebuilds the sheet (#461), so a concurrent start or switch
/// refreshes the preview while it is open instead of leaving the old
/// game, phase, lineup and scores on screen. [model] is the model the
/// sheet opens with; a listenable's later values replace it. The modal
/// bounds the scrollable body to the height left after the sheet
/// chrome, so a taller live preview scrolls instead of overflowing.
Future<void> showSwitchGameSheet(
  BuildContext context, {
  required SwitchGameModel model,
  ValueListenable<SwitchGameModel>? modelListenable,
  wire.Game? initialTarget,
  ValueChanged<SwitchPreview>? onConfirm,
}) {
  final listenable = modelListenable;
  return showModalBottomSheet<void>(
    context: context,
    isScrollControlled: true,
    useSafeArea: true,
    builder: (context) => LayoutBuilder(
      builder: (context, constraints) {
        // Derive the body bound from the modal's current constraints,
        // not a pre-open viewport read: the handle, header and padding
        // take about 160px, and the rest scrolls. Re-derived on every
        // build, so a resize re-bounds the body, and a short landscape
        // viewport gets a short body instead of a fixed floor that
        // overflows it.
        final maxHeight = math.max(0.0, constraints.maxHeight - 160);
        Widget sheet(SwitchGameModel liveModel) => SwitchGameSheet(
          model: liveModel,
          initialTarget: initialTarget,
          onConfirm: onConfirm,
          onClose: () => Navigator.of(context).pop(),
          bodyMaxHeight: maxHeight,
        );
        return listenable == null
            ? sheet(model)
            : ValueListenableBuilder<SwitchGameModel>(
                valueListenable: listenable,
                builder: (context, liveModel, _) => sheet(liveModel),
              );
      },
    ),
  );
}
