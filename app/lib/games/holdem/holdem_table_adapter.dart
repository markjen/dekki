import 'dart:async';

import 'package:fixnum/fixnum.dart';
import 'package:material_ui/material_ui.dart';

import '../../api/gen/dekki/card/v1/commands.pb.dart';
import '../../api/gen/dekki/card/v1/common.pb.dart' as wire;
import '../../api/gen/dekki/card/v1/holdem.pb.dart';
import '../../api/gen/dekki/card/v1/table.pb.dart';
import '../../api/table_command_sync.dart';
import '../../api/table_read_sync.dart';
import '../../core/core.dart';
import '../../features/table/table_screen.dart';
import 'holdem_betting_panel.dart';
import 'holdem_view_model.dart';

/// Hold'em table UI (#90): the felt with board and pot, bets on the
/// felt, the betting panel, sending and stale states, side pots,
/// showdown and the zero-stack state, as a [GameTableAdapter] over the
/// table framework (#80) and the Hold'em module's proto view (#79).
///
/// The adapter reads the game state from the [HoldEmView] supplied by
/// [viewOf] for each [SessionView]. The view carries the board, the
/// pots with eligibility, the viewer's legal actions with their
/// server-computed ranges, the current-street commitments, the
/// showdown reveals and the settlement awards. The table screen
/// supplies the table membership, the turn and the card selection; the
/// adapter turns actions into [HoldEmCommand]s and submits them through
/// [commands].
///
/// The service projection that delivers a live [HoldEmView] alongside
/// the session view lands with the game-flow slice (#73); until then the
/// owner supplies the view (tests construct it directly) and the
/// adapter's command path is exercised against a fake transport.
///
/// Amount math is display-only: the betting panel shows `Raise to X ·
/// Adds Y · Stack after Z` from the server's range, and only amounts
/// inside that range submit. The client never computes legality beyond
/// the range.
///
/// Out of turn the Fold and Call/Check buttons stay visible but
/// disabled (the framework disables them), as in the mockups; Raise is
/// not offered out of turn because whether a raise will be legal is
/// not in the view. While a command is in flight the panel shows
/// `Sending …` with every input disabled, the action bar specs come
/// back disabled (`TableCommandSync.hasPending`, which also covers a
/// lost response awaiting retry), and the adapter nudges a sync
/// refresh when the command starts so the framework rebuilds the bar
/// promptly instead of waiting for the next poll; a second submit is
/// refused by [TableCommandSync] itself, so a double tap cannot send
/// twice.
///
/// The shared hand view supplies folds, total contributions and settled
/// pot winners. Older snapshots still use eligibility and award inference.
/// The showdown headline, reveal awards and player-detail winnings read
/// the live settled pots first and fall back to the view's awards, so a
/// current table stream drives the result even when the Hold'em view's
/// awards are absent.
///
/// The centre's semantics (#115) mirror the Hearts (#657), Euchre
/// (#658) and Big Two (#659) centres: the state title is a heading,
/// state that changes under a waiting player (pot, board, street and
/// actor, bets and folds, the result) is a live region, and spoken
/// labels replace caps titles, '·' separators and fragmented card
/// rows. Labels carry only already-visible public state: shown
/// reveals are named, mucked hands stay mucked.
///
/// No model is needed: this is presentation only. No game rule or
/// shared state changes; the adapter only renders the server's view
/// and submits the commands the view authorises.
class HoldemTableAdapter implements GameTableAdapter {
  HoldemTableAdapter({
    required this.commands,
    required this.reads,
    required this.viewOf,
  });

  final TableCommandSync commands;
  final TableReadSync reads;

  /// The current Hold'em view for a session, or null while none is
  /// available. The owner refreshes it (for example from the game-view
  /// stream) and rebuilds the table screen with the same adapter.
  final HoldEmView? Function(SessionView session) viewOf;

  /// Betting-panel state: open/closed, sending, and the stale notice
  /// from a refused wager. The panel observes this; the action bar's
  /// Raise button opens it.
  final HoldemBettingController _betting = HoldemBettingController();

  String? _handId;

  /// The wager most recently submitted, for the retry path and the
  /// stale notice after a refused retry.
  int? _lastWagerTarget;

  /// Member ids seen eligible for a pot in the current hand, for the
  /// folded-seat inference: a seat that was eligible and is eligible
  /// for no pot now has folded (see [holdemIsFolded]). Cleared when
  /// the hand changes.
  final Set<String> _everEligible = {};

