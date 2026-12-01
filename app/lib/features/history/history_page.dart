import 'package:dekki/api/gen/dekki/card/v1/history.pb.dart';
import 'package:material_ui/material_ui.dart';

import 'history_formatting.dart';
import 'history_source.dart';
import 'history_views.dart';
import 'table_history_page.dart';

/// The History tab: the viewer's tables, resumable and archived.
///
/// Loads `ListMySessions` page by page (see [HistorySource] for the
/// seam: the RPC is unimplemented server-side until #257, so outside the
/// dev flavor this screen shows its error state). Tapping a table opens
/// its hands and chip ledger in [TableHistoryPage].
class HistoryPage extends StatefulWidget {
  const HistoryPage({required this.source, super.key});

  final HistorySource source;

  @override
  State<HistoryPage> createState() => _HistoryPageState();
}

class _HistoryPageState extends State<HistoryPage> {
  final _sessions = <SessionSummary>[];
  String _nextPageToken = '';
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
        _hasMore = response.nextPageToken.isNotEmpty;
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
        _hasMore = response.nextPageToken.isNotEmpty;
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
      return const Center(child: CircularProgressIndicator());
    }
    if (_error != null && _sessions.isEmpty) {
      return HistoryErrorView(
        message: _errorMessage(_error!),
        onRetry: _loadFirstPage,
      );
    }
    if (_sessions.isEmpty) {
      return const HistoryEmptyView(
        message: 'No tables yet.\nTables you join will appear here.',
      );
    }
    final resumable = _sessions.where(sessionIsResumable).toList();
    final archived = _sessions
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
              message: _errorMessage(_error!),
              onRetry: _loadMore,
            ),
          )
        else if (_hasMore)
          HistoryLoadMoreButton(onPressed: _loadMore, loading: _loadingMore),
      ],
    );
  }

  String _errorMessage(Object error) {
    if (error is HistoryUnavailable) {
      return error.message;
    }
    return "Couldn't load your tables.";
  }
}

class _SectionHeader extends StatelessWidget {
  const _SectionHeader({required this.label});

  final String label;

  @override
  Widget build(BuildContext context) {
    return Padding(
      padding: const EdgeInsets.only(top: 8, bottom: 4),
      child: Text(label, style: Theme.of(context).textTheme.titleMedium),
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
        leading: CircleAvatar(
          child: Text(
            session.title.isEmpty ? '?' : session.title.characters.first,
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
