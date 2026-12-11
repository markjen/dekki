import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../api/gen/dekki/card/v1/commands.pb.dart';
import '../../api/gen/dekki/card/v1/common.pb.dart' as wire;
import '../../api/gen/dekki/card/v1/euchre.pb.dart';
import '../../api/gen/dekki/card/v1/table.pb.dart';
import '../../api/table_command_sync.dart';
import '../../api/table_read_sync.dart';
import '../../core/core.dart';
import '../../features/table/table_screen.dart';
import 'euchre_view_model.dart';

/// Euchre table UI (#92): call trump, going alone, dealer discard, tricks
/// and team score, as a [GameTableAdapter] over the table framework (#80)
/// and the Euchre module's proto view (#78).
///
/// The adapter reads the game state from the [EuchreView] supplied by
/// [viewOf] for each [SessionView]. The view carries the trump, upcard,
/// maker and alone seats, the viewer's hand with bower flags, the current
/// trick, team trick counts, hand points and the legal moves with their
/// explanations. The table screen supplies the table membership, the turn
/// and the card selection; the adapter turns the selection into
/// [EuchreCommand]s and submits them through [commands].
///
/// The service projection that delivers a live [EuchreView] alongside the
/// session view lands with the game-flow slice (#73); until then the owner
/// supplies the view (tests construct it directly) and the adapter's
/// command path is exercised against a fake transport.
///
/// The go-alone switch beside the trump call follows the mockups
/// (`docs/ui-design.md`, Euchre screens): turning it on asks for
/// confirmation in a sheet, and confirming arms the choice. The armed
/// choice is submitted when the maker reaches the declare-alone step, so
/// the maker can still change their mind with "Play with partner".
class EuchreTableAdapter implements GameTableAdapter {
  EuchreTableAdapter({
    required this.commands,
    required this.reads,
    required this.viewOf,
  });

  final TableCommandSync commands;
  final TableReadSync reads;

  /// The current Euchre view for a session, or null while none is
  /// available. The owner refreshes it (for example from the game-view
  /// stream) and rebuilds the table screen with the same adapter.
  final EuchreView? Function(SessionView session) viewOf;

  /// Whether the viewer confirmed going alone at the trump call. Armed
  /// by the confirmation sheet, cleared when the hand changes or the
  /// hand leaves the bidding and declare-alone steps.
  bool _goAloneArmed = false;

  String? _handId;

  /// The most recent centre context, used only to present the go-alone
  /// sheet from the action-bar button, which receives no context of its
  /// own. Guarded by [BuildContext.mounted] at the point of use.
  BuildContext? _sheetContext;

  /// The last upcard seen on the table. The view stops carrying the
  /// upcard once the dealer picks it up, so the discard step reads the
  /// remembered card ("You picked up J♦").
  wire.Card? _lastUpcard;

  void _syncState(SessionView session, EuchreView? view) {
    final handId = session.hasActiveHand() ? session.activeHand.handId : null;
    if (handId != _handId) {
      _handId = handId;
      _goAloneArmed = false;
    }
    if (view == null ||
        (view.phase != EuchrePhase.EUCHRE_PHASE_BID_ROUND_ONE &&
            view.phase != EuchrePhase.EUCHRE_PHASE_BID_ROUND_TWO &&
            view.phase != EuchrePhase.EUCHRE_PHASE_DEALER_DISCARD &&
            view.phase != EuchrePhase.EUCHRE_PHASE_DECLARE_ALONE)) {
      _goAloneArmed = false;
    }
    if (view != null && view.hasUpcard()) {
      _lastUpcard = view.upcard;
    }
  }

  bool _isViewerTurn(SessionView session) {
    return session.viewerMemberId.isNotEmpty &&
        session.hasActiveHand() &&
        session.activeHand.actingMemberId == session.viewerMemberId;
  }

  int _viewerSeat(SessionView session) {
    for (final member in session.members) {
      if (member.memberId == session.viewerMemberId && member.hasSeatNumber()) {
        return member.seatNumber;
      }
    }
    return 0;
  }

  bool _hasMove(EuchreView view, EuchreCommand_Action action) {
    return view.legalMoves.any((move) => move.command.whichAction() == action);
  }

  List<wire.Suit> _nameTrumpSuits(EuchreView view) {
    return [
      for (final move in view.legalMoves)
        if (move.command.whichAction() == EuchreCommand_Action.nameTrump)
          move.command.nameTrump.suit,
    ];
  }

  ({String partnerName, String opponentTeamName}) _aloneNames(
    SessionView session,
    EuchreView view,
  ) {
    final viewerSeat = _viewerSeat(session);
    final partnerSeat = viewerSeat == 0 ? 0 : euchrePartnerSeat(viewerSeat);
    final partnerName = partnerSeat == 0
        ? 'Your partner'
        : euchreNameOnSeat(session, partnerSeat) ?? 'Your partner';
    final viewerTeam = euchreTeamOfSeat(viewerSeat);
    return (
      partnerName: partnerName,
      opponentTeamName: euchreTeamName(session, 1 - viewerTeam),
    );
  }

