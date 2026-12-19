/// Lobby, seating and leadership UI (#87).
///
/// Renders `docs/user-flows.md` ("Lobby, game selection and switching")
/// and the Lobby / Acting leader & seating / On the rail mockups over the
/// table read sync: table name, connection status, selected game, seat
/// list with the ★ leader, the rail, Share invite until seats fill, Start
/// hand with its reason, Ready for everyone else, Choose game with
/// per-game settings inline, and the table menu — leader: Chips (the
/// host chips sheet, #286), Move deal, End hand during a hand, Euchre
/// settings between hands (#42); owner: rotate invite, archive;
/// everyone: leave.
///
/// The screen owns no authority: every button sends one command through
/// [TableCommandSync] and the server re-checks the leader, phase and
/// preconditions at commit (#56). A refused draft — a deposed leader's
/// Start, a seat move drafted before a hand started — shows the refreshed
/// lobby, never an error toast: `conflict` is already refetched by the
/// command sync and `rejected` triggers a refresh here.
///
/// Presentation only, over modelled state: no TLA+ model is needed for
/// this change because it adds no shared or durable state — it renders
/// the `SessionView` the #73 projection already delivers and sends the
/// commands #56/#58/#63/#73 already model (reset chips and move deal
/// are #73's `reset_chips` and `move_deal`, end hand is #58's
/// `end_hand`). The gaps where the projection does not yet deliver what
/// the mockups show are recorded in `lobby_view_model.dart` and in the
/// PR, not papered over here.
library;

import 'dart:async';

import 'package:fixnum/fixnum.dart';
import 'package:flutter/services.dart' show FilteringTextInputFormatter;
import 'package:material_ui/material_ui.dart';

import '../../api/gen/dekki/card/v1/commands.pb.dart';
import '../../api/gen/dekki/card/v1/common.pb.dart' as wire;
import '../../api/gen/dekki/card/v1/table.pb.dart';
import '../../api/table_command_sync.dart';
import '../../api/table_read_sync.dart';
import '../../core/core.dart';
import '../join/invite_clipboard.dart';
import '../table/block_member_action.dart';
import '../table/report_name_dialog.dart';
import 'chips/chip_adjustment.dart' show TableChipLimits;
import 'chips/chip_ledger_sheet.dart';
import 'chips/host_chips_sheet.dart';
import 'game_settings.dart';
import 'lobby_view_model.dart';

/// Presents the lobby for one table and polls while mounted and the app
/// is in the foreground. The caller owns the read sync and disposes it
/// after this screen is removed, as with the table screen.
class LobbyScreen extends StatefulWidget {
  const LobbyScreen({
    required this.sync,
    required this.commands,
    this.leaderMemberId,
    this.inviteCode,
    this.onShareInvite,
    this.onReportTableName,
    this.onBlockPlayer,
    this.chipLedgerSource,
    this.railHandOf,
    this.onLeftTable,
    this.onTableArchived,
    this.postHandPrompt,
    super.key,
  });

  final TableReadSync sync;
  final TableCommandSync commands;

  /// Overrides the projected leader id for previews and tests. Null
  /// (the production path) uses the session view's `leader_member_id`
  /// (#570); the leader is never approximated as the owner.
  final String? leaderMemberId;

  /// Invite code to copy, when the caller holds one. The session view
  /// does not carry the code today, so this comes from the create/join
  /// flow that opened the lobby.
  final String? inviteCode;

  /// Opens the Share invite flow (#81). The button is hidden without it.
  final VoidCallback? onShareInvite;

  /// Files a table-title report. The menu entry is hidden without it.
  /// The live table page passes `ReportNameSubmitter.call` (see
  /// `features/table/report_name_submitter.dart`) through
  /// `LiveTablePage.onReportName`.
  final Future<void> Function(ReportNameSubmission submission)?
  onReportTableName;

  /// Blocks or unblocks another member from the member sheet (#71),
  /// between hands — the lobby-phase counterpart of the table
  /// screen's seat-sheet entry. Null shows no block entry. The live
  /// table page forwards its `onBlockPlayer` (the
  /// `BlockMemberSubmitter.call` the table screen uses while a hand
  /// runs), so a member can be blocked before the first hand starts
  /// or from the rail, not only while seated in a hand.
  final BlockPlayerHandler? onBlockPlayer;

  /// Loads the authenticated viewer's chip entries when available.
  final ChipLedgerSource? chipLedgerSource;

  /// Public hand snapshot for the rail view during a hand, typically
  /// [LobbyRailHand.fromSession] over `SessionView.active_hand`.
  final LobbyRailHand? Function(SessionView session)? railHandOf;

  /// Called after Leave table commits; otherwise the screen pops.
  final VoidCallback? onLeftTable;

  /// Called after Archive table commits; otherwise the screen pops.
  final VoidCallback? onTableArchived;

  /// Quiet post-hand sign-in prompt for guests (#88), shown above
  /// the lobby body between hands. The live table page builds it
  /// only after a hand it watched ends and the app offers sign-in;
  /// null shows nothing. It sits in the column rather than over
  /// the body so it never covers the primary bar.
  final Widget? postHandPrompt;

  @override
  State<LobbyScreen> createState() => _LobbyScreenState();
}

class _LobbyScreenState extends State<LobbyScreen> with WidgetsBindingObserver {
  late TableReadState _table;
  late StreamSubscription<TableReadState> _subscription;
  var _sending = false;
  var _retryAvailable = false;
  var _inviteRotated = false;

  /// One focus node per member, so the member details sheet can
  /// return focus to the row that opened it (#115,
  /// docs/ui-design.md: sheets "return focus to the opener").
  /// Without an explicit opener the sheet relied on framework scope
  /// restoration, which returns focus to whatever held it before the
  /// sheet opened — not necessarily the tapped row. Keyed by member
  /// id so the node follows the member between seat and rail.
  final Map<String, FocusNode> _memberFocusNodes = {};

  FocusNode _memberFocusNode(String memberId) =>
      _memberFocusNodes.putIfAbsent(memberId, FocusNode.new);

  @override
  void initState() {
    super.initState();
    _watchTable();
    WidgetsBinding.instance.addObserver(this);
    _updateVisibility(WidgetsBinding.instance.lifecycleState);
  }

