/// Create table: name or default, Online or Nearby, then the invite (#81).
///
/// Follows the mockup in `docs/ui-design.md` ("Create table") and
/// `docs/user-flows.md`: the game and its settings are picked in the lobby
/// (#87), not here — creating lands on the share invite with Copy code and
/// a QR code. An online failure keeps the entered values for retry. The
/// Nearby path is wired in #31, so choosing Nearby explains that and
/// offers Online instead of pretending to pair.
///
/// The host's display name is optional here; it is the `display_name` of
/// `CreateSession` and the "you" row on the share screen.
library;

import 'package:material_ui/material_ui.dart';

import '../join/invite_resolution.dart';
import '../join/share_invite_page.dart';
import '../lobby/report_name_validation.dart';

/// Default table title when the name is left blank.
const defaultTableTitle = 'Dekki table';

/// Creates a table and lands on its share invite.
///
/// [tableCreator] defaults to [UnavailableInviteServices]; the app wires
/// the dev fake in the dev flavor and the table-service client once #73
/// lands.
class CreateTablePage extends StatefulWidget {
  const CreateTablePage({
    this.tableCreator = const UnavailableInviteServices(),
    super.key,
  });

  final TableCreator tableCreator;

  @override
  State<CreateTablePage> createState() => _CreateTablePageState();
}

class _CreateTablePageState extends State<CreateTablePage> {
  final _nameController = TextEditingController();
  final _hostNameController = TextEditingController();
  TableMode _mode = TableMode.online;
  bool _busy = false;
  bool _failed = false;
  bool _nearbyUnavailable = false;
  String? _titleError;
  String? _hostNameError;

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
    // Client-side mirror of the server name rules (#71): the same
    // rejection the server would return, before anything is sent. A
    // blank title falls back to the default, and a blank host name is
    // optional, so neither is validated.
    final title = validateNameOrNull(NameKind.tableTitle, _nameController.text);
    final hostName = validateNameOrNull(
      NameKind.displayName,
      _hostNameController.text,
    );
    setState(() {
      _titleError = title;
      _hostNameError = hostName;
    });
    if (_titleError != null || _hostNameError != null) return;
    if (_mode == TableMode.nearby) {
      // Nearby pairing lands with #31; say so instead of failing.
      setState(() => _nearbyUnavailable = true);
      return;
    }
    setState(() {
      _busy = true;
      _failed = false;
      _nearbyUnavailable = false;
    });
    try {
      final created = await widget.tableCreator.createTable(
        title: _title,
        mode: _mode,
        displayName: _hostNameController.text.trim(),
      );
      if (!mounted) return;
      setState(() => _busy = false);
      final hostName = _hostNameController.text.trim();
      await Navigator.of(context).pushReplacement<void, void>(
        MaterialPageRoute(
          builder: (context) => ShareInvitePage(
            tableTitle: created.title,
            canonicalCode: created.joinCode,
            hostName: hostName.isEmpty ? null : hostName,
          ),
        ),
      );
    } on InviteException {
      if (!mounted) return;
      // Any creation failure keeps the entered values for retry.
      setState(() {
        _busy = false;
        _failed = true;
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
              TextField(
                controller: _nameController,
                decoration: InputDecoration(
                  labelText: 'Table name',
                  hintText: 'Friday cards',
                  errorText: _titleError,
                ),
                textCapitalization: TextCapitalization.words,
                enabled: !_busy,
                onChanged: (_) {
                  if (_titleError != null) {
                    setState(() => _titleError = null);
                  }
                },
                onSubmitted: (_) => _create(),
              ),
              const SizedBox(height: 16),
              Text('Where', style: Theme.of(context).textTheme.titleMedium),
              const SizedBox(height: 8),
              SegmentedButton<TableMode>(
                segments: const [
                  ButtonSegment(value: TableMode.online, label: Text('Online')),
                  ButtonSegment(value: TableMode.nearby, label: Text('Nearby')),
                ],
                selected: {_mode},
                onSelectionChanged: (selection) {
                  setState(() {
                    _mode = selection.single;
                    _nearbyUnavailable = false;
                    _failed = false;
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
              TextField(
                controller: _hostNameController,
                decoration: InputDecoration(
                  labelText: 'Your name at this table',
                  hintText: 'Your display name',
                  errorText: _hostNameError,
                ),
                textCapitalization: TextCapitalization.words,
                enabled: !_busy,
                onChanged: (_) {
                  if (_hostNameError != null) {
                    setState(() => _hostNameError = null);
                  }
                },
                onSubmitted: (_) => _create(),
              ),
              if (_nearbyUnavailable) ...[
                const SizedBox(height: 16),
                const _CreateNote(
                  message:
                      'Nearby tables arrive with #31. Choose Online for '
                      'now.',
                ),
              ],
              if (_failed) ...[
                const SizedBox(height: 16),
                const _CreateNote(
                  message:
                      'Couldn\u2019t reach Dekki. Your table name and '
                      'choices are saved \u2014 try again.',
                ),
              ],
              const SizedBox(height: 16),
              FilledButton(
                onPressed: _busy ? null : _create,
                child: _busy
                    ? const Text('Creating\u2026')
                    : Text(_failed ? 'Try again' : 'Create table'),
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
  final noun = kind == NameKind.tableTitle ? 'table name' : 'display name';
  return switch (rejection) {
    NameRejection.empty => 'Enter a $noun.',
    NameRejection.tooLong => 'Keep it under ${kind.maxChars} characters.',
    NameRejection.invalidCharacter => 'Remove invisible or control characters.',
    NameRejection.confusable =>
      'Mixing lookalike letters from another alphabet isn\u2019t allowed.',
    NameRejection.blockedWord => 'That word isn\u2019t allowed in a $noun.',
    NameRejection.reservedWord =>
      'That name looks like Dekki or support \u2014 pick another.',
  };
}

/// Plain note for create-flow states; the message carries the state.
class _CreateNote extends StatelessWidget {
  const _CreateNote({required this.message});

  final String message;

  @override
  Widget build(BuildContext context) {
    return Container(
      padding: const EdgeInsets.all(12),
      decoration: BoxDecoration(
        color: Theme.of(context).colorScheme.surfaceContainerHighest,
        borderRadius: BorderRadius.circular(8),
      ),
      child: Text(message),
    );
  }
}
