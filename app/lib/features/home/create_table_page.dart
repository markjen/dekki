/// Create table: name or default, Online or Nearby, then the invite (#81).
///
/// Follows the mockup in `docs/ui-design.md` ("Create table") and
/// `docs/user-flows.md`: the game and its settings are picked in the lobby
/// (#87), not here — creating lands in the lobby (#541), where Share invite
/// and Copy code live. An online failure keeps the entered values for retry, and
/// the retry reuses the create attempt's `request_id` (#529), so a lost
/// response replays the original receipt instead of creating a second
/// table. Nearby uses [NearbyCreateFlow] where the device can host (it
/// starts the embedded host and lands in the lobby over it (#575),
/// with the Nearby share screen behind Share invite);
/// without one, choosing Nearby explains that and offers Online instead
/// of pretending to pair.
///
/// The host's display name is optional here; it is the `display_name` of
/// `CreateSession` and the "you" row on the share screen.
library;

import 'package:material_ui/material_ui.dart';

import '../../api/transport/invite_client.dart';
import '../../core/crash_reporting.dart';
import '../join/invite_resolution.dart';
import '../join/share_invite_page.dart';
import '../lobby/report_name_validation.dart';
import '../table/live_table.dart';

/// Default table title when the name is left blank.
///
/// Must pass the server's name rules (#579): 'Dekki table' contains
/// the reserved word 'dekki', so a blank title could never create.
const defaultTableTitle = 'Card table';

/// Create → Nearby: the creator that hosts the table on this device,
/// the lobby it lands in, and the share screen behind Share invite.
final class NearbyCreateFlow {
  /// Creates the flow.
  const NearbyCreateFlow({
    required this.creator,
    required this.shareBuilder,
    this.liveTableBuilder,
  });

  /// Creates the table on this device's host.
  final TableCreator creator;

  /// The share screen for the created table; [hostName] is the
  /// creator's display name, or null when left blank. With
  /// [liveTableBuilder] wired it is reached from the lobby's Share
  /// invite; without one it is the landing screen (unit tests).
  final Widget Function(
    BuildContext context,
    CreatedTable table,
    String? hostName,
  )
  shareBuilder;

  /// Builds the lobby page over this device's host (#575), given the
  /// created table and the creator's display name so Share invite can
  /// show the pairing QR. Null keeps the share-screen landing.
  final LiveTableBuilder Function(CreatedTable table, String? hostName)?
  liveTableBuilder;
}

/// Creates a table and lands on its share invite.
///
/// [tableCreator] defaults to [UnavailableInviteServices]; the app wires
/// the dev fake in the dev flavor and the table-service client once #73
/// lands.
///
/// [reporter] defaults to the installed [CrashReporter]; a handled
/// create failure is reported through it (#587), so a failure that
/// never reaches the service — a token fetch or network blip — still
/// leaves a trace. The report carries scrubbed context only: the flow,
/// the failure kind, the mode, and the attempt's request ID (the same
/// ID the service logs on its `rpc` line, so the two sides join). It
/// never carries the title or display name.
class CreateTablePage extends StatefulWidget {
  const CreateTablePage({
    this.tableCreator = const UnavailableInviteServices(),
    this.linkBase,
    this.nearby,
    this.reporter,
    this.liveTableBuilder,
    this.onTableOpened,
    this.onTableClosed,
    super.key,
  });

  final TableCreator tableCreator;

  /// Create → Nearby, or null where this device cannot host.
  final NearbyCreateFlow? nearby;

  /// Base URL for invite join links (#540), passed to the share invite
  /// so the QR and share link use this flavor's play host. Null keeps
  /// `joinLinkForCode`'s prod default.
  final Uri? linkBase;

  /// Reports handled create failures; null uses the installed reporter.
  final CrashReporter? reporter;

  /// Builds the lobby page an online create lands on (#541). Null
  /// keeps the share-invite landing (unit tests). Nearby lands in
  /// its own lobby over the local host (#575).
  final LiveTableBuilder? liveTableBuilder;

  /// Notified with the created table so Home can show it on the
  /// Table tab.
  final LiveTableOpened? onTableOpened;

  /// Notified after Leave/Archive in the lobby, to clear the
  /// Table tab.
  final VoidCallback? onTableClosed;

  @override
  State<CreateTablePage> createState() => _CreateTablePageState();
}