  void _syncState(SessionView session, HoldEmView? view) {
    final handId = session.hasActiveHand() ? session.activeHand.handId : null;
    if (handId != _handId) {
      _handId = handId;
      _lastWagerTarget = null;
      _everEligible.clear();
      _betting.resetForHand();
    }
    if (view != null) {
      for (final pot in view.pots) {
        _everEligible.addAll(pot.eligibleMemberIds);
      }
    }
  }

  bool _isViewerTurn(SessionView session) {
    return session.viewerMemberId.isNotEmpty &&
        session.hasActiveHand() &&
        session.activeHand.actingMemberId == session.viewerMemberId;
  }

  Future<TableCommandResult?> _submit(
    SessionView session,
    HoldEmCommand command,
  ) async {
    if (!session.hasActiveHand()) {
      return null;
    }
    try {
      final pending = commands.submit(
        ApplyCommandRequest(
          act: TurnCommand(handId: session.activeHand.handId, holdEm: command),
        ),
      );
      // The framework rebuilds the action bar only on a sync update,
      // so nudge one now: the next build reads `hasPending` and the
      // bar renders disabled while this command is in flight, instead
      // of staying enabled-looking until the next poll. The refresh
      // is best-effort — a failed read must not fail the submit.
      reads.refresh().ignore();
      final result = await pending;
      if (result.outcome == TableCommandOutcome.committed) {
        await reads.refresh();
      }
      return result;
    } on StateError {
      // A command is already in flight, or the view went stale under
      // the tap. The next sync update rebuilds the screen.
      return null;
    }
  }

  Future<void> _submitReady() async {
    try {
      final pending = commands.submit(
        ApplyCommandRequest(setReady: SetReady(ready: true)),
      );
      // As in [_submit]: nudge a rebuild so the bar renders disabled
      // while the Ready is in flight.
      reads.refresh().ignore();
      final result = await pending;
      if (result.outcome == TableCommandOutcome.committed) {
        await reads.refresh();
      }
    } on StateError {
      return;
    }
  }

  /// Maps a command outcome onto the panel's outcome, handling the
  /// panel state. `null` means the submit never started (a command
  /// was already in flight): the panel treats it as retryable, and
  /// Retry resolves the pending command.
  Future<HoldemSubmitOutcome> _wagerOutcome(
    TableCommandResult? result,
    int target,
  ) async {
    switch (result?.outcome) {
      case TableCommandOutcome.committed:
        _betting.closePanel();
        return HoldemSubmitOutcome.committed;
      case TableCommandOutcome.conflict:
        await reads.refresh();
        final current = reads.current.session;
        final freshView = current == null ? null : viewOf(current);
        final raiser = current == null || freshView == null
            ? null
            : holdemStaleRaiser(current, freshView);
        _betting.noteStale(
          detail: raiser == null
              ? 'the pot and range changed'
              : '${raiser.name} raised to ${raiser.amount}',
          draft: target,
        );
        return HoldemSubmitOutcome.conflict;
      case TableCommandOutcome.retryable:
      case null:
        return HoldemSubmitOutcome.retryable;
      case TableCommandOutcome.rejected:
        return HoldemSubmitOutcome.rejected;
    }
  }

  Future<HoldemSubmitOutcome> _submitWager(
    SessionView session,
    int target,
  ) async {
    _lastWagerTarget = target;
    _betting.setSending(true);
    try {
      // An all-in submits the server's distinct all-in command when
      // the view offers one; any other amount submits a wager to the
      // cumulative street total.
      final view = viewOf(session);
      final range = view == null ? null : holdemWagerRange(view);
      final command = range?.allIn != null && target == range!.allIn
          ? HoldEmCommand(allIn: wire.Empty())
          : HoldEmCommand(wagerTo: Int64(target));
      final result = await _submit(session, command);
      return await _wagerOutcome(result, target);
    } finally {
      _betting.setSending(false);
    }
  }

  Future<HoldemSubmitOutcome> _retryWager(SessionView session) async {
    _betting.setSending(true);
    try {
      final pending = commands.retryPending();
      // As in [_submit]: nudge a rebuild so the bar renders disabled
      // while the retry is in flight.
      reads.refresh().ignore();
      final result = await pending;
      if (result.outcome == TableCommandOutcome.committed) {
        await reads.refresh();
      }
      return await _wagerOutcome(result, _lastWagerTarget ?? 0);
    } on StateError {
      return HoldemSubmitOutcome.retryable;
    } finally {
      _betting.setSending(false);
    }
  }

