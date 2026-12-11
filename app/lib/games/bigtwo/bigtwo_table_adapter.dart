import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../api/gen/dekki/card/v1/big_two.pb.dart';
import '../../api/gen/dekki/card/v1/commands.pb.dart';
import '../../api/gen/dekki/card/v1/common.pb.dart' as wire;
import '../../api/gen/dekki/card/v1/table.pb.dart';
import '../../api/table_command_sync.dart';
import '../../api/table_read_sync.dart';
import '../../core/core.dart';
import '../../features/table/table_screen.dart';
import 'bigtwo_view_model.dart';

/// Big Two table UI (#91): the hand sorted by Big Two order, group by
/// rank pattern, play or pass, the lead reset and the finishing order,
/// as a [GameTableAdapter] over the table framework (#80) and the Big
/// Two module's proto view (#77).
///
/// The adapter reads the game state from the [BigTwoView] supplied by
/// [viewOf] for each [SessionView]. The view carries the current play
/// and its owner, the passed seats, the turn seat, the finishing order
/// and cards left, the rank-pattern groups in the viewer's hand, and
/// whether the hand-1 opening play must still contain the 3 of
/// diamonds. The viewer's hand itself comes from the session, as in
/// Euchre; the table screen renders it sorted by Big Two order when
/// constructed with `handSortOrder: HandSortOrder.bigTwoRank`. The
/// table screen supplies the card selection; the adapter turns the
/// selection into [BigTwoCommand]s and submits them through [commands].
///
/// The service projection that delivers a live [BigTwoView] alongside
/// the session view lands with the game-flow slice (#73); until then
/// the owner supplies the view (tests construct it directly) and the
/// adapter's command path is exercised against a fake transport.
///
/// Grouping is only a view (`docs/ui-design.md`, "Big Two: group by
/// rank pattern, not by legal play"): the "Group by pattern" action
/// opens a sheet listing the view's rank-pattern groups, and grouping
/// one drops any grouped group sharing a card with it. The grouped
/// cards are the pending play while the fan selection is empty; tapping
/// cards in the fan selects a different play instead. Grouped cards are
/// not lifted in the fan — the fan's selection is owned by the table
/// screen, so lifting grouped cards needs a #80 follow-up for
/// adapter-driven selection.
///
/// The last combination and its owner stay in the centre until the lead
/// resets: the adapter remembers the last non-empty current play, and
/// when the view clears it the centre announces the reset ("All passed
/// on your 2♣ · centre cleared") instead. No model is needed: this is
/// presentation over the #77 module's view, and no game rule or shared
/// or durable state changes here.
///
/// The mockup screens (`docs/ui-design.md`, Big Two) map to the adapter
/// as:
///
/// - Your 13: the hand in Big Two order with drag-to-select, the
///   "Group by pattern · 5 groups" action, and Play naming the
///   selected combination.
/// - Group by pattern: the sheet listing the five groups with Group /
///   Grouped ✓ chips; grouping is exclusive per card.
/// - Play — felt: the last play and its owner in the centre with the
///   type to beat, passed seats tagged, and Pass / Play.
/// - All passed — your lead: the reset announcement in the centre and
///   Play with no Pass.
/// - Finish: the finishing order with cards left, and Ready.
class BigTwoTableAdapter implements GameTableAdapter {
  BigTwoTableAdapter({
    required this.commands,
    required this.reads,
    required this.viewOf,
  });

  final TableCommandSync commands;
  final TableReadSync reads;

  /// The current Big Two view for a session, or null while none is
  /// available. The owner refreshes it (for example from the game-view
  /// stream) and rebuilds the table screen with the same adapter.
  final BigTwoView? Function(SessionView session) viewOf;

  /// The pattern groups currently grouped, as indices into the view's
  /// `patternGroups`. Cleared when the hand or the viewer's cards
  /// change; the sheet toggles it through [bigtwoApplyGrouping].
  Set<int> _grouped = {};

  /// The last combination played and its owner seat (view seats 0–3),
  /// remembered while the centre still shows it. Cleared when the hand
  /// changes; replaced when a new combination is played.
  ({List<PlayingCard> cards, int ownerSeat})? _lastPlay;

  String? _handId;
  String _handFingerprint = '';

  /// The most recent centre context, used only to present the grouping
  /// sheet from the action-bar button, which receives no context of its
  /// own. Guarded by [BuildContext.mounted] at the point of use.
  BuildContext? _sheetContext;