class _CreateTablePageState extends State<CreateTablePage> {
  final _nameController = TextEditingController();
  final _hostNameController = TextEditingController();
  TableMode _mode = TableMode.online;
  bool _busy = false;
  bool _failed = false;

  /// Diagnostic code of the last `unavailable` failure — which step
  /// failed (`token-refresh`, `anonymous-sign-up`, `api-call`, …,
  /// #1750) — shown in the failure note so a screenshot identifies
  /// the cause. Null when the failure carries no code.
  String? _failureDiagnosticCode;

  /// Message for the failure note; null shows the connectivity text.
  /// A server name rejection without field metadata lands here (#579).
  String? _failureMessage;
  bool _nearbyUnavailable = false;
  String? _titleError;
  String? _hostNameError;

  /// Idempotency key for the current create attempt (#529). Minted on
  /// the first tap and reused across retries after an unknown outcome;
  /// cleared on success, on a known rejection, and whenever the player
  /// edits the attempt's inputs, so a retry never replays a stale
  /// title or name.
  String? _pendingRequestId;

  @override
  void dispose() {
    _nameController.dispose();
    _hostNameController.dispose();
    super.dispose();
  }

  String get _title {
    final name = _nameController.text.trim();
    return name.isEmpty ? defaultTableTitle : name;
  }