  @override
  Widget buildCenter(BuildContext context, SessionView session) {
    final view = viewOf(session);
    _syncState(session, view);
    if (view == null) {
      return _waitingCenter;
    }
    return switch (view.phase) {
      HoldEmPhase.HOLD_EM_PHASE_SHOWDOWN ||
      HoldEmPhase.HOLD_EM_PHASE_COMPLETE => _showdownCenter(session, view),
      HoldEmPhase.HOLD_EM_PHASE_PREFLOP ||
      HoldEmPhase.HOLD_EM_PHASE_FLOP ||
      HoldEmPhase.HOLD_EM_PHASE_TURN ||
      HoldEmPhase.HOLD_EM_PHASE_RIVER => _playCenter(context, session, view),
      // Unspecified (and any unknown wire value) carries no hand
      // state to show; the live projection already maps it to a null
      // view, so this is the same named wait.
      _ => _waitingCenter,
    };
  }

  /// The named waiting state (#115): a live region, so arriving at
  /// (or returning to) the wait is announced instead of silent.
  static final _waitingCenter = Semantics(
    liveRegion: true,
    child: const Text('Waiting for the Hold’em hand…'),
  );

  /// Centre text as a screen reader meets it (#115): [heading] makes
  /// the state title reachable by heading navigation, [live] announces
  /// a line that changes under a waiting player, and [spoken] replaces
  /// the visible text where it shouts in caps or carries a '·'
  /// separator a screen reader may skip. The visible text never
  /// changes. Mirrors the Hearts centre (#657), the Euchre centre
  /// (#658) and the Big Two centre (#659).
  Widget _centreText(
    String text, {
    String? spoken,
    bool heading = false,
    bool live = false,
    TextStyle? style,
    TextAlign? textAlign,
  }) {
    final child = Text(text, style: style, textAlign: textAlign);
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

  String _name(
    SessionView session,
    String memberId, {
    String viewerName = 'You',
  }) {
    if (memberId == session.viewerMemberId) {
      return viewerName;
    }
    return holdemMember(session, memberId)?.displayName ?? 'Seat';
  }

  String _seatName(SessionView session, int seat) {
    if (seat == 0) {
      return 'Seat';
    }
    if (seat == holdemViewerSeat(session)) {
      return 'You';
    }
    return holdemNameOnSeat(session, seat) ?? 'Seat $seat';
  }

  Widget _boardRow(HoldEmView view) {
    final cards = view.board
        .map(holdemWireCard)
        .whereType<PlayingCard>()
        .toList();
    if (cards.isEmpty) {
      return const SizedBox.shrink();
    }
    final children = <Widget>[];
    for (var i = 0; i < 5; i++) {
      if (children.isNotEmpty) {
        children.add(const SizedBox(width: 4));
      }
      if (i < cards.length) {
        children.add(DekkiPlayingCard(card: cards[i]));
      } else {
        children.add(const DekkiPlayingCard(faceDown: true));
      }
    }
    // One announced stop for the board (#115): the cards in words,
    // live so a new street is announced as it lands. The face-down
    // placeholders for undealt streets are visual only — they are
    // not hidden cards and must not read as 'Face-down card' stops.
    return Semantics(
      label: 'Board: ${cards.map((card) => card.accessibleName).join(', ')}',
      liveRegion: true,
      excludeSemantics: true,
      child: Row(mainAxisSize: MainAxisSize.min, children: children),
    );
  }

  /// Bets on the felt, as in the mockups: one chip per seat with a
  /// current-street bet, `folded` for seats that folded, and the pot.
  Widget _betsRow(SessionView session, HoldEmView view) {
    final chips = <Widget>[];
    for (final member in session.members) {
      if (!member.hasSeatNumber()) {
        continue;
      }
      final commitment = holdemCommitmentOf(view, member.memberId);
      if (holdemIsFolded(
        session,
        view,
        member.memberId,
        everEligible: _everEligible,
      )) {
        // Bets and folds change under a waiting player: announce
        // them, with a verb the bare visible number lacks (#115).
        chips.add(
          _centreText('${_name(session, member.memberId)} folded', live: true),
        );
      } else if (commitment > 0) {
        chips.add(
          _centreText(
            '${_name(session, member.memberId)} $commitment',
            spoken: '${_name(session, member.memberId)} bet $commitment',
            live: true,
          ),
        );
      }
    }
    if (chips.isEmpty && view.pots.isEmpty) {
      return const SizedBox.shrink();
    }
    // Visual duplicate of the centre's pot title (or the side-pots
    // tile total): excluded so the pot is not announced twice (#115).
    chips.add(
      ExcludeSemantics(
        child: Text(
          'Pot ${holdemPotTotal(view)}',
          style: const TextStyle(fontWeight: FontWeight.w700),
        ),
      ),
    );
    return Wrap(
      alignment: WrapAlignment.center,
      spacing: 8,
      runSpacing: 4,
      children: chips,
    );
  }

  /// `Main` for the main pot, `Side` for a lone side pot, `Side 1`,
  /// `Side 2`, … when there are several.
  String _potLabel(int index, int count) {
    if (index == 0) {
      return 'Main';
    }
    return count == 2 ? 'Side' : 'Side $index';
  }

  String _potEligibleNames(SessionView session, Pot pot) {
    final names = <String>[];
    for (final member in session.members) {
      if (pot.eligibleMemberIds.contains(member.memberId)) {
        names.add(_name(session, member.memberId, viewerName: 'you'));
      }
    }
    return names.join(', ');
  }

  /// A pot row spelled out for a semantics label (#115): 'Main pot
  /// 1455, eligible: Mia, Priya, you', not the visible 'Main 1455 ·
  /// Mia, Priya, you' with its bare name list.
  String _spokenPot(SessionView session, Pot pot, int index, int count) {
    final label = '${_potLabel(index, count)} pot ${pot.amount}';
    final eligible = _potEligibleNames(session, pot);
    return eligible.isEmpty ? label : '$label, eligible: $eligible';
  }

  Widget _playCenter(
    BuildContext context,
    SessionView session,
    HoldEmView view,
  ) {
    final children = <Widget>[
      if (view.pots.length <= 1)
        // Heading for navigation, live so the pot is announced as it
        // grows under a waiting player (#115). The visible title
        // shouts in caps; the spoken label does not.
        _centreText(
          'POT ${holdemPotTotal(view)}',
          spoken: 'Pot ${holdemPotTotal(view)}',
          heading: true,
          live: true,
          style: const TextStyle(fontWeight: FontWeight.w700),
        ),
      _boardRow(view),
      // Street and actor change under the viewer: announce them.
      // With side pots there is no pot title, so this line carries
      // the centre's heading instead (#115).
      _centreText(
        '${holdemPhaseLabel(view.phase)} · ${_actingLine(session, view)}',
        spoken:
            '${holdemPhaseLabel(view.phase)}, '
            '${_actingLine(session, view)}',
        heading: view.pots.length > 1,
        live: true,
      ),
      _betsRow(session, view),
    ];
    if (view.pots.length > 1) {
      children.add(_sidePots(context, session, view));
    }
    final viewerId = session.viewerMemberId;
    if (viewerId.isNotEmpty) {
      if (holdemStackOf(session, viewerId) == 0 &&
          !holdemIsAllIn(session, view, viewerId)) {
        children.add(
          _centreText(
            'You’re out of chips. Ask the host for chips.',
            live: true,
            style: const TextStyle(fontWeight: FontWeight.w700),
          ),
        );
        children.add(const Text('Only the host can add chips, between hands.'));
      } else if (holdemIsAllIn(session, view, viewerId)) {
        children.add(_centreText('You are all-in.', live: true));
      }
    }
    children.add(_bettingPanelHost(session, view));
    return _centerColumn(children);
  }

  String _actingLine(SessionView session, HoldEmView view) {
    final turnSeat = view.turnSeat;
    if (turnSeat == 0) {
      // No one to act: the board is running out to the next street.
      return switch (view.phase) {
        HoldEmPhase.HOLD_EM_PHASE_FLOP => 'dealing the turn',
        HoldEmPhase.HOLD_EM_PHASE_TURN => 'dealing the river',
        HoldEmPhase.HOLD_EM_PHASE_RIVER => 'going to showdown',
        _ => 'waiting',
      };
    }
    if (turnSeat == holdemViewerSeat(session)) {
      return 'your turn';
    }
    return '${holdemNameOnSeat(session, turnSeat) ?? 'Seat $turnSeat'}'
        ' to act';
  }

  /// Expandable side pots with eligibility, as in the mockups.
  Widget _sidePots(BuildContext context, SessionView session, HoldEmView view) {
    return ExpansionTile(
      key: const ValueKey('holdem-pots'),
      // The tile sits on the felt, so the heading needs the felt's
      // accessible foreground instead of the default ListTile title
      // colour (dark text on dark felt, 1.51:1 in light theme).
      // An explicit style holds in both collapsed and expanded states.
      // The visible title shouts in caps; the spoken label does
      // not (#115).
      title: Semantics(
        label: 'Pots ${holdemPotTotal(view)}',
        excludeSemantics: true,
        child: Text(
          'POTS ${holdemPotTotal(view)}',
          style: TextStyle(color: context.dekkiColors.feltInk),
        ),
      ),
      children: [
        for (var i = 0; i < view.pots.length; i++)
          Padding(
            padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 2),
            child: _centreText(
              '${_potLabel(i, view.pots.length)} ${view.pots[i].amount} · '
              '${_potEligibleNames(session, view.pots[i])}',
              spoken: _spokenPot(session, view.pots[i], i, view.pots.length),
            ),
          ),
      ],
    );
  }