  void _syncState(SessionView session, BigTwoView? view) {
    final handId = session.hasActiveHand() ? session.activeHand.handId : null;
    final handFingerprint = session.hasActiveHand()
        ? session.activeHand.ownCards
              .map(bigtwoWireCard)
              .whereType<PlayingCard>()
              .map((card) => card.shortLabel)
              .join(' ')
        : '';
    if (handId != _handId || handFingerprint != _handFingerprint) {
      _handId = handId;
      _handFingerprint = handFingerprint;
      _grouped = {};
      _lastPlay = null;
    }
    if (view != null) {
      _grouped = _grouped
          .where((index) => index >= 0 && index < view.patternGroups.length)
          .toSet();
      if (view.hasCurrentPlay()) {
        final cards = bigtwoWireCards(view.currentPlay);
        if (cards.isNotEmpty && view.hasCurrentOwnerSeat()) {
          _lastPlay = (cards: cards, ownerSeat: view.currentOwnerSeat);
        }
      }
    }
  }

  bool _isViewerTurn(SessionView session) {
    return session.viewerMemberId.isNotEmpty &&
        session.hasActiveHand() &&
        session.activeHand.actingMemberId == session.viewerMemberId;
  }

  Future<void> _submit(SessionView session, BigTwoCommand command) async {
    if (!session.hasActiveHand()) {
      return;
    }
    try {
      final result = await commands.submit(
        ApplyCommandRequest(
          act: TurnCommand(handId: session.activeHand.handId, bigTwo: command),
        ),
      );
      if (result.outcome == TableCommandOutcome.committed) {
        await reads.refresh();
      }
    } on StateError {
      // A command is already in flight, or the view went stale under
      // the tap. The next sync update rebuilds the screen.
      return;
    }
  }

  Future<void> _submitReady() async {
    try {
      final result = await commands.submit(
        ApplyCommandRequest(setReady: SetReady(ready: true)),
      );
      if (result.outcome == TableCommandOutcome.committed) {
        await reads.refresh();
      }
    } on StateError {
      return;
    }
  }

  /// The "Group by pattern" sheet from the mockups: the view's
  /// rank-pattern groups with Group / Grouped ✓ chips. Toggling a group
  /// drops any grouped group sharing a card with it. Closing the sheet
  /// refreshes the read sync so the table rebuilds with the new grouped
  /// state (and the Play button names the grouped combination).
  Future<void> _showGroupSheet(SessionView session, BigTwoView view) async {
    final context = _sheetContext;
    if (context == null || !context.mounted) {
      return;
    }
    final handCount = session.hasActiveHand()
        ? session.activeHand.ownCards.length
        : 0;
    await showDekkiBottomSheet<void>(
      context: context,
      title: 'Group by pattern',
      subtitle:
          'Groups by rank pattern in your $handCount · '
          '${view.patternGroups.length} groups',
      bodyBuilder: (sheetContext) =>
          _GroupByPatternSheet(adapter: this, view: view),
    );
    await reads.refresh();
  }

  @override
  Widget buildCenter(BuildContext context, SessionView session) {
    _sheetContext = context;
    final view = viewOf(session);
    _syncState(session, view);
    if (view == null) {
      return _waitingCenter;
    }
    if (view.handComplete) {
      return _finishCenter(session, view);
    }
    final current = bigtwoWireCards(view.currentPlay);
    if (current.isNotEmpty) {
      return _playCenter(session, view, current);
    }
    if (_lastPlay != null) {
      return _leadResetCenter(session, view);
    }
    return _freshLeadCenter(session, view);
  }

  /// The named waiting state (#115): a live region, so arriving at
  /// (or returning to) the wait is announced instead of silent.
  static final _waitingCenter = Semantics(
    liveRegion: true,
    child: const Text('Waiting for the Big Two hand…'),
  );

  /// Centre text as a screen reader meets it (#115): [heading] makes
  /// the state title reachable by heading navigation, [live] announces
  /// a line that changes under a waiting player, and [spoken] replaces
  /// the visible text where it carries a suit glyph or short card
  /// label a screen reader may skip or misread. The visible text
  /// never changes. Mirrors the Hearts centre (#657) and the Euchre
  /// centre (#658).
  Widget _centreText(
    String text, {
    String? spoken,
    bool heading = false,
    bool live = false,
    TextStyle? style,
  }) {
    final child = Text(text, style: style);
    if (spoken == null) {
      return Semantics(header: heading, liveRegion: live, child: child);
    }
    return Semantics(
      header: heading,
      liveRegion: live,
      label: spoken,
      excludeSemantics: true,
      child: child,
    );
  }

