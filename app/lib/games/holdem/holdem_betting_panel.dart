import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../core/models/playing_card.dart';
import '../../core/widgets/drawn_marks.dart';
import '../../core/widgets/playing_card_widget.dart';
import 'holdem_view_model.dart';

/// Outcome of submitting a wager, mirroring [TableCommandOutcome] for
/// the wagers the panel sends.
enum HoldemSubmitOutcome { committed, conflict, retryable, rejected }

/// Panel state owned by the adapter and observed by the betting panel.
///
/// The panel itself is a [StatefulWidget] inside the table centre; the
/// controller is how the action bar ("Raise") opens it and how a
/// refused wager reports back, without a table-screen rebuild.
class HoldemBettingController extends ChangeNotifier {
  bool _panelOpen = false;

  bool get panelOpen => _panelOpen;

  bool _sending = false;

  bool get sending => _sending;

  /// The refused wager's notice, set when the server refuses a wager
  /// because the table changed: the human detail (for example
  /// `Mia raised to 60`) and the refused amount, kept when still legal.
  ({String detail, int draft})? _staleNotice;

  ({String detail, int draft})? get staleNotice => _staleNotice;

  void openPanel() {
    _panelOpen = true;
    notifyListeners();
  }

  void closePanel() {
    _panelOpen = false;
    _staleNotice = null;
    notifyListeners();
  }

  void setSending(bool value) {
    if (_sending == value) {
      return;
    }
    _sending = value;
    notifyListeners();
  }

  void noteStale({required String detail, required int draft}) {
    _staleNotice = (detail: detail, draft: draft);
    notifyListeners();
  }

  void clearStale() {
    if (_staleNotice == null) {
      return;
    }
    _staleNotice = null;
    notifyListeners();
  }

  /// A new hand clears the panel, any sending flag and any stale notice.
  void resetForHand() {
    _panelOpen = false;
    _sending = false;
    _staleNotice = null;
    notifyListeners();
  }
}

/// The compact betting panel from the Hold'em mockups
/// (`docs/ui-design.md`, Betting): a number field, a slider and quick
/// amounts (Min, Pot, All-in) editing one value; only legal amounts
/// submit.
///
/// The panel shows `Raise to X · Adds Y · Stack after Z` (or `Bet …`
/// when nothing is due yet) — display-only math over the server's
/// range. Picking All-in from the quick amounts only sets the amount;
/// submitting an all-in always takes two taps on the main button
/// (`All-in 760`, then `Confirm all-in 760`). While a wager is in
/// flight every input is disabled and the button reads `Sending …`.
/// When the table refuses a wager the panel shows `The table changed`,
/// refreshes the range and keeps the draft when it is still legal.
class HoldemBettingPanel extends StatefulWidget {
  const HoldemBettingPanel({
    required this.controller,
    required this.range,
    required this.callAmount,
    required this.ownCommitment,
    required this.stack,
    required this.potTotal,
    required this.currentBet,
    required this.ownCards,
    required this.onSubmit,
    required this.onRetry,
    required this.onClose,
    super.key,
  });

  final HoldemBettingController controller;
  final HoldemWagerRange range;

  /// Additional chips a call costs (0 when nothing is due yet).
  final int callAmount;

  /// The viewer's current-street commitment.
  final int ownCommitment;

  /// The viewer's stack.
  final int stack;

  /// Total chips in all pots.
  final int potTotal;

  /// The highest current-street commitment at the table.
  final int currentBet;

  /// The viewer's hole cards, shown in the panel's hand row.
  final List<PlayingCard> ownCards;

  /// Submits a wager to [target] (cumulative street total) and reports
  /// the outcome. The adapter owns the send and the stale handling.
  final Future<HoldemSubmitOutcome> Function(int target) onSubmit;

  /// Resends the unresolved wager after a lost response.
  final Future<HoldemSubmitOutcome> Function() onRetry;

  /// Closes the panel.
  final VoidCallback onClose;

  @override
  State<HoldemBettingPanel> createState() => _HoldemBettingPanelState();
}

class _HoldemBettingPanelState extends State<HoldemBettingPanel> {
  late final TextEditingController _fieldController;
  late int _draft;
  bool _armed = false;
  bool _fieldValid = true;

  /// The stale notice this state has already applied, so a rebuild
  /// does not re-adopt the draft.
  ({String detail, int draft})? _appliedStale;

  /// Whether the kept draft survived the refreshed range.
  bool _draftKept = false;

  /// A transient message after a lost or refused response.
  String? _notice;

  bool get _isBet => widget.currentBet == 0;

  String get _verb => _isBet ? 'Bet' : 'Raise';

  int get _allInTotal =>
      widget.range.allIn ?? widget.ownCommitment + widget.stack;

  bool get _draftIsAllIn => _draft == _allInTotal;

  bool get _draftLegal =>
      _fieldValid && holdemAmountLegal(widget.range, _draft);

  int get _potTarget {
    // Pot-sized raise per the mockup: call, then raise the pot that
    // would result. Display-only; clamped to the server's range.
    final target = widget.currentBet + widget.potTotal + widget.callAmount;
    return target.clamp(widget.range.min, widget.range.max);
  }