  /// The betting panel host: the panel itself when the viewer is to act
  /// with a legal wager and opened it from the Raise button, nothing
  /// otherwise. The host listens to the betting controller, so opening
  /// the panel needs no table-screen rebuild.
  Widget _bettingPanelHost(SessionView session, HoldEmView view) {
    final range = holdemWagerRange(view);
    if (!_isViewerTurn(session) || range == null) {
      return const SizedBox.shrink();
    }
    final viewerId = session.viewerMemberId;
    final ownCards = view.ownCards
        .map(holdemWireCard)
        .whereType<PlayingCard>()
        .toList();
    return KeyedSubtree(
      key: const ValueKey('holdem-betting-panel-host'),
      child: AnimatedBuilder(
        animation: _betting,
        builder: (context, _) {
          if (!_betting.panelOpen) {
            return const SizedBox.shrink();
          }
          return HoldemBettingPanel(
            key: const ValueKey('holdem-betting-panel'),
            controller: _betting,
            range: range,
            callAmount: holdemCallAmount(view) ?? 0,
            ownCommitment: holdemCommitmentOf(view, viewerId),
            stack: holdemStackOf(session, viewerId),
            potTotal: holdemPotTotal(view),
            currentBet: view.currentBet.toInt(),
            ownCards: ownCards,
            onSubmit: (target) => _submitWager(session, target),
            onRetry: () => _retryWager(session),
            onClose: _betting.closePanel,
          );
        },
      ),
    );
  }

