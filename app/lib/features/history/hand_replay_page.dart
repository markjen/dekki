import 'package:dekki/api/gen/dekki/card/v1/history.pb.dart';
import 'package:dekki/core/theme/dekki_theme.dart';
import 'package:dekki/core/widgets/playing_card_widget.dart';
import 'package:material_ui/material_ui.dart';

import 'history_formatting.dart';
import 'history_source.dart';
import 'history_views.dart';
import 'replay_state.dart';

/// Step-through replay of one hand, read-only.
///
/// Loads `GetHand` (all event pages) and walks the returned [EventView]s
/// one step at a time. The felt reuses the shared table framework
/// ([DekkiFeltSurface] and [DekkiPlayingCard]) with no actions, no
/// polling, and no live sync: a full [TableScreen] reuse would need a
/// replay-backed `TableReadSync`, which is out of scope for this slice.
///
/// The replay shows only what the API returns — the same visibility as
/// live play. Card faces come from `visibleCards` (the viewer's own
/// cards), `cardsPlayed` (a trick-taking play) and `cardsRevealed`
/// (showdown); every other member is shown by dealt count with
/// face-down backs. Nothing here reveals a card the server did not
/// return.
class HandReplayPage extends StatefulWidget {
  const HandReplayPage({
    required this.source,
    required this.sessionId,
    required this.handId,
    this.hand,
    super.key,
  });

  final HistorySource source;
  final String sessionId;
  final String handId;

  /// The hand summary when the caller already has it (e.g. from the
  /// hands list), used for the title while events load. `GetHand` still
  /// supplies the authoritative summary.
  final HandSummary? hand;

  @override
  State<HandReplayPage> createState() => _HandReplayPageState();
}

class _HandReplayPageState extends State<HandReplayPage> {
  HandSummary? _hand;
  final _events = <EventView>[];
  int _step = 0;
  bool _loading = false;
  Object? _error;

  @override
  void initState() {
    super.initState();
    _hand = widget.hand;
    _loadEvents();
  }

  Future<void> _loadEvents() async {
    if (_loading) {
      return;
    }
    setState(() {
      _loading = true;
      _error = null;
    });
    try {
      var pageToken = '';
      final seenPageTokens = <String>{};
      HandSummary? hand;
      final events = <EventView>[];
      do {
        final response = await widget.source.getHand(
          sessionId: widget.sessionId,
          handId: widget.handId,
          pageToken: pageToken,
        );
        if (!mounted) {
          return;
        }
        hand = response.hand;
        events.addAll(response.events);
        pageToken = response.nextPageToken;
        if (pageToken.isNotEmpty && !seenPageTokens.add(pageToken)) {
          throw StateError('Repeated replay page token');
        }
      } while (pageToken.isNotEmpty);
      setState(() {
        _hand = hand;
        _events
          ..clear()
          ..addAll(events);
        _step = 0;
      });
    } catch (error) {
      if (!mounted) {
        return;
      }
      setState(() => _error = error);
    } finally {
      if (mounted) {
        setState(() => _loading = false);
      }
    }
  }

  void _setStep(int step) {
    setState(() => _step = step.clamp(0, _events.length));
  }

  @override
  Widget build(BuildContext context) {
    final hand = _hand;
    final title = hand == null ? 'Hand' : 'Hand ${hand.handNumber}';
    return Scaffold(
      appBar: AppBar(
        title: Text(title),
        bottom: PreferredSize(
          preferredSize: const Size.fromHeight(24),
          child: Padding(
            padding: const EdgeInsets.only(bottom: 8),
            child: Text(
              hand == null
                  ? 'Replay · read-only'
                  : '${gameName(hand.rules)} · Replay · read-only',
              style: Theme.of(context).textTheme.bodySmall,
            ),
          ),
        ),
      ),
      body: _loading
          ? const Center(
              child: HistoryLoadingIndicator(label: 'Loading hand replay'),
            )
          : _error != null && _events.isEmpty
          ? HistoryErrorView(
              error: _error!,
              fallbackMessage: "Couldn't load this hand's replay.",
              onRetry: _loadEvents,
            )
          : _events.isEmpty
          ? const HistoryEmptyView(
              message: 'This hand has no recorded events yet.',
            )
          : _ReplayBody(
              events: _events,
              step: _step,
              completed: hand,
              onStepChanged: _setStep,
            ),
    );
  }
}

class _ReplayBody extends StatelessWidget {
  const _ReplayBody({
    required this.events,
    required this.step,
    required this.completed,
    required this.onStepChanged,
  });

  final List<EventView> events;
  final int step;
  final HandSummary? completed;
  final ValueChanged<int> onStepChanged;