  Future<void> _submit(SessionView session, EuchreCommand command) async {
    if (!session.hasActiveHand()) {
      return;
    }
    try {
      final result = await commands.submit(
        ApplyCommandRequest(
          act: TurnCommand(handId: session.activeHand.handId, euchre: command),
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

  /// The go-alone confirmation sheet from the mockups: it names the
  /// benched partner and states the scoring difference in one line.
  /// Returns true when the viewer confirms going alone.
  Future<bool?> _confirmGoAlone(
    BuildContext context, {
    required String partnerName,
    required String opponentTeamName,
  }) {
    return showDekkiBottomSheet<bool>(
      context: context,
      title: 'Go alone this hand?',
      bodyBuilder: (sheetContext) {
        return Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Text(
              '$partnerName sits out. Take all 5 tricks alone for '
              '4 points; 3 or 4 tricks still score 1; fewer than 3 and '
              '$opponentTeamName score 2.',
            ),
            const SizedBox(height: 16),
            Row(
              children: [
                Expanded(
                  child: OutlinedButton(
                    onPressed: () => Navigator.of(sheetContext).pop(false),
                    child: Text('Play with $partnerName'),
                  ),
                ),
                const SizedBox(width: 8),
                Expanded(
                  child: FilledButton(
                    onPressed: () => Navigator.of(sheetContext).pop(true),
                    child: const Text('Go alone'),
                  ),
                ),
              ],
            ),
          ],
        );
      },
    );
  }

  /// The action-bar "Go alone" in the declare-alone step: submits at
  /// once when the choice was already confirmed at the trump call, and
  /// otherwise asks for confirmation first.
  Future<void> _goAloneAction(SessionView session, EuchreView view) async {
    if (_goAloneArmed) {
      await _submit(session, EuchreCommand(goAlone: wire.Empty()));
      return;
    }
    final sheetContext = _sheetContext;
    if (sheetContext == null || !sheetContext.mounted) {
      return;
    }
    final names = _aloneNames(session, view);
    final confirmed = await _confirmGoAlone(
      sheetContext,
      partnerName: names.partnerName,
      opponentTeamName: names.opponentTeamName,
    );
    if (confirmed == true) {
      _goAloneArmed = true;
      await _submit(session, EuchreCommand(goAlone: wire.Empty()));
    }
  }

  @override
  Widget buildCenter(BuildContext context, SessionView session) {
    _sheetContext = context;
    final view = viewOf(session);
    _syncState(session, view);
    if (view == null) {
      return _waitingCenter;
    }
    return switch (view.phase) {
      EuchrePhase.EUCHRE_PHASE_BID_ROUND_ONE => _bidCenter(
        session,
        view,
        round: 1,
      ),
      EuchrePhase.EUCHRE_PHASE_BID_ROUND_TWO => _bidCenter(
        session,
        view,
        round: 2,
      ),
      EuchrePhase.EUCHRE_PHASE_DEALER_DISCARD => _discardCenter(session, view),
      EuchrePhase.EUCHRE_PHASE_DECLARE_ALONE => _aloneCenter(session, view),
      EuchrePhase.EUCHRE_PHASE_DECLARE_DEFEND_ALONE => _defendCenter(
        session,
        view,
      ),
      EuchrePhase.EUCHRE_PHASE_PLAY => _playCenter(session, view),
      EuchrePhase.EUCHRE_PHASE_COMPLETE => _scoreCenter(session, view),
      EuchrePhase.EUCHRE_PHASE_UNSPECIFIED => _waitingCenter,
      // Protobuf enums can carry unknown wire values; treat them as
      // no Euchre state.
      _ => _waitingCenter,
    };
  }

  /// The named waiting state (#115): a live region, so arriving at
  /// (or returning to) the wait is announced instead of silent.
  static final _waitingCenter = Semantics(
    liveRegion: true,
    child: const Text('Waiting for the Euchre hand…'),
  );

  /// Centre text as a screen reader meets it (#115): [heading] makes
  /// the state title reachable by heading navigation, [live] announces
  /// a line that changes under a waiting player, and [spoken] replaces
  /// the visible text where it carries a suit glyph or short card
  /// label a screen reader may skip or misread. The visible text
  /// never changes. Mirrors the Hearts centre (#657).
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

  /// [text] with the centre's visual shorthand spelled out for a
  /// semantics label: suit glyphs, the team-line '+' and 'vs', and
  /// the '·' separator a screen reader may skip.
  static String _spoken(String text) => text
      .replaceAll('♣ Clubs', 'Clubs')
      .replaceAll('♦ Diamonds', 'Diamonds')
      .replaceAll('♥ Hearts', 'Hearts')
      .replaceAll('♠ Spades', 'Spades')
      .replaceAll('♣', 'clubs')
      .replaceAll('♦', 'diamonds')
      .replaceAll('♥', 'hearts')
      .replaceAll('♠', 'spades')
      .replaceAll(' + ', ' and ')
      .replaceAll(' vs ', ' versus ')
      .replaceAll(' · ', ', ');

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

  String _teamsLine(SessionView session) {
    final viewerTeam = euchreTeamOfSeat(_viewerSeat(session));
    return '${euchreTeamName(session, viewerTeam)}'
        ' vs ${euchreTeamName(session, 1 - viewerTeam)}';
  }

  String? _passedLine(SessionView session, EuchreView view) {
    final passed = euchrePassedSeats(view);
    if (passed.isEmpty) {
      return null;
    }
    final names = [
      for (final seat in passed)
        euchreNameOnSeat(session, seat) ?? 'Seat $seat',
    ];
    if (names.length == 1) {
      return '${names.single} passed';
    }
    if (names.length == 2) {
      return '${names[0]} and ${names[1]} passed';
    }
    return '${names.sublist(0, names.length - 1).join(', ')}'
        ' and ${names.last} passed';
  }

  String _suitLabel(CardSuit suit) {
    final name = suit.spokenName;
    return '${suit.symbol} ${name[0].toUpperCase()}${name.substring(1)}';
  }

  String _upcardLabel() {
    final upcard = _lastUpcard;
    if (upcard == null) {
      return 'the upcard';
    }
    return euchreWireCard(upcard)?.shortLabel ?? 'the upcard';
  }

  /// [_upcardLabel] spelled out for a semantics label (#115).
  String _upcardSpokenLabel() {
    final upcard = _lastUpcard;
    if (upcard == null) {
      return 'the upcard';
    }
    return euchreWireCard(upcard)?.accessibleName ?? 'the upcard';
  }

  Widget _upcard(
    EuchreView view, {
    PlayingCardSize size = PlayingCardSize.large,
  }) {
    if (!view.hasUpcard()) {
      return const SizedBox.shrink();
    }
    final card = euchreWireCard(view.upcard);
    if (card == null) {
      return const SizedBox.shrink();
    }
    return DekkiPlayingCard(size: size, card: card);
  }

  Widget _goAloneRow(SessionView session, EuchreView view) {
    final names = _aloneNames(session, view);
    return _GoAloneSwitch(
      key: const ValueKey('go-alone-switch'),
      adapter: this,
      partnerName: names.partnerName,
      opponentTeamName: names.opponentTeamName,
    );
  }

  Widget _bidCenter(
    SessionView session,
    EuchreView view, {
    required int round,
  }) {
    final viewerTurn = _isViewerTurn(session);
    final children = <Widget>[];
    if (round == 1) {
      // Heading for navigation, live so the round opening (and the
      // upcard with it) is announced to a waiting player (#115).
      final teamsLine = '${_teamsLine(session)} · turned up:';
      children.add(
        _centreText(
          teamsLine,
          spoken: _spoken(teamsLine),
          heading: true,
          live: true,
        ),
      );
      children.add(_upcard(view));
    } else {
      final teamsLine = _teamsLine(session);
      children.add(_centreText(teamsLine, spoken: _spoken(teamsLine)));
      // 'Turned up:' and its card are one fact, so one semantics
      // stop, spelled out (#115).
      final upcardCard = view.hasUpcard() ? euchreWireCard(view.upcard) : null;
      children.add(
        Semantics(
          label: upcardCard == null
              ? 'Turned up'
              : 'Turned up: ${upcardCard.accessibleName}',
          excludeSemantics: true,
          child: Row(
            mainAxisSize: MainAxisSize.min,
            children: [
              const Text('Turned up: '),
              _upcard(view, size: PlayingCardSize.medium),
            ],
          ),
        ),
      );
      final upcardSuit = view.hasUpcard()
          ? euchreWireSuit(view.upcard.suit)
          : null;
      final nameTrumpLine = upcardSuit == null
          ? 'Name trump'
          : 'Name trump — not ${_suitLabel(upcardSuit)}';
      children.add(
        _centreText(
          nameTrumpLine,
          spoken: _spoken(nameTrumpLine),
          heading: true,
          live: true,
        ),
      );
      if (viewerTurn) {
        children.add(_suitChips(session, view));
      }
      final forced =
          !_hasMove(view, EuchreCommand_Action.pass) &&
          view.turnSeat == view.dealerSeat &&
          view.dealerSeat != 0;
      if (forced) {
        final dealerName =
            euchreNameOnSeat(session, view.dealerSeat) ?? 'The dealer';
        children.add(
          _centreText(
            viewerTurn
                ? 'You must name trump — the dealer is stuck.'
                : '$dealerName must name trump — the dealer is stuck.',
            live: true,
          ),
        );
      }
    }
    if (_passedLine(session, view) case final passed?) {
      // Who has passed changes under the viewer: announce it (#115).
      children.add(_centreText(passed, live: true));
    }
    final canCall = round == 1
        ? _hasMove(view, EuchreCommand_Action.orderUp)
        : _hasMove(view, EuchreCommand_Action.nameTrump);
    if (viewerTurn && canCall) {
      if (round == 1) {
        // The module's explanation for the call, in UI copy.
        for (final move in view.legalMoves) {
          if (move.command.whichAction() == EuchreCommand_Action.orderUp &&
              move.explanation.isNotEmpty) {
            children.add(
              _centreText(
                move.explanation,
                spoken: _spoken(move.explanation),
                live: true,
                style: const TextStyle(fontSize: 12),
                textAlign: TextAlign.center,
              ),
            );
            break;
          }
        }
      }
      children.add(_goAloneRow(session, view));
    }
    return _centerColumn(children);
  }

  Widget _suitChips(SessionView session, EuchreView view) {
    final viewerTurn = _isViewerTurn(session);
    return Wrap(
      alignment: WrapAlignment.center,
      spacing: 8,
      runSpacing: 8,
      children: [
        for (final suit in _nameTrumpSuits(view))
          if (euchreWireSuit(suit) case final cardSuit?)
            // The chip's visible '♣ Clubs' carries a suit glyph a
            // screen reader may skip; the button's accessible name
            // spells the suit and the choice it makes (#115).
            Semantics(
              button: true,
              enabled: viewerTurn,
              label: 'Name trump: ${_spoken(_suitLabel(cardSuit))}',
              onTap: viewerTurn
                  ? () => unawaited(
                      _submit(
                        session,
                        EuchreCommand(nameTrump: TrumpChoice(suit: suit)),
                      ),
                    )
                  : null,
              child: ExcludeSemantics(
                child: FilledButton.tonal(
                  onPressed: viewerTurn
                      ? () => unawaited(
                          _submit(
                            session,
                            EuchreCommand(nameTrump: TrumpChoice(suit: suit)),
                          ),
                        )
                      : null,
                  child: Text(_suitLabel(cardSuit)),
                ),
              ),
            ),
      ],
    );
  }

  Widget _discardCenter(SessionView session, EuchreView view) {
    final trump = euchreWireSuit(view.trump);
    final trumpLabel = trump == null ? 'trump' : _suitLabel(trump);
    final viewerSeat = _viewerSeat(session);
    final viewerIsDealer = viewerSeat != 0 && viewerSeat == view.dealerSeat;
    final dealerName =
        euchreNameOnSeat(session, view.dealerSeat) ?? 'The dealer';
    final children = <Widget>[];
    // Heading for navigation, live so the pick-up and the trump suit
    // are announced when bidding ends under a waiting player (#115);
    // the card and suit are spelled out in the label.
    if (viewerIsDealer) {
      children.add(
        _centreText(
          'You picked up ${_upcardLabel()}. $trumpLabel is trump.',
          spoken:
              'You picked up ${_upcardSpokenLabel()}. '
              '${_spoken(trumpLabel)} is trump.',
          heading: true,
          live: true,
        ),
      );
      final trumpCards = euchreTrumpCardsInHand(view);
      if (trumpCards.isNotEmpty) {
        children.add(
          _centreText(
            'Trump: ${trumpCards.map((card) => card.shortLabel).join(' ')}'
            ' · tap one card to discard',
            spoken:
                'Trump: '
                '${trumpCards.map((card) => card.accessibleName).join(', ')}'
                ', tap one card to discard',
            live: true,
          ),
        );
      } else {
        children.add(_centreText('Tap one card to discard', live: true));
      }
    } else {
      children.add(
        _centreText(
          '$dealerName picked up ${_upcardLabel()}. $trumpLabel is trump.',
          spoken:
              '$dealerName picked up ${_upcardSpokenLabel()}. '
              '${_spoken(trumpLabel)} is trump.',
          heading: true,
          live: true,
        ),
      );
    }
    return _centerColumn(children);
  }

  Widget _aloneCenter(SessionView session, EuchreView view) {
    final trump = euchreWireSuit(view.trump);
    final trumpLabel = trump == null ? 'trump' : _suitLabel(trump);
    final viewerSeat = _viewerSeat(session);
    final viewerIsMaker = viewerSeat != 0 && viewerSeat == view.makerSeat;
    final makerName = viewerIsMaker
        ? 'You'
        : euchreNameOnSeat(session, view.makerSeat) ?? 'The maker';
    final aloneLine = viewerIsMaker
        ? 'You called $trumpLabel — go alone, or play with your partner?'
        : '$makerName called $trumpLabel and is deciding whether to go alone.';
    final children = <Widget>[
      _centreText(
        aloneLine,
        spoken: _spoken(aloneLine),
        heading: true,
        live: true,
      ),
    ];
    if (viewerIsMaker) {
      children.add(_goAloneRow(session, view));
    }
    return _centerColumn(children);
  }

  Widget _defendCenter(SessionView session, EuchreView view) {
    final viewerSeat = _viewerSeat(session);
    final makerName = viewerSeat != 0 && viewerSeat == view.aloneSeat
        ? 'You'
        : euchreNameOnSeat(session, view.aloneSeat) ?? 'The maker';
    final going = makerName == 'You' ? 'are' : 'is';
    final viewerOnTurn = viewerSeat != 0 && viewerSeat == view.turnSeat;
    final turnName = euchreNameOnSeat(session, view.turnSeat) ?? 'A defender';
    return _centerColumn([
      _centreText(
        viewerOnTurn
            ? '$makerName $going going alone — defend alone, or play with '
                  'your partner?'
            : '$makerName $going going alone. $turnName is deciding whether '
                  'to defend alone.',
        heading: true,
        live: true,
      ),
    ]);
  }

  Widget _playCenter(SessionView session, EuchreView view) {
    final trump = euchreWireSuit(view.trump);
    final viewerSeat = _viewerSeat(session);
    final viewerTeam = euchreTeamOfSeat(viewerSeat);
    final otherTeam = 1 - viewerTeam;
    final tricks = [
      view.teamTricks.isNotEmpty ? view.teamTricks[0] : 0,
      view.teamTricks.length > 1 ? view.teamTricks[1] : 0,
    ];
    final trickNumber = euchreCompletedTricks(view) + 1;
    final trumpLabel = trump == null ? 'TRUMP' : '${trump.symbol} TRUMP';
    final tricksLine =
        '${euchreTeamName(session, viewerTeam)} ${tricks[viewerTeam]}'
        ' · ${euchreTeamName(session, otherTeam)} ${tricks[otherTeam]}'
        ' tricks';
    final children = <Widget>[
      // Heading for navigation, live so a new trick is announced to
      // a waiting player; the trump glyph is spelled out (#115).
      _centreText(
        '$trumpLabel — Trick $trickNumber',
        spoken: trump == null
            ? 'Trick $trickNumber'
            : '${_spoken(_suitLabel(trump))} trump, trick $trickNumber',
        heading: true,
        live: true,
        style: const TextStyle(fontWeight: FontWeight.w700),
      ),
      // The trick counts change under the viewer: announce them.
      _centreText(tricksLine, spoken: _spoken(tricksLine), live: true),
    ];
    final plays = euchreTrickPlaysBySeat(view);
    if (plays.isEmpty) {
      if (euchreCompletedTricks(view) == 0) {
        final out = euchreSittingOutSeats(view);
        var leader = euchreNextSeat(view.dealerSeat);
        while (out.contains(leader)) {
          leader = euchreNextSeat(leader);
        }
        children.add(
          _centreText(
            leader == viewerSeat
                ? 'Your lead'
                : '${euchreNameOnSeat(session, leader) ?? 'Seat $leader'} leads',
            live: true,
          ),
        );
      }
    } else {
      children.add(_trickRow(session, view, plays, trump));
      if (trump != null) {
        final winner = euchreTrickWinnerSeat(plays, trump);
        if (winner != 0) {
          final winnerName = winner == viewerSeat
              ? 'You are'
              : '${euchreNameOnSeat(session, winner) ?? 'Seat $winner'} is';
          children.add(
            _centreText('$winnerName winning this trick', live: true),
          );
        }
      }
    }
    for (final loneSeat in [view.aloneSeat, view.defendAloneSeat]) {
      if (loneSeat < 1 || loneSeat > 4) {
        continue;
      }
      final fallback = loneSeat == view.aloneSeat
          ? 'The maker'
          : 'The defender';
      final sitterSeat = euchrePartnerSeat(loneSeat);
      final sitterName = sitterSeat == viewerSeat
          ? 'You'
          : euchreNameOnSeat(session, sitterSeat) ?? 'Their partner';
      if (viewerSeat == sitterSeat) {
        final loneName = euchreNameOnSeat(session, loneSeat) ?? fallback;
        children.add(
          _centreText('You sit out — $loneName plays alone', live: true),
        );
      } else if (loneSeat == viewerSeat) {
        children.add(
          _centreText('You play alone — $sitterName sits out', live: true),
        );
      } else {
        final loneName = euchreNameOnSeat(session, loneSeat) ?? fallback;
        children.add(
          _centreText(
            '$loneName plays alone — $sitterName sits out',
            live: true,
          ),
        );
      }
    }
    if (trump != null) {
      for (final handCard in view.hand) {
        if (handCard.isLeftBower) {
          final card = euchreWireCard(handCard.card);
          if (card != null) {
            children.add(
              _centreText(
                '${card.shortLabel} is the left bower — it counts as '
                '${trump.symbol} trump',
                // Lead with 'Left bower' so the label does not read
                // as (or collide with) the hand card of the same name.
                spoken:
                    'Left bower: ${card.accessibleName} counts as '
                    '${trump.spokenName} trump',
              ),
            );
          }
          break;
        }
      }
    }
    return _centerColumn(children);
  }

  Widget _trickRow(
    SessionView session,
    EuchreView view,
    List<EuchreTrickPlay> plays,
    CardSuit? trump,
  ) {
    return Row(
      mainAxisSize: MainAxisSize.min,
      children: [
        for (var i = 0; i < plays.length; i++) ...[
          if (i > 0) const SizedBox(width: 12),
          _trickPlay(session, plays[i], trump),
        ],
      ],
    );
  }

  Widget _trickPlay(
    SessionView session,
    EuchreTrickPlay play,
    CardSuit? trump,
  ) {
    final name = play.seat == _viewerSeat(session)
        ? 'You'
        : euchreNameOnSeat(session, play.seat) ?? 'Seat ${play.seat}';
    final isLeftBower = trump != null && euchreIsLeftBower(play.card, trump);
    final label = isLeftBower
        ? '$name played ${play.card.accessibleName}, the left bower, trump'
        : '$name played ${play.card.accessibleName}';
    return Semantics(
      label: label,
      excludeSemantics: true,
      child: Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          DekkiPlayingCard(size: PlayingCardSize.small, card: play.card),
          const SizedBox(height: 2),
          Text(name, style: const TextStyle(fontSize: 11)),
          if (isLeftBower)
            const Text(
              'Left bower',
              style: TextStyle(fontSize: 11, fontWeight: FontWeight.w700),
            ),
        ],
      ),
    );
  }