  @override
  void didUpdateWidget(LobbyScreen oldWidget) {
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
      unawaited(widget.sync.show(TablePollMode.lobby));
    } else {
      widget.sync.hide(TablePollMode.lobby);
    }
  }

  void _watchTable() {
    _table = widget.sync.current;
    _subscription = widget.sync.updates.listen((next) {
      setState(() => _table = next);
    });
  }

  @override
  void dispose() {
    WidgetsBinding.instance.removeObserver(this);
    unawaited(_subscription.cancel());
    // Mode-scoped: on a phase swap the table successor has already
    // shown the sync in playing mode before this dispose runs (#116).
    widget.sync.hide(TablePollMode.lobby);
    for (final node in _memberFocusNodes.values) {
      node.dispose();
    }
    _memberFocusNodes.clear();
    super.dispose();
  }

  LobbyViewModel _model(TableReadState state) {
    final session = state.session!;
    return LobbyViewModel.fromSession(
      session,
      // The projected leader (#570), unless a preview/test overrides
      // it through the widget. Absent means no leader, never owner.
      leaderMemberId:
          widget.leaderMemberId ??
          (session.hasLeaderMemberId() ? session.leaderMemberId : null),
      railHand: widget.railHandOf?.call(session),
    );
  }

  /// Sends one lobby command. Returns true when it committed.
  ///
  /// A refused draft shows the refreshed lobby, not an error toast:
  /// `conflict` was already refetched by the command sync and `rejected`
  /// refreshes here. A lost response leaves the retry banner up; the
  /// command sync keeps the payload so [retryPending] resends the same
  /// bytes.
  Future<bool> _submit(ApplyCommandRequest draft) async {
    if (_sending) return false;
    setState(() {
      _sending = true;
      _retryAvailable = false;
    });
    try {
      final result = await widget.commands.submit(draft);
      if (!mounted) return false;
      switch (result.outcome) {
        case TableCommandOutcome.committed:
          await widget.sync.refresh();
          return true;
        case TableCommandOutcome.conflict:
          return false;
        case TableCommandOutcome.rejected:
          await widget.sync.refresh();
          return false;
        case TableCommandOutcome.retryable:
          setState(() => _retryAvailable = true);
          return false;
      }
    } on StateError {
      // A command is already in flight, or the view went stale under
      // the tap. The next sync update rebuilds the screen.
      return false;
    } finally {
      if (mounted) setState(() => _sending = false);
    }
  }

  Future<void> _retryPending() async {
    if (_sending) return;
    setState(() => _sending = true);
    try {
      final result = await widget.commands.retryPending();
      if (!mounted) return;
      switch (result.outcome) {
        case TableCommandOutcome.committed:
          setState(() => _retryAvailable = false);
          await widget.sync.refresh();
        case TableCommandOutcome.conflict:
          setState(() => _retryAvailable = false);
        case TableCommandOutcome.rejected:
          setState(() => _retryAvailable = false);
          await widget.sync.refresh();
        case TableCommandOutcome.retryable:
          break;
      }
    } on StateError {
      return;
    } finally {
      if (mounted) setState(() => _sending = false);
    }
  }

  Future<void> _startHand() {
    return _submit(ApplyCommandRequest(startHand: wire.Empty()));
  }

  Future<void> _toggleReady(LobbyViewModel model) {
    final ready = model.viewerMember?.ready ?? false;
    return _submit(ApplyCommandRequest(setReady: SetReady(ready: !ready)));
  }

  /// Moves [member] to [seat], or to the rail when [seat] is null.
  ///
  /// Only the leader may move a member to a seat or another member to
  /// the rail; a seated member standing up sends the same rail move
  /// for themself, which the server routes through
  /// `Seating::stand_up` (#569), so Stand up works for non-leaders
  /// between hands.
  Future<void> _moveSeat(MemberView member, int? seat) {
    final change = seat == null
        ? SeatChange(memberId: member.memberId)
        : SeatChange(memberId: member.memberId, seatNumber: seat);
    return _submit(ApplyCommandRequest(setSeat: change));
  }

  /// Fills open seat [seat] with a computer player, or empties a
  /// computer seat (#1563). Leader-only and between hands only; the
  /// server re-checks (`spec/ComputerSeats.tla`), and the refreshed
  /// view lists the seat in `SessionView.computer_seats`.
  Future<void> _setComputerSeat(int seat, {required bool add}) {
    final change = ComputerSeatChange(seatNumber: seat);
    return _submit(
      add
          ? ApplyCommandRequest(addComputerSeat: change)
          : ApplyCommandRequest(removeComputerSeat: change),
    );
  }

  Future<void> _showMemberSheet(LobbyViewModel model, MemberView member) async {
    final session = model.session;
    final isViewer = member.memberId == session.viewerMemberId;
    final chipLedgerSource = widget.chipLedgerSource;
    final seatNumber = member.hasSeatNumber() ? member.seatNumber : null;
    final actions = <Widget>[];
    if (model.viewerIsLeader && !isViewer) {
      for (final open in model.openSeats) {
        actions.add(
          TextButton(
            onPressed: () {
              Navigator.of(context).pop();
              unawaited(_moveSeat(member, open));
            },
            child: Text(
              seatNumber == null ? 'Seat in seat $open' : 'Move to seat $open',
            ),
          ),
        );
      }
      if (seatNumber != null) {
        actions.add(
          TextButton(
            onPressed: () {
              Navigator.of(context).pop();
              unawaited(_moveSeat(member, null));
            },
            child: const Text('Move to rail'),
          ),
        );
      }
    }
    if (isViewer && seatNumber != null) {
      actions.add(
        TextButton(
          onPressed: () {
            Navigator.of(context).pop();
            unawaited(_moveSeat(member, null));
          },
          child: const Text('Stand up'),
        ),
      );
    }
    final blockAction = blockMemberAction(
      context: context,
      sessionId: session.sessionId,
      viewerMemberId: session.viewerMemberId,
      member: member,
      onBlockPlayer: widget.onBlockPlayer,
    );
    if (blockAction != null) actions.add(blockAction);
    final rows = <DekkiDetailRow>[
      DekkiDetailRow(
        label: 'Seat',
        value: seatNumber == null ? 'On the rail' : 'Seat $seatNumber',
      ),
      DekkiDetailRow(
        label: 'Stack',
        value: formatChips(member.stack.toInt()),
        onTap: isViewer && chipLedgerSource != null
            ? () => unawaited(
                showChipLedgerSheet(
                  context: context,
                  sessionId: widget.sync.sessionId,
                  memberName: member.displayName,
                  balance: member.stack.toInt(),
                  source: chipLedgerSource,
                  memberNames: {
                    for (final player in session.members)
                      player.memberId: player.displayName,
                  },
                ),
              )
            : null,
      ),
      DekkiDetailRow(
        label: 'Ready',
        value: member.ready ? 'Ready' : 'Not ready',
      ),
    ];
    await showDekkiDetailsSheet(
      context: context,
      playerName: member.displayName,
      initials: _initials(member.displayName),
      statusSummary: model.roleFor(member),
      rows: rows,
      actions: actions,
      openerFocusNode: _memberFocusNode(member.memberId),
    );
  }

  Future<void> _seatMemberPicker(
    LobbyViewModel model, {
    int? seatNumber,
  }) async {
    if (model.rail.isEmpty) return;
    final picked = await showDekkiBottomSheet<String>(
      context: context,
      title: seatNumber == null ? 'Seat a member' : 'Seat in seat $seatNumber',
      subtitle: 'On the rail',
      bodyBuilder: (sheetContext) => Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          for (final member in model.rail)
            ListTile(
              // The initials are decoration beside the name; without
              // this they merge into the row's label as a gibberish
              // prefix ("AN\nAna\nStack 760") for screen readers
              // (#115), as in the Move deal picker.
              leading: ExcludeSemantics(
                child: CircleAvatar(child: Text(_initials(member.displayName))),
              ),
              title: Text(member.displayName),
              subtitle: Text(
                'Stack ${formatChips(member.stack.toInt())}'
                '${member.away ? ' · Away' : ''}',
              ),
              onTap: () => Navigator.of(sheetContext).pop(member.memberId),
            ),
        ],
      ),
    );
    if (picked == null || !mounted) return;
    final member = model.rail.firstWhere(
      (candidate) => candidate.memberId == picked,
    );
    if (seatNumber != null) {
      await _moveSeat(member, seatNumber);
      return;
    }
    final seat = await showDekkiBottomSheet<int>(
      context: context,
      title: 'Seat ${member.displayName}',
      subtitle: 'Open seats',
      bodyBuilder: (sheetContext) => Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          for (final open in model.openSeats)
            ListTile(
              title: Text('Seat $open'),
              subtitle: const Text('Open seat'),
              onTap: () => Navigator.of(sheetContext).pop(open),
            ),
        ],
      ),
    );
    if (seat == null || !mounted) return;
    await _moveSeat(member, seat);
  }

  Future<void> _chooseGame(LobbyViewModel model) async {
    final settings = await showDekkiBottomSheet<LobbyGameSettings>(
      context: context,
      title: 'Choose game',
      subtitle: '${model.title} · game settings',
      // The sheet's Column allocates the remaining height to the form.
      bodyBuilder: (sheetContext) => Flexible(
        child: _ChooseGameSheet(
          currentRules: model.hasGame ? model.session.selectedRules : null,
          currentDefaultStack: model.session.defaultStack.toInt(),
          onUse: (chosen) => Navigator.of(sheetContext).pop(chosen),
        ),
      ),
    );
    if (settings == null || !mounted) return;
    final committed = await _submit(
      ApplyCommandRequest(selectGame: settings.toRules()),
    );
    if (!committed || !mounted) return;
    if (settings.game == LobbyGame.texasHoldEm &&
        settings.startingStack != model.session.defaultStack.toInt()) {
      await _submit(
        ApplyCommandRequest(setDefaultStack: Int64(settings.startingStack)),
      );
    }
  }

  Future<bool> _confirm(String title, String body, String action) async {
    final confirmed = await showDialog<bool>(
      context: context,
      builder: (dialogContext) => AlertDialog(
        // Heading, so a screen reader user can jump to the question
        // before the consequences are read (as in #767).
        title: Semantics(header: true, child: Text(title)),
        content: Text(body),
        actions: [
          TextButton(
            onPressed: () => Navigator.of(dialogContext).pop(false),
            child: const Text('Cancel'),
          ),
          FilledButton(
            onPressed: () => Navigator.of(dialogContext).pop(true),
            child: Text(action),
          ),
        ],
      ),
    );
    return confirmed ?? false;
  }

  Future<void> _reportTableName(LobbyViewModel model) async {
    final onReportTableName = widget.onReportTableName;
    if (onReportTableName == null || model.session.viewerMemberId.isEmpty) {
      return;
    }
    final submitted = await showReportNameDialog(
      context: context,
      sessionId: model.session.sessionId,
      reportedMemberId: '',
      reportedName: model.title,
      onSubmit: onReportTableName,
    );
    if (submitted && mounted) {
      ScaffoldMessenger.of(context).showSnackBar(
        const SnackBar(content: Text('Report sent. Thanks for flagging it.')),
      );
    }
  }

  /// Opens the host chips sheet (#286). The sheet stays reachable
  /// during a hand: adjustments disable then, but Reset chips does not.
  Future<void> _openChipsSheet(LobbyViewModel model) {
    return showHostChipsSheet(
      context: context,
      tableTitle: model.title,
      members: model.session.members,
      defaultStack: model.session.defaultStack.toInt(),
      viewerMemberId: model.session.viewerMemberId,
      leaderMemberId: model.leaderMemberId,
      handInProgress: model.isPlaying,
      chipLimits: TableChipLimits.fromSession(model.session),
      onSubmit: (request) => unawaited(_submit(request)),
    );
  }

  /// Moves the dealer button to a seated member's flow seat (#286).
  ///
  /// The projection carries no current dealer seat, so the picker shows
  /// seats, not who deals now. The picked seat deals the next hand when
  /// the table is between hands; the seat after it deals when a hand is
  /// in progress or just settled. The picker and confirm show the table
  /// seat number (what the member sees), but the wire wants a flow seat
  /// (1-based, in hand order), so the submitted number is the picked
  /// member's rank among seated members in table-seat order — the two
  /// coincide only when seats are contiguous from 1.
  Future<void> _moveDeal(LobbyViewModel model) async {
    final seated = [
      for (final seat in model.seats)
        if (seat.member != null) seat,
    ];
    if (seated.isEmpty) return;
    final picked = await showDekkiBottomSheet<int>(
      context: context,
      title: 'Move deal',
      subtitle: 'The dealer button moves to that seat',
      bodyBuilder: (sheetContext) => Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          for (final seat in seated)
            ListTile(
              // The initials are decoration beside the name; without
              // this they merge into the row's label as a gibberish
              // prefix ("SA\nSam\nSeat 2") for screen readers (#115).
              leading: ExcludeSemantics(
                child: CircleAvatar(
                  child: Text(_initials(seat.member!.displayName)),
                ),
              ),
              title: Text(
                seat.member!.memberId == model.session.viewerMemberId
                    ? '${seat.member!.displayName} (you)'
                    : seat.member!.displayName,
              ),
              subtitle: Text('Seat ${seat.seatNumber}'),
              onTap: () => Navigator.of(sheetContext).pop(seat.seatNumber),
            ),
        ],
      ),
    );
    if (picked == null || !mounted) return;
    final seat = seated.firstWhere((entry) => entry.seatNumber == picked);
    final name = seat.member!.displayName;
    // The wire wants a flow seat, not the table seat the picker shows:
    // the picked member's rank among seated members in table-seat order.
    // Seating is frozen mid-hand, so the rank is exact then, and exact
    // between hands barring a sit/stand race before the next BeginHand.
    final flowSeat = seated.indexOf(seat) + 1;
    final confirmed = await _confirm(
      'Move deal to seat $picked',
      model.isPlaying
          ? 'The dealer button moves to seat $picked ($name). The seat '
                'after it deals when this hand ends.'
          : 'Seat $picked ($name) deals the next hand.',
      'Move deal',
    );
    if (!confirmed || !mounted) return;
    await _submit(
      ApplyCommandRequest(moveDeal: MoveDeal(seatNumber: flowSeat)),
    );
  }

  /// Flips the Euchre variant options (#42): stick-the-dealer vs.
  /// redeal, and defending alone, between hands only. The official
  /// defaults are stick-the-dealer on and defending alone off; the leader
  /// (or owner) flips them here for the next hand. The hand in progress
  /// keeps the config it was dealt under, so the item is only offered
  /// between hands.
  Future<void> _euchreSettings(LobbyViewModel model) async {
    final chosen = await showDekkiBottomSheet<({bool stick, bool defendAlone})>(
      context: context,
      title: 'Euchre settings',
      subtitle: 'Applies to the next hand',
      bodyBuilder: (sheetContext) => _EuchreSettingsSheet(
        stickTheDealer: model.euchreStickTheDealer,
        allowDefendAlone: model.euchreAllowDefendAlone,
        onSave: (stick, defendAlone) =>
            Navigator.of(sheetContext)
                .pop((stick: stick, defendAlone: defendAlone)),
      ),
    );
    if (chosen == null || !mounted) return;
    await _submit(
      ApplyCommandRequest(
        setEuchreConfig: SetEuchreConfig(
          stickTheDealer: chosen.stick,
          allowDefendAlone: chosen.defendAlone,
        ),
      ),
    );
  }

  /// Flips the Big Two variant options (#550): 3♦ opening every hand and
  /// stopping when the first player goes out, between hands only.
  Future<void> _bigTwoSettings(LobbyViewModel model) async {
    final chosen =
        await showDekkiBottomSheet<({bool threeDiamonds, bool stopFirst})>(
          context: context,
          title: 'Big Two settings',
          subtitle: 'Applies to the next hand',
          bodyBuilder: (sheetContext) => _BigTwoSettingsSheet(
            threeDiamondsEveryHand: model.bigTwoThreeDiamondsEveryHand,
            stopOnFirstOut: model.bigTwoStopOnFirstOut,
            onSave: (threeDiamonds, stopFirst) =>
                Navigator.of(sheetContext)
                    .pop((threeDiamonds: threeDiamonds, stopFirst: stopFirst)),
          ),
        );
    if (chosen == null || !mounted) return;
    await _submit(
      ApplyCommandRequest(
        setBigTwoConfig: SetBigTwoConfig(
          threeDiamondsEveryHand: chosen.threeDiamonds,
          stopOnFirstOut: chosen.stopFirst,
        ),
      ),
    );
  }

  /// Sets the host turn-timer table setting (#581): off by default, or
  /// 15, 30, 60 or 120 seconds per turn, between hands only. Takes
  /// effect at the next deal; the hand in progress keeps the timer it
  /// was dealt under.
  Future<void> _turnTimer(LobbyViewModel model) async {
    final chosen = await showDekkiBottomSheet<({int? seconds})>(
      context: context,
      title: 'Turn timer',
      subtitle: 'Applies to the next hand',
      bodyBuilder: (sheetContext) => _TurnTimerSheet(
        seconds: model.turnTimerSeconds,
        onSave: (seconds) => Navigator.of(sheetContext).pop((seconds: seconds)),
      ),
    );
    if (chosen == null || !mounted) return;
    await _submit(
      ApplyCommandRequest(
        setTurnTimer: chosen.seconds == null
            ? SetTurnTimer()
            : SetTurnTimer(seconds: chosen.seconds!),
      ),
    );
  }

  /// Ends the current hand (#286, `end_hand`): a finished hand settles
  /// and credits the winner one run point; an unfinished hand is voided
  /// with no winner. The UI cannot tell which, so the confirm says both.
  Future<void> _endHand(LobbyViewModel model) async {
    final confirmed = await _confirm(
      'End hand',
      'Ends the current hand now. A finished hand settles and credits '
          'the winner one run point; an unfinished hand is voided with '
          'no winner.',
      'End hand',
    );
    if (!confirmed || !mounted) return;
    await _submit(ApplyCommandRequest(endHand: wire.Empty()));
  }

  Future<void> _rotateInvite(LobbyViewModel model) async {
    final confirmed = await _confirm(
      'Rotate invite',
      'The old code stops working at once. Share the new link after '
          'rotating.',
      'Rotate invite',
    );
    if (!confirmed || !mounted) return;
    final committed = await _submit(
      ApplyCommandRequest(rotateInvite: wire.Empty()),
    );
    if (!committed || !mounted) return;
    setState(() => _inviteRotated = true);
    ScaffoldMessenger.of(context).showSnackBar(
      const SnackBar(
        content: Text('Invite rotated. The old code stopped working.'),
      ),
    );
  }

  Future<void> _archiveTable(LobbyViewModel model) async {
    final confirmed = await _confirm(
      'Archive table',
      'Members lose access to live views. Hand and chip history stays '
          'with the table.',
      'Archive table',
    );
    if (!confirmed || !mounted) return;
    final committed = await _submit(ApplyCommandRequest(archive: wire.Empty()));
    if (!committed || !mounted) return;
    if (widget.onTableArchived != null) {
      widget.onTableArchived!();
    } else {
      await Navigator.of(context).maybePop();
    }
  }

  Future<void> _leaveTable(LobbyViewModel model) async {
    final confirmed = await _confirm(
      'Leave table',
      'Your seat opens at once. Your stack is frozen and your hand and '
          'chip history stays with the table.',
      'Leave table',
    );
    if (!confirmed || !mounted) return;
    final committed = await _submit(
      ApplyCommandRequest(leaveSession: wire.Empty()),
    );
    if (!committed || !mounted) return;
    if (widget.onLeftTable != null) {
      widget.onLeftTable!();
    } else {
      await Navigator.of(context).maybePop();
    }
  }

  Future<void> _restoreTable() async {
    await _submit(ApplyCommandRequest(restore: wire.Empty()));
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
        appBar: AppBar(title: const Text('Lobby')),
        body: SafeArea(child: Center(child: banner)),
      );
    }
    final model = _model(state);
    return Scaffold(
      appBar: AppBar(
        title: Text(model.title),
        actions: [
          PopupMenuButton<String>(
            tooltip: 'Table menu',
            icon: const Icon(Icons.more_vert),
            onSelected: (choice) {
              switch (choice) {
                case 'chips':
                  unawaited(_openChipsSheet(model));
                case 'moveDeal':
                  unawaited(_moveDeal(model));
                case 'euchreSettings':
                  unawaited(_euchreSettings(model));
                case 'bigTwoSettings':
                  unawaited(_bigTwoSettings(model));
                case 'turnTimer':
                  unawaited(_turnTimer(model));
                case 'endHand':
                  unawaited(_endHand(model));
                case 'rotate':
                  unawaited(_rotateInvite(model));
                case 'archive':
                  unawaited(_archiveTable(model));
                case 'reportName':
                  unawaited(_reportTableName(model));
                case 'leave':
                  unawaited(_leaveTable(model));
              }
            },
            itemBuilder: (context) => [
              if (model.viewerIsLeader && !model.isArchived)
                const PopupMenuItem(value: 'chips', child: Text('Chips')),
              if (model.viewerIsLeader &&
                  !model.isArchived &&
                  model.seatedCount > 0)
                const PopupMenuItem(
                  value: 'moveDeal',
                  child: Text('Move deal'),
                ),
              if ((model.viewerIsLeader || model.viewerIsOwner) &&
                  model.isEuchre &&
                  model.isBetweenHands)
                const PopupMenuItem(
                  value: 'euchreSettings',
                  child: Text('Euchre settings'),
                ),
              if ((model.viewerIsLeader || model.viewerIsOwner) &&
                  model.isBigTwo &&
                  model.isBetweenHands)
                const PopupMenuItem(
                  value: 'bigTwoSettings',
                  child: Text('Big Two settings'),
                ),
              if ((model.viewerIsLeader || model.viewerIsOwner) &&
                  model.isBetweenHands)
                const PopupMenuItem(
                  value: 'turnTimer',
                  child: Text('Turn timer'),
                ),
              if (model.viewerIsLeader && !model.isArchived && model.isPlaying)
                const PopupMenuItem(value: 'endHand', child: Text('End hand')),
              if (model.viewerIsOwner)
                const PopupMenuItem(
                  value: 'rotate',
                  child: Text('Rotate invite'),
                ),
              if (model.viewerIsOwner)
                const PopupMenuItem(
                  value: 'archive',
                  child: Text('Archive table'),
                ),
              if (widget.onReportTableName != null &&
                  session.viewerMemberId.isNotEmpty)
                const PopupMenuItem(
                  value: 'reportName',
                  child: Text('Report name'),
                ),
              const PopupMenuItem(value: 'leave', child: Text('Leave table')),
            ],
          ),
        ],
      ),
      body: SafeArea(
        top: false,
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            ?banner,
            if (_sending) const DekkiStatusBanner.sending(),
            if (_retryAvailable)
              _RetryBanner(onRetry: () => unawaited(_retryPending())),
            if (widget.postHandPrompt != null && model.isBetweenHands)
              Padding(
                padding: const EdgeInsets.fromLTRB(16, 12, 16, 0),
                child: widget.postHandPrompt,
              ),
            Expanded(
              child: model.isArchived
                  ? _archivedBody(model)
                  : model.isPlaying
                  ? _railBody(model)
                  : _lobbyBody(model),
            ),
            if (!model.isArchived && model.isBetweenHands) _primaryBar(model),
            if (!model.isArchived && model.isPlaying) _railBar(model),
          ],
        ),
      ),
    );
  }

  Widget _archivedBody(LobbyViewModel model) {
    return SingleChildScrollView(
      padding: const EdgeInsets.all(24),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Text(
            'This table is archived.',
            style: Theme.of(context).textTheme.titleMedium,
          ),
          const SizedBox(height: 8),
          const Text(
            'Members lose access to live views. Hand and chip history '
            'stays with the table.',
          ),
          if (model.viewerIsOwner) ...[
            const SizedBox(height: 16),
            FilledButton(
              onPressed: _sending ? null : () => unawaited(_restoreTable()),
              child: const Text('Restore table'),
            ),
          ],
        ],
      ),
    );
  }

  Widget _lobbyBody(LobbyViewModel model) {
    // A scroll view over a column, not a ListView: every row is built
    // eagerly, so the seat list is complete for screen readers and
    // tests even before it is scrolled into view.
    return SingleChildScrollView(
      padding: const EdgeInsets.all(16),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          _gameCard(model),
          const SizedBox(height: 8),
          if (model.shareInviteVisible && widget.onShareInvite != null)
            _shareInvite(model),
          const SizedBox(height: 8),
          _sectionHeader(
            'Seats',
            '${model.seatedCount} of ${model.seatCount} seated'
                ' · ${model.readyCount} ready',
            // The counts change under the waiting leader as members
            // seat and ready up, without focus moving (#115).
            liveSummary: true,
          ),
          if (!model.hasGame)
            const ListTile(
              title: Text('Choose a game to see seats.'),
              subtitle: Text('Seats depend on the game.'),
            )
          else
            for (final seat in model.seats) _seatRow(model, seat),
          _sectionHeader('On the rail', _railSummary(model)),
          if (model.rail.isEmpty)
            const ListTile(title: Text('Nobody is waiting on the rail.'))
          else
            for (final member in model.rail) _railRow(model, member),
          if (model.viewerIsLeader &&
              model.rail.isNotEmpty &&
              model.openSeats.isNotEmpty) ...[
            const SizedBox(height: 16),
            Row(
              children: [
                Expanded(
                  child: FilledButton.tonal(
                    onPressed: _sending
                        ? null
                        : () => unawaited(_seatMemberPicker(model)),
                    child: const Text('Seat a member'),
                  ),
                ),
                if (model.viewerIsSeated) ...[
                  const SizedBox(width: 8),
                  Expanded(
                    child: OutlinedButton(
                      onPressed: _sending
                          ? null
                          : () =>
                                unawaited(_moveSeat(model.viewerMember!, null)),
                      child: const Text('Stand up'),
                    ),
                  ),
                ],
              ],
            ),
          ] else if (model.viewerIsSeated) ...[
            const SizedBox(height: 16),
            Align(
              alignment: Alignment.centerLeft,
              child: OutlinedButton(
                onPressed: _sending
                    ? null
                    : () => unawaited(_moveSeat(model.viewerMember!, null)),
                child: const Text('Stand up'),
              ),
            ),
          ],
        ],
      ),
    );
  }

  Widget _shareInvite(LobbyViewModel model) {
    final code = _inviteRotated ? null : widget.inviteCode;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        FilledButton.tonalIcon(
          onPressed: _sending ? null : widget.onShareInvite,
          icon: const Icon(Icons.share),
          label: const Text('Share invite'),
        ),
        if (code != null) ...[
          const SizedBox(height: 8),
          OutlinedButton(
            onPressed: _sending ? null : () => copyInviteCode(context, code),
            child: const Text('Copy code'),
          ),
        ],
        if (_inviteRotated)
          Padding(
            padding: const EdgeInsets.only(top: 8),
            child: Text(
              'Invite rotated — the old code stopped working.',
              style: Theme.of(context).textTheme.bodySmall,
            ),
          ),
      ],
    );
  }

  Widget _gameCard(LobbyViewModel model) {
    final summary = model.settingsSummary;
    return Card(
      child: ListTile(
        key: const ValueKey('lobby-game'),
        title: Text(model.gameLabelText),
        subtitle: summary == null ? null : Text(summary),
        trailing: model.viewerIsLeader
            ? TextButton(
                onPressed: _sending
                    ? null
                    : () => unawaited(_chooseGame(model)),
                child: const Text('Choose game'),
              )
            : const Chip(label: Text('Host picks')),
      ),
    );
  }

  Widget _sectionHeader(
    String title,
    String trailing, {
    bool liveSummary = false,
  }) {
    final summary = Text(
      trailing,
      style: Theme.of(context).textTheme.bodySmall,
    );
    return Padding(
      padding: const EdgeInsets.fromLTRB(4, 16, 4, 4),
      child: Row(
        children: [
          Expanded(
            // A heading, so heading navigation can jump between the
            // lobby sections instead of swiping every row (#115).
            child: Semantics(
              header: true,
              child: Text(
                title,
                style: Theme.of(context).textTheme.titleMedium,
              ),
            ),
          ),
          if (liveSummary)
            Semantics(liveRegion: true, child: summary)
          else
            summary,
        ],
      ),
    );
  }

  String _railSummary(LobbyViewModel model) {
    if (model.rail.isEmpty) return 'Empty';
    final names = model.rail.map((member) => member.displayName).join(', ');
    return names;
  }

  Widget _seatRow(
    LobbyViewModel model,
    LobbySeat seat, {
    int? handSize,
    bool interactive = true,
  }) {
    final member = seat.member;
    if (member == null && seat.isComputer) {
      // Computer seats hold no member (#1563): mark the seat as a
      // computer player instead of offering it as open. The leader
      // can empty it between hands.
      return ListTile(
        key: ValueKey('lobby-seat-${seat.seatNumber}'),
        leading: const ExcludeSemantics(child: CircleAvatar(child: Text('AI'))),
        title: Text('Seat ${seat.seatNumber} · Computer'),
        subtitle: const Text('Computer player'),
        trailing: interactive && model.canManageComputerSeats
            ? TextButton(
                key: ValueKey('lobby-remove-computer-${seat.seatNumber}'),
                onPressed: _sending
                    ? null
                    : () => unawaited(
                        _setComputerSeat(seat.seatNumber, add: false),
                      ),
                child: const Text('Remove'),
              )
            : null,
      );
    }
    if (member == null) {
      return ListTile(
        key: ValueKey('lobby-seat-${seat.seatNumber}'),
        // The placeholder dot is decoration; without this it merges
        // into the row's label as a prefix ("·\nSeat 4 open") for
        // screen readers (#115).
        leading: const ExcludeSemantics(child: CircleAvatar(child: Text('·'))),
        title: Text('Seat ${seat.seatNumber} open'),
        subtitle: const Text('Open seat'),
        // The leader can fill the seat with a computer player
        // (#1563) or tap the row to seat a rail member instead.
        trailing: interactive && model.canManageComputerSeats
            ? TextButton(
                key: ValueKey('lobby-add-computer-${seat.seatNumber}'),
                onPressed: _sending
                    ? null
                    : () => unawaited(
                        _setComputerSeat(seat.seatNumber, add: true),
                      ),
                child: const Text('Add computer'),
              )
            : null,
        onTap: interactive && model.viewerIsLeader
            ? () => unawaited(
                _seatMemberPicker(model, seatNumber: seat.seatNumber),
              )
            : null,
      );
    }
    return _memberRow(
      model,
      member,
      seatNumber: seat.seatNumber,
      handSize: handSize,
      interactive: interactive,
    );
  }

  Widget _railRow(
    LobbyViewModel model,
    MemberView member, {
    bool interactive = true,
  }) {
    return _memberRow(
      model,
      member,
      seatNumber: null,
      interactive: interactive,
    );
  }

  Widget _memberRow(
    LobbyViewModel model,
    MemberView member, {
    required int? seatNumber,
    int? handSize,
    bool interactive = true,
  }) {
    final isLeader = member.memberId == model.leaderMemberId;
    final isViewer = member.memberId == model.session.viewerMemberId;
    final key = seatNumber == null
        ? ValueKey('lobby-rail-${member.memberId}')
        : ValueKey('lobby-seat-$seatNumber');
    final name = StringBuffer(member.displayName);
    if (isViewer) name.write(' (you)');
    final meta = StringBuffer(
      model.metaLabelFor(member, seatNumber: seatNumber),
    );
    if (handSize != null) {
      meta.write(' · $handSize ${handSize == 1 ? 'card' : 'cards'}');
    }
    return ListTile(
      key: key,
      focusNode: interactive ? _memberFocusNode(member.memberId) : null,
      // The initials are decoration beside the name; without this
      // they merge into the row's label as a gibberish prefix
      // ("PR\nPriya\nOwner · seat 1 · Ready") for screen readers
      // (#115), as in the Move deal picker.
      leading: ExcludeSemantics(
        child: CircleAvatar(child: Text(_initials(member.displayName))),
      ),
      title: Row(
        children: [
          Flexible(child: Text(name.toString())),
          if (isLeader) ...[
            const SizedBox(width: 4),
            const Icon(Icons.star, size: 14, semanticLabel: 'Leader'),
          ],
        ],
      ),
      subtitle: Text(meta.toString()),
      trailing: Chip(label: Text(formatChips(member.stack.toInt()))),
      onTap: interactive
          ? () => unawaited(_showMemberSheet(model, member))
          : null,
    );
  }

  /// The primary action bar between hands: Start hand for the leader,
  /// Ready for everyone else, with the reason or who starts beside it.
  Widget _primaryBar(LobbyViewModel model) {
    final gate = model.startGate;
    final help = model.viewerIsLeader
        ? DekkiHelpSpec(
            shortText: gate.enabled
                ? 'You start the next hand'
                : gate.reason ?? 'Start hand',
            sheetTitle: gate.enabled
                ? 'Who starts the hand'
                : 'Why the hand is waiting',
            sheetBody: gate.enabled
                ? 'Only the current leader starts a hand.'
                : gate.help ?? '',
          )
        : DekkiHelpSpec(
            shortText: model.startsText,
            sheetTitle: 'Who starts the hand',
            sheetBody:
                'Only the current leader starts a hand. Marking Ready '
                'tells the leader you are set.'
                '${model.leaderIsAway ? ' ${model.leaderName} is away, so the next hand waits until they are active again.' : ''}'
                '${model.seatsFilled && model.rail.isNotEmpty ? ' The table is full, so ${_railSummary(model)} stay on the rail.' : ''}',
          );
    if (model.viewerIsLeader) {
      return Padding(
        padding: const EdgeInsets.fromLTRB(16, 8, 16, 16),
        child: DekkiActionBar(
          actions: [
            DekkiActionSpec(
              label: 'Start hand',
              onPressed: gate.enabled && !_sending
                  ? () => unawaited(_startHand())
                  : null,
            ),
          ],
          help: help,
        ),
      );
    }
    final ready = model.viewerMember?.ready ?? false;
    return Padding(
      padding: const EdgeInsets.fromLTRB(16, 8, 16, 16),
      child: DekkiActionBar(
        actions: [
          DekkiActionSpec(
            label: 'Ready',
            variant: ready
                ? DekkiActionVariant.tonal
                : DekkiActionVariant.filled,
            // The variant is the only visible state change, so the
            // toggled flag is what tells a screen reader whether the
            // viewer is already ready (#115).
            toggled: ready,
            onPressed: _sending ? null : () => unawaited(_toggleReady(model)),
          ),
        ],
        help: help,
      ),
    );
  }

  /// The rail view during a hand: public plays only, seats pinned.
  ///
  /// Rows are inert here: seats stay fixed during the hand, so no
  /// seat-picker tap and no member-sheet move actions. The server
  /// refuses such moves mid-hand (`require_run_idle`); the UI now
  /// agrees instead of offering them.
  Widget _railBody(LobbyViewModel model) {
    final railHand = model.railHand;
    final acting = railHand?.actingMemberId;
    final actingName = acting == null || acting.isEmpty
        ? null
        : model.session.members
              .where((member) => member.memberId == acting)
              .map((member) => member.displayName)
              .firstOrNull;
    return SingleChildScrollView(
      padding: const EdgeInsets.all(16),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          const DekkiStatusBanner(
            message: 'Watching · seats stay fixed during the hand',
          ),
          const SizedBox(height: 16),
          Text(
            model.viewerIsOnRail ? 'You’re on the rail' : 'Hand in progress',
            style: Theme.of(context).textTheme.titleMedium,
          ),
          const SizedBox(height: 4),
          Text(
            '${model.seatedCount} of ${model.seatCount} seated'
            '${model.viewerIsSeated ? ' · you are in seat ${model.viewerSeatNumber}' : ''}',
          ),
          if (railHand != null) ...[
            const SizedBox(height: 16),
            Card(
              child: Padding(
                padding: const EdgeInsets.all(16),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: [
                    // The rail card as a screen reader meets it
                    // (#115), mirroring the game centres (#657-#660):
                    // the pot is the card's heading and a live
                    // region, the public cards are one live stop
                    // naming the cards in words instead of a stop
                    // per card, and the actor line is live, so a
                    // spectator is told as the hand moves instead of
                    // meeting plain text that merged into the
                    // seated count above. Only the public board is
                    // named; no private cards reach this card. The
                    // visible text never changes.
                    Semantics(
                      container: true,
                      header: true,
                      liveRegion: true,
                      child: Text(
                        'Pot ${formatChips(railHand.pot)}',
                        style: Theme.of(context).textTheme.titleMedium,
                      ),
                    ),
                    const SizedBox(height: 12),
                    if (railHand.board.isNotEmpty)
                      Semantics(
                        container: true,
                        liveRegion: true,
                        label:
                            'Public cards: '
                            '${railHand.board.map((card) => card.accessibleName).join(', ')}',
                        excludeSemantics: true,
                        child: Wrap(
                          spacing: 8,
                          runSpacing: 8,
                          children: [
                            for (final card in railHand.board)
                              DekkiPlayingCard(card: card),
                          ],
                        ),
                      )
                    else
                      Semantics(
                        container: true,
                        liveRegion: true,
                        child: const Text('No public cards yet.'),
                      ),
                    const SizedBox(height: 12),
                    Semantics(
                      container: true,
                      liveRegion: true,
                      child: Text(
                        actingName == null
                            ? 'Waiting for the next play'
                            : '$actingName to act',
                      ),
                    ),
                  ],
                ),
              ),
            ),
          ],
          const SizedBox(height: 8),
          _sectionHeader('Seats', 'Pinned during the hand'),
          for (final seat in model.seats)
            _seatRow(
              model,
              seat,
              handSize: seat.member == null
                  ? null
                  : railHand?.handSizes[seat.member!.memberId],
              interactive: false,
            ),
          _sectionHeader('On the rail', _railSummary(model)),
          if (model.rail.isEmpty)
            const ListTile(title: Text('Nobody is waiting on the rail.'))
          else
            for (final member in model.rail)
              _railRow(model, member, interactive: false),
        ],
      ),
    );
  }

  Widget _railBar(LobbyViewModel model) {
    return Padding(
      padding: const EdgeInsets.fromLTRB(16, 8, 16, 16),
      child: Row(
        children: [
          Expanded(
            child: Text(
              model.viewerIsOnRail
                  ? 'Watching from the rail'
                  : 'Hand in progress',
              style: Theme.of(context).textTheme.titleMedium,
            ),
          ),
          TextButton(
            onPressed: () => unawaited(
              showDekkiBottomSheet<void>(
                context: context,
                title: 'How seating works',
                bodyBuilder: (_) => const Text(
                  'Between hands, open seats fill from the rail. The '
                  'current leader can also move a member into an open '
                  'seat. A member with no activity for a minute is '
                  'marked Away until they are active again.',
                ),
              ),
            ),
            child: const Text('How seating works'),
          ),
        ],
      ),
    );
  }
}

