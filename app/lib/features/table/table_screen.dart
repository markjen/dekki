import 'dart:async';
import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../../api/gen/dekki/card/v1/common.pb.dart' as wire;
import '../../api/gen/dekki/card/v1/table.pb.dart';
import '../../api/table_read_sync.dart';
import '../../core/core.dart';
import 'block_member_action.dart';
import 'report_name_dialog.dart';
import 'switch/switch_game_sheet.dart';
import 'switch/switch_preview.dart';
import 'table_action_summary.dart';
import 'table_private_hand.dart';
import 'turn_timer.dart';

export 'table_private_hand.dart' show TablePeekMode;

enum TableSeatCount {
  four(4),
  six(6),
  nine(9),
  ten(10);

  const TableSeatCount(this.value);

  final int value;
}

/// Supplies game-specific content for the shared table layout.
///
/// The screen enforces connection health for every action. Actions
/// require the viewer's turn unless the adapter opts out for a post-hand
/// action. Adapters set additional eligibility in each action spec.
abstract interface class GameTableAdapter {
  Widget buildCenter(BuildContext context, SessionView session);

  List<DekkiActionSpec> actions(
    SessionView session,
    Set<PlayingCard> selection,
  );

  TablePlayerDetails playerDetails(SessionView session, MemberView player);
}

class TablePlayerDetails {
  const TablePlayerDetails({
    this.status = SeatStatus.normal,
    this.tag,
    this.rows = const [],
  });

  final SeatStatus status;
  final String? tag;
  final List<DekkiDetailRow> rows;
}

/// Presents a table and polls while mounted and the app is in the foreground.
/// The caller owns the read sync and disposes it after this screen is removed.
class TableScreen extends StatefulWidget {
  const TableScreen({
    required this.sync,
    required this.seatCount,
    required this.adapter,
    this.peekMode = TablePeekMode.nearby,
    this.handSortOrder = HandSortOrder.suitHighToLow,
    this.onUnplayableCardTap,
    this.onReportPlayer,
    this.onBlockPlayer,
    this.onSwitchGame,
    super.key,
  });

  final TableReadSync sync;
  final TableSeatCount seatCount;
  final GameTableAdapter adapter;
  final TablePeekMode peekMode;
  final HandSortOrder handSortOrder;

  /// Called with a card the player cannot select, when the game
  /// explains why (Hearts #89). Null keeps unplayable cards inert, as
  /// before. Games that explain wire their adapter's handler here.
  final ValueChanged<PlayingCard>? onUnplayableCardTap;

  /// Files a report for another player's display name (#71). Null shows
  /// no report entry: the sheet keeps its current rows only. The live
  /// table page passes `ReportNameSubmitter.call` (see
  /// `report_name_submitter.dart`) through `LiveTablePage.onReportName`;
  /// without a handler the RPC stays callable and the email fallback in
  /// `docs/legal/support.md` stays available.
  final Future<void> Function(ReportNameSubmission submission)? onReportPlayer;

  /// Blocks ([blocked] true) or unblocks ([blocked] false) another
  /// player for the viewer (#71). Null shows no block entry. The live
  /// table page passes `BlockMemberSubmitter.call` (see
  /// `block_member_submitter.dart`) through `LiveTablePage.onBlockPlayer`.
  /// The entry's label comes from `MemberView.blockedByViewer`, so only
  /// the viewer's own blocks are ever shown.
  final Future<void> Function({
    required String sessionId,
    required String memberId,
    required bool blocked,
  })?
  onBlockPlayer;

  /// Commits a confirmed game switch (#116): submits `selectGame` for
  /// the preview's target through the service commit path (#614),
  /// after which the new snapshot returns everyone to the lobby. The
  /// live table page passes its command submitter; null keeps the
  /// switch sheet browse-only, as before. Throwing reports the
  /// failure to the viewer; the sheet has already closed.
  final Future<void> Function(SwitchPreview preview)? onSwitchGame;

  @override
  State<TableScreen> createState() => _TableScreenState();
}

class _TableScreenState extends State<TableScreen> with WidgetsBindingObserver {
  late TableReadState _table;
  late StreamSubscription<TableReadState> _subscription;
  String? _recentAction;
  Set<PlayingCard> _selection = const {};

  /// Feeds replacement switch models into the open preview sheet
  /// (#461). Null while the sheet is closed.
  ValueNotifier<SwitchGameModel>? _switchModel;

  /// One focus node per occupied seat number, so the player details
  /// sheet can return focus to the seat that opened it (#115,
  /// docs/ui-design.md: sheets "return focus to the opener"). Without
  /// an explicit opener the sheet relied on framework scope
  /// restoration, which returns focus to whatever held it before the
  /// sheet opened — not necessarily the tapped seat.
  final Map<int, FocusNode> _seatFocusNodes = {};