  Widget _scoreCenter(SessionView session, EuchreView view) {
    if (view.thrownIn) {
      return _centerColumn([
        _centreText(
          'Hand thrown in',
          heading: true,
          live: true,
          style: const TextStyle(fontWeight: FontWeight.w700),
        ),
        _centreText('Everyone passed — the hand is redealt.', live: true),
      ]);
    }
    final trump = euchreWireSuit(view.trump);
    final trumpLabel = trump == null ? 'trump' : _suitLabel(trump);
    final viewerSeat = _viewerSeat(session);
    final viewerTeam = euchreTeamOfSeat(viewerSeat);
    final makerTeam = euchreTeamOfSeat(view.makerSeat);
    final tricks = [
      view.teamTricks.isNotEmpty ? view.teamTricks[0] : 0,
      view.teamTricks.length > 1 ? view.teamTricks[1] : 0,
    ];
    final points = [
      view.handPoints.isNotEmpty ? view.handPoints[0] : 0,
      view.handPoints.length > 1 ? view.handPoints[1] : 0,
    ];
    final makerName = view.makerSeat == viewerSeat
        ? 'You'
        : euchreNameOnSeat(session, view.makerSeat) ?? 'The maker';
    final makerLine = points[makerTeam] > 0
        ? '$makerName called $trumpLabel and took '
              '${tricks[makerTeam]} of 5 — that’s +${points[makerTeam]}.'
        : '$makerName called $trumpLabel and took '
              '${tricks[makerTeam]} of 5 — euchred, '
              '${euchreTeamName(session, 1 - makerTeam)} '
              'take ${points[1 - makerTeam]}.';
    final children = <Widget>[
      // Heading for navigation, live so the result is announced when
      // the hand ends under a waiting player (#115).
      _centreText(
        'Hand complete',
        heading: true,
        live: true,
        style: const TextStyle(fontWeight: FontWeight.w700),
      ),
      _centreText(makerLine, spoken: _spoken(makerLine), live: true),
    ];
    for (var team = 0; team < 2; team++) {
      final total = _matchTotal(session, team);
      final row =
          '${euchreTeamName(session, team)} — +${points[team]}'
          ' · ${tricks[team]} tricks'
          '${total == null ? '' : ' — $total total'}';
      // Each score row reads as one labelled stop (#115).
      children.add(
        _centreText(row, spoken: _spoken(row).replaceAll(' — ', ', ')),
      );
    }
    final target = view.targetScore;
    final viewerTotal = _matchTotal(session, viewerTeam);
    if (target > 0 && viewerTotal != null) {
      final targetLine = viewerTotal >= target
          ? '${euchreTeamName(session, viewerTeam)} win the match!'
          : '${euchreTeamName(session, viewerTeam)} need '
                '${target - viewerTotal} more · first to $target';
      children.add(
        _centreText(targetLine, spoken: _spoken(targetLine), live: true),
      );
    } else if (target > 0) {
      children.add(_centreText('First to $target takes the match', live: true));
    }
    return _centerColumn(children);
  }