String _initials(String displayName) {
  final trimmed = displayName.trim();
  if (trimmed.isEmpty) return '?';
  return trimmed.characters.take(2).join().toUpperCase();
}

/// Retry banner for a command whose response was lost. The payload is
/// kept by the command sync, so retry resends the same bytes.
class _RetryBanner extends StatelessWidget {
  const _RetryBanner({required this.onRetry});

  final VoidCallback onRetry;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    return Container(
      width: double.infinity,
      color: scheme.errorContainer,
      padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 8),
      child: Row(
        children: [
          Expanded(
            child: Semantics(
              container: true,
              liveRegion: true,
              child: Text(
                'Couldn’t reach the table — your change may not have applied.',
                style: TextStyle(color: scheme.onErrorContainer),
              ),
            ),
          ),
          TextButton(onPressed: onRetry, child: const Text('Retry')),
        ],
      ),
    );
  }
}

/// Euchre settings sheet (#42): the stick-the-dealer and defending-alone
/// flips. The sheet returns both chosen values.
class _EuchreSettingsSheet extends StatefulWidget {
  const _EuchreSettingsSheet({
    required this.stickTheDealer,
    required this.allowDefendAlone,
    required this.onSave,
  });

  final bool stickTheDealer;
  final bool allowDefendAlone;
  final void Function(bool stickTheDealer, bool allowDefendAlone) onSave;