  FocusNode _seatFocusNode(int number) =>
      _seatFocusNodes.putIfAbsent(number, FocusNode.new);

  @override
  void initState() {
    super.initState();
    _watchTable();
    WidgetsBinding.instance.addObserver(this);
    _updateVisibility(WidgetsBinding.instance.lifecycleState);
  }

  @override
  void didUpdateWidget(TableScreen oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (oldWidget.sync != widget.sync) {
      unawaited(_subscription.cancel());
      oldWidget.sync.hide();
      _watchTable();
      _updateVisibility(WidgetsBinding.instance.lifecycleState);
    }
  }

  @override
  void didChangeAppLifecycleState(AppLifecycleState state) {
    _updateVisibility(state);
  }

  void _updateVisibility(AppLifecycleState? state) {
    if (state == null || state == AppLifecycleState.resumed) {
      unawaited(widget.sync.show(TablePollMode.playing));
    } else {
      widget.sync.hide(TablePollMode.playing);
    }
  }

  void _watchTable() {
    _table = widget.sync.current;
    _recentAction = null;
    _selection = const {};
    _subscription = widget.sync.updates.listen((next) {
      final session = next.session;
      final actions = session != null && _table.canAct && next.canAct
          ? next.events
                .map((event) => tableActionSummary(event, session))
                .whereType<String>()
                .toList()
          : const <String>[];
      setState(() {
        if (!next.canAct ||
            next.session?.stateVersion != _table.session?.stateVersion) {
          _selection = const {};
        }
        _table = next;
        if (!next.canAct) {
          _recentAction = null;
        } else if (actions.isNotEmpty) {
          _recentAction = actions.join('. ');
        }
      });
      // An open switch preview follows the live table (#461): rebuild
      // its model from the new snapshot so a concurrent start or switch
      // refreshes the game, phase, lineup and scores in place. The
      // sheet drops a target that became the game in play
      // (`didUpdateWidget` in `switch_game_sheet.dart`).
      final switchModel = _switchModel;
      if (session != null && switchModel != null) {
        switchModel.value = SwitchGameModel.fromSession(
          session,
          seatCount: _seatCountFor(session),
        );
      }
    });
  }

