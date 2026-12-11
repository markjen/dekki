/// Join with code: paste-tolerant entry, table preview, guest display
/// name and invalid-invite handling (#81).
///
/// Follows the mockups in `docs/ui-design.md` ("Join with code",
/// "Code not active") and `docs/user-flows.md`: the code entry accepts
/// paste, removes separators and normalizes case; the preview shows the
/// table name and host; guests join with a display name and can sign in
/// later. Invalid, rotated, expired and rate-limited codes all show one
/// message — "Ask the host for a new link" — with the code kept editable,
/// so a guesser cannot tell which codes once existed. An online failure
/// keeps the entered values for retry, and the retry reuses the join
/// attempt's `request_id` (#529), so a lost response replays the
/// original receipt instead of joining a second time.
///
/// A deep link `/j/<code>` lands here with the code prefilled and the
/// preview resolved automatically (the route lives in `app/router.dart`).
library;

import 'package:material_ui/material_ui.dart';

import '../../api/transport/invite_client.dart';
import '../lobby/report_name_validation.dart';
import '../table/live_table.dart';
import 'invite_code.dart';
import 'invite_resolution.dart';

/// Joins a table from an invite code.
///
/// [inviteResolver] and [tableJoiner] default to
/// [UnavailableInviteServices]; the app wires the dev fakes in the dev
/// flavor and the table-service client in staging/prod. After a
/// successful join the guest lands in the lobby (#541) when
/// [liveTableBuilder] is wired; without it the page shows a
/// confirmation. [onJoined] fires either way.
class JoinPage extends StatefulWidget {
  const JoinPage({
    this.initialCode,
    this.inviteResolver = const UnavailableInviteServices(),
    this.tableJoiner = const UnavailableInviteServices(),
    this.onJoined,
    this.liveTableBuilder,
    this.onTableOpened,
    this.onTableClosed,
    this.isNearby = false,
    super.key,
  });

  final String? initialCode;
  final InviteResolver inviteResolver;
  final TableJoiner tableJoiner;

  /// Called with the joined table; defaults to an in-page confirmation.
  final ValueChanged<JoinedTable>? onJoined;

  /// Builds the lobby page a successful join lands on (#541).
  final LiveTableBuilder? liveTableBuilder;

  /// Notified with the joined table so Home can show it on the
  /// Table tab.
  final LiveTableOpened? onTableOpened;

  /// Notified after Leave/Archive in the lobby, to clear the
  /// Table tab.
  final VoidCallback? onTableClosed;

  /// Whether the table is hosted on a nearby device (#575): the
  /// joined table is marked Nearby (hold-to-peek) and reopens over
  /// its local host from the Table tab.
  final bool isNearby;

  @override
  State<JoinPage> createState() => _JoinPageState();
}

enum _Step { code, preview, joined }

class _JoinPageState extends State<JoinPage> {
  late final TextEditingController _codeController;
  late final TextEditingController _nameController;
  _Step _step = _Step.code;
  TablePreview? _preview;
  JoinedTable? _joined;
  String? _joinedAs;
  bool _busy = false;
  bool _formatError = false;
  String? _nameError;
  InviteFailure? _failure;

  /// Idempotency key for the current join attempt (#529). Minted on
  /// the first tap and reused across retries after an unknown outcome;
  /// cleared on success, on a known rejection, and whenever the player
  /// edits the attempt's inputs, so a retry never replays a stale
  /// code or name.
  String? _pendingRequestId;

  @override
  void initState() {
    super.initState();
    final initialCode = widget.initialCode;
    final normalized = initialCode == null
        ? null
        : normalizeInviteCode(initialCode);
    _codeController = TextEditingController(
      text: normalized ?? initialCode ?? '',
    );
    _nameController = TextEditingController();
    _formatError = initialCode != null && normalized == null;
    if (normalized != null) {
      // A deep link lands on the preview, not on an empty form.
      _resolve(normalized);
    }
  }

  @override
  void dispose() {
    _codeController.dispose();
    _nameController.dispose();
    super.dispose();
  }

  Future<void> _resolve(String canonicalCode) async {
    setState(() {
      _busy = true;
      _formatError = false;
      _failure = null;
    });
    final resolution = await widget.inviteResolver.resolveInvite(canonicalCode);
    if (!mounted) return;
    setState(() {
      _busy = false;
      switch (resolution) {
        case InviteResolved(:final preview):
          _preview = preview;
          _step = _Step.preview;
        case InviteNotResolved(:final failure):
          _failure = failure;
          _preview = null;
          _step = _Step.code;
      }
    });
  }

  void _previewInvite() {
    if (_busy || _step != _Step.code) return;

    final code = normalizeInviteCode(_codeController.text);
    if (code == null) {
      setState(() {
        _formatError = true;
        _failure = null;
        _preview = null;
      });
      return;
    }
    _codeController.text = code;
    _resolve(code);
  }

