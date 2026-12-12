/// The live table page: lobby until a hand starts, table while it runs
/// (#541).
///
/// Create and Join used to dead-end on the share invite and a
/// "lobby isn't ready yet" confirmation: `LobbyScreen` and
/// `TableScreen` existed but no route reached them. [LiveTablePage] is
/// that route. It owns one [TableReadSync] + [TableCommandSync] pair
/// for a session and swaps between the two screens on the session
/// phase the sync delivers — between hands (and archived) is the
/// lobby, playing is the table with the selected game's adapter — so
/// the host picking a game and starting, and a guest joining, both
/// land in the same live lobby and move to the table together when
/// the hand starts. Members update through the lobby poll.
///
/// Callers build the page through a [LiveTableBuilder] so the app can
/// wire the online transport (staging/prod), the dev fake, or the
/// local host (#575), without the create/join/home screens knowing
/// which. Without a builder those screens keep their old behaviour,
/// which is what their unit tests exercise.
library;

import 'dart:async';

import 'package:fixnum/fixnum.dart';
import 'package:material_ui/material_ui.dart';
import 'package:protobuf/protobuf.dart';

import '../../api/gen/dekki/card/v1/commands.pb.dart';
import '../../api/gen/dekki/card/v1/common.pb.dart' as wire;
import '../../api/gen/dekki/card/v1/history.pb.dart';
import '../../api/gen/dekki/card/v1/table.pb.dart';
import '../../api/table_command_sync.dart';
import '../../api/table_read_sync.dart';
import '../../games/bigtwo/bigtwo_table_adapter.dart';
import '../../games/euchre/euchre_table_adapter.dart';
import '../../games/hearts/hearts_table_adapter.dart';
import '../../games/holdem/holdem_table_adapter.dart';
import '../account/post_hand_prompt_scope.dart';
import '../join/share_invite_page.dart';
import '../lobby/chips/chip_ledger_sheet.dart' show ChipLedgerSource;
import '../lobby/game_settings.dart';
import '../lobby/lobby_screen.dart';
import '../lobby/lobby_view_model.dart'
    show LobbyRailHand, LobbyViewModel, seatCountForGame;
import '../settings/hold_to_peek_scope.dart';
import '../settings/settings_preferences.dart';
import 'live_game_views.dart';
import 'report_name_dialog.dart';
import 'switch/switch_preview.dart';
import 'table_screen.dart';

/// A table the player just created, joined, or reopened.
final class LiveTableHandle {
  const LiveTableHandle({
    required this.sessionId,
    required this.title,
    this.inviteCode,
    this.displayName,
    this.isHost = false,
    this.linkBase,
    this.isNearby = false,
    this.builder,
  });

  final String sessionId;
  final String title;

  /// Invite code to share/copy from the lobby, when this player holds
  /// one (the creator, or the owner reopening from Recent tables —
  /// the session view also carries it for the owner).
  final String? inviteCode;

  /// The viewer's display name at this table, when known.
  final String? displayName;

  /// Whether the viewer created (hosts) this table.
  final bool isHost;

  /// Base URL for invite join links; null keeps the prod default.
  final Uri? linkBase;

  /// Whether this table is hosted on a nearby device (#575). It feeds
  /// `tablePeekMode` (#775): under the hold-to-peek default
  /// (`HoldToPeek.nearby`) a Nearby table keeps cards face down until
  /// held, because the other players are in the room, while a saved
  /// Always or Never overrides that. The session view's authority
  /// does not carry this yet (the service reports cloud authority for
  /// local sessions), so the flow that opened the table marks it here.
  final bool isNearby;

  /// The builder that opened this table, when it is not Home's online
  /// builder — a Nearby table must reopen over its local host, not
  /// the cloud (#575). The Table tab prefers this over its own
  /// builder; null keeps Home's.
  final LiveTableBuilder? builder;

  @override
  bool operator ==(Object other) =>
      other is LiveTableHandle && other.sessionId == sessionId;