  @override
  void initState() {
    super.initState();
    final stale = widget.controller.staleNotice;
    if (stale != null && holdemAmountLegal(widget.range, stale.draft)) {
      _draft = stale.draft;
      _draftKept = true;
    } else {
      _draft = widget.range.min;
    }
    _appliedStale = stale;
    _fieldController = TextEditingController(text: '$_draft');
  }

  @override
  void didUpdateWidget(HoldemBettingPanel oldWidget) {
    super.didUpdateWidget(oldWidget);
    final stale = widget.controller.staleNotice;
    if (stale != null && stale != _appliedStale) {
      _appliedStale = stale;
      _notice = null;
      if (holdemAmountLegal(widget.range, stale.draft)) {
        _setDraft(stale.draft);
        _draftKept = true;
      } else {
        _setDraft(widget.range.min);
        _draftKept = false;
      }
      return;
    }
    // The range moved under an open panel (a poll refresh, not a
    // refusal): keep the draft when still legal, otherwise clamp it.
    if (_draft < widget.range.min || _draft > widget.range.max) {
      _setDraft(_draft.clamp(widget.range.min, widget.range.max));
    }
  }

  @override
  void dispose() {
    _fieldController.dispose();
    super.dispose();
  }

  void _setDraft(int value) {
    _armed = false;
    _fieldValid = true;
    _notice = null;
    setState(() {
      _draft = value;
      _fieldController.text = '$value';
      _fieldController.selection = TextSelection.collapsed(
        offset: _fieldController.text.length,
      );
    });
  }

  void _onFieldChanged(String text) {
    final parsed = int.tryParse(text);
    setState(() {
      _armed = false;
      _notice = null;
      if (parsed == null) {
        _fieldValid = false;
      } else {
        _fieldValid = true;
        _draft = parsed;
      }
    });
  }

  Future<void> _submit() async {
    if (!_draftLegal || widget.controller.sending) {
      return;
    }
    if (_draftIsAllIn && !_armed) {
      setState(() => _armed = true);
      return;
    }
    final outcome = await widget.onSubmit(_draft);
    if (!mounted) {
      return;
    }
    setState(() {
      _armed = false;
      switch (outcome) {
        case HoldemSubmitOutcome.committed:
        case HoldemSubmitOutcome.conflict:
          // Committed: the adapter closed the panel. Conflict: the
          // adapter set the stale notice and the rebuild shows it.
          _notice = null;
        case HoldemSubmitOutcome.retryable:
          _notice = 'Couldn’t confirm your wager — tap Retry to send it again.';
        case HoldemSubmitOutcome.rejected:
          _notice = 'The table refused that wager.';
      }
    });
  }

  Future<void> _retry() async {
    final outcome = await widget.onRetry();
    if (!mounted) {
      return;
    }
    setState(() {
      switch (outcome) {
        case HoldemSubmitOutcome.committed:
        case HoldemSubmitOutcome.conflict:
          _notice = null;
        case HoldemSubmitOutcome.retryable:
          _notice = 'Couldn’t confirm your wager — tap Retry to send it again.';
        case HoldemSubmitOutcome.rejected:
          _notice = 'The table refused that wager.';
      }
    });
  }

