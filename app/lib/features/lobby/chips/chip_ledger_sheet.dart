/// Member chip ledger sheet: awards, refunds and host adjustments for
/// one member, from `ListChipEntries` (#100, over the #86 history APIs).
///
/// Renders the "Out of chips" mockup (`docs/ui-mockups`, "Table &
/// chips") and `docs/user-flows.md` ("Stack setup and betting"): between
/// hands a member sees their awards and refunds and taps their balance
/// for these ledger rows. A zero stack says what to do next to the
/// balance: only the host can add chips, between hands.
///
/// The server filters `ListChipEntries` to the viewer's own ledger, so
/// this sheet shows one member's rows only — the viewer themself. Each
/// row carries the signed change and the balance after it; host
/// adjustments carry the host's reason, contributions and refunds name
/// the hand they belong to.
///
/// The sheet loads its own rows through [ChipLedgerSource] so it can be
/// pumped in tests with canned entries; the Connect implementation lives
/// in `chip_ledger_client.dart`. The "Ask the host for chips" action in
/// the mockup has no wire command — there is no chip-request API — so
/// this sheet shows the note and not a dead button; see `README.md` in
/// this directory.
library;

import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../../api/gen/dekki/card/v1/history.pb.dart';
import '../../../core/core.dart';
import '../lobby_view_model.dart';
import 'chip_adjustment.dart';

/// Loads one member's ledger rows, newest first, for [sessionId].
/// Implemented by `fetchChipEntries` in `chip_ledger_client.dart`.
typedef ChipLedgerSource = Future<List<ChipEntry>> Function(String sessionId);

/// Presents one member's chip ledger.
///
/// Pumps directly in tests; [showChipLedgerSheet] opens it as a modal
/// bottom sheet.
class ChipLedgerSheet extends StatefulWidget {
  const ChipLedgerSheet({
    required this.sessionId,
    required this.memberName,
    required this.balance,
    required this.source,
    this.memberNames = const {},
    this.onClose,
    super.key,
  });

  /// Session the rows belong to.
  final String sessionId;

  /// Whose ledger this is (usually the viewer).
  final String memberName;

  /// Current stack, from the session view.
  final int balance;

  /// Loads the rows. Called once on open and again on retry.
  final ChipLedgerSource source;

  /// Display names by member id, for naming the acting leader on host
  /// adjustments. Unknown actors are shown without a name.
  final Map<String, String> memberNames;

  /// Called from the Close button. Defaults to popping the route.
  final VoidCallback? onClose;

  @override
  State<ChipLedgerSheet> createState() => _ChipLedgerSheetState();
}

class _ChipLedgerSheetState extends State<ChipLedgerSheet> {
  var _loading = false;
  var _failed = false;
  var _entries = const <ChipEntry>[];

  @override
  void initState() {
    super.initState();
    unawaited(_load());
  }

  Future<void> _load() async {
    if (_loading) return;
    setState(() {
      _loading = true;
      _failed = false;
    });
    try {
      final entries = await widget.source(widget.sessionId);
      if (!mounted) return;
      setState(() {
        _entries = entries;
        _loading = false;
      });
    } catch (_) {
      if (!mounted) return;
      setState(() {
        _failed = true;
        _loading = false;
      });
    }
  }