  @override
  int get hashCode => sessionId.hashCode;
}

/// Builds the live page for [table]; wired by the app per flavor.
/// [onClosed] fires after Leave/Archive commits so the host can
/// clear its active table (the page also pops itself when pushed).
typedef LiveTableBuilder = Widget Function(
  BuildContext context,
  LiveTableHandle table, {
  VoidCallback? onClosed,
});

/// Called when a create/join/reopen lands on a live table, so Home can
/// show it on the Table tab.
typedef LiveTableOpened = void Function(LiveTableHandle table);

/// Lobby-or-table page for one live session. Owns and disposes [sync]
/// when removed; [commands] must be built over the same sync.
class LiveTablePage extends StatefulWidget {
  const LiveTablePage({
    required this.table,
    required this.sync,
    required this.commands,
    this.onReportName,
    this.onBlockPlayer,
    this.chipLedgerSource,
    this.onClosed,
    this.sharePageBuilder,
    super.key,
  });

  final LiveTableHandle table;
  final TableReadSync sync;
  final TableCommandSync commands;

  /// Files a name report from the lobby menu / seat details (#71).
  final Future<void> Function(ReportNameSubmission submission)? onReportName;

  /// Blocks or unblocks another player from the player details
  /// sheet (#71); forwarded to [TableScreen] while a hand runs and
  /// to [LobbyScreen] between hands, so the entry exists in both
  /// phases.
  final Future<void> Function({
    required String sessionId,
    required String memberId,
    required bool blocked,
  })?
  onBlockPlayer;

  /// Loads the authenticated viewer's chip entries for the lobby ledger
  /// sheet (#100).
  final ChipLedgerSource? chipLedgerSource;

  /// Called after Leave/Archive commits, before popping when pushed.
  /// Embedded on the Table tab there is nothing to pop, so the host
  /// uses this to clear the active table.
  final VoidCallback? onClosed;

  /// What Share invite opens, when the default online share page is
  /// wrong — the Nearby creator passes the pairing-QR share screen
  /// (#575). Null keeps [ShareInvitePage] over the invite code.
  final WidgetBuilder? sharePageBuilder;

  @override
  State<LiveTablePage> createState() => _LiveTablePageState();
}

class _LiveTablePageState extends State<LiveTablePage> {
  late TableReadState _state;
  late StreamSubscription<TableReadState> _subscription;
  final _adapters = <wire.Game, GameTableAdapter>{};

  /// A hand this page watched has just ended, so the quiet
  /// post-hand sign-in prompt may show between hands (#88). Set on
  /// the playing → between-hands transition only — opening a table
  /// that is already between hands does not offer it — and cleared
  /// on dismissal or when the next hand starts, so a later hand
  /// offers it again.
  var _postHandPromptPending = false;

  @override
  void initState() {
    super.initState();
    _state = widget.sync.current;
    _subscription = widget.sync.updates.listen((next) {
      if (!mounted) return;
      final wasPlaying = _state.session?.phase == wire.Phase.PHASE_PLAYING;
      final phase = next.session?.phase;
      setState(() {
        _state = next;
        if (wasPlaying && phase == wire.Phase.PHASE_BETWEEN_HANDS) {
          _postHandPromptPending = true;
        } else if (phase != wire.Phase.PHASE_BETWEEN_HANDS) {
          _postHandPromptPending = false;
        }
      });
    });
  }

  @override
  void dispose() {
    unawaited(_subscription.cancel());
    unawaited(widget.sync.dispose());
    super.dispose();
  }

  GameTableAdapter _adapterFor(wire.Game game) {
    return _adapters.putIfAbsent(
      game,
      () => switch (game) {
        wire.Game.GAME_HEARTS => HeartsTableAdapter(
          commands: widget.commands,
          reads: widget.sync,
          viewOf: liveHeartsView,
        ),
        wire.Game.GAME_BIG_TWO => BigTwoTableAdapter(
          commands: widget.commands,
          reads: widget.sync,
          viewOf: liveBigTwoView,
        ),
        wire.Game.GAME_EUCHRE => EuchreTableAdapter(
          commands: widget.commands,
          reads: widget.sync,
          viewOf: liveEuchreView,
        ),
        _ => HoldemTableAdapter(
          commands: widget.commands,
          reads: widget.sync,
          viewOf: liveHoldemView,
        ),
      },
    );
  }

