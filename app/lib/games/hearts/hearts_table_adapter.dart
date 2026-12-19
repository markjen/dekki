import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../api/gen/dekki/card/v1/commands.pb.dart';
import '../../api/gen/dekki/card/v1/common.pb.dart' as wire;
import '../../api/gen/dekki/card/v1/hearts.pb.dart';
import '../../api/gen/dekki/card/v1/table.pb.dart';
import '../../api/table_command_sync.dart';
import '../../api/table_read_sync.dart';
import '../../core/core.dart';
import '../../features/table/table_screen.dart';
import 'hearts_view_model.dart';

/// Hearts table UI (#89): pass, play with legality explanations, trick
/// felt and scores, as a [GameTableAdapter] over the table framework
/// (#80) and the Hearts module's proto view (#76).
///
/// The adapter reads the game state from the [HeartsView] supplied by
/// [viewOf] for each [SessionView]. The view carries the pass
/// direction, the viewer's hand with per-card legality and the module's
/// explanations, the current trick, points taken this hand, and the
/// cumulative match scores. The table screen supplies the table
/// membership, the turn and the card selection; the adapter turns the
/// selection into [HeartsCommand]s and submits them through [commands].
///
/// The service projection that delivers a live [HeartsView] alongside
/// the session view lands with the game-flow slice (#73); until then the
/// owner supplies the view (tests construct it directly) and the
/// adapter's command path is exercised against a fake transport.
///
/// Tapping an unplayable card explains why, using the module's reason:
/// the owner wires [explainIllegalCard] as the table screen's
/// `onUnplayableCardTap`, and the adapter shows the view's explanation
/// for that card in a snackbar ("Can't play K♥: Must follow ♣").
class HeartsTableAdapter implements GameTableAdapter {
  HeartsTableAdapter({
    required this.commands,
    required this.reads,
    required this.viewOf,
  });

  final TableCommandSync commands;
  final TableReadSync reads;

  /// The current Hearts view for a session, or null while none is
  /// available. The owner refreshes it (for example from the game-view
  /// stream) and rebuilds the table screen with the same adapter.
  final HeartsView? Function(SessionView session) viewOf;

  /// The most recent centre context and session, used only to present
  /// the illegal-card snackbar from [explainIllegalCard], which
  /// receives no context of its own. Guarded by [BuildContext.mounted]
  /// at the point of use.
  BuildContext? _snackContext;
  SessionView? _lastSession;

  int _viewerSeat(SessionView session) {
    for (final member in session.members) {
      if (member.memberId == session.viewerMemberId && member.hasSeatNumber()) {
        return member.seatNumber;
      }
    }
    return 0;
  }

  bool _isViewerTurn(SessionView session) {
    return session.viewerMemberId.isNotEmpty &&
        session.hasActiveHand() &&
        session.activeHand.actingMemberId == session.viewerMemberId;
  }