  Widget _showdownCenter(SessionView session, HoldEmView view) {
    final winnings = _winnings(session, view);
    final children = <Widget>[
      // Heading for navigation, live so the result is announced
      // when the hand ends under a waiting player (#115).
      _centreText(
        _showdownHeadline(session, view, winnings),
        heading: true,
        live: true,
        style: const TextStyle(fontWeight: FontWeight.w700),
        textAlign: TextAlign.center,
      ),
      _boardRow(view),
    ];
    final settledPots = session.activeHand.pots;
    if (settledPots.any((pot) => pot.winnerMemberIds.isNotEmpty)) {
      for (var i = 0; i < settledPots.length; i++) {
        children.add(
          _settledPotRow(session, settledPots[i], i, settledPots.length),
        );
      }
    } else {
      for (var i = 0; i < view.pots.length; i++) {
        children.add(_showdownPotRow(session, view, i));
      }
    }
    for (final reveal in view.reveals) {
      children.add(_revealRow(session, view, reveal, winnings));
    }
    return _centerColumn(children);
  }

  /// Winnings by member id for the showdown: the live settled pots
  /// when they name winners, otherwise the Hold'em view's awards
  /// mapped through seats (older snapshots). Refunds are included,
  /// as they are in the awards.
  Map<String, int> _winnings(SessionView session, HoldEmView view) {
    final live = holdemSettledWinnings(session);
    if (live.isNotEmpty) {
      return live;
    }
    final winnings = <String, int>{};
    for (final award in view.awards) {
      final amount = award.amount.toInt();
      if (amount <= 0) {
        continue;
      }
      final memberId = holdemMemberIdOnSeat(session, award.seat);
      if (memberId == null) {
        continue;
      }
      winnings[memberId] = (winnings[memberId] ?? 0) + amount;
    }
    return winnings;
  }