  /// Commits a confirmed switch from the table screen (#116):
  /// `selectGame` for the preview's target, which the service routes
  /// through the #84 switch commit (#614 — prefill reseat, saved
  /// scores, stacks preserved). Settings are the lobby defaults for
  /// the target game, except Hold'em seats, which must match the
  /// preview the leader confirmed (a four-seat table previews six,
  /// not the lobby's ten-seat default). The committed snapshot is
  /// between hands, so this page swaps back to the lobby — everyone
  /// returns there. Throws when the command does not commit, so the
  /// table screen can report it.
  Future<void> _switchGame(SwitchPreview preview) async {
    final session = _state.session;
    final game = LobbyGame.fromProto(preview.game);
    if (session == null || game == null) {
      throw StateError('No table to switch');
    }
    var settings = LobbyGameSettings.defaultsFor(
      game,
      session.hasSelectedRules() ? session.selectedRules : null,
      currentDefaultStack: session.defaultStack.toInt(),
    );
    if (game == LobbyGame.texasHoldEm &&
        settings.seats != preview.targetSeatCount) {
      settings = LobbyGameSettings.holdEm(
        seats: preview.targetSeatCount,
        smallBlind: settings.smallBlind,
        bigBlind: settings.bigBlind,
        startingStack: settings.startingStack,
      );
    }
    final result = await widget.commands.submit(
      ApplyCommandRequest(selectGame: settings.toRules()),
    );
    if (result.outcome != TableCommandOutcome.committed) {
      throw StateError('Switch did not commit: ${result.outcome}');
    }
  }

  void _closed() {
    widget.onClosed?.call();
    final navigator = Navigator.of(context);
    if (navigator.canPop()) navigator.pop();
  }