  int? _matchTotal(SessionView session, int team) {
    final seats = team == 0 ? [1, 3] : [2, 4];
    final memberIds = {
      for (final seat in seats) euchreMemberIdOnSeat(session, seat),
    }..remove(null);
    var total = 0;
    var found = false;
    for (final score in session.gameScores) {
      if (score.memberIds.any(memberIds.contains)) {
        total += score.points.toInt();
        found = true;
      }
    }
    return found ? total : null;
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
    if (view.phase == EuchrePhase.EUCHRE_PHASE_COMPLETE) {
      return _completeActions();
    }
    if (!session.hasActiveHand()) {
      return const [];
    }
    return switch (view.phase) {
      EuchrePhase.EUCHRE_PHASE_BID_ROUND_ONE => _bidActions(session, view),
      EuchrePhase.EUCHRE_PHASE_BID_ROUND_TWO => _bidActions(session, view),
      EuchrePhase.EUCHRE_PHASE_DEALER_DISCARD => _discardActions(
        session,
        view,
        selection,
      ),
      EuchrePhase.EUCHRE_PHASE_DECLARE_ALONE => _aloneActions(session, view),
      EuchrePhase.EUCHRE_PHASE_DECLARE_DEFEND_ALONE => _defendActions(
        session,
        view,
      ),
      EuchrePhase.EUCHRE_PHASE_PLAY => _playActions(session, view, selection),
      // Protobuf enums can carry unknown wire values; no actions.
      _ => const [],
    };
  }