  Future<void> _submit(SessionView session, HeartsCommand command) async {
    if (!session.hasActiveHand()) {
      return;
    }
    try {
      final result = await commands.submit(
        ApplyCommandRequest(
          act: TurnCommand(handId: session.activeHand.handId, hearts: command),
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

  /// Explains why [card] may not be played, using the module's reason
  /// from the current view's per-card legality. Shown as a snackbar,
  /// as in the mockups (`docs/ui-design.md`, Hearts: "Your play —
  /// can't play that"). Does nothing when the card is legal, when no
  /// view is available, or when the centre has not built yet.
  void explainIllegalCard(PlayingCard card) {
    final session = _lastSession;
    final context = _snackContext;
    if (session == null || context == null || !context.mounted) {
      return;
    }
    final view = viewOf(session);
    if (view == null) {
      return;
    }
    final explanation = heartsIllegalExplanation(view, card);
    if (explanation == null || explanation.isEmpty) {
      return;
    }
    ScaffoldMessenger.of(context).showSnackBar(
      SnackBar(
        content: Semantics(
          // Spell the card and any suit glyph in the module's reason
          // ('Must follow ♣'): a screen reader may skip or misread
          // the glyph, unlike card accessible names elsewhere (#115).
          label:
              'Can’t play ${card.accessibleName}: '
              '${_spellSuitGlyphs(explanation)}',
          excludeSemantics: true,
          child: Text('Can’t play ${card.shortLabel}: $explanation'),
        ),
      ),
    );
  }

  @override
  Widget buildCenter(BuildContext context, SessionView session) {
    _snackContext = context;
    _lastSession = session;
    final view = viewOf(session);
    if (view == null) {
      return _waitingCenter;
    }
    return switch (view.phase) {
      HeartsPhase.HEARTS_PHASE_PASSING => _passCenter(session, view),
      HeartsPhase.HEARTS_PHASE_PLAYING => _playCenter(session, view),
      HeartsPhase.HEARTS_PHASE_COMPLETE => _scoreCenter(session, view),
      HeartsPhase.HEARTS_PHASE_UNSPECIFIED => _waitingCenter,
      // Protobuf enums can carry unknown wire values; treat them as
      // no Hearts state.
      _ => _waitingCenter,
    };
  }

  /// The named waiting state (#115): a live region, so arriving at
  /// (or returning to) the wait is announced instead of silent.
  static final _waitingCenter = Semantics(
    liveRegion: true,
    child: const Text('Waiting for the Hearts hand…'),
  );

  /// Centre text as a screen reader meets it (#115): [heading] makes
  /// the state title reachable by heading navigation, [live] announces
  /// a line that changes under a waiting player, and [spoken] replaces
  /// the visible text where it carries a suit glyph a screen reader
  /// may skip or misread. The visible text never changes.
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

  /// [text] with suit glyphs spelled out for a semantics label.
  static String _spellSuitGlyphs(String text) => text
      .replaceAll('♣', 'clubs')
      .replaceAll('♦', 'diamonds')
      .replaceAll('♥', 'hearts')
      .replaceAll('♠', 'spades');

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

  String _seatName(SessionView session, int seat, {String fallback = ''}) {
    if (seat == _viewerSeat(session)) {
      return 'You';
    }
    final name = heartsNameOnSeat(session, seat);
    if (name != null) {
      return name;
    }
    // Computer seats hold no member (#1563): mark them in every
    // in-hand line (pass target, passed, lead, trick, score) with the
    // lobby's label instead of a bare seat number.
    if (heartsIsComputerSeat(session, seat)) {
      return 'Seat $seat · Computer';
    }
    return fallback.isNotEmpty ? fallback : 'Seat $seat';
  }

  String _passedLine(SessionView session, HeartsView view) {
    final passed = <String>[];
    for (var seat = 1; seat <= 4; seat++) {
      if (seat - 1 < view.passed.length && view.passed[seat - 1]) {
        passed.add(_seatName(session, seat));
      }
    }
    if (passed.isEmpty) {
      return '';
    }
    if (passed.length == 1) {
      return '${passed.single} passed';
    }
    if (passed.length == 2) {
      return '${passed[0]} and ${passed[1]} passed';
    }
    return '${passed.sublist(0, passed.length - 1).join(', ')}'
        ' and ${passed.last} passed';
  }

  Widget _passCenter(SessionView session, HeartsView view) {
    final viewerSeat = _viewerSeat(session);
    final children = <Widget>[];
    if (view.passDirection == HeartsPassDirection.HEARTS_PASS_DIRECTION_HOLD) {
      children.add(
        _centreText('Hold hand — no passing this hand.', heading: true),
      );
    } else {
      final targetSeat = heartsPassTargetSeat(viewerSeat, view.passDirection);
      final direction = heartsPassDirectionName(view.passDirection);
      final targetName = targetSeat == null
          ? 'your neighbour'
          : _seatName(session, targetSeat);
      children.add(
        _centreText(
          'Pass 3 cards to $targetName (on your $direction)',
          heading: true,
          style: const TextStyle(fontWeight: FontWeight.w700),
          textAlign: TextAlign.center,
        ),
      );
      children.add(
        const Text(
          'Drag across to select · Pass is enabled once exactly 3 are picked',
          textAlign: TextAlign.center,
        ),
      );
    }
    final viewerPassed =
        viewerSeat >= 1 &&
        viewerSeat - 1 < view.passed.length &&
        view.passed[viewerSeat - 1];
    if (viewerPassed) {
      children.add(
        _centreText('You passed — waiting for the other seats.', live: true),
      );
    } else if (_passedLine(session, view) case final passed
        when passed.isNotEmpty) {
      // Who has passed changes under the viewer: announce it (#115).
      children.add(_centreText(passed, live: true));
    }
    return _centerColumn(children);
  }

  Widget _playCenter(SessionView session, HeartsView view) {
    final viewerSeat = _viewerSeat(session);
    final plays = heartsTrickPlays(view);
    final led = heartsLedSuit(view);
    final children = <Widget>[];
    final title = StringBuffer('TRICK ${view.trickNumber}');
    if (view.heartsBroken) {
      title.write(' · hearts broken');
    }
    // Heading for navigation, live so a new trick — and hearts
    // breaking — is announced to a waiting player (#115).
    children.add(
      _centreText(
        title.toString(),
        heading: true,
        live: true,
        style: const TextStyle(fontWeight: FontWeight.w700),
      ),
    );
    if (plays.isEmpty) {
      if (view.trickNumber == 1) {
        final leader = view.leaderSeat != 0 ? view.leaderSeat : view.turnSeat;
        final leadLine = leader == viewerSeat
            ? 'Your lead — 2♣ opens the hand'
            : '${_seatName(session, leader)} leads — 2♣ opens the hand';
        children.add(
          _centreText(
            leadLine,
            spoken: leadLine.replaceAll('2♣', '2 of clubs'),
            live: true,
          ),
        );
      } else if (view.turnSeat != 0) {
        children.add(
          _centreText(
            view.turnSeat == viewerSeat
                ? 'Your lead'
                : '${_seatName(session, view.turnSeat)} leads',
            live: true,
          ),
        );
      }
    } else {
      final leaderSeat = plays.first.seat;
      final ledLabel = led == null
          ? 'led'
          : '${led.symbol} led by ${_seatName(session, leaderSeat)}';
      children.add(
        _centreText(
          ledLabel,
          spoken: led == null
              ? null
              : '${led.spokenName} led by ${_seatName(session, leaderSeat)}',
          live: true,
        ),
      );
      children.add(_trickRow(session, plays));
      final winner = heartsTrickWinnerSeat(plays);
      if (winner != 0) {
        children.add(
          _centreText(
            winner == viewerSeat
                ? 'You are winning this trick'
                : '${_seatName(session, winner)} is winning this trick',
            live: true,
          ),
        );
      }
    }
    final viewerPlays = plays.where((play) => play.seat == viewerSeat);
    final viewerPlay = viewerPlays.isEmpty ? null : viewerPlays.first;
    if (viewerPlay != null) {
      // The trick row already labels this card 'You played …';
      // exclude the centre copy so it is not announced twice (#115).
      children.add(
        Semantics(
          excludeSemantics: true,
          child: Text('You played ${viewerPlay.card.shortLabel}'),
        ),
      );
    } else if (_isViewerTurn(session)) {
      // The viewer's constraint for this turn, announced when it
      // becomes theirs (#115).
      if (led != null) {
        final holdsLed = view.hand.any(
          (wireCard) => heartsWireCard(wireCard)?.suit == led,
        );
        children.add(
          _centreText(
            holdsLed
                ? 'You · must follow ${led.symbol}'
                : 'You · free to play anything',
            spoken: holdsLed ? 'You · must follow ${led.spokenName}' : null,
            live: true,
          ),
        );
      } else if (view.trickNumber == 1) {
        children.add(
          _centreText(
            'You · lead 2♣',
            spoken: 'You · lead 2 of clubs',
            live: true,
          ),
        );
      } else if (view.heartsBroken) {
        children.add(_centreText('Your lead', live: true));
      } else {
        children.add(_centreText('Your lead — hearts not broken', live: true));
      }
    } else if (view.turnSeat != 0 && plays.isNotEmpty) {
      children.add(Text('${_seatName(session, view.turnSeat)} to play'));
    }
    return _centerColumn(children);
  }

  Widget _trickRow(SessionView session, List<HeartsTrickPlay> plays) {
    return Row(
      mainAxisSize: MainAxisSize.min,
      children: [
        for (var i = 0; i < plays.length; i++) ...[
          if (i > 0) const SizedBox(width: 12),
          _trickPlay(session, plays[i]),
        ],
      ],
    );
  }

  Widget _trickPlay(SessionView session, HeartsTrickPlay play) {
    final name = _seatName(session, play.seat);
    return Semantics(
      label: '$name played ${play.card.accessibleName}',
      excludeSemantics: true,
      child: Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          DekkiPlayingCard(size: PlayingCardSize.small, card: play.card),
          const SizedBox(height: 2),
          Text(name, style: const TextStyle(fontSize: 11)),
        ],
      ),
    );
  }

  Widget _scoreCenter(SessionView session, HeartsView view) {
    final viewerSeat = _viewerSeat(session);
    final target = heartsTargetScore(view);
    final children = <Widget>[];
    if (view.matchOver) {
      final winnerNames = [
        for (final seat in view.winners) _seatName(session, seat),
      ];
      final winnersLine = winnerNames.isEmpty
          ? 'Match over'
          : winnerNames.length == 1
          ? '${winnerNames.single} win${winnerNames.single == 'You' ? '' : 's'} the match!'
          : '${winnerNames.sublist(0, winnerNames.length - 1).join(', ')}'
                ' and ${winnerNames.last} tie for the match!';
      // Heading for navigation, live so the result is announced
      // when the hand ends under a waiting player (#115).
      children.add(
        _centreText(
          winnersLine,
          heading: true,
          live: true,
          style: const TextStyle(fontWeight: FontWeight.w700),
          textAlign: TextAlign.center,
        ),
      );
    } else {
      children.add(
        _centreText(
          'Hand ${view.handNumber} complete',
          heading: true,
          live: true,
          style: const TextStyle(fontWeight: FontWeight.w700),
        ),
      );
    }
    if (view.moonShooterSeat != 0) {
      final shooter = _seatName(session, view.moonShooterSeat);
      children.add(
        _centreText(
          shooter == 'You'
              ? 'You shot the moon! −26 for you, 0 for everyone else.'
              : '$shooter shot the moon! −26 for $shooter, 0 for everyone else.',
          live: true,
        ),
      );
    }
    for (var seat = 1; seat <= 4; seat++) {
      final handScore = seat - 1 < view.handScores.length
          ? view.handScores[seat - 1]
          : 0;
      final total = seat - 1 < view.matchScores.length
          ? view.matchScores[seat - 1]
          : 0;
      children.add(
        _centreText(
          '${_seatName(session, seat)} — $handScore this hand · $total total',
          spoken:
              '${_seatName(session, seat)}, $handScore this hand, '
              '$total total',
        ),
      );
    }
    children.add(Text('Lowest score wins · game to $target'));
    if (!view.matchOver) {
      final viewerTotal =
          viewerSeat >= 1 && viewerSeat - 1 < view.matchScores.length
          ? view.matchScores[viewerSeat - 1]
          : null;
      if (viewerTotal != null) {
        children.add(
          Text(
            viewerTotal >= target
                ? 'You reached $target — the match is over.'
                : 'You need ${target - viewerTotal} more · first to $target',
          ),
        );
      }
    }
    return _centerColumn(children);
  }

  @override
  List<DekkiActionSpec> actions(
    SessionView session,
    Set<PlayingCard> selection,
  ) {
    final view = viewOf(session);
    if (view == null) {
      return const [];
    }
    if (view.phase == HeartsPhase.HEARTS_PHASE_COMPLETE) {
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
    return switch (view.phase) {
      HeartsPhase.HEARTS_PHASE_PASSING => _passActions(
        session,
        view,
        selection,
      ),
      HeartsPhase.HEARTS_PHASE_PLAYING => _playActions(
        session,
        view,
        selection,
      ),
      // Protobuf enums can carry unknown wire values; no actions.
      _ => const [],
    };
  }

  List<DekkiActionSpec> _passActions(
    SessionView session,
    HeartsView view,
    Set<PlayingCard> selection,
  ) {
    final viewerSeat = _viewerSeat(session);
    if (viewerSeat == 0) {
      return const [];
    }
    if (view.passDirection == HeartsPassDirection.HEARTS_PASS_DIRECTION_HOLD) {
      return const [];
    }
    if (viewerSeat - 1 < view.passed.length && view.passed[viewerSeat - 1]) {
      return const [];
    }
    final ready = selection.length == 3;
    final sorted = PlayingCard.sortHand(selection, HandSortOrder.suitHighToLow);
    return [
      DekkiActionSpec(
        label: ready ? 'Pass 3 cards' : 'Pass 3 cards (${selection.length}/3)',
        onPressed: ready
            ? () => unawaited(
                _submit(
                  session,
                  HeartsCommand(
                    passCards: wire.CardList(
                      cards: sorted.map(heartsPlayingCardToWire),
                    ),
                  ),
                ),
              )
            : null,
      ),
    ];
  }

  List<DekkiActionSpec> _playActions(
    SessionView session,
    HeartsView view,
    Set<PlayingCard> selection,
  ) {
    final viewerSeat = _viewerSeat(session);
    if (viewerSeat == 0) {
      return const [];
    }
    final selected = selection.length == 1 ? selection.single : null;
    return [
      DekkiActionSpec(
        label: selected == null ? 'Play a card' : 'Play ${selected.shortLabel}',
        onPressed: selected == null
            ? null
            : () => unawaited(
                _submit(
                  session,
                  HeartsCommand(playCard: heartsPlayingCardToWire(selected)),
                ),
              ),
      ),
    ];
  }

  @override
  TablePlayerDetails playerDetails(SessionView session, MemberView player) {
    final view = viewOf(session);
    if (view == null || !player.hasSeatNumber()) {
      return const TablePlayerDetails();
    }
    final seat = player.seatNumber;
    final viewerSeat = _viewerSeat(session);
    final cardsLeft = heartsCardsLeftForSeat(
      view,
      seat,
      viewerSeat: viewerSeat,
    );
    final plays = heartsTrickPlays(view);
    final seatPlays = plays.where((play) => play.seat == seat);
    final played = seatPlays.isEmpty ? null : seatPlays.first;
    final score = seat - 1 < view.matchScores.length
        ? view.matchScores[seat - 1]
        : 0;
    final thisHand = seat - 1 < view.takenPoints.length
        ? view.takenPoints[seat - 1]
        : 0;
    final rows = <DekkiDetailRow>[
      DekkiDetailRow(label: 'Score', value: '$score'),
      DekkiDetailRow(label: 'This hand', value: '$thisHand'),
      DekkiDetailRow(label: 'Cards left', value: '$cardsLeft'),
    ];
    if (played != null) {
      rows.add(DekkiDetailRow(label: 'Played', value: played.card.shortLabel));
    }
    if (seat == view.moonShooterSeat && view.moonShooterSeat != 0) {
      rows.add(const DekkiDetailRow(label: 'Moon', value: 'Shot the moon −26'));
    }
    return TablePlayerDetails(
      tag: played != null
          ? 'Played ${played.card.shortLabel}'
          : '🂠 $cardsLeft',
      rows: rows,
    );
  }
}