  void _shareInvite(String code) {
    final sharePageBuilder = widget.sharePageBuilder;
    if (sharePageBuilder != null) {
      unawaited(
        Navigator.of(context)
            .push<void>(MaterialPageRoute(builder: sharePageBuilder)),
      );
      return;
    }
    final title = _state.session?.title ?? widget.table.title;
    unawaited(
      Navigator.of(context).push<void>(
        MaterialPageRoute(
          builder: (context) => ShareInvitePage(
            tableTitle: title,
            canonicalCode: code,
            hostName: widget.table.isHost ? widget.table.displayName : null,
            linkBase: widget.table.linkBase,
          ),
        ),
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final session = _state.session;
    final game = session?.selectedRules.game ?? wire.Game.GAME_UNSPECIFIED;
    final playing =
        session?.phase == wire.Phase.PHASE_PLAYING &&
        game != wire.Game.GAME_UNSPECIFIED;
    final viewerIsOnRail =
        session != null && LobbyViewModel.fromSession(session).viewerIsOnRail;
    if (playing && !viewerIsOnRail) {
      final seats = seatCountForGame(game, rules: session!.selectedRules);
      return TableScreen(
        sync: widget.sync,
        seatCount: switch (seats) {
          4 => TableSeatCount.four,
          6 => TableSeatCount.six,
          9 => TableSeatCount.nine,
          _ => TableSeatCount.ten,
        },
        adapter: _adapterFor(game),
        // The saved Settings choice (#775).
        peekMode: tablePeekMode(
          HoldToPeekScope.of(context),
          isNearby: widget.table.isNearby,
        ),
        onReportPlayer: widget.onReportName,
        onBlockPlayer: widget.onBlockPlayer,
        onSwitchGame: _switchGame,
      );
    }
    // The owner sees the join code in the session view; the creator
    // also holds it from CreateSession before the first poll lands.
    final inviteCode =
        widget.table.inviteCode ??
        (session != null && session.hasJoinCode() ? session.joinCode : null);
    // The post-hand sign-in prompt (#88): offered only while the
    // app root publishes a builder (guest with a configured
    // provider) and a hand this page watched has just ended.
    // Signing in opens the sheet over this table, so cancelling
    // returns here; dismissing hides it until the next hand ends.
    final promptBuilder = PostHandSignInScope.of(context);
    return LobbyScreen(
      sync: widget.sync,
      commands: widget.commands,
      postHandPrompt: _postHandPromptPending && promptBuilder != null
          ? promptBuilder(
              context,
              () => setState(() => _postHandPromptPending = false),
            )
          : null,
      inviteCode: inviteCode,
      onShareInvite: inviteCode == null && widget.sharePageBuilder == null
          ? null
          : () => _shareInvite(inviteCode ?? ''),
      onReportTableName: widget.onReportName,
      onBlockPlayer: widget.onBlockPlayer,
      railHandOf: LobbyRailHand.fromSession,
      chipLedgerSource: widget.chipLedgerSource,
      onLeftTable: _closed,
      onTableArchived: _closed,
    );
  }
}

/// Dev-flavor [LiveTableBuilder]: a canned in-memory table so Create
/// and Join reach a working lobby in dev and in widget tests, the way
/// `FakeInviteServices` stands in for the service there. Staging and
/// prod use the live transport instead; no fake table ships there.
Widget fakeLiveTable(
  BuildContext context,
  LiveTableHandle table, {
  VoidCallback? onClosed,
}) {
  final transport = FakeLiveTableTransport(table);
  final sync = TableReadSync(
    sessionId: table.sessionId,
    transport: transport,
    tokens: const _FakeTokens(),
    intervals: const TablePollIntervals(
      lobby: Duration(seconds: 1),
      playing: Duration(seconds: 1),
    ),
  );
  return LiveTablePage(
    table: table,
    onClosed: onClosed,
    sync: sync,
    commands: TableCommandSync(
      reads: sync,
      transport: transport,
      tokens: const _FakeTokens(),
    ),
  );
}

final class _FakeTokens implements TableTokenProvider {
  const _FakeTokens();

  @override
  Future<String?> token({required bool refresh}) async => 'fake';
}

/// In-memory session behind [fakeLiveTable]. Applies the lobby
/// commands the screen sends (select game, seat, ready, start/end
/// hand, leave, archive) to a single [SessionView] so the dev lobby
/// behaves like the real one at the seams the UI checks.
final class FakeLiveTableTransport
    implements TableReadTransport, TableCommandTransport {
  FakeLiveTableTransport(LiveTableHandle table)
    : _session = SessionView(
        sessionId: table.sessionId,
        title: table.title,
        stateVersion: Int64.ONE,
        eventCursor: Int64.ONE,
        authorityEpoch: Int64.ONE,
        authority: wire.Authority.AUTHORITY_CLOUD,
        phase: wire.Phase.PHASE_BETWEEN_HANDS,
        ownerMemberId: table.isHost ? 'you' : 'priya',
        // The owner leads the fake table, as the real projection
        // reports while the owner is connected (#570).
        leaderMemberId: table.isHost ? 'you' : 'priya',
        viewerMemberId: 'you',
        members: [
          if (!table.isHost)
            MemberView(
              memberId: 'priya',
              displayName: 'Priya',
              seatNumber: 1,
              stack: Int64(1000),
              ready: true,
            ),
          MemberView(
            memberId: 'you',
            displayName: table.displayName ?? 'Guest',
            stack: Int64(1000),
          ),
        ],
        joinCode: table.inviteCode,
        defaultStack: Int64(1000),
      );

  SessionView _session;

  @override
  Future<SessionView> getSession(String sessionId, String? token) async =>
      _session.deepCopy();

  @override
  Future<ReadEventsResponse> readEvents(
    ReadEventsRequest request,
    String? token,
  ) async => ReadEventsResponse(headView: _session.deepCopy());

  @override
  Future<({Int64 cursor, Int64 version})> readHead(
    String sessionId,
    String? token,
  ) async => (cursor: _session.eventCursor, version: _session.stateVersion);

  @override
  Future<ApplyCommandResponse> applyCommand(
    List<int> payload,
    String? token,
  ) async {
    final request = ApplyCommandRequest.fromBuffer(payload);
    final session = _session.deepCopy();
    switch (request.whichCommand()) {
      case ApplyCommandRequest_Command.selectGame:
        session.selectedRules = request.selectGame;
        for (final member in session.members) {
          member.clearSeatNumber();
          member.ready = false;
        }
      case ApplyCommandRequest_Command.setSeat:
        for (final member in session.members) {
          if (member.memberId == request.setSeat.memberId) {
            if (request.setSeat.hasSeatNumber()) {
              member.seatNumber = request.setSeat.seatNumber;
            } else {
              member.clearSeatNumber();
            }
          }
        }
      case ApplyCommandRequest_Command.setReady:
        for (final member in session.members) {
          if (member.memberId == session.viewerMemberId) {
            member.ready = request.setReady.ready;
          }
        }
      case ApplyCommandRequest_Command.startHand:
        session.phase = wire.Phase.PHASE_PLAYING;
        session.activeHand = HandView(
          handId: 'fake-hand-1',
          rules: session.selectedRules,
          stage: switch (session.selectedRules.game) {
            wire.Game.GAME_HEARTS => 'passing',
            wire.Game.GAME_EUCHRE => 'bid-round-one',
            wire.Game.GAME_BIG_TWO => 'playing',
            _ => 'preflop',
          },
          actingMemberId: session.viewerMemberId,
          ownCards: [
            wire.Card(rank: wire.Rank.RANK_ACE, suit: wire.Suit.SUIT_SPADES),
            wire.Card(rank: wire.Rank.RANK_KING, suit: wire.Suit.SUIT_SPADES),
          ],
        );
      case ApplyCommandRequest_Command.endHand:
        session.phase = wire.Phase.PHASE_BETWEEN_HANDS;
        session.clearActiveHand();
      case ApplyCommandRequest_Command.archive:
        session.phase = wire.Phase.PHASE_ARCHIVED;
      case ApplyCommandRequest_Command.restore:
        session.phase = wire.Phase.PHASE_BETWEEN_HANDS;
      case ApplyCommandRequest_Command.setTurnTimer:
        if (request.setTurnTimer.hasSeconds()) {
          session.turnTimerSeconds = request.setTurnTimer.seconds;
        } else {
          session.clearTurnTimerSeconds();
        }
      case ApplyCommandRequest_Command.leaveSession:
        session.members.removeWhere(
          (member) => member.memberId == session.viewerMemberId,
        );
      default:
        break;
    }
    session.stateVersion = session.stateVersion + Int64.ONE;
    session.eventCursor = session.eventCursor + Int64.ONE;
    _session = session;
    return ApplyCommandResponse(
      committedStateVersion: session.stateVersion,
      committedEventCursor: session.eventCursor,
      session: session.deepCopy(),
    );
  }
}

/// The table's peek mode for the saved Settings choice (#775).
///
/// [HoldToPeek.always] and [HoldToPeek.never] apply at every table. The
/// default, [HoldToPeek.nearby], holds cards face down at a table marked
/// Nearby (#575), where the other players can see the screen; elsewhere
/// it holds them only for a table with local authority.
TablePeekMode tablePeekMode(HoldToPeek setting, {required bool isNearby}) =>
    switch (setting) {
      HoldToPeek.always => TablePeekMode.always,
      HoldToPeek.never => TablePeekMode.never,
      HoldToPeek.nearby =>
        isNearby ? TablePeekMode.always : TablePeekMode.nearby,
    };