  @override
  Widget build(BuildContext context) {
    final state = ReplayState.fold(events, step);
    // The felt takes its natural height up to 45% of the screen and
    // scrolls internally past that, so the step list and (at the end)
    // the result footer always fit — even on short screens where the
    // full felt (board, own cards, dealt counts, showdown) is taller
    // than the viewport.
    return LayoutBuilder(
      builder: (context, constraints) {
        final feltCap = constraints.maxHeight.isFinite
            ? constraints.maxHeight * 0.45
            : 400.0;
        return Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            ConstrainedBox(
              constraints: BoxConstraints(maxHeight: feltCap),
              child: SingleChildScrollView(
                child: _ReplayFelt(state: state, step: step),
              ),
            ),
            _StepControls(
              step: step,
              total: events.length,
              onStepChanged: onStepChanged,
            ),
            const Divider(height: 1),
            Expanded(
              child: _StepList(
                events: events,
                step: step,
                viewerMemberId: state.viewerMemberId,
                onStepChanged: onStepChanged,
              ),
            ),
            if (state.completed != null)
              _CompletionFooter(hand: state.completed!),
          ],
        );
      },
    );
  }
}

class _ReplayFelt extends StatelessWidget {
  const _ReplayFelt({required this.state, required this.step});

  final ReplayState state;
  final int step;

  @override
  Widget build(BuildContext context) {
    final titleStyle = Theme.of(context).textTheme.titleSmall;
    final feltInk = context.dekkiColors.feltInk;
    final headingStyle = titleStyle?.copyWith(color: feltInk);
    final revealed = state.revealedCards.entries
        .expand((entry) => entry.value.map((card) => (entry.key, card)))
        .toList();
    // The viewer's own cards already render face-up under "Your cards"
    // above, so they are not repeated as face-down backs under "Dealt".
    final dealt = state.dealtCounts.entries
        .where((entry) => entry.key != state.viewerMemberId)
        .toList();
    final played = state.playedCards.entries
        .where((entry) => entry.value.isNotEmpty)
        .toList();
    // A trick-taking hand has no board: once a play has landed, an
    // empty "Board / No board cards yet" block above the played faces
    // is noise. Before the hand, and while a board game is still
    // pre-flop, the empty board stays.
    final showBoard =
        step == 0 || state.boardCards.isNotEmpty || played.isEmpty;
    return DekkiFeltSurface(
      child: Padding(
        padding: const EdgeInsets.all(16),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            if (showBoard) ...[
              _FeltHeading(
                step == 0 ? 'Before the hand' : 'Board',
                style: headingStyle,
              ),
              const SizedBox(height: 8),
              SizedBox(
                height: 58,
                child: Center(
                  child: state.boardCards.isEmpty
                      ? const Text('No board cards yet')
                      : Wrap(
                          spacing: 6,
                          children: [
                            for (final card in state.boardCards)
                              DekkiPlayingCard(card: card),
                          ],
                        ),
                ),
              ),
            ],
            if (state.ownCards.isNotEmpty) ...[
              if (showBoard) const SizedBox(height: 12),
              _FeltHeading('Your cards', style: headingStyle),
              const SizedBox(height: 8),
              Center(
                child: Wrap(
                  spacing: 6,
                  children: [
                    for (final card in state.ownCards)
                      DekkiPlayingCard(card: card),
                  ],
                ),
              ),
            ],
            if (dealt.isNotEmpty) ...[
              if (showBoard || state.ownCards.isNotEmpty)
                const SizedBox(height: 12),
              _FeltHeading('Dealt', style: headingStyle),
              const SizedBox(height: 8),
              Wrap(
                alignment: WrapAlignment.center,
                spacing: 16,
                runSpacing: 8,
                children: [
                  for (final entry in dealt)
                    _DealtCount(memberId: entry.key, count: entry.value),
                ],
              ),
            ],
            if (played.isNotEmpty) ...[
              if (showBoard || state.ownCards.isNotEmpty || dealt.isNotEmpty)
                const SizedBox(height: 12),
              _FeltHeading('Played', style: headingStyle),
              const SizedBox(height: 8),
              Wrap(
                alignment: WrapAlignment.center,
                spacing: 16,
                runSpacing: 8,
                children: [
                  for (final entry in played)
                    Column(
                      mainAxisSize: MainAxisSize.min,
                      children: [
                        Wrap(
                          alignment: WrapAlignment.center,
                          spacing: 4,
                          runSpacing: 4,
                          children: [
                            for (final card in entry.value)
                              DekkiPlayingCard(
                                card: card,
                                size: PlayingCardSize.small,
                              ),
                          ],
                        ),
                        const SizedBox(height: 2),
                        Text(entry.key),
                      ],
                    ),
                ],
              ),
            ],
            if (revealed.isNotEmpty) ...[
              const SizedBox(height: 12),
              _FeltHeading('Shown at showdown', style: headingStyle),
              const SizedBox(height: 8),
              Wrap(
                alignment: WrapAlignment.center,
                spacing: 16,
                runSpacing: 8,
                children: [
                  for (final (memberId, card) in revealed)
                    Column(
                      mainAxisSize: MainAxisSize.min,
                      children: [
                        DekkiPlayingCard(
                          card: card,
                          size: PlayingCardSize.small,
                        ),
                        const SizedBox(height: 2),
                        Text(memberId),
                      ],
                    ),
                ],
              ),
            ],
          ],
        ),
      ),
    );
  }
}