  @override
  State<_EuchreSettingsSheet> createState() => _EuchreSettingsSheetState();
}

class _EuchreSettingsSheetState extends State<_EuchreSettingsSheet> {
  late bool _stickTheDealer;
  late bool _allowDefendAlone;

  @override
  void initState() {
    super.initState();
    _stickTheDealer = widget.stickTheDealer;
    _allowDefendAlone = widget.allowDefendAlone;
  }

  @override
  Widget build(BuildContext context) {
    return SingleChildScrollView(
      child: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          SwitchListTile(
            title: const Text('Stick the dealer'),
            subtitle: const Text(
              'On: when everyone passes in the second round, the dealer '
              'must name trump. Off: the hand is redealt.',
            ),
            value: _stickTheDealer,
            onChanged: (next) => setState(() => _stickTheDealer = next),
          ),
          SwitchListTile(
            title: const Text('Defend alone'),
            subtitle: const Text(
              'Off: only the player who names trump can go alone. On: when '
              'they do, a defender can defend alone, and euchring them '
              'scores 4.',
            ),
            value: _allowDefendAlone,
            onChanged: (next) => setState(() => _allowDefendAlone = next),
          ),
          const SizedBox(height: 8),
          FilledButton(
            onPressed: () => widget.onSave(_stickTheDealer, _allowDefendAlone),
            child: const Text('Save Euchre settings'),
          ),
        ],
      ),
    );
  }
}