  @override
  void dispose() {
    WidgetsBinding.instance.removeObserver(this);
    unawaited(_subscription.cancel());
    // An open switch sheet still listens to the notifier and disposes
    // it on completion (see _openSwitchSheet); disposing here too
    // would leave the sheet subscribed to a disposed notifier when
    // this screen unmounts under it (hand ends, back to the lobby).
    _switchModel = null;
    for (final node in _seatFocusNodes.values) {
      node.dispose();
    }
    _seatFocusNodes.clear();
    // Mode-scoped: on a phase swap the lobby successor has already
    // shown the sync in lobby mode before this dispose runs (#116).
    widget.sync.hide(TablePollMode.playing);
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final state = _table;
    final session = state.session;
    final banner = switch (state.connection) {
      TableConnection.waitingForHost =>
        const DekkiStatusBanner.waitingForHost(),
      TableConnection.reconnecting =>
        session == null
            ? const DekkiStatusBanner(message: 'Connecting to table…')
            : const DekkiStatusBanner.stale(),
      TableConnection.connected =>
        state.catchingUp
            ? const DekkiStatusBanner(message: 'Updating table…')
            : null,
    };

    if (session == null) {
      return Scaffold(
        body: SafeArea(child: Center(child: banner)),
      );
    }

    final seats = {
      for (final member in session.members)
        if (member.hasSeatNumber()) member.seatNumber: member,
    };
    final actorId = session.hasActiveHand()
        ? session.activeHand.actingMemberId
        : '';
    // The acting player's table seat (#1564): the only way to ring a
    // computer chip, which holds no member for actorId to match.
    // Absent from an older server, in which case no computer chip
    // rings, as before.
    final actingSeat =
        session.hasActiveHand() && session.activeHand.hasActingSeatNumber()
        ? session.activeHand.actingSeatNumber
        : null;
    final yourTurn = actorId.isNotEmpty && actorId == session.viewerMemberId;
    var turnLabel = 'Waiting for the next turn';
    if (yourTurn) {
      turnLabel = 'Your turn';
    } else if (actorId.isNotEmpty) {
      final actor = session.members.where(
        (member) => member.memberId == actorId,
      );
      // A computer seat's acting id is a reserved id, never a table
      // member (#1563, #1564), so an actor no member matches at a
      // table with computer seats is the computer to act.
      turnLabel = actor.isNotEmpty
          ? '${actor.first.displayName} is to act'
          : session.computerSeats.isNotEmpty
          ? 'Computer is to act'
          : 'Another player is to act';
    }

    final canAct = yourTurn && state.canAct;
    final hand = session.hasActiveHand() ? session.activeHand : null;
    final cardActions = <wire.CardSelection>[
      if (canAct && hand != null)
        for (final action in hand.legalActions) ...[
          if (action.hasPlayCards()) action.playCards,
          if (action.hasPassCards()) action.passCards,
          if (action.hasDiscard()) action.discard,
        ],
    ];
    final eligibleCards = {
      for (final action in cardActions)
        if (action.maxCards > 0)
          ...action.eligibleCards
              .map(tablePlayingCard)
              .whereType<PlayingCard>(),
    };
    final maxSelection = cardActions.fold(
      0,
      (maximum, action) => math.max(maximum, action.maxCards),
    );
    final selection = Set<PlayingCard>.unmodifiable(
      _selection.intersection(eligibleCards),
    );
    final canActAfterHand =
        state.canAct &&
        actorId.isEmpty &&
        session.phase != wire.Phase.PHASE_ARCHIVED &&
        session.viewerMemberId.isNotEmpty &&
        seats.values.any((member) => member.memberId == session.viewerMemberId);
    final actions = [
      for (final action in widget.adapter.actions(session, selection))
        DekkiActionSpec(
          label: action.label,
          variant: action.variant,
          flex: action.flex,
          onPressed: (action.requiresTurn ? canAct : canActAfterHand)
              ? action.onPressed
              : null,
        ),
    ];
    final controls = SingleChildScrollView(
      primary: false,
      padding: const EdgeInsets.all(16),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Semantics(
            liveRegion: true,
            child: Text(
              turnLabel,
              style: Theme.of(context).textTheme.titleMedium,
            ),
          ),
          // The optional turn timer (#231): shown only when the hand
          // carries a turn deadline. Absence means no timer is running,
          // never an expired turn.
          if (hand != null && hand.hasTurnDeadlineUnixMs()) ...[
            const SizedBox(height: 4),
            TurnTimer(
              deadline: DateTime.fromMillisecondsSinceEpoch(
                hand.turnDeadlineUnixMs.toInt(),
                isUtc: true,
              ),
            ),
          ],
          if (_recentAction case final recentAction?) ...[
            const SizedBox(height: 8),
            Semantics(liveRegion: true, child: Text(recentAction)),
          ],
          if (actions.isNotEmpty) ...[
            const SizedBox(height: 12),
            DekkiActionBar(actions: actions),
          ],
        ],
      ),
    );
    final ownCards = session.viewerMemberId.isEmpty ? null : hand?.ownCards;
    final holdToPeek = switch (widget.peekMode) {
      TablePeekMode.nearby =>
        session.authority == wire.Authority.AUTHORITY_LOCAL,
      TablePeekMode.always => true,
      TablePeekMode.never => false,
    };
    final backRowSize = (widget.seatCount.value + 1) ~/ 2;
    final felt = DekkiFeltSurface(
      stale: !state.canAct,
      child: LayoutBuilder(
        builder: (context, constraints) => SingleChildScrollView(
          primary: false,
          padding: const EdgeInsets.all(12),
          child: ConstrainedBox(
            constraints: BoxConstraints(
              minHeight: math.max(0.0, constraints.maxHeight - 24),
            ),
            child: Column(
              mainAxisAlignment: MainAxisAlignment.spaceBetween,
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                _seatRow(session, seats, actorId, actingSeat, 1, backRowSize),
                Padding(
                  padding: const EdgeInsets.symmetric(vertical: 24),
                  child: Center(
                    child: widget.adapter.buildCenter(context, session),
                  ),
                ),
                _seatRow(
                  session,
                  seats,
                  actorId,
                  actingSeat,
                  backRowSize + 1,
                  widget.seatCount.value,
                ),
              ],
            ),
          ),
        ),
      ),
    );

    return Scaffold(
      appBar: AppBar(
        title: Text(session.title),
        actions: [
          // "Change game" opens the switch preview (#116,
          // `docs/user-flows.md`, "Lobby, game selection and switching",
          // step 5). The sheet itself gates confirming on the leader and
          // the phase; everyone can browse it.
          TextButton(
            onPressed: () => unawaited(_openSwitchSheet(session)),
            child: const Text('Change game'),
          ),
        ],
      ),
      body: SafeArea(
        top: false,
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            ?banner,
            Expanded(
              child: LayoutBuilder(
                builder: (context, constraints) {
                  final wide = constraints.maxWidth >= 740;
                  return Flex(
                    direction: wide ? Axis.horizontal : Axis.vertical,
                    crossAxisAlignment: CrossAxisAlignment.stretch,
                    children: [
                      Expanded(
                        child: Column(
                          crossAxisAlignment: CrossAxisAlignment.stretch,
                          children: [
                            Expanded(child: felt),
                            if (ownCards != null && ownCards.isNotEmpty)
                              ConstrainedBox(
                                constraints: BoxConstraints(
                                  maxHeight: constraints.maxHeight / 3,
                                ),
                                child: SingleChildScrollView(
                                  primary: false,
                                  child: TablePrivateHand(
                                    key: ValueKey((
                                      session.sessionId,
                                      session.viewerMemberId,
                                      hand!.handId,
                                    )),
                                    cards: ownCards,
                                    sortOrder: widget.handSortOrder,
                                    holdToPeek: holdToPeek,
                                    revealAllowed: state.canAct,
                                    eligibleCards: eligibleCards,
                                    selectedCards: selection,
                                    maxSelection: maxSelection,
                                    onUnplayableTap: widget.onUnplayableCardTap,
                                    onSelectionChanged: (cards) =>
                                        setState(() => _selection = cards),
                                  ),
                                ),
                              ),
                          ],
                        ),
                      ),
                      ConstrainedBox(
                        constraints: wide
                            ? const BoxConstraints.tightFor(width: 300)
                            : BoxConstraints(
                                maxHeight: constraints.maxHeight / 2,
                              ),
                        child: controls,
                      ),
                    ],
                  );
                },
              ),
            ),
          ],
        ),
      ),
    );
  }

  Widget _seatRow(
    SessionView session,
    Map<int, MemberView> seats,
    String actorId,
    int? actingSeat,
    int first,
    int last,
  ) {
    return Wrap(
      alignment: WrapAlignment.spaceEvenly,
      spacing: 4,
      runSpacing: 4,
      children: [
        for (var number = first; number <= last; number++)
          _seat(session, seats[number], actorId, actingSeat, number),
      ],
    );
  }

  Widget _seat(
    SessionView session,
    MemberView? player,
    String actorId,
    int? actingSeat,
    int number,
  ) {
    final key = ValueKey('table-seat-$number');
    if (player == null) {
      // A computer seat holds no member (#1563, #1564): mark it as a
      // computer player in game, as the lobby does, instead of
      // rendering it empty. There is no member to report, block, or
      // show details for, so the chip has no tap action. A member
      // seated at the same number wins over a stale computer-seat
      // entry because that seat takes the member branch below.
      if (session.computerSeats.contains(number)) {
        return DekkiSeat(
          key: key,
          playerName: 'Computer',
          initials: 'PC',
          avatarColorIndex: number - 1,
          compact: widget.seatCount.value >= 9,
          // The acting computer gets the to-act ring like a member
          // (#1564); the custom tag keeps naming it Computer.
          status: actingSeat == number ? SeatStatus.toAct : SeatStatus.normal,
          customTag: 'Computer',
          extraSemantics: 'seat $number, computer player',
        );
      }
      return Semantics(
        key: key,
        label: 'Seat $number, empty',
        child: const SizedBox(
          width: 48,
          height: 48,
          child: Center(child: ExcludeSemantics(child: Text('·'))),
        ),
      );
    }
    final details = widget.adapter.playerDetails(session, player);
    // Away (#75) is presence, shown with the dotted ring when the seat
    // has no hand state of its own: to-act, folded and all-in win.
    final status = actorId.isNotEmpty && player.memberId == actorId
        ? SeatStatus.toAct
        : details.status == SeatStatus.normal && player.away
        ? SeatStatus.away
        : details.status;
    final initials = player.displayName
        .trim()
        .characters
        .take(2)
        .join()
        .toUpperCase();
    final reportAction = _reportNameAction(session, player);
    final blockAction = _blockMemberAction(session, player);
    return DekkiSeat(
      key: key,
      playerName: player.displayName,
      initials: initials,
      avatarColorIndex: number - 1,
      compact: widget.seatCount.value >= 9,
      status: status,
      customTag: status == SeatStatus.toAct ? null : details.tag,
      focusNode: _seatFocusNode(number),
      onTap: () => unawaited(
        showDekkiDetailsSheet(
          context: context,
          playerName: player.displayName,
          initials: initials,
          avatarColorIndex: number - 1,
          statusSummary: status.spokenName,
          rows: details.rows,
          actions: [?reportAction, ?blockAction],
          openerFocusNode: _seatFocusNode(number),
        ),
      ),
    );
  }

  /// Seat count for a refreshed snapshot (#461): derive it from the
  /// new game, not the screen's stale count. A switch to a four-seat
  /// game seats four even on a six-seat Hold'em table, and a switch
  /// back to Hold'em keeps the table's known capacity (six when the
  /// four-seat count does not fit). Passing the stale count would leave
  /// "From Hearts · 6 seats" in the open preview.
  int _seatCountFor(SessionView session) {
    final game = session.selectedRules.game;
    if (!session.hasSelectedRules() || game == wire.Game.GAME_UNSPECIFIED) {
      return widget.seatCount.value;
    }
    return switchSeatCountForGame(game, widget.seatCount.value);
  }

  /// Opens the switch preview for this table (#116).
  ///
  /// The model is built from the latest session snapshot, with the
  /// table's seat count, the projected leader and saved scores, and
  /// the default button (the projection carries no button seat yet).
  /// While the sheet is open, table updates rebuild the model through
  /// [_switchModel] (#461), so a concurrent start or switch refreshes
  /// the preview in place instead of leaving the old game, phase,
  /// lineup and scores on screen. Confirming (leader, between hands)
  /// submits through [TableScreen.onSwitchGame]; without that handler
  /// the sheet is browse-only. During a hand the sheet itself shows
  /// the browse-only "available when the hand ends" state.
  Future<void> _openSwitchSheet(SessionView session) {
    final model = SwitchGameModel.fromSession(
      session,
      seatCount: widget.seatCount.value,
    );
    final notifier = _switchModel = ValueNotifier<SwitchGameModel>(model);
    final onSwitchGame = widget.onSwitchGame;
    // Capture the messenger now, while this screen is mounted: by the
    // time the leader can confirm (between hands) this screen has
    // unmounted under the sheet and the lobby is showing, so a failure
    // reported through this screen's context would never appear (#116).
    final messenger = ScaffoldMessenger.of(context);
    return showSwitchGameSheet(
      context,
      model: model,
      modelListenable: notifier,
      onConfirm: onSwitchGame == null
          ? null
          : (preview) =>
                unawaited(_confirmSwitch(onSwitchGame, preview, messenger)),
    ).whenComplete(() {
      // The sheet owns the notifier's disposal: this screen may
      // unmount under the open sheet (hand ends, back to the lobby),
      // and its dispose only drops the reference.
      if (identical(_switchModel, notifier)) _switchModel = null;
      notifier.dispose();
    });
  }

  /// Submits a confirmed switch (#116). The sheet has already
  /// closed; success needs no message here — the committed snapshot
  /// returns everyone to the lobby. A failure is reported through the
  /// [messenger] captured when the sheet opened, which outlives this
  /// screen unmounting under the sheet at hand end.
  Future<void> _confirmSwitch(
    Future<void> Function(SwitchPreview preview) onSwitchGame,
    SwitchPreview preview,
    ScaffoldMessengerState messenger,
  ) async {
    try {
      await onSwitchGame(preview);
    } catch (_) {
      if (!messenger.mounted) return;
      messenger.showSnackBar(
        const SnackBar(content: Text('Couldn’t switch games. Try again.')),
      );
    }
  }

  /// The "Report name" entry for another player's details sheet (#71).
  ///
  /// Null when the host did not wire a report handler, or for the
  /// viewer's own seat: players do not report themselves.
  Widget? _reportNameAction(SessionView session, MemberView player) {
    final onReportPlayer = widget.onReportPlayer;
    if (onReportPlayer == null) return null;
    if (player.memberId == session.viewerMemberId) return null;
    return OutlinedButton(
      onPressed: () async {
        Navigator.of(context).pop();
        final submitted = await showReportNameDialog(
          context: context,
          sessionId: session.sessionId,
          reportedMemberId: player.memberId,
          reportedName: player.displayName,
          onSubmit: onReportPlayer,
        );
        if (submitted && mounted) {
          ScaffoldMessenger.of(context).showSnackBar(
            const SnackBar(
              content: Text('Report sent. Thanks for flagging it.'),
            ),
          );
        }
      },
      child: const Text('Report name'),
    );
  }

  /// The "Block player" / "Unblock player" entry for another
  /// player's details sheet (#71), shared with the lobby member
  /// sheet so the two phases cannot drift.
  Widget? _blockMemberAction(SessionView session, MemberView player) {
    return blockMemberAction(
      context: context,
      sessionId: session.sessionId,
      viewerMemberId: session.viewerMemberId,
      member: player,
      onBlockPlayer: widget.onBlockPlayer,
    );
  }
}
