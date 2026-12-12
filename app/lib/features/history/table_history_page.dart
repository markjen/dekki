import 'package:dekki/api/gen/dekki/card/v1/history.pb.dart';
import 'package:dekki/core/theme/dekki_theme.dart';
import 'package:fixnum/fixnum.dart';
import 'package:material_ui/material_ui.dart';

import 'hand_replay_page.dart';
import 'history_formatting.dart';
import 'history_source.dart';
import 'history_views.dart';

enum _Section { hands, chips }

/// One table's history: its hands and its chip ledger.
///
/// Hands are grouped by game and date (newest first, as the API
/// returns them); tapping a hand opens the step-through replay.
/// Chips show the running balance — the newest entry's `balanceAfter`
/// is the current balance — with each row's reason and linked hand;
/// tapping a row linked to a hand opens that hand's replay.
class TableHistoryPage extends StatefulWidget {
  const TableHistoryPage({
    required this.source,
    required this.session,
    super.key,
  });

  final HistorySource source;
  final SessionSummary session;

  @override
  State<TableHistoryPage> createState() => _TableHistoryPageState();
}

class _TableHistoryPageState extends State<TableHistoryPage> {
  _Section _section = _Section.hands;

  final _hands = <HandSummary>[];
  String _handsToken = '';
  final _handsSeenTokens = <String>{};
  bool _handsHasMore = true;
  bool _handsLoading = false;
  bool _handsLoadingMore = false;
  Object? _handsError;

  final _entries = <ChipEntry>[];
  String _entriesToken = '';
  final _entriesSeenTokens = <String>{};
  bool _entriesHasMore = true;
  bool _entriesLoading = false;
  bool _entriesLoadingMore = false;
  Object? _entriesError;
  bool _entriesLoaded = false;

  @override
  void initState() {
    super.initState();
    _loadHandsFirstPage();
  }

  String get _sessionId => widget.session.sessionId;

  Future<void> _loadHandsFirstPage() async {
    if (_handsLoading) {
      return;
    }
    setState(() {
      _handsLoading = true;
      _handsError = null;
    });
    try {
      final response = await widget.source.listHands(
        sessionId: _sessionId,
        pageSize: 20,
      );
      if (!mounted) {
        return;
      }
      setState(() {
        _hands
          ..clear()
          ..addAll(response.hands);
        _handsToken = response.nextPageToken;
        _handsSeenTokens.clear();
        _handsHasMore = historyNextPageIsNew(_handsSeenTokens, _handsToken);
      });
    } catch (error) {
      if (!mounted) {
        return;
      }
      setState(() => _handsError = error);
    } finally {
      if (mounted) {
        setState(() => _handsLoading = false);
      }
    }
  }

  Future<void> _loadHandsMore() async {
    if (_handsLoadingMore || !_handsHasMore) {
      return;
    }
    setState(() {
      _handsLoadingMore = true;
      _handsError = null;
    });
    try {
      final response = await widget.source.listHands(
        sessionId: _sessionId,
        pageToken: _handsToken,
        pageSize: 20,
      );
      if (!mounted) {
        return;
      }
      setState(() {
        _hands.addAll(response.hands);
        _handsToken = response.nextPageToken;
        _handsHasMore = historyNextPageIsNew(_handsSeenTokens, _handsToken);
      });
    } catch (error) {
      if (!mounted) {
        return;
      }
      setState(() => _handsError = error);
    } finally {
      if (mounted) {
        setState(() => _handsLoadingMore = false);
      }
    }
  }

  Future<void> _loadEntriesFirstPage() async {
    if (_entriesLoading) {
      return;
    }
    setState(() {
      _entriesLoading = true;
      _entriesError = null;
    });
    try {
      final response = await widget.source.listChipEntries(
        sessionId: _sessionId,
        pageSize: 20,
      );
      if (!mounted) {
        return;
      }
      setState(() {
        _entries
          ..clear()
          ..addAll(response.entries);
        _entriesToken = response.nextPageToken;
        _entriesSeenTokens.clear();
        _entriesHasMore = historyNextPageIsNew(
          _entriesSeenTokens,
          _entriesToken,
        );
        _entriesLoaded = true;
      });
    } catch (error) {
      if (!mounted) {
        return;
      }
      setState(() => _entriesError = error);
    } finally {
      if (mounted) {
        setState(() => _entriesLoading = false);
      }
    }
  }

  Future<void> _loadEntriesMore() async {
    if (_entriesLoadingMore || !_entriesHasMore) {
      return;
    }
    setState(() {
      _entriesLoadingMore = true;
      _entriesError = null;
    });
    try {
      final response = await widget.source.listChipEntries(
        sessionId: _sessionId,
        pageToken: _entriesToken,
        pageSize: 20,
      );
      if (!mounted) {
        return;
      }
      setState(() {
        _entries.addAll(response.entries);
        _entriesToken = response.nextPageToken;
        _entriesHasMore = historyNextPageIsNew(
          _entriesSeenTokens,
          _entriesToken,
        );
      });
    } catch (error) {
      if (!mounted) {
        return;
      }
      setState(() => _entriesError = error);
    } finally {
      if (mounted) {
        setState(() => _entriesLoadingMore = false);
      }
    }
  }

