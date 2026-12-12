import 'package:dekki/api/gen/dekki/card/v1/history.pb.dart';
import 'package:material_ui/material_ui.dart';

import 'history_formatting.dart';
import 'history_source.dart';
import 'history_views.dart';
import 'table_history_page.dart';

/// The History tab: the viewer's tables, resumable and archived.
///
/// Loads `ListMySessions` page by page through [HistorySource]. Tapping a
/// table opens its hands and chip ledger in [TableHistoryPage].
class HistoryPage extends StatefulWidget {
  const HistoryPage({required this.source, super.key});

  final HistorySource source;

  @override
  State<HistoryPage> createState() => _HistoryPageState();
}

class _HistoryPageState extends State<HistoryPage> {
  static const _loadError = "Couldn't load your tables.";

  final _sessions = <SessionSummary>[];
  String _nextPageToken = '';
  final _seenPageTokens = <String>{};
  bool _hasMore = true;
  bool _loading = false;
  bool _loadingMore = false;
  Object? _error;

  @override
  void initState() {
    super.initState();
    _loadFirstPage();
  }

  Future<void> _loadFirstPage() async {
    if (_loading) {
      return;
    }
    setState(() {
      _loading = true;
      _error = null;
    });
    try {
      final response = await widget.source.listMySessions(pageSize: 20);
      if (!mounted) {
        return;
      }
      setState(() {
        _sessions
          ..clear()
          ..addAll(response.sessions);
        _nextPageToken = response.nextPageToken;
        _seenPageTokens.clear();
        _hasMore = historyNextPageIsNew(_seenPageTokens, _nextPageToken);
      });
    } catch (error) {
      if (!mounted) {
        return;
      }
      setState(() => _error = error);
    } finally {
      if (mounted) {
        setState(() => _loading = false);
      }
    }
  }

  Future<void> _loadMore() async {
    if (_loadingMore || !_hasMore) {
      return;
    }
    setState(() {
      _loadingMore = true;
      _error = null;
    });
    try {
      final response = await widget.source.listMySessions(
        pageToken: _nextPageToken,
        pageSize: 20,
      );
      if (!mounted) {
        return;
      }
      setState(() {
        _sessions.addAll(response.sessions);
        _nextPageToken = response.nextPageToken;
        _hasMore = historyNextPageIsNew(_seenPageTokens, _nextPageToken);
      });
    } catch (error) {
      if (!mounted) {
        return;
      }
      setState(() => _error = error);
    } finally {
      if (mounted) {
        setState(() => _loadingMore = false);
      }
    }
  }

  void _openTable(SessionSummary session) {
    Navigator.of(context).push<void>(
      MaterialPageRoute(
        builder: (context) =>
            TableHistoryPage(source: widget.source, session: session),
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    if (_loading) {
      return const Center(
        child: HistoryLoadingIndicator(label: 'Loading tables'),
      );
    }
    if (_error != null && _sessions.isEmpty) {
      return HistoryErrorView(
        error: _error!,
        fallbackMessage: _loadError,
        onRetry: _nextPageToken.isEmpty ? _loadFirstPage : _loadMore,
      );
    }
    if (_sessions.isEmpty && !_hasMore) {
      return const HistoryEmptyView(
        message: 'No tables yet.\nTables you join will appear here.',
      );
    }
    // The API returns sessions in session-ID order; each section
    // shows newest activity first (see sortSessionsByRecency).
    final sorted = sortSessionsByRecency(_sessions);
    final resumable = sorted.where(sessionIsResumable).toList();
    final archived = sorted
        .where((session) => !sessionIsResumable(session))
        .toList();
    return ListView(
      padding: const EdgeInsets.all(16),
      children: [
        if (resumable.isNotEmpty) ...[
          const _SectionHeader(label: 'Resumable'),
          for (final session in resumable)
            _TableRow(session: session, onOpen: _openTable),
        ],
        if (archived.isNotEmpty) ...[
          const _SectionHeader(label: 'Archived'),
          for (final session in archived)
            _TableRow(session: session, onOpen: _openTable),
        ],
        if (_error != null)
          Padding(
            padding: const EdgeInsets.only(top: 8),
            child: HistoryErrorView(
              error: _error!,
              fallbackMessage: _loadError,
              onRetry: _loadMore,
            ),
          )
        else if (_hasMore)
          HistoryLoadMoreButton(onPressed: _loadMore, loading: _loadingMore),
      ],
    );
  }
}

class _SectionHeader extends StatelessWidget {
  const _SectionHeader({required this.label});

  final String label;

  @override
  Widget build(BuildContext context) {
    return Padding(
      padding: const EdgeInsets.only(top: 8, bottom: 4),
      // A heading, so screen-reader heading navigation can reach
      // each section (#115), as in Settings (#639).
      child: Semantics(
        header: true,
        child: Text(label, style: Theme.of(context).textTheme.titleMedium),
      ),
    );
  }
}

class _TableRow extends StatelessWidget {
  const _TableRow({required this.session, required this.onOpen});

  final SessionSummary session;
  final ValueChanged<SessionSummary> onOpen;

  @override
  Widget build(BuildContext context) {
    final updated = sessionUpdatedAt(session);
    final subtitle = [
      sessionPhaseLabel(session.phase),
      if (updated != null) formatHistoryDate(updated),
    ].join(' · ');
    return Card(
      child: ListTile(
        // The avatar initial is decoration; left in semantics it
        // merges into the row label as a gibberish prefix
        // ("F\nFriday cards\nIn progress") for screen readers
        // (#115), as in the lobby and Home rows.
        leading: ExcludeSemantics(
          child: CircleAvatar(
            child: Text(
              session.title.isEmpty ? '?' : session.title.characters.first,
            ),
          ),
        ),
        title: Text(session.title),
        subtitle: Text(subtitle),
        trailing: const Icon(Icons.chevron_right),
        onTap: () => onOpen(session),
      ),
    );
  }
}