  /// A combination's display label spelled out for a semantics label
  /// (#115): a single names its card ('Single King of clubs', not
  /// 'Single K♣') and a straight names its range in words ('Straight
  /// 8 to Queen', not 'Straight 8–Q'). The other labels ('Pair of 3s',
  /// 'Flush') already read as words.
  static String _spokenCombinationLabel(
    BigTwoCombination? kind,
    List<PlayingCard> cards,
  ) {
    if (kind == null || cards.isEmpty) {
      return 'Combination';
    }
    return switch (kind) {
      BigTwoCombination.BIG_TWO_COMBINATION_SINGLE =>
        'Single ${cards.single.accessibleName}',
      BigTwoCombination.BIG_TWO_COMBINATION_STRAIGHT =>
        'Straight ${cards.first.rank.spokenName} to '
            '${cards.last.rank.spokenName}',
      _ => bigtwoCombinationLabel(kind, cards),
    };
  }

  Widget _centerColumn(List<Widget> children) {
    return Column(
      mainAxisSize: MainAxisSize.min,
      children: [
        for (var i = 0; i < children.length; i++) ...[
          if (i > 0) const SizedBox(height: 8),
          children[i],
        ],
      ],
    );
  }

  Widget _playCenter(
    SessionView session,
    BigTwoView view,
    List<PlayingCard> current,
  ) {
    final ownerSeat = view.hasCurrentOwnerSeat() ? view.currentOwnerSeat : 0;
    final ownerName = bigtwoSeatName(session, ownerSeat);
    final kind = bigtwoClassifySelection(current);
    final typeLabel = kind == null
        ? 'Combination'
        : bigtwoCombinationLabel(kind, current);
    final children = <Widget>[
      // Heading for navigation, live so a new play — and whose it
      // is — is announced to a waiting player (#115). The visible
      // title shouts in caps; the spoken label does not.
      _centreText(
        'LAST PLAY · ${ownerName.toUpperCase()}',
        spoken: 'Last play, ${ownerName == 'You' ? 'you' : ownerName}',
        heading: true,
        live: true,
      ),
      Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          for (var i = 0; i < current.length; i++) ...[
            if (i > 0) const SizedBox(width: 4),
            DekkiPlayingCard(card: current[i]),
          ],
        ],
      ),
      _centreText(
        '$typeLabel to beat',
        spoken: '${_spokenCombinationLabel(kind, current)} to beat',
        live: true,
      ),
    ];
    if (bigtwoPassedLine(session, view) case final passed?) {
      // Who has passed changes under the viewer: announce it (#115).
      children.add(_centreText(passed, live: true));
    }
    return _centerColumn(children);
  }

  Widget _leadResetCenter(SessionView session, BigTwoView view) {
    final last = _lastPlay!;
    final leaderSeat = view.turnSeat >= 0 && view.turnSeat <= 3
        ? view.turnSeat
        : last.ownerSeat;
    final viewerSeat = bigtwoViewerSeat(session);
    final isViewerLead =
        viewerSeat != 0 && bigtwoViewSeat(viewerSeat) == leaderSeat;
    final leaderName = bigtwoSeatName(session, leaderSeat);
    final kind = bigtwoClassifySelection(last.cards);
    final playedLabel = last.cards.length == 1
        ? last.cards.single.shortLabel
        : kind == null
        ? 'combination'
        : () {
            final label = bigtwoCombinationLabel(kind, last.cards);
            return '${label[0].toLowerCase()}${label.substring(1)}';
          }();
    // The reset line spelled out (#115): a single names its card
    // ('your 2 of clubs'), a combination reads in words, and the
    // '·' separator becomes a comma a screen reader pauses on.
    final playedSpoken = last.cards.length == 1
        ? last.cards.single.accessibleName
        : () {
            final label = _spokenCombinationLabel(kind, last.cards);
            return '${label[0].toLowerCase()}${label.substring(1)}';
          }();
    return _centerColumn([
      _centreText(
        isViewerLead ? 'YOUR LEAD' : '${leaderName.toUpperCase()} LEADS',
        spoken: isViewerLead ? 'Your lead' : '$leaderName leads',
        heading: true,
        live: true,
        style: const TextStyle(fontWeight: FontWeight.w700),
      ),
      _centreText(
        'All passed on ${bigtwoPossessive(session, last.ownerSeat)} '
        '$playedLabel · centre cleared',
        spoken:
            'All passed on ${bigtwoPossessive(session, last.ownerSeat)} '
            '$playedSpoken, centre cleared',
        live: true,
      ),
    ]);
  }

  Widget _freshLeadCenter(SessionView session, BigTwoView view) {
    final viewerSeat = bigtwoViewerSeat(session);
    final isViewerLead =
        viewerSeat != 0 && bigtwoViewSeat(viewerSeat) == view.turnSeat;
    final leaderName = bigtwoSeatName(session, view.turnSeat);
    final children = <Widget>[
      // Heading for navigation, live so a new lead is announced to
      // a waiting player (#115).
      _centreText(
        isViewerLead ? 'Your lead' : '$leaderName leads',
        heading: true,
        live: true,
        style: const TextStyle(fontWeight: FontWeight.w700),
      ),
      if (view.openingCardRequired)
        _centreText(
          'The opening play must include 3♦',
          spoken: 'The opening play must include 3 of diamonds',
          live: true,
        )
      else
        _centreText(
          isViewerLead
              ? 'Play any single, pair, triple or five-card hand'
              : 'Any combination may start the round',
          live: true,
        ),
    ];
    return _centerColumn(children);
  }

  Widget _finishCenter(SessionView session, BigTwoView view) {
    final placed = <int>{};
    // The header row is visual only (#115): each finish row below
    // reads as one labelled stop carrying its own column meanings
    // ('1st, Jo, 0 cards left'), so the headers would only repeat
    // as disconnected stops.
    final rows = <TableRow>[
      const TableRow(
        children: [
          ExcludeSemantics(
            child: Padding(
              padding: EdgeInsets.only(right: 16),
              child: Text(
                'Finish',
                style: TextStyle(fontWeight: FontWeight.w700),
              ),
            ),
          ),
          ExcludeSemantics(
            child: Padding(
              padding: EdgeInsets.only(right: 16),
              child: Text(
                'Player',
                style: TextStyle(fontWeight: FontWeight.w700),
              ),
            ),
          ),
          ExcludeSemantics(
            child: Text(
              'Cards left',
              style: TextStyle(fontWeight: FontWeight.w700),
            ),
          ),
        ],
      ),
    ];
    var place = 0;
    for (final seat in view.finishOrder) {
      place++;
      placed.add(seat);
      rows.add(_finishRow(session, view, place, seat));
    }
    for (var seat = 0; seat < 4; seat++) {
      if (!placed.contains(seat)) {
        place++;
        rows.add(_finishRow(session, view, place, seat));
      }
    }
    final winner = view.finishOrder.isEmpty
        ? null
        : bigtwoSeatName(session, view.finishOrder.first);
    return _centerColumn([
      // Heading for navigation, live so the result — and who
      // finished first — is announced when the hand ends under a
      // waiting player (#115).
      _centreText(
        'Hand complete',
        spoken: winner == null
            ? 'Hand complete'
            : 'Hand complete, ${winner == 'You' ? 'you' : winner} '
                  'finished first',
        heading: true,
        live: true,
        style: const TextStyle(fontWeight: FontWeight.w700),
      ),
      Table(
        defaultColumnWidth: const IntrinsicColumnWidth(),
        columnWidths: const {1: FlexColumnWidth()},
        children: rows,
      ),
    ]);
  }

  TableRow _finishRow(
    SessionView session,
    BigTwoView view,
    int place,
    int seat,
  ) {
    final viewerSeat = bigtwoViewerSeat(session);
    final isViewer = viewerSeat != 0 && bigtwoViewSeat(viewerSeat) == seat;
    final cardsLeft = bigtwoCardsLeftForSeat(view, seat);
    // One spoken stop per row (#115): place, player and cards left
    // together, instead of three disconnected cell stops. The label
    // rides on the first cell; the other cells are excluded.
    return TableRow(
      children: [
        Semantics(
          label:
              '${bigtwoFinishPlace(place)}, '
              '${bigtwoSeatName(session, seat)}, '
              '$cardsLeft ${cardsLeft == 1 ? 'card' : 'cards'} left',
          excludeSemantics: true,
          child: Padding(
            padding: const EdgeInsets.only(right: 16),
            child: Text(bigtwoFinishPlace(place)),
          ),
        ),
        ExcludeSemantics(
          child: Padding(
            padding: const EdgeInsets.only(right: 16),
            child: Text(
              bigtwoSeatName(session, seat),
              style: isViewer
                  ? const TextStyle(fontWeight: FontWeight.w700)
                  : null,
            ),
          ),
        ),
        ExcludeSemantics(child: Text('$cardsLeft')),
      ],
    );
  }

  @override
  List<DekkiActionSpec> actions(
    SessionView session,
    Set<PlayingCard> selection,
  ) {
    final view = viewOf(session);
    _syncState(session, view);
    if (view == null) {
      return const [];
    }
    if (view.handComplete) {
      return [
        DekkiActionSpec(
          label: 'Ready',
          requiresTurn: false,
          onPressed: () => unawaited(_submitReady()),
        ),
      ];
    }
    if (!session.hasActiveHand()) {
      return const [];
    }
    final specs = <DekkiActionSpec>[];
    if (view.patternGroups.isNotEmpty) {
      final groupCount = view.patternGroups.length;
      specs.add(
        DekkiActionSpec(
          label:
              'Group by pattern · '
              '${groupCount == 1 ? '1 group' : '$groupCount groups'}',
          variant: DekkiActionVariant.tonal,
          flex: 2,
          onPressed: () => unawaited(_showGroupSheet(session, view)),
        ),
      );
    }
    if (!_isViewerTurn(session)) {
      return specs;
    }
    final current = bigtwoWireCards(view.currentPlay);
    if (current.isNotEmpty) {
      specs.add(
        DekkiActionSpec(
          label: 'Pass',
          variant: DekkiActionVariant.outlined,
          onPressed: () => unawaited(
            _submit(session, BigTwoCommand(passTurn: wire.Empty())),
          ),
        ),
      );
    }
    specs.add(_playAction(session, view, selection, current));
    return specs;
  }

  /// The Play action for the effective selection: the fan selection when
  /// non-empty, otherwise the grouped pattern cards. The label names the
  /// combination; the button stays disabled with a reason when the
  /// selection is not a legal combination, does not beat the current
  /// play, or misses the required opening 3♦. The service remains the
  /// authority — this is the local check the mockups show.
  DekkiActionSpec _playAction(
    SessionView session,
    BigTwoView view,
    Set<PlayingCard> selection,
    List<PlayingCard> current,
  ) {
    final effective = selection.isNotEmpty
        ? PlayingCard.sortHand(selection, HandSortOrder.bigTwoRank)
        : bigtwoGroupedCards(_grouped, view.patternGroups);
    if (effective.isEmpty) {
      return const DekkiActionSpec(label: 'Play', onPressed: null);
    }
    final kind = bigtwoClassifySelection(effective);
    if (kind == null) {
      return const DekkiActionSpec(label: 'Not a combination', onPressed: null);
    }
    if (view.openingCardRequired &&
        !effective.contains(
          const PlayingCard(CardRank.three, CardSuit.diamonds),
        )) {
      return const DekkiActionSpec(label: 'Must include 3♦', onPressed: null);
    }
    if (current.isNotEmpty && !bigtwoBeats(effective, current)) {
      final currentKind = bigtwoClassifySelection(current);
      final currentLabel = currentKind == null
          ? 'Combination'
          : bigtwoCombinationLabel(currentKind, current);
      return DekkiActionSpec(
        label: 'Doesn’t beat $currentLabel',
        onPressed: null,
      );
    }
    return DekkiActionSpec(
      label: bigtwoPlayLabel(kind, effective),
      flex: 2,
      onPressed: () => unawaited(
        _submit(
          session,
          BigTwoCommand(
            playCards: wire.CardList(
              cards: effective.map(bigtwoPlayingCardToWire),
            ),
          ),
        ),
      ),
    );
  }

  @override
  TablePlayerDetails playerDetails(SessionView session, MemberView player) {
    final view = viewOf(session);
    _syncState(session, view);
    if (view == null || !player.hasSeatNumber()) {
      return const TablePlayerDetails();
    }
    final viewSeat = bigtwoViewSeat(player.seatNumber);
    if (viewSeat < 0 || viewSeat > 3) {
      return const TablePlayerDetails();
    }
    final cardsLeft = bigtwoCardsLeftForSeat(view, viewSeat);
    final passed = view.passedSeats.contains(viewSeat);
    final finishIndex = view.finishOrder.indexOf(viewSeat);
    final isCurrentOwner =
        view.hasCurrentOwnerSeat() && view.currentOwnerSeat == viewSeat;
    final String tag;
    if (finishIndex >= 0) {
      tag = 'Finished ${bigtwoFinishPlace(finishIndex + 1)}';
    } else if (passed) {
      tag = 'Passed';
    } else {
      tag = '🂠 $cardsLeft';
    }
    final rows = <DekkiDetailRow>[
      DekkiDetailRow(label: 'Cards left', value: '$cardsLeft'),
    ];
    if (isCurrentOwner) {
      final current = bigtwoWireCards(view.currentPlay);
      rows.add(
        DekkiDetailRow(
          label: 'Last play',
          value: current.map((card) => card.shortLabel).join(' '),
        ),
      );
    } else if (passed) {
      rows.add(const DekkiDetailRow(label: 'Last play', value: 'Passed'));
    }
    if (finishIndex >= 0) {
      rows.add(
        DekkiDetailRow(
          label: 'Finish',
          value: bigtwoFinishPlace(finishIndex + 1),
        ),
      );
    }
    return TablePlayerDetails(tag: tag, rows: rows);
  }
}