  Future<void> _join() async {
    if (_busy || _step != _Step.preview) return;

    final preview = _preview;
    if (preview == null) return;
    // Client-side mirror of the server name rules (#71, #431): show the
    // rejection inline before anything is sent. The preview and the
    // entered name stay put so the player can correct the name.
    final validation = validateName(NameKind.displayName, _nameController.text);
    final rejection = validation.rejection;
    if (rejection != null) {
      setState(
        () =>
            _nameError = nameRejectionMessage(NameKind.displayName, rejection),
      );
      return;
    }
    final name = validation.name!;
    // Minted once per attempt, outside the call, so a screen-level
    // retry after a lost response replays the original receipt with
    // the same ID instead of joining a second time (#529).
    _pendingRequestId ??= newInviteRequestId();
    setState(() {
      _busy = true;
      _nameError = null;
      _failure = null;
    });
    try {
      final joined = await widget.tableJoiner.joinTable(
        canonicalCode: preview.code,
        displayName: name,
        requestId: _pendingRequestId,
      );
      if (!mounted) return;
      _pendingRequestId = null;
      widget.onJoined?.call(joined);
      if (!mounted) return;
      final liveTableBuilder = widget.liveTableBuilder;
      if (liveTableBuilder != null) {
        // Land in the same lobby as the host (#541), not on a
        // confirmation placeholder.
        final table = LiveTableHandle(
          sessionId: joined.sessionId,
          title: joined.title,
          displayName: name,
          isNearby: widget.isNearby,
          builder: widget.isNearby ? liveTableBuilder : null,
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
      setState(() {
        _busy = false;
        _joined = joined;
        _joinedAs = name;
        _step = _Step.joined;
      });
    } on InviteException catch (error) {
      if (!mounted) return;
      setState(() {
        _busy = false;
        _failure = error.failure;
        if (error.failure == InviteFailure.invalidName) {
          // The server rejected the display name: show why on the
          // name field and stay on the preview, so the player can fix
          // the name and retry (#579). The outcome is known, so the
          // attempt's request_id is dropped.
          _pendingRequestId = null;
          _nameError = error.nameRejection == null
              ? 'That name isn\u2019t allowed \u2014 try another.'
              : nameRejectionMessage(
                  NameKind.displayName,
                  error.nameRejection!,
                );
        } else if (error.failure != InviteFailure.unavailable) {
          // An inactive or rate-limited code goes back to the editable
          // code step, and the attempt's request_id is dropped: the
          // outcome is known, so the next join starts fresh.
          _pendingRequestId = null;
          _preview = null;
          _step = _Step.code;
        }
        // An online failure stays on the preview so the entered name
        // is kept for retry — and the attempt's request_id with it.
      });
    }
  }

  void _editCode() {
    if (_busy || _step != _Step.preview) return;

    setState(() {
      _preview = null;
      _failure = null;
      _formatError = false;
      _pendingRequestId = null;
      _step = _Step.code;
    });
  }

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      appBar: AppBar(title: const Text('Join a table')),
      body: Align(
        alignment: Alignment.topCenter,
        child: ConstrainedBox(
          constraints: const BoxConstraints(maxWidth: 480),
          child: ListView(
            padding: const EdgeInsets.all(24),
            shrinkWrap: true,
            children: [
              switch (_step) {
                _Step.code => _buildCodeStep(context),
                _Step.preview => _buildPreviewStep(context),
                _Step.joined => _buildJoinedStep(context),
              },
            ],
          ),
        ),
      ),
    );
  }