/// Big Two settings sheet (#550): toggles for 3♦ opening every hand and
/// stopping the hand as soon as the first player goes out.
class _BigTwoSettingsSheet extends StatefulWidget {
  const _BigTwoSettingsSheet({
    required this.threeDiamondsEveryHand,
    required this.stopOnFirstOut,
    required this.onSave,
  });

  final bool threeDiamondsEveryHand;
  final bool stopOnFirstOut;
  final void Function(bool threeDiamondsEveryHand, bool stopOnFirstOut) onSave;

  @override
  State<_BigTwoSettingsSheet> createState() => _BigTwoSettingsSheetState();
}

class _BigTwoSettingsSheetState extends State<_BigTwoSettingsSheet> {
  late bool _threeDiamondsEveryHand;
  late bool _stopOnFirstOut;

  @override
  void initState() {
    super.initState();
    _threeDiamondsEveryHand = widget.threeDiamondsEveryHand;
    _stopOnFirstOut = widget.stopOnFirstOut;
  }

  @override
  Widget build(BuildContext context) {
    return SingleChildScrollView(
      child: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          SwitchListTile(
            title: const Text('3♦ opens every hand'),
            subtitle: const Text(
              'Off: the previous hand’s winner leads hands 2 and later with '
              'any legal combination. On: 3♦ opens every hand.',
            ),
            value: _threeDiamondsEveryHand,
            onChanged: (next) => setState(() => _threeDiamondsEveryHand = next),
          ),
          SwitchListTile(
            title: const Text('Stop on first player out'),
            subtitle: const Text(
              'Off: play to a full finishing order. On: the hand ends when '
              'the first player goes out and the others rank by cards left.',
            ),
            value: _stopOnFirstOut,
            onChanged: (next) => setState(() => _stopOnFirstOut = next),
          ),
          const SizedBox(height: 8),
          FilledButton(
            onPressed: () =>
                widget.onSave(_threeDiamondsEveryHand, _stopOnFirstOut),
            child: const Text('Save Big Two settings'),
          ),
        ],
      ),
    );
  }
}