  String _showdownHeadline(
    SessionView session,
    HoldEmView view,
    Map<String, int> winnings,
  ) {
    if (view.foldWinSeat != 0) {
      if (view.foldWinSeat == holdemViewerSeat(session)) {
        return 'You take the pot — everyone else folded';
      }
      final winner = _seatName(session, view.foldWinSeat);
      return '$winner takes the pot — everyone else folded';
    }
    final viewerSeat = holdemViewerSeat(session);
    final viewerWin = winnings[session.viewerMemberId];
    if (viewerWin != null) {
      final reveal = holdemRevealForSeat(view, viewerSeat);
      final hand = reveal != null && reveal.handName.isNotEmpty
          ? ' with ${reveal.handName}'
          : '';
      return 'You win $viewerWin$hand';
    }
    String? bestId;
    var bestAmount = 0;
    for (final entry in winnings.entries) {
      if (entry.value > bestAmount) {
        bestId = entry.key;
        bestAmount = entry.value;
      }
    }
    if (bestId != null) {
      final seat = holdemSeatOfMember(session, bestId);
      final reveal = seat == 0 ? null : holdemRevealForSeat(view, seat);
      final hand = reveal != null && reveal.handName.isNotEmpty
          ? ' with ${reveal.handName}'
          : '';
      return '${_seatName(session, seat)} wins $bestAmount$hand';
    }
    return 'Hand complete';
  }

  Widget _settledPotRow(SessionView session, Pot pot, int index, int count) {
    final label = '${_potLabel(index, count)} pot ${pot.amount}';
    final winners = pot.winnerMemberIds;
    // A refund pot's sole recipient reads as a return, whether or not
    // they are still listed eligible (#79): without the flag a sole
    // eligible refund recipient is indistinguishable from a sole
    // eligible winner. The empty-eligibility rule stays for older
    // servers that do not send the flag yet.
    if (winners.length == 1 &&
        (pot.eligibleMemberIds.isEmpty || pot.isRefund)) {
      final recipient = _name(session, winners.single, viewerName: 'you');
      return _centreText(
        '$label · returned to $recipient',
        spoken: '$label, returned to $recipient',
        textAlign: TextAlign.center,
      );
    }
    final amounts = <String>[];
    for (final share in holdemSettledPotShares(pot)) {
      final verb = share.memberId == session.viewerMemberId ? 'win' : 'wins';
      amounts.add('${_name(session, share.memberId)} $verb ${share.amount}');
    }
    final winnerText = amounts.isEmpty ? '' : ' — ${amounts.join(', ')}';
    return _centreText(
      '$label · ${_potEligibleNames(session, pot)}$winnerText',
      spoken:
          '${_spokenPot(session, pot, index, count)}'
          '${amounts.isEmpty ? '' : '. ${amounts.join(', ')}'}',
      textAlign: TextAlign.center,
    );
  }

  Widget _showdownPotRow(SessionView session, HoldEmView view, int index) {
    final pot = view.pots[index];
    final shares = holdemPotShares(
      view,
      index,
      (seat) => holdemMemberIdOnSeat(session, seat),
    );
    final amounts = [
      for (final share in shares)
        '${_seatName(session, share.seat)} '
            'win${share.seat == holdemViewerSeat(session) ? '' : 's'} '
            '${share.amount}',
    ];
    final winnerText = amounts.isEmpty ? '' : ' — ${amounts.join(', ')}';
    return _centreText(
      '${_potLabel(index, view.pots.length)} pot ${pot.amount} · '
      '${_potEligibleNames(session, pot)}$winnerText',
      spoken:
          '${_spokenPot(session, pot, index, view.pots.length)}'
          '${amounts.isEmpty ? '' : '. ${amounts.join(', ')}'}',
      textAlign: TextAlign.center,
    );
  }