  void _selectSection(_Section section) {
    setState(() => _section = section);
    if (section == _Section.chips && !_entriesLoaded && !_entriesLoading) {
      _loadEntriesFirstPage();
    }
  }

  void _openReplay(HandSummary hand) {
    Navigator.of(context).push<void>(
      MaterialPageRoute(
        builder: (context) => HandReplayPage(
          source: widget.source,
          sessionId: _sessionId,
          handId: hand.handId,
          hand: hand,
        ),
      ),
    );
  }

  void _openReplayById(String handId) {
    Navigator.of(context).push<void>(
      MaterialPageRoute(
        builder: (context) => HandReplayPage(
          source: widget.source,
          sessionId: _sessionId,
          handId: handId,
        ),
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      appBar: AppBar(
        title: Text(widget.session.title),
        bottom: PreferredSize(
          preferredSize: const Size.fromHeight(24),
          child: Padding(
            padding: const EdgeInsets.only(bottom: 8),
            child: Text(
              'History · ${sessionPhaseLabel(widget.session.phase)}',
              style: Theme.of(context).textTheme.bodySmall,
            ),
          ),
        ),
      ),
      body: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Padding(
            padding: const EdgeInsets.fromLTRB(16, 12, 16, 4),
            child: SegmentedButton<_Section>(
              segments: const [
                ButtonSegment(value: _Section.hands, label: Text('Hands')),
                ButtonSegment(value: _Section.chips, label: Text('Chips')),
              ],
              selected: {_section},
              onSelectionChanged: (selected) => _selectSection(selected.single),
            ),
          ),
          Expanded(
            child: switch (_section) {
              _Section.hands => _HandsView(
                sessionId: _sessionId,
                hands: _hands,
                loading: _handsLoading,
                loadingMore: _handsLoadingMore,
                hasMore: _handsHasMore,
                error: _handsError,
                onRetry: _handsToken.isEmpty
                    ? _loadHandsFirstPage
                    : _loadHandsMore,
                onLoadMore: _loadHandsMore,
                onOpenHand: _openReplay,
              ),
              _Section.chips => _ChipsView(
                sessionId: _sessionId,
                entries: _entries,
                hands: _hands,
                loading: _entriesLoading,
                loadingMore: _entriesLoadingMore,
                hasMore: _entriesHasMore,
                error: _entriesError,
                onRetry: _entriesToken.isEmpty
                    ? _loadEntriesFirstPage
                    : _loadEntriesMore,
                onLoadMore: _loadEntriesMore,
                onOpenHand: _openReplayById,
              ),
            },
          ),
        ],
      ),
    );
  }
}

class _HandsView extends StatelessWidget {
  const _HandsView({
    required this.sessionId,
    required this.hands,
    required this.loading,
    required this.loadingMore,
    required this.hasMore,
    required this.error,
    required this.onRetry,
    required this.onLoadMore,
    required this.onOpenHand,
  });

  final String sessionId;
  final List<HandSummary> hands;
  final bool loading;
  final bool loadingMore;
  final bool hasMore;
  final Object? error;
  final VoidCallback onRetry;
  final VoidCallback onLoadMore;
  final ValueChanged<HandSummary> onOpenHand;

  @override
  Widget build(BuildContext context) {
    if (loading) {
      return const Center(
        child: HistoryLoadingIndicator(label: 'Loading hands'),
      );
    }
    if (error != null && hands.isEmpty) {
      return HistoryErrorView(
        error: error!,
        fallbackMessage: _loadError,
        onRetry: onRetry,
      );
    }
    if (hands.isEmpty && !hasMore) {
      return const HistoryEmptyView(message: 'No hands yet.');
    }
    final groups = groupHandsByGameAndDate(hands);
    return ListView(
      key: PageStorageKey<String>('$sessionId-hands'),
      padding: const EdgeInsets.all(16),
      children: [
        for (final group in groups) ...[
          Padding(
            padding: const EdgeInsets.only(top: 8, bottom: 4),
            // A heading, so screen-reader heading navigation can
            // reach each hand group (#115), as in the History
            // sections (#641).
            child: Semantics(
              header: true,
              child: Text(
                handGroupLabel(group),
                style: Theme.of(context).textTheme.titleMedium,
              ),
            ),
          ),
          for (final hand in group.hands)
            Card(
              child: ListTile(
                title: Text('Hand ${hand.handNumber}'),
                subtitle: Text(handResultLabel(hand)),
                trailing: TextButton(
                  onPressed: () => onOpenHand(hand),
                  // Name the hand: a bare "Replay" on every row is
                  // indistinguishable in a list (#115), as with the
                  // Home row actions (#640).
                  child: Text(
                    'Replay',
                    semanticsLabel: 'Replay hand ${hand.handNumber}',
                  ),
                ),
                onTap: () => onOpenHand(hand),
              ),
            ),
        ],
        if (error != null)
          HistoryErrorView(
            error: error!,
            fallbackMessage: _loadError,
            onRetry: onLoadMore,
          )
        else if (hasMore)
          HistoryLoadMoreButton(onPressed: onLoadMore, loading: loadingMore),
      ],
    );
  }
}