  @override
  Widget build(BuildContext context) {
    return SingleChildScrollView(
      child: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          _balanceHeader(context),
          if (widget.balance == 0) ...[
            const SizedBox(height: 12),
            const DekkiStatusBanner(
              message:
                  'You’re out of chips. Only the host can add chips, '
                  'between hands.',
            ),
          ],
          const SizedBox(height: 16),
          if (_loading)
            const Center(
              child: CircularProgressIndicator(
                semanticsLabel: 'Loading chip ledger',
              ),
            )
          else if (_failed) ...[
            Semantics(
              container: true,
              liveRegion: true,
              child: const Text('Couldn’t load the ledger.'),
            ),
            const SizedBox(height: 8),
            FilledButton.tonal(
              key: const ValueKey('chip-ledger-retry'),
              onPressed: () => unawaited(_load()),
              child: const Text('Retry'),
            ),
          ] else if (_entries.isEmpty)
            const Text('No chip entries yet.')
          else
            for (final entry in _entries) _entryRow(context, entry),
        ],
      ),
    );
  }

  Widget _balanceHeader(BuildContext context) {
    final textTheme = Theme.of(context).textTheme;
    final scheme = Theme.of(context).colorScheme;
    // One stop naming the amount and its unit, not "Balance" and a
    // bare number as separate stops (#115).
    return Semantics(
      container: true,
      label: 'Balance: ${_spokenChips(widget.balance)}',
      excludeSemantics: true,
      child: Row(
        children: [
          Expanded(
            child: Text(
              'Balance',
              style: textTheme.bodyMedium?.copyWith(
                color: scheme.onSurfaceVariant,
                fontWeight: FontWeight.w500,
              ),
            ),
          ),
          Text(
            formatChips(widget.balance),
            style: DekkiTheme.tabular(
              textTheme.titleMedium?.copyWith(fontWeight: FontWeight.w700),
            ),
          ),
        ],
      ),
    );
  }

  Widget _entryRow(BuildContext context, ChipEntry entry) {
    final textTheme = Theme.of(context).textTheme;
    final scheme = Theme.of(context).colorScheme;
    final delta = entry.delta.toInt();
    final title = chipEntryKindLabel(entry.kind);
    final subtitle = StringBuffer(entry.reason);
    if (entry.hasHandId() && entry.handId.isNotEmpty) {
      subtitle.write(' · Hand ${entry.handId}');
    }
    final actor = entry.hasActorMemberId()
        ? widget.memberNames[entry.actorMemberId]
        : null;
    if (actor != null && actor.isNotEmpty) {
      subtitle.write(' · by $actor');
    }
    // One stop per row (#115): kind, reason/hand/actor, the change in
    // words — direction must not ride on the delta's sign alone — and
    // the balance after it, each amount named in chips. The visible
    // fragments below are excluded so they are not read again.
    final spokenSubtitle = subtitle
        .toString()
        .trim()
        .replaceFirst(RegExp(r'^·\s*'), '')
        .replaceFirst(RegExp(r'\.$'), '');
    final spokenChange = switch (delta) {
      > 0 => 'Added ${_spokenChips(delta)}',
      < 0 => 'Removed ${_spokenChips(-delta)}',
      _ => 'No chips added or removed',
    };
    final spokenLabel = [
      title,
      if (spokenSubtitle.isNotEmpty) spokenSubtitle,
      spokenChange,
      'Balance after: ${_spokenChips(entry.balanceAfter.toInt())}',
    ].join('. ');
    return Semantics(
      container: true,
      label: '$spokenLabel.',
      excludeSemantics: true,
      child: ListTile(
        key: ValueKey('chip-ledger-entry-${entry.entryId}'),
        contentPadding: EdgeInsets.zero,
        // Three lines: the kind, the reason line, and the balance after.
        // The balance sits in the subtitle, not stacked under the delta:
        // a two-line trailing column overflows the tile at 2x text scale.
        isThreeLine: true,
        title: Text(title),
        subtitle: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Text(subtitle.toString()),
            Text(
              'Balance ${formatChips(entry.balanceAfter.toInt())}',
              style: textTheme.bodySmall?.copyWith(
                color: scheme.onSurfaceVariant,
              ),
            ),
          ],
        ),
        trailing: Text(
          formatSignedChips(delta),
          style: DekkiTheme.tabular(
            textTheme.bodyMedium?.copyWith(fontWeight: FontWeight.w700),
          ),
        ),
      ),
    );
  }
}

/// Opens one member's chip ledger as a modal bottom sheet.
Future<void> showChipLedgerSheet({
  required BuildContext context,
  required String sessionId,
  required String memberName,
  required int balance,
  required ChipLedgerSource source,
  Map<String, String> memberNames = const {},
}) {
  return showDekkiBottomSheet<void>(
    context: context,
    title: '$memberName’s chips',
    subtitle: 'Ledger · newest first',
    // The shell's Column gives the scroll view the space left after
    // laying out the header and insets.
    bodyBuilder: (_) => Flexible(
      child: ChipLedgerSheet(
        sessionId: sessionId,
        memberName: memberName,
        balance: balance,
        source: source,
        memberNames: memberNames,
      ),
    ),
  );
}

/// A chip amount as a screen reader should hear it, unit included and
/// singularised: "1 chip", "1,150 chips".
String _spokenChips(int amount) =>
    '${formatChips(amount)} ${amount == 1 ? 'chip' : 'chips'}';