  List<DekkiActionSpec> _bidActions(SessionView session, EuchreView view) {
    final specs = <DekkiActionSpec>[];
    if (_hasMove(view, EuchreCommand_Action.pass)) {
      specs.add(
        DekkiActionSpec(
          label: 'Pass',
          variant: DekkiActionVariant.outlined,
          onPressed: () =>
              unawaited(_submit(session, EuchreCommand(pass: wire.Empty()))),
        ),
      );
    }
    if (view.phase == EuchrePhase.EUCHRE_PHASE_BID_ROUND_ONE &&
        _hasMove(view, EuchreCommand_Action.orderUp)) {
      final viewerSeat = _viewerSeat(session);
      final viewerIsDealer = viewerSeat != 0 && viewerSeat == view.dealerSeat;
      specs.add(
        DekkiActionSpec(
          label: viewerIsDealer ? 'Pick it up' : 'Order it up',
          flex: 2,
          onPressed: () =>
              unawaited(_submit(session, EuchreCommand(orderUp: wire.Empty()))),
        ),
      );
    }
    return specs;
  }

  List<DekkiActionSpec> _discardActions(
    SessionView session,
    EuchreView view,
    Set<PlayingCard> selection,
  ) {
    final viewerSeat = _viewerSeat(session);
    if (viewerSeat == 0 || viewerSeat != view.dealerSeat) {
      return const [];
    }
    final selected = selection.length == 1 ? selection.single : null;
    return [
      DekkiActionSpec(
        label: selected == null
            ? 'Discard a card'
            : 'Discard ${selected.shortLabel}',
        onPressed: selected == null
            ? null
            : () => unawaited(
                _submit(
                  session,
                  EuchreCommand(discard: euchrePlayingCardToWire(selected)),
                ),
              ),
      ),
    ];
  }