  Future<void> _create() async {
    if (_busy) return;

    // Client-side mirror of the server name rules (#71): the same
    // rejection the server would return, before anything is sent. The
    // title validated is the one that will actually be sent — a blank
    // field falls back to the default, and the default itself must
    // pass the server's name rules (#579).
    final title = validateNameOrNull(NameKind.tableTitle, _title);
    final hostName = validateNameOrNull(
      NameKind.displayName,
      _hostNameController.text,
    );
    setState(() {
      _titleError = title;
      _hostNameError = hostName;
    });
    if (_titleError != null || _hostNameError != null) return;
    final nearby = widget.nearby;
    if (_mode == TableMode.nearby && nearby == null) {
      // This device cannot host a Nearby table; say so instead of failing.
      setState(() => _nearbyUnavailable = true);
      return;
    }
    final creator = _mode == TableMode.nearby
        ? nearby!.creator
        : widget.tableCreator;
    setState(() {
      _busy = true;
      _failed = false;
      _failureMessage = null;
      _failureDiagnosticCode = null;
      _nearbyUnavailable = false;
    });
    // The button label swaps to "Creating…" and the form disables
    // without focus moving, so entering busy must announce itself
    // (#115): build adds a live-region status node that exists only
    // while busy (below), and its insertion is the announcement. An
    // explicit SemanticsService.sendAnnouncement is not used:
    // Android has deprecated announcement events and TalkBack may
    // ignore them (or clear its speech queue), so the implicit
    // live-region mechanism is the reliable one there.
    // Minted once per attempt, outside the call, so a screen-level
    // retry after a lost response replays the original receipt with
    // the same ID instead of creating a second table (#529).
    _pendingRequestId ??= newInviteRequestId();
    try {
      final created = await creator.createTable(
        title: _title,
        mode: _mode,
        displayName: _hostNameController.text.trim(),
        requestId: _pendingRequestId,
      );
      if (!mounted) return;
      _pendingRequestId = null;
      final hostName = _hostNameController.text.trim();
      final nearbyBuilder = _mode == TableMode.nearby
          ? nearby?.liveTableBuilder?.call(
              created,
              hostName.isEmpty ? null : hostName,
            )
          : null;
      final liveTableBuilder = nearbyBuilder ?? widget.liveTableBuilder;
      if (liveTableBuilder != null &&
          (_mode == TableMode.online || nearbyBuilder != null)) {
        // Land in the lobby as host (#541 online, #575 Nearby):
        // Share invite and Copy code live there, members update as
        // they join, and the host picks the game and starts from
        // the lobby. A Nearby table is marked Nearby (hold-to-peek)
        // and reopens over its local host from the Table tab.
        final table = LiveTableHandle(
          sessionId: created.sessionId,
          title: created.title,
          inviteCode: created.joinCode,
          displayName: hostName.isEmpty ? null : hostName,
          isHost: true,
          linkBase: widget.linkBase,
          isNearby: nearbyBuilder != null,
          builder: nearbyBuilder,
        );
        widget.onTableOpened?.call(table);
        await Navigator.of(context).pushReplacement<void, void>(
          MaterialPageRoute(
            builder: (context) => liveTableBuilder(
              context,
              table,
              onClosed: widget.onTableClosed,
            ),
          ),
        );
        return;
      }
      await Navigator.of(context).pushReplacement<void, void>(
        MaterialPageRoute(
          builder: (context) => _mode == TableMode.nearby && nearby != null
              ? nearby.shareBuilder(
                  context,
                  created,
                  hostName.isEmpty ? null : hostName,
                )
              : ShareInvitePage(
                  tableTitle: created.title,
                  canonicalCode: created.joinCode,
                  hostName: hostName.isEmpty ? null : hostName,
                  linkBase: widget.linkBase,
                ),
        ),
      );
    } on InviteException catch (error) {
      // Report the failure before anything else, including the mounted
      // check below: a failure that never reached the service leaves
      // no server-side trace (#587), so the client report is the only
      // record — and the page can be disposed mid-create (the user
      // navigates away while the call is in flight). The report
      // touches no BuildContext, so it is safe unmounted. The context
      // is scrubbed by the reporter; the request ID joins this report
      // to the service's `rpc` line when the call did reach the
      // service.
      (widget.reporter ?? CrashReporter.instance)?.report(
        error,
        StackTrace.empty,
        context: {
          'flow': 'create_session',
          'failure': error.failure.name,
          // Which step failed (#1750): token-refresh /
          // anonymous-sign-up never reached the service, api-call
          // did. Null for failures with no diagnostic code.
          'diagnostic': error.diagnosticCode,
          'mode': _mode.name,
          // Always minted before the call (#529); null only if the
          // minting ever moves, in which case the report simply
          // carries a null request_id.
          'request_id': _pendingRequestId,
        },
      );
      if (!mounted) return;
      // Any creation failure keeps the entered values for retry. The
      // attempt's request_id is kept only when the outcome is unknown
      // (`unavailable`): a known rejection starts a fresh attempt.
      if (error.failure != InviteFailure.unavailable) {
        _pendingRequestId = null;
      }
      setState(() {
        _busy = false;
        _failed = false;
        _failureMessage = null;
        _failureDiagnosticCode = error.diagnosticCode;
        if (error.failure == InviteFailure.invalidName) {
          // The server rejected a name: say which one and why, on the
          // field itself, instead of the connectivity note (#579).
          // Without the metadata, fall back to an honest name message.
          final message = error.nameRejection == null
              ? 'That name isn\u2019t allowed \u2014 try another.'
              : nameRejectionMessage(
                  error.nameKind ?? NameKind.tableTitle,
                  error.nameRejection!,
                );
          switch (error.nameKind) {
            case NameKind.tableTitle:
              _titleError = message;
            case NameKind.displayName:
              _hostNameError = message;
            case null:
              _failed = true;
              _failureMessage = message;
          }
        } else {
          _failed = true;
        }
      });
    }
  }

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      appBar: AppBar(title: const Text('Create table')),
      body: Align(
        alignment: Alignment.topCenter,
        child: ConstrainedBox(
          constraints: const BoxConstraints(maxWidth: 480),
          child: ListView(
            padding: const EdgeInsets.all(24),
            shrinkWrap: true,
            children: [
              // Live region only while the field carries an error:
              // the rejection appears without focus moving off the
              // Create button, so it must announce (#115); editing
              // clears the error, so typing is never announced.
              Semantics(
                liveRegion: _titleError != null,
                child: TextField(
                  controller: _nameController,
                  decoration: InputDecoration(
                    labelText: 'Table name',
                    hintText: 'Friday cards',
                    errorText: _titleError,
                  ),
                  textCapitalization: TextCapitalization.words,
                  enabled: !_busy,
                  onChanged: (_) {
                    // Editing the attempt's inputs starts a fresh attempt:
                    // a retry must not replay the previous title.
                    _pendingRequestId = null;
                    if (_titleError != null) {
                      setState(() => _titleError = null);
                    }
                  },
                  onSubmitted: (_) => _create(),
                ),
              ),
              const SizedBox(height: 16),
              // A heading, so screen-reader heading navigation can
              // reach the mode choice (#115), as in Settings, History
              // and Home.
              Semantics(
                header: true,
                child: Text(
                  'Where',
                  style: Theme.of(context).textTheme.titleMedium,
                ),
              ),
              const SizedBox(height: 8),
              SegmentedButton<TableMode>(
                segments: const [
                  ButtonSegment(value: TableMode.online, label: Text('Online')),
                  ButtonSegment(value: TableMode.nearby, label: Text('Nearby')),
                ],
                selected: {_mode},
                onSelectionChanged: _busy
                    ? null
                    : (selection) {
                        if (_busy) return;
                        setState(() {
                          _mode = selection.single;
                          _nearbyUnavailable = false;
                          _failed = false;
                          _failureMessage = null;
                          _failureDiagnosticCode = null;
                          _pendingRequestId = null;
                        });
                      },
              ),
              const SizedBox(height: 8),
              Text(
                _mode == TableMode.online
                    ? 'Online: anyone with the link or code can join from '
                          'anywhere.'
                    : 'Nearby: phones in the same room, no internet needed.',
                style: Theme.of(context).textTheme.bodySmall,
              ),
              const SizedBox(height: 16),
              // Live region only while in error, as above (#115).
              Semantics(
                liveRegion: _hostNameError != null,
                child: TextField(
                  controller: _hostNameController,
                  decoration: InputDecoration(
                    labelText: 'Your name at this table',
                    hintText: 'Your display name',
                    errorText: _hostNameError,
                  ),
                  textCapitalization: TextCapitalization.words,
                  enabled: !_busy,
                  onChanged: (_) {
                    // Editing the attempt's inputs starts a fresh attempt:
                    // a retry must not replay the previous host name.
                    _pendingRequestId = null;
                    if (_hostNameError != null) {
                      setState(() => _hostNameError = null);
                    }
                  },
                  onSubmitted: (_) => _create(),
                ),
              ),
              if (_nearbyUnavailable) ...[
                const SizedBox(height: 16),
                const _CreateNote(
                  message:
                      // Nearby play is #31; players never see issue
                      // numbers (#542).
                      'Nearby tables aren\u2019t available yet. Choose '
                      'Online to play with anyone who has the link.',
                ),
              ],
              if (_failed) ...[
                const SizedBox(height: 16),
                _CreateNote(
                  message:
                      _failureMessage ??
                      (_failureDiagnosticCode == null
                          ? 'Couldn\u2019t reach Dekki. Your table name and '
                                'choices are saved \u2014 try again.'
                          : 'Couldn\u2019t reach Dekki '
                                '($_failureDiagnosticCode). Your table '
                                'name and choices are saved \u2014 try '
                                'again.'),
                ),
              ],
              const SizedBox(height: 16),
              // Busy status for screen readers (#115): while busy, a
              // live-region status node wraps the button, in the
              // shape of _CreateNote and the History/Home loading
              // states, so its appearance announces "Creating…" on
              // TalkBack and VoiceOver alike — explicit
              // announcements may be ignored on Android. It carries
              // no visible UI (the button label already shows the
              // state) and is not a second button stop: the disabled
              // button inside stays the only button node. A retry
              // re-creates it, so each attempt announces once. (A
              // zero-size sibling node is pruned from the semantics
              // tree, hence wrapping the button for real bounds.)
              Semantics(
                container: _busy,
                liveRegion: _busy,
                label: _busy ? 'Creating\u2026' : null,
                child: FilledButton(
                  onPressed: _busy ? null : _create,
                  child: _busy
                      ? const Text('Creating\u2026')
                      : Text(_failed ? 'Try again' : 'Create table'),
                ),
              ),
              const SizedBox(height: 8),
              Text(
                'You host \u00b7 invite next. After you create, you land '
                'in the lobby as host with Share invite and Copy code.',
                style: Theme.of(context).textTheme.bodySmall,
              ),
            ],
          ),
        ),
      ),
    );
  }
}

/// Validate [raw] as a name of [kind], or null when it passes. Blank
/// input is not validated: a blank title falls back to the default and a
/// blank host name is optional.
String? validateNameOrNull(NameKind kind, String raw) {
  if (raw.trim().isEmpty) return null;
  final validation = validateName(kind, raw);
  final rejection = validation.rejection;
  if (rejection == null) return null;
  return nameRejectionMessage(kind, rejection);
}

/// Plain note for create-flow states; the message carries the state.
class _CreateNote extends StatelessWidget {
  const _CreateNote({required this.message});

  final String message;

  @override
  Widget build(BuildContext context) {
    return Semantics(
      container: true,
      liveRegion: true,
      child: Container(
        padding: const EdgeInsets.all(12),
        decoration: BoxDecoration(
          color: Theme.of(context).colorScheme.surfaceContainerHighest,
          borderRadius: BorderRadius.circular(8),
        ),
        child: Text(message),
      ),
    );
  }
}