class _ChipsView extends StatelessWidget {
  const _ChipsView({
    required this.sessionId,
    required this.entries,
    required this.hands,
    required this.loading,
    required this.loadingMore,
    required this.hasMore,
    required this.error,
    required this.onRetry,
    required this.onLoadMore,
    required this.onOpenHand,
  });

  final String sessionId;
  final List<ChipEntry> entries;
  final List<HandSummary> hands;
  final bool loading;
  final bool loadingMore;
  final bool hasMore;
  final Object? error;
  final VoidCallback onRetry;
  final VoidCallback onLoadMore;
  final ValueChanged<String> onOpenHand;

  @override
  Widget build(BuildContext context) {
    if (loading) {
      return const Center(
        child: HistoryLoadingIndicator(label: 'Loading chip entries'),
      );
    }
    if (error != null && entries.isEmpty) {
      return HistoryErrorView(
        error: error!,
        fallbackMessage: _loadError,
        onRetry: onRetry,
      );
    }
    if (entries.isEmpty && !hasMore) {
      return const HistoryEmptyView(
        message:
            'No chip activity yet.\nGrants, contributions and awards '
            'will appear here.',
      );
    }
    // Entries arrive newest first, so the first row's balanceAfter is the
    // current running balance.
    final handNumbers = {
      for (final hand in hands) hand.handId: hand.handNumber.toInt(),
    };
    return ListView(
      key: PageStorageKey<String>('$sessionId-chips'),
      padding: const EdgeInsets.all(16),
      children: [
        if (entries.isNotEmpty) ...[
          // One stop naming the amount and its unit, as the lobby
          // chip ledger announces its balance (#115).
          Semantics(
            container: true,
            label: chipBalanceSpokenLabel(entries.first.balanceAfter),
            excludeSemantics: true,
            child: Card(
              child: ListTile(
                title: const Text('Balance'),
                trailing: Text(
                  formatChipAmount(entries.first.balanceAfter),
                  style: Theme.of(context).textTheme.titleLarge,
                ),
              ),
            ),
          ),
          const SizedBox(height: 8),
        ],
        for (final entry in entries)
          _ChipRow(
            entry: entry,
            handNumber: entry.hasHandId() ? handNumbers[entry.handId] : null,
            onOpenHand: onOpenHand,
          ),
        if (error != null)
          HistoryErrorView(
            error: error!,
            fallbackMessage: _loadError,
            onRetry: onLoadMore,
          )
        else if (hasMore)
          HistoryLoadMoreButton(onPressed: onLoadMore, loading: loadingMore),
      ],
    );
  }
}

class _ChipRow extends StatelessWidget {
  const _ChipRow({
    required this.entry,
    required this.handNumber,
    required this.onOpenHand,
  });

  final ChipEntry entry;
  final int? handNumber;
  final ValueChanged<String> onOpenHand;

  @override
  Widget build(BuildContext context) {
    final delta = formatChipDelta(entry.delta);
    final isPositive = entry.delta > Int64.ZERO;
    final title = chipEntryTitle(entry, handNumber: handNumber);
    final actor = chipEntryActorLabel(entry);
    final subtitle = [
      chipKindLabel(entry.kind),
      ?actor,
      'Balance ${formatChipAmount(entry.balanceAfter)}',
    ].join(' · ');
    final row = ListTile(
      title: Text(title),
      subtitle: Text(subtitle),
      trailing: Text(
        delta,
        style: Theme.of(context).textTheme.titleMedium?.copyWith(
          color: isPositive
              ? context.dekkiColors.positive
              : entry.delta < Int64.ZERO
              ? Theme.of(context).colorScheme.error
              : null,
        ),
      ),
      onTap: entry.hasHandId() ? () => onOpenHand(entry.handId) : null,
    );
    // One stop per row (#115): the visible fragments carry the
    // delta's direction by sign and color alone and never name the
    // chips unit, so the row reads as one spoken label — title, kind
    // and actor, the change in words, the balance after — as the
    // lobby chip ledger reads the same rows. A linked row stays a
    // button: excluding the tile's semantics drops its tap action, so
    // this node carries the button flag, enabled state and tap
    // itself, plus the hint that tapping leaves the ledger for that
    // hand's replay (as with the Settings browser links, #639). The
    // hand number is only known when the hand is in the loaded hands.
    final linked = entry.hasHandId();
    return Semantics(
      container: true,
      label: chipEntrySpokenLabel(entry, handNumber: handNumber),
      excludeSemantics: true,
      button: linked,
      enabled: linked ? true : null,
      hint: linked
          ? (handNumber != null
                ? 'Opens hand $handNumber replay'
                : 'Opens hand replay')
          : null,
      onTap: linked ? () => onOpenHand(entry.handId) : null,
      child: row,
    );
  }
}

const _loadError = "Couldn't load this table's history.";