  List<DekkiActionSpec> _aloneActions(SessionView session, EuchreView view) {
    final viewerSeat = _viewerSeat(session);
    if (viewerSeat == 0 || viewerSeat != view.makerSeat) {
      return const [];
    }
    return [
      DekkiActionSpec(
        label: 'Play with partner',
        variant: DekkiActionVariant.outlined,
        onPressed: () =>
            unawaited(_submit(session, EuchreCommand(pass: wire.Empty()))),
      ),
      DekkiActionSpec(
        label: 'Go alone',
        onPressed: () => unawaited(_goAloneAction(session, view)),
      ),
    ];
  }

  List<DekkiActionSpec> _defendActions(SessionView session, EuchreView view) {
    final viewerSeat = _viewerSeat(session);
    if (viewerSeat == 0 || viewerSeat != view.turnSeat) {
      return const [];
    }
    return [
      if (_hasMove(view, EuchreCommand_Action.pass))
        DekkiActionSpec(
          label: 'Play with partner',
          variant: DekkiActionVariant.outlined,
          onPressed: () =>
              unawaited(_submit(session, EuchreCommand(pass: wire.Empty()))),
        ),
      if (_hasMove(view, EuchreCommand_Action.goAlone))
        DekkiActionSpec(
          label: 'Defend alone',
          onPressed: () =>
              unawaited(_submit(session, EuchreCommand(goAlone: wire.Empty()))),
        ),
    ];
  }