  Widget _revealRow(
    SessionView session,
    HoldEmView view,
    HoldEmReveal reveal,
    Map<String, int> winnings,
  ) {
    final name = _seatName(session, reveal.seat);
    final verb = reveal.seat == holdemViewerSeat(session) ? 'show' : 'shows';
    final won = winnings[holdemMemberIdOnSeat(session, reveal.seat)];
    final wonText = won == null ? '' : ' · +$won';
    if (!reveal.shown) {
      // Mucked stays mucked (#115): the label names no cards, only
      // the winnings the visible '+N' carries.
      return _centreText(
        '$name mucked$wonText',
        spoken: won == null ? null : '$name mucked, won $won',
      );
    }
    final cards = reveal.holeCards
        .map(holdemWireCard)
        .whereType<PlayingCard>()
        .toList();
    final hand = reveal.handName.isEmpty ? '' : ' · ${reveal.handName}';
    // One spoken stop per reveal (#115): who, their shown cards in
    // words, the hand and any winnings, instead of text / card /
    // text fragments. Only shown cards are named.
    return Semantics(
      label:
          '$name $verb '
          '${cards.map((card) => card.accessibleName).join(', ')}'
          '${reveal.handName.isEmpty ? '' : ', ${reveal.handName}'}'
          '${won == null ? '' : ', won $won'}',
      excludeSemantics: true,
      child: Wrap(
        alignment: WrapAlignment.center,
        crossAxisAlignment: WrapCrossAlignment.center,
        spacing: 4,
        children: [
          Text('$name $verb '),
          for (final card in cards)
            DekkiPlayingCard(size: PlayingCardSize.small, card: card),
          Text('$hand$wonText'),
        ],
      ),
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
    if (view.phase == HoldEmPhase.HOLD_EM_PHASE_SHOWDOWN ||
        view.phase == HoldEmPhase.HOLD_EM_PHASE_COMPLETE) {
      return [
        DekkiActionSpec(
          label: 'Ready',
          requiresTurn: false,
          onPressed: commands.hasPending
              ? null
              : () => unawaited(_submitReady()),
        ),
      ];
    }
    if (view.turnSeat == 0) {
      // No one to act (the street is closing or the board is running
      // out): no actions, disabled or otherwise.
      return const [];
    }
    if (!session.hasActiveHand()) {
      return const [];
    }
    final viewerId = session.viewerMemberId;
    if (viewerId.isEmpty ||
        holdemIsFolded(session, view, viewerId, everEligible: _everEligible) ||
        holdemIsAllIn(session, view, viewerId) ||
        holdemStackOf(session, viewerId) == 0) {
      return const [];
    }
    final viewerTurn = _isViewerTurn(session);
    // Honest mid-flight state: while a command is in flight — or a
    // lost response is still pending a retry — every action comes back
    // disabled, so the bar cannot offer a second submit. The submit
    // paths nudge a sync refresh when the command starts, so the
    // framework rebuilds the bar promptly.
    final sending = _betting.sending || commands.hasPending;
    if (!viewerTurn) {
      // Out of turn the buttons stay visible but disabled, as in the
      // mockups; the framework disables them. Raise is not offered:
      // whether a raise will be legal on the viewer's turn is not in
      // the view.
      final specs = <DekkiActionSpec>[
        const DekkiActionSpec(
          label: 'Fold',
          variant: DekkiActionVariant.outlined,
          onPressed: null,
        ),
      ];
      final callAmount = _callOrCheckAmount(session, view);
      if (callAmount != null) {
        specs.add(
          DekkiActionSpec(label: callAmount.label, flex: 2, onPressed: null),
        );
      }
      return specs;
    }
    final specs = <DekkiActionSpec>[];
    if (holdemHasAction(view, HoldEmLegalAction_Action.fold)) {
      specs.add(
        DekkiActionSpec(
          label: 'Fold',
          variant: DekkiActionVariant.outlined,
          onPressed: sending
              ? null
              : () => unawaited(
                  _submit(session, HoldEmCommand(fold: wire.Empty())),
                ),
        ),
      );
    }
    final callAmount = _callOrCheckAmount(session, view);
    if (callAmount != null) {
      specs.add(
        DekkiActionSpec(
          label: callAmount.label,
          flex: 2,
          onPressed: sending
              ? null
              : () => unawaited(
                  _submit(
                    session,
                    callAmount.isCheck
                        ? HoldEmCommand(check_1: wire.Empty())
                        : HoldEmCommand(call: wire.Empty()),
                  ),
                ),
        ),
      );
    }
    final range = holdemWagerRange(view);
    if (range != null) {
      specs.add(
        DekkiActionSpec(
          label: view.currentBet.toInt() == 0 ? 'Bet' : 'Raise',
          onPressed: sending ? null : _betting.openPanel,
        ),
      );
    }
    return specs;
  }

  /// The Call-or-Check action for the viewer, from the server's legal
  /// actions on their turn, or from the view's own commitments when the
  /// viewer is not to act: `Check` when nothing is due, otherwise
  /// `Call N` for the additional chips. A call that takes the whole
  /// stack says so. Returns null when neither applies.
  ({String label, bool isCheck})? _callOrCheckAmount(
    SessionView session,
    HoldEmView view,
  ) {
    final viewerId = session.viewerMemberId;
    final stack = holdemStackOf(session, viewerId);
    final commitment = holdemCommitmentOf(view, viewerId);
    if (holdemHasAction(view, HoldEmLegalAction_Action.check_1)) {
      return (label: 'Check', isCheck: true);
    }
    final call = holdemCallAmount(view);
    if (call != null) {
      if (call == 0) {
        return (label: 'Check', isCheck: true);
      }
      final allIn = call >= stack ? ' — all-in' : '';
      return (label: 'Call $call$allIn', isCheck: false);
    }
    // On the viewer's turn the server's legal actions decide: no
    // check and no call means no Call/Check button. Out of turn the
    // view carries no legal actions for the viewer, so the button
    // label comes from the view's own commitments (the framework
    // disables it).
    if (_isViewerTurn(session)) {
      return null;
    }
    if (view.currentBet.toInt() <= commitment) {
      return (label: 'Check', isCheck: true);
    }
    final due = view.currentBet.toInt() - commitment;
    final allIn = due >= stack ? ' — all-in' : '';
    return (label: 'Call $due$allIn', isCheck: false);
  }

  @override
  TablePlayerDetails playerDetails(SessionView session, MemberView player) {
    final view = viewOf(session);
    _syncState(session, view);
    if (view == null || !player.hasSeatNumber()) {
      return const TablePlayerDetails();
    }
    final seat = player.seatNumber;
    final memberId = player.memberId;
    final stack = player.stack.toInt();
    final commitment = holdemCommitmentOf(view, memberId);
    final folded = holdemIsFolded(
      session,
      view,
      memberId,
      everEligible: _everEligible,
    );
    final allIn = holdemIsAllIn(session, view, memberId);
    final status = folded
        ? SeatStatus.folded
        : allIn
        ? SeatStatus.allIn
        : SeatStatus.normal;
    // A status pill (Folded / All-in) replaces the tag; only show a
    // tag when the seat has no status of its own.
    final String? tag;
    if (folded || allIn) {
      tag = null;
    } else if (seat == view.buttonSeat) {
      tag = 'Dealer';
    } else if (commitment > 0) {
      tag = 'Bet $commitment';
    } else {
      tag = null;
    }
    final rows = <DekkiDetailRow>[
      DekkiDetailRow(label: 'Stack', value: '$stack'),
      DekkiDetailRow(label: 'Bet this street', value: '$commitment'),
    ];
    for (final contribution in session.activeHand.handContributions) {
      if (contribution.memberId == memberId) {
        rows.add(
          DekkiDetailRow(
            label: 'In this hand',
            value: '${contribution.amount}',
          ),
        );
        break;
      }
    }
    final canWin = holdemPotsWonBy(view, memberId);
    if (canWin.isNotEmpty && view.pots.length > 1) {
      rows.add(DekkiDetailRow(label: 'Can win', value: canWin.join(' + ')));
    }
    final reveal = holdemRevealForSeat(view, seat);
    if (reveal != null) {
      if (reveal.shown) {
        final cards = reveal.holeCards
            .map(holdemWireCard)
            .whereType<PlayingCard>()
            .map((card) => card.shortLabel)
            .join(' ');
        final hand = reveal.handName.isEmpty
            ? cards
            : '$cards · ${reveal.handName}';
        rows.add(DekkiDetailRow(label: 'Showed', value: hand));
      } else {
        rows.add(const DekkiDetailRow(label: 'Showed', value: 'Mucked'));
      }
    }
    final won = _winnings(session, view)[memberId];
    if (won != null) {
      rows.add(DekkiDetailRow(label: 'Won', value: '$won'));
    }
    return TablePlayerDetails(status: status, tag: tag, rows: rows);
  }
}