/// The mockup's "Group by pattern" sheet: the view's rank-pattern
/// groups with Group / Grouped ✓ chips.
///
/// Toggling a group drops any grouped group sharing a card with it
/// (one card, one group); the sheet keeps its own visual state so the
/// toggle round-trip needs no screen rebuild, while the grouped set
/// itself lives on the adapter, where the Play action reads it. Closing
/// the sheet refreshes the table so the Play button names the grouped
/// combination.
class _GroupByPatternSheet extends StatefulWidget {
  const _GroupByPatternSheet({required this.adapter, required this.view});

  final BigTwoTableAdapter adapter;
  final BigTwoView view;

  @override
  State<_GroupByPatternSheet> createState() => _GroupByPatternSheetState();
}

class _GroupByPatternSheetState extends State<_GroupByPatternSheet> {
  void _toggle(int index) {
    setState(() {
      widget.adapter._grouped = bigtwoApplyGrouping(
        widget.adapter._grouped,
        index,
        widget.view.patternGroups,
      );
    });
  }

  @override
  Widget build(BuildContext context) {
    final grouped = widget.adapter._grouped;
    final groups = widget.view.patternGroups;
    return Column(
      mainAxisSize: MainAxisSize.min,
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        const Text(
          'Grouping is only a view — nothing is played until you tap Play.',
        ),
        const SizedBox(height: 12),
        for (var i = 0; i < groups.length; i++)
          Padding(
            padding: const EdgeInsets.only(bottom: 8),
            child: Row(
              children: [
                Expanded(
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    mainAxisSize: MainAxisSize.min,
                    children: [
                      Text(
                        bigtwoPatternGroupName(groups[i]),
                        style: const TextStyle(fontWeight: FontWeight.w700),
                      ),
                      Text(bigtwoPatternGroupCardsLabel(groups[i])),
                    ],
                  ),
                ),
                const SizedBox(width: 8),
                // The visible chip text is the same on every row, so
                // the accessible name names the group it toggles and
                // the toggled flag carries the grouped state; without
                // this a screen reader meets five identical "Group"
                // buttons and a "Grouped ✓" with no group named.
                Semantics(
                  button: true,
                  enabled: true,
                  toggled: grouped.contains(i),
                  label:
                      '${grouped.contains(i) ? 'Ungroup' : 'Group'} '
                      '${bigtwoPatternGroupName(groups[i])}',
                  onTap: () => _toggle(i),
                  child: ExcludeSemantics(
                    child: grouped.contains(i)
                        ? FilledButton.tonal(
                            onPressed: () => _toggle(i),
                            child: const Text('Grouped ✓'),
                          )
                        : OutlinedButton(
                            onPressed: () => _toggle(i),
                            child: const Text('Group'),
                          ),
                  ),
                ),
              ],
            ),
          ),
        if (grouped.isNotEmpty) ...[
          const SizedBox(height: 4),
          // Live region: toggling a chip changes this summary away
          // from the focused button, so announce the new set.
          Semantics(
            liveRegion: true,
            child: Text(
              '${grouped.length} ${grouped.length == 1 ? 'group' : 'groups'} set: '
              '${[for (final index in grouped.toList()..sort())
                if (index >= 0 && index < groups.length) bigtwoPatternGroupName(groups[index])].join(', ')}',
            ),
          ),
        ],
      ],
    );
  }
}