  List<DekkiActionSpec> _playActions(
    SessionView session,
    EuchreView view,
    Set<PlayingCard> selection,
  ) {
    final viewerSeat = _viewerSeat(session);
    if (viewerSeat == 0) {
      return const [];
    }
    if (euchreSittingOutSeats(view).contains(viewerSeat)) {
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
                  EuchreCommand(playCard: euchrePlayingCardToWire(selected)),
                ),
              ),
      ),
    ];
  }

  List<DekkiActionSpec> _completeActions() {
    return [
      DekkiActionSpec(
        label: 'Ready',
        requiresTurn: false,
        onPressed: () => unawaited(_submitReady()),
      ),
    ];
  }

  @override
  TablePlayerDetails playerDetails(SessionView session, MemberView player) {
    final view = viewOf(session);
    _syncState(session, view);
    if (view == null || !player.hasSeatNumber()) {
      return const TablePlayerDetails();
    }
    final seat = player.seatNumber;
    final viewerSeat = _viewerSeat(session);
    final team = euchreTeamOfSeat(seat);
    final cardsLeft = seat == viewerSeat
        ? view.hand.length
        : euchreCardsLeftForSeat(view, seat);
    final trump = euchreWireSuit(view.trump);
    String? playedLabel;
    var playedLeftBower = false;
    if (trump != null) {
      for (final play in euchreTrickPlaysBySeat(view)) {
        if (play.seat == seat) {
          playedLabel = play.card.shortLabel;
          playedLeftBower = euchreIsLeftBower(play.card, trump);
        }
      }
    }
    final isSitter = euchreSittingOutSeats(view).contains(seat);
    final isDealer = seat == view.dealerSeat;
    final isPartner = viewerSeat != 0 && seat == euchrePartnerSeat(viewerSeat);
    final String tag;
    if (playedLeftBower) {
      tag = 'Left bower';
    } else if (isSitter) {
      tag = 'Sitting out';
    } else if (isDealer) {
      tag = 'Dealer';
    } else if (isPartner) {
      tag = 'Partner · 🂠 $cardsLeft';
    } else {
      tag = '🂠 $cardsLeft';
    }
    final rows = <DekkiDetailRow>[
      DekkiDetailRow(label: 'Team', value: euchreTeamName(session, team)),
      DekkiDetailRow(label: 'Cards left', value: '$cardsLeft'),
    ];
    if (playedLabel != null && trump != null) {
      rows.add(
        DekkiDetailRow(
          label: 'Played',
          value: playedLeftBower
              ? '$playedLabel — left bower, counts as ${trump.symbol} trump'
              : playedLabel,
        ),
      );
    }
    return TablePlayerDetails(tag: tag, rows: rows);
  }
}