  @override
  Widget build(BuildContext context) {
    final controller = widget.controller;
    final range = widget.range;
    return AnimatedBuilder(
      animation: controller,
      builder: (context, _) {
        final sending = controller.sending;
        final stale = controller.staleNotice;
        final theme = Theme.of(context);
        final scheme = theme.colorScheme;
        final submitLabel = sending
            ? 'Sending ${_verb.toLowerCase()} to $_draft…'
            : _armed
            ? 'Confirm all-in $_draft'
            : _draftIsAllIn
            ? 'All-in $_draft'
            : '$_verb to $_draft';
        return Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            if (stale != null) _staleBanner(stale, scheme, theme),
            Row(
              children: [
                Text(
                  '$_verb to',
                  style: theme.textTheme.titleMedium?.copyWith(
                    fontWeight: FontWeight.w700,
                  ),
                ),
                const SizedBox(width: 8),
                SizedBox(
                  width: 96,
                  child: MergeSemantics(
                    child: Semantics(
                      label: '$_verb amount in chips',
                      child: TextField(
                        controller: _fieldController,
                        enabled: !sending,
                        keyboardType: TextInputType.number,
                        inputFormatters: [
                          FilteringTextInputFormatter.digitsOnly,
                        ],
                        decoration: const InputDecoration(
                          isDense: true,
                          border: OutlineInputBorder(),
                        ),
                        onChanged: _onFieldChanged,
                      ),
                    ),
                  ),
                ),
                const SizedBox(width: 8),
                Expanded(
                  // Announce the invalid-amount error when it appears
                  // (#115); the legal summary changes with every
                  // slider step, so it stays a plain text.
                  child: Semantics(
                    liveRegion: !_draftLegal,
                    child: _draftLegal
                        ? Text(
                            'Adds ${holdemAdds(_draft, widget.ownCommitment)}'
                            ' · Stack after ${holdemStackAfter(widget.stack, _draft, widget.ownCommitment)}',
                            style: theme.textTheme.bodySmall,
                          )
                        : Text(
                            _fieldValid
                                ? 'Enter ${range.min} to ${range.max}'
                                : 'Enter an amount from ${range.min}'
                                      ' to ${range.max}',
                            style: theme.textTheme.bodySmall?.copyWith(
                              color: scheme.error,
                            ),
                          ),
                  ),
                ),
                IconButton(
                  icon: DrawnCross(size: 14, color: scheme.onSurface),
                  tooltip: 'Cancel ${_verb.toLowerCase()}',
                  onPressed: sending ? null : widget.onClose,
                ),
              ],
            ),
            if (range.min < range.max) ...[
              const SizedBox(height: 4),
              MergeSemantics(
                child: Semantics(
                  label: 'Adjust ${_verb.toLowerCase()} amount',
                  child: Slider(
                    value: _draft.clamp(range.min, range.max).toDouble(),
                    min: range.min.toDouble(),
                    max: range.max.toDouble(),
                    divisions: range.max - range.min <= 200
                        ? range.max - range.min
                        : null,
                    label: '$_draft',
                    semanticFormatterCallback: (value) =>
                        '${value.round()} chips',
                    onChanged: sending
                        ? null
                        : (value) => _setDraft(value.round()),
                  ),
                ),
              ),
            ],
            Wrap(
              spacing: 8,
              children: [
                _quickAmount('Min ${range.min}', range.min, sending),
                _quickAmount('Pot $_potTarget', _potTarget, sending),
                _quickAmount(
                  'All-in',
                  _allInTotal,
                  sending,
                  semanticLabel: 'All-in $_allInTotal',
                ),
              ],
            ),
            const SizedBox(height: 8),
            Row(
              children: [
                const Text('Your hand'),
                const SizedBox(width: 8),
                for (final card in widget.ownCards) ...[
                  DekkiPlayingCard(size: PlayingCardSize.small, card: card),
                  const SizedBox(width: 4),
                ],
                if (_draftLegal)
                  Expanded(
                    child: Text(
                      'Stack ${widget.stack} → '
                      '${holdemStackAfter(widget.stack, _draft, widget.ownCommitment)}',
                      style: theme.textTheme.bodySmall,
                      textAlign: TextAlign.right,
                    ),
                  ),
              ],
            ),
            const SizedBox(height: 8),
            FilledButton(
              onPressed: _draftLegal && !sending ? _submit : null,
              child: Text(submitLabel),
            ),
            if (_notice != null) ...[
              const SizedBox(height: 8),
              Row(
                children: [
                  Expanded(
                    child: Semantics(liveRegion: true, child: Text(_notice!)),
                  ),
                  if (_notice!.contains('Retry'))
                    FilledButton.tonal(
                      onPressed: sending ? null : _retry,
                      child: const Text('Retry'),
                    ),
                ],
              ),
            ],
            const SizedBox(height: 4),
            Text(
              widget.callAmount > 0
                  ? 'Call ${widget.callAmount} · min ${range.min}'
                        ' · max ${range.max}'
                  : 'Min ${range.min} · max ${range.max}',
              style: theme.textTheme.bodySmall,
              textAlign: TextAlign.center,
            ),
          ],
        );
      },
    );
  }

  Widget _staleBanner(
    ({String detail, int draft}) stale,
    ColorScheme scheme,
    ThemeData theme,
  ) {
    // Announced when it appears: the table moved under the draft
    // and the player must know before tapping again (#115).
    return Semantics(
      liveRegion: true,
      child: Container(
        margin: const EdgeInsets.only(bottom: 8),
        padding: const EdgeInsets.all(8),
        decoration: BoxDecoration(
          color: scheme.errorContainer,
          borderRadius: BorderRadius.circular(8),
        ),
        child: Text(
          _draftKept
              ? 'The table changed · ${stale.detail}. '
                    'Your draft ${stale.draft} was kept — still legal, '
                    'tap again to send it.'
              : 'The table changed · ${stale.detail}. '
                    'Your draft ${stale.draft} is no longer legal — '
                    'reset to the minimum.',
          style: theme.textTheme.bodyMedium?.copyWith(
            color: scheme.onErrorContainer,
          ),
        ),
      ),
    );
  }

  Widget _quickAmount(
    String label,
    int amount,
    bool sending, {
    String? semanticLabel,
  }) {
    // The drafted amount reads as selected, and [semanticLabel]
    // names an amount the visible label omits (All-in) (#115).
    // Semantics carries the name/state/tap and the button's own
    // semantics are excluded, as in the Big Two group sheet:
    // MergeSemantics around a button leaves a second, unlabelled
    // button node in the tree.
    return Semantics(
      button: true,
      enabled: !sending,
      selected: _draft == amount,
      label: semanticLabel ?? label,
      onTap: sending ? null : () => _setDraft(amount),
      child: ExcludeSemantics(
        child: OutlinedButton(
          onPressed: sending ? null : () => _setDraft(amount),
          child: Text(label),
        ),
      ),
    );
  }
}