  Widget _buildCodeStep(BuildContext context) {
    final failure = _failure;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        // A heading, so screen-reader heading navigation can reach
        // the step (#115), as in Settings, History and Home.
        // container: the step Column otherwise merges title, field
        // and footnote into one semantics stop.
        Semantics(
          container: true,
          header: true,
          child: Text(
            'Enter the invite code',
            style: Theme.of(context).textTheme.titleMedium,
          ),
        ),
        const SizedBox(height: 16),
        // Live region only while the field carries an error: the
        // rejection appears without focus moving off the button, so
        // it must announce (#115); editing clears the error, so
        // typing is never announced.
        Semantics(
          container: true,
          liveRegion: _formatError,
          child: TextField(
            controller: _codeController,
            decoration: InputDecoration(
              labelText: 'Invite code',
              hintText: 'ABCD-EFGH',
              errorText: _formatError
                  ? 'Enter an 8-character invite code.'
                  : null,
            ),
            textCapitalization: TextCapitalization.characters,
            enabled: !_busy,
            onChanged: (_) {
              // Editing the code starts a fresh attempt: a retry must
              // not replay the previous code.
              _pendingRequestId = null;
              if (_formatError || failure != null) {
                setState(() {
                  _formatError = false;
                  _failure = null;
                });
              }
            },
            onSubmitted: (_) => _previewInvite(),
          ),
        ),
        if (failure == InviteFailure.inactive ||
            failure == InviteFailure.rateLimited) ...[
          const SizedBox(height: 16),
          const _FailureBanner(
            message:
                'This code isn\u2019t active. It may be mistyped, rotated '
                'or expired. Ask the host for a new link.',
          ),
        ],
        if (failure == InviteFailure.unavailable) ...[
          const SizedBox(height: 16),
          const _FailureBanner(
            message:
                'Couldn\u2019t reach Dekki. Your code is saved \u2014 '
                'try again.',
          ),
        ],
        const SizedBox(height: 16),
        // Busy status for screen readers (#115): while busy, a
        // live-region status node wraps the button, as on the
        // Create table form, so its appearance announces
        // "Checking…" on TalkBack and VoiceOver alike — explicit
        // announcements may be ignored on Android. It carries no
        // visible UI and is not a second button stop: the disabled
        // button inside stays the only button node.
        Semantics(
          container: _busy,
          liveRegion: _busy,
          label: _busy ? 'Checking\u2026' : null,
          child: FilledButton(
            onPressed: _busy ? null : _previewInvite,
            child: _busy
                ? const Text('Checking\u2026')
                : Text(failure == null ? 'Preview invite' : 'Try again'),
          ),
        ),
        const SizedBox(height: 8),
        Text(
          'Codes last up to 90 days. The host can rotate a code at any '
          'time; the old one stops working at once.',
          style: Theme.of(context).textTheme.bodySmall,
        ),
      ],
    );
  }

  Widget _buildPreviewStep(BuildContext context) {
    final preview = _preview!;
    final failure = _failure;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Card(
          child: ListTile(
            // The avatar initial is decoration; left in semantics it
            // merges into the row label as a gibberish prefix
            // ("F\nFriday cards\nHosted by Priya …") for screen
            // readers (#115), as in the lobby, Home and History rows.
            leading: ExcludeSemantics(
              child: CircleAvatar(
                child: Text(
                  preview.title.isEmpty ? '?' : preview.title.characters.first,
                ),
              ),
            ),
            title: Text(preview.title),
            subtitle: preview.subtitle.isEmpty ? null : Text(preview.subtitle),
            trailing: TextButton(
              onPressed: _busy ? null : _editCode,
              child: const Text('Edit code'),
            ),
          ),
        ),
        const SizedBox(height: 16),
        // Live region only while in error, as on the code step
        // (#115).
        Semantics(
          container: true,
          liveRegion: _nameError != null,
          child: TextField(
            controller: _nameController,
            decoration: InputDecoration(
              labelText: 'Your name at this table',
              hintText: 'Your display name',
              errorText: _nameError,
            ),
            textCapitalization: TextCapitalization.words,
            enabled: !_busy,
            onChanged: (_) {
              // Editing the name starts a fresh attempt: a retry must
              // not replay the previous name.
              _pendingRequestId = null;
              if (_nameError != null) setState(() => _nameError = null);
            },
            onSubmitted: (_) => _join(),
          ),
        ),
        if (failure == InviteFailure.unavailable) ...[
          const SizedBox(height: 16),
          const _FailureBanner(
            message:
                'Couldn\u2019t reach Dekki. Your code and name are saved '
                '\u2014 try again.',
          ),
        ],
        const SizedBox(height: 16),
        // Busy status live region, as on the code step (#115).
        Semantics(
          container: _busy,
          liveRegion: _busy,
          label: _busy ? 'Joining\u2026' : null,
          child: FilledButton(
            onPressed: _busy ? null : _join,
            child: _busy
                ? const Text('Joining\u2026')
                : const Text('Join table'),
          ),
        ),
        const SizedBox(height: 8),
        Text(
          'Join as guest \u00b7 sign in later. Signing in later keeps this '
          'table, your seat and your chips.',
          style: Theme.of(context).textTheme.bodySmall,
        ),
      ],
    );
  }

  Widget _buildJoinedStep(BuildContext context) {
    final joined = _joined!;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        // A heading, as on the code step (#115).
        Semantics(
          container: true,
          header: true,
          child: Text(
            'You\u2019re at the table',
            style: Theme.of(context).textTheme.titleMedium,
          ),
        ),
        const SizedBox(height: 8),
        Text(
          'You joined ${joined.title}'
          '${_joinedAs == null ? '' : ' as $_joinedAs'}.',
        ),
        const SizedBox(height: 8),
        Text(
          'Head back Home to see it under Recent tables.',
          style: Theme.of(context).textTheme.bodySmall,
        ),
        const SizedBox(height: 16),
        FilledButton(
          onPressed: () => Navigator.of(context).pop(),
          child: const Text('Done'),
        ),
      ],
    );
  }
}

/// Warning banner for invite failures; the message, not colour alone,
/// carries the state.
class _FailureBanner extends StatelessWidget {
  const _FailureBanner({required this.message});

  final String message;

  @override
  Widget build(BuildContext context) {
    final colors = Theme.of(context).colorScheme;
    return Semantics(
      container: true,
      liveRegion: true,
      child: Container(
        padding: const EdgeInsets.all(12),
        decoration: BoxDecoration(
          color: colors.errorContainer,
          borderRadius: BorderRadius.circular(8),
        ),
        child: Text(message, style: TextStyle(color: colors.onErrorContainer)),
      ),
    );
  }
}