/// The mockup's "Go alone" switch beside the trump call.
///
/// Turning it on opens the confirmation sheet; confirming arms the choice
/// on the adapter, declining leaves the switch off. The switch keeps its
/// own visual state so the sheet round-trip needs no screen rebuild; the
/// armed choice itself lives on the adapter, where the action bar reads it.
class _GoAloneSwitch extends StatefulWidget {
  const _GoAloneSwitch({
    required this.adapter,
    required this.partnerName,
    required this.opponentTeamName,
    super.key,
  });

  final EuchreTableAdapter adapter;
  final String partnerName;
  final String opponentTeamName;

  @override
  State<_GoAloneSwitch> createState() => _GoAloneSwitchState();
}

class _GoAloneSwitchState extends State<_GoAloneSwitch> {
  late bool _on;

  @override
  void initState() {
    super.initState();
    _on = widget.adapter._goAloneArmed;
  }

  Future<void> _toggle(bool value) async {
    if (!value) {
      widget.adapter._goAloneArmed = false;
      setState(() => _on = false);
      return;
    }
    final confirmed = await widget.adapter._confirmGoAlone(
      context,
      partnerName: widget.partnerName,
      opponentTeamName: widget.opponentTeamName,
    );
    if (!mounted) {
      return;
    }
    if (confirmed == true) {
      widget.adapter._goAloneArmed = true;
      setState(() => _on = true);
    } else {
      setState(() => _on = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    // Merge the label column and the switch into one semantics node so
    // the switch carries its label ('Go alone' + what it means) for
    // screen readers and the labelled-tap-target guideline (#115).
    return MergeSemantics(
      child: Row(
        children: [
          Expanded(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              mainAxisSize: MainAxisSize.min,
              children: [
                const Text('Go alone'),
                Text('${widget.partnerName} sits out · all 5 alone scores 4'),
              ],
            ),
          ),
          Switch(value: _on, onChanged: (value) => unawaited(_toggle(value))),
        ],
      ),
    );
  }
}