/// Host turn-timer sheet (#581): off by default, or one of the fixed
/// per-turn durations (`15`, `30`, `60`, `120` seconds).
class _TurnTimerSheet extends StatefulWidget {
  const _TurnTimerSheet({required this.seconds, required this.onSave});

  final int? seconds;
  final ValueChanged<int?> onSave;

  @override
  State<_TurnTimerSheet> createState() => _TurnTimerSheetState();
}

class _TurnTimerSheetState extends State<_TurnTimerSheet> {
  int? _seconds;

  @override
  void initState() {
    super.initState();
    _seconds = widget.seconds;
  }

  @override
  Widget build(BuildContext context) {
    return SingleChildScrollView(
      child: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          RadioGroup<int?>(
            groupValue: _seconds,
            onChanged: (next) => setState(() => _seconds = next),
            child: Column(
              mainAxisSize: MainAxisSize.min,
              children: [
                const RadioListTile<int?>(
                  value: null,
                  title: Text('Off'),
                  subtitle: Text('No per-turn time limit (default).'),
                ),
                for (final duration in LobbyViewModel.turnTimerDurationOptions)
                  RadioListTile<int?>(
                    value: duration,
                    title: Text('$duration seconds'),
                  ),
              ],
            ),
          ),
          const SizedBox(height: 8),
          FilledButton(
            onPressed: _seconds == widget.seconds
                ? null
                : () => widget.onSave(_seconds),
            child: const Text('Save turn timer'),
          ),
        ],
      ),
    );
  }
}