/// A felt section label as a heading a screen reader can navigate to;
/// as plain text it was unreachable by heading navigation (#115), the
/// gap fixed for Settings sections in #639 and History sections in
/// #641.
class _FeltHeading extends StatelessWidget {
  const _FeltHeading(this.label, {required this.style});

  final String label;
  final TextStyle? style;

  @override
  Widget build(BuildContext context) {
    return Semantics(
      header: true,
      child: Text(label, style: style, textAlign: TextAlign.center),
    );
  }
}

class _DealtCount extends StatelessWidget {
  const _DealtCount({required this.memberId, required this.count});

  final String memberId;
  final int count;

  @override
  Widget build(BuildContext context) {
    return Column(
      mainAxisSize: MainAxisSize.min,
      children: [
        Wrap(
          alignment: WrapAlignment.center,
          runSpacing: 4,
          children: [
            for (var i = 0; i < count; i++)
              const Padding(
                padding: EdgeInsets.symmetric(horizontal: 1),
                child: DekkiPlayingCard(
                  faceDown: true,
                  size: PlayingCardSize.small,
                ),
              ),
          ],
        ),
        const SizedBox(height: 2),
        Text(memberId),
      ],
    );
  }
}

class _StepControls extends StatelessWidget {
  const _StepControls({
    required this.step,
    required this.total,
    required this.onStepChanged,
  });

  final int step;
  final int total;
  final ValueChanged<int> onStepChanged;

  @override
  Widget build(BuildContext context) {
    return Padding(
      padding: const EdgeInsets.fromLTRB(16, 12, 16, 4),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Row(
            children: [
              OutlinedButton(
                onPressed: step > 0 ? () => onStepChanged(step - 1) : null,
                child: const Text('Previous'),
              ),
              Expanded(
                // Shrinks to one line instead of wrapping at large text
                // scales (the 2x golden wrapped "Step 8 of 16").
                child: FittedBox(
                  fit: BoxFit.scaleDown,
                  child: Semantics(
                    container: true,
                    liveRegion: true,
                    child: Text(
                      'Step $step of $total',
                      textAlign: TextAlign.center,
                      style: Theme.of(context).textTheme.titleMedium,
                    ),
                  ),
                ),
              ),
              FilledButton(
                onPressed: step < total ? () => onStepChanged(step + 1) : null,
                child: const Text('Next'),
              ),
            ],
          ),
          // Name the control and speak its value as a step, not a
          // bare percentage (#115, as with the Hold'em wager slider).
          MergeSemantics(
            child: Semantics(
              label: 'Replay step',
              child: Slider(
                value: step.toDouble(),
                max: total.toDouble(),
                divisions: total == 0 ? null : total,
                label: 'Step $step of $total',
                semanticFormatterCallback: (value) =>
                    'Step ${value.round()} of $total',
                onChanged: (value) => onStepChanged(value.round()),
              ),
            ),
          ),
        ],
      ),
    );
  }
}

class _StepList extends StatelessWidget {
  const _StepList({
    required this.events,
    required this.step,
    required this.viewerMemberId,
    required this.onStepChanged,
  });

  final List<EventView> events;
  final int step;
  final String? viewerMemberId;
  final ValueChanged<int> onStepChanged;

  @override
  Widget build(BuildContext context) {
    return ListView.builder(
      padding: const EdgeInsets.symmetric(vertical: 8),
      itemCount: events.length,
      itemBuilder: (context, index) {
        final event = events[index];
        final current = index + 1 == step;
        final description = replayEventDescription(
          event,
          viewerMemberId: viewerMemberId,
        );
        return ListTile(
          selected: current,
          // The step number is carried by the row's semantic label
          // below; left in, the bare number merges into the label as
          // a prefix ("1\nHand started") with no "Step N of M"
          // context for screen readers (#115), as with the avatar
          // initials on the lobby/Home/History rows.
          leading: ExcludeSemantics(
            child: CircleAvatar(radius: 14, child: Text('${index + 1}')),
          ),
          title: Text(
            description,
            semanticsLabel:
                'Step ${index + 1} of ${events.length}: $description',
            style: Theme.of(context).textTheme.bodyMedium
                ?.copyWith(fontWeight: current ? FontWeight.bold : null),
          ),
          onTap: () => onStepChanged(index + 1),
        );
      },
    );
  }
}

class _CompletionFooter extends StatelessWidget {
  const _CompletionFooter({required this.hand});

  final HandSummary hand;

  @override
  Widget build(BuildContext context) {
    return Container(
      padding: const EdgeInsets.all(16),
      decoration: BoxDecoration(
        border: Border(top: BorderSide(color: Theme.of(context).dividerColor)),
      ),
      child: Text(
        'Result: ${handResultLabel(hand)}',
        style: Theme.of(context).textTheme.titleMedium,
        textAlign: TextAlign.center,
      ),
    );
  }
}