/// Choose game sheet: one game at a time with its settings inline.
class _ChooseGameSheet extends StatefulWidget {
  const _ChooseGameSheet({
    required this.currentRules,
    required this.currentDefaultStack,
    required this.onUse,
  });

  final GameRules? currentRules;
  final int currentDefaultStack;
  final ValueChanged<LobbyGameSettings> onUse;

  @override
  State<_ChooseGameSheet> createState() => _ChooseGameSheetState();
}

class _ChooseGameSheetState extends State<_ChooseGameSheet> {
  late LobbyGame _game;
  late TextEditingController _smallBlind;
  late TextEditingController _bigBlind;
  late TextEditingController _stack;
  late TextEditingController _target;
  var _seats = 10;

  /// Euchre stick-the-dealer and defending alone, prefilled from the
  /// current rules (#42). The sheet shows no toggles for them — the flips
  /// live in the admin UI — but the values are carried so re-selecting
  /// Euchre does not reset them.
  var _stickTheDealer = true;
  var _allowDefendAlone = false;

  /// Big Two variant flags, prefilled from the current rules (#550).
  /// Carried through Choose game so re-selecting Big Two does not reset
  /// a leader's flip.
  var _threeDiamondsEveryHand = false;
  var _stopOnFirstOut = false;

  @override
  void initState() {
    super.initState();
    _game =
        LobbyGame.fromProto(
          widget.currentRules?.game ?? wire.Game.GAME_UNSPECIFIED,
        ) ??
        LobbyGame.texasHoldEm;
    _smallBlind = TextEditingController();
    _bigBlind = TextEditingController();
    _stack = TextEditingController();
    _target = TextEditingController();
    _resetControllers();
  }

  void _resetControllers() {
    final defaults = LobbyGameSettings.defaultsFor(
      _game,
      widget.currentRules,
      currentDefaultStack: widget.currentDefaultStack,
    );
    _smallBlind.text = '${defaults.smallBlind}';
    _bigBlind.text = '${defaults.bigBlind}';
    _stack.text = '${defaults.startingStack}';
    _target.text = '${defaults.targetScore}';
    _seats = defaults.seats;
    _stickTheDealer = defaults.stickTheDealer;
    _allowDefendAlone = defaults.allowDefendAlone;
    _threeDiamondsEveryHand = defaults.threeDiamondsEveryHand;
    _stopOnFirstOut = defaults.stopOnFirstOut;
  }

  @override
  void dispose() {
    _smallBlind.dispose();
    _bigBlind.dispose();
    _stack.dispose();
    _target.dispose();
    super.dispose();
  }

  int _number(TextEditingController controller) =>
      int.tryParse(controller.text.trim()) ?? 0;

  LobbyGameSettings _settings() {
    return switch (_game) {
      LobbyGame.texasHoldEm => LobbyGameSettings.holdEm(
        seats: _seats,
        smallBlind: _number(_smallBlind),
        bigBlind: _number(_bigBlind),
        startingStack: _number(_stack),
      ),
      LobbyGame.hearts => LobbyGameSettings.hearts(
        targetScore: _number(_target),
      ),
      LobbyGame.bigTwo => LobbyGameSettings.bigTwo(
        threeDiamondsEveryHand: _threeDiamondsEveryHand,
        stopOnFirstOut: _stopOnFirstOut,
      ),
      LobbyGame.euchre => LobbyGameSettings.euchre(
        targetScore: _number(_target),
        stickTheDealer: _stickTheDealer,
        allowDefendAlone: _allowDefendAlone,
      ),
    };
  }

  @override
  Widget build(BuildContext context) {
    final settings = _settings();
    final error = settings.validate();
    return SingleChildScrollView(
      child: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          RadioGroup<LobbyGame>(
            groupValue: _game,
            onChanged: (next) {
              if (next == null) return;
              setState(() {
                _game = next;
                _resetControllers();
              });
            },
            child: Column(
              mainAxisSize: MainAxisSize.min,
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                for (final game in LobbyGame.values)
                  RadioListTile<LobbyGame>(
                    value: game,
                    title: Text(game.label),
                    subtitle: Text(game.requirement),
                  ),
              ],
            ),
          ),
          const SizedBox(height: 8),
          if (_game == LobbyGame.texasHoldEm) ...[
            Text('Seats', style: Theme.of(context).textTheme.titleSmall),
            const SizedBox(height: 8),
            SegmentedButton<int>(
              segments: const [
                ButtonSegment(value: 6, label: Text('6 seats')),
                ButtonSegment(value: 9, label: Text('9 seats')),
                ButtonSegment(value: 10, label: Text('10 seats')),
              ],
              selected: {_seats},
              onSelectionChanged: (next) {
                if (next.isNotEmpty) setState(() => _seats = next.first);
              },
            ),
            const SizedBox(height: 16),
            Text('Blinds', style: Theme.of(context).textTheme.titleSmall),
            const SizedBox(height: 8),
            Row(
              children: [
                Expanded(
                  child: TextField(
                    controller: _smallBlind,
                    decoration: const InputDecoration(labelText: 'Small blind'),
                    keyboardType: TextInputType.number,
                    inputFormatters: [FilteringTextInputFormatter.digitsOnly],
                    onChanged: (_) => setState(() {}),
                  ),
                ),
                const SizedBox(width: 8),
                Expanded(
                  child: TextField(
                    controller: _bigBlind,
                    decoration: const InputDecoration(labelText: 'Big blind'),
                    keyboardType: TextInputType.number,
                    inputFormatters: [FilteringTextInputFormatter.digitsOnly],
                    onChanged: (_) => setState(() {}),
                  ),
                ),
              ],
            ),
            const SizedBox(height: 16),
            TextField(
              controller: _stack,
              decoration: const InputDecoration(
                labelText: 'Starting stack for new players',
              ),
              keyboardType: TextInputType.number,
              inputFormatters: [FilteringTextInputFormatter.digitsOnly],
              onChanged: (_) => setState(() {}),
            ),
          ],
          if (_game == LobbyGame.hearts) ...[
            TextField(
              controller: _target,
              decoration: const InputDecoration(
                labelText: 'Target score',
                helperText: 'The match ends when a player reaches this score.',
              ),
              keyboardType: TextInputType.number,
              inputFormatters: [FilteringTextInputFormatter.digitsOnly],
              onChanged: (_) => setState(() {}),
            ),
          ],
          if (_game == LobbyGame.bigTwo) ...[
            const Text(
              'Pinned variant · always 4 seats. The 3 of diamonds opens '
              'the first hand.',
            ),
          ],
          if (_game == LobbyGame.euchre) ...[
            TextField(
              controller: _target,
              decoration: const InputDecoration(
                labelText: 'Target score',
                helperText: 'The match ends when a team reaches this score.',
              ),
              keyboardType: TextInputType.number,
              inputFormatters: [FilteringTextInputFormatter.digitsOnly],
              onChanged: (_) => setState(() {}),
            ),
            const SizedBox(height: 8),
            const Text(
              'Opposite seats play together: seats 1 & 3 vs seats 2 & 4. '
              'If trump passes out twice, the hand is redealt.',
            ),
          ],
          if (error != null) ...[
            const SizedBox(height: 12),
            // The error appears (and Use disables) without focus
            // moving, so a screen reader must announce it (#115).
            Semantics(
              container: true,
              liveRegion: true,
              child: Text(
                error,
                style: TextStyle(color: Theme.of(context).colorScheme.error),
              ),
            ),
          ],
          const SizedBox(height: 16),
          FilledButton(
            onPressed: error == null ? () => widget.onUse(settings) : null,
            child: Text('Use ${_game.label}'),
          ),
          const SizedBox(height: 8),
          const Text('Applies from the next hand.'),
        ],
      ),
    );
  }
}
