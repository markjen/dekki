import 'package:material_ui/material_ui.dart';

import 'history_source.dart';

/// Records [nextPageToken] in [seenPageTokens] and reports whether
/// another page can be followed.
///
/// An empty token ends pagination. A token the list has already seen
/// also ends it: following the same token again would refetch the
/// same page and append its rows as duplicates, with Load more never
/// clearing. The rows already loaded stay on screen. (The replay
/// loader, which fetches every page before showing anything, errors
/// on a repeated token instead.)
bool historyNextPageIsNew(Set<String> seenPageTokens, String nextPageToken) {
  return nextPageToken.isNotEmpty && seenPageTokens.add(nextPageToken);
}

/// Shared empty/error/load-more views for the History screens.
///
/// Every paginated list in this feature renders one of these three
/// states alongside its rows: an empty state when the API returns no
/// rows, an error state with a retry button for load errors, and a
/// "Load more" button while the server reports another page.
class HistoryEmptyView extends StatelessWidget {
  const HistoryEmptyView({required this.message, super.key});

  final String message;

  @override
  Widget build(BuildContext context) {
    return Center(
      child: Padding(
        padding: const EdgeInsets.all(24),
        // A live region, like the loading and error states (#115):
        // the empty state replaces the loading indicator when the
        // async load resolves, so a screen reader must be told the
        // list is empty rather than left waiting on "Loading…".
        child: Semantics(
          container: true,
          liveRegion: true,
          child: Text(
            message,
            textAlign: TextAlign.center,
            style: Theme.of(context).textTheme.bodyLarge,
          ),
        ),
      ),
    );
  }
}

class HistoryErrorView extends StatelessWidget {
  const HistoryErrorView({
    required this.error,
    required this.fallbackMessage,
    required this.onRetry,
    super.key,
  });

  final Object error;
  final String fallbackMessage;
  final VoidCallback onRetry;

  @override
  Widget build(BuildContext context) {
    final failure = error;
    return Center(
      child: Padding(
        padding: const EdgeInsets.all(24),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            Semantics(
              container: true,
              liveRegion: true,
              child: Text(
                failure is HistoryUnavailable
                    ? failure.message
                    : fallbackMessage,
                textAlign: TextAlign.center,
                style: Theme.of(context).textTheme.bodyLarge,
              ),
            ),
            if (failure is! HistoryUnavailable) ...[
              const SizedBox(height: 12),
              FilledButton(onPressed: onRetry, child: const Text('Retry')),
            ],
          ],
        ),
      ),
    );
  }
}

class HistoryLoadingIndicator extends StatelessWidget {
  const HistoryLoadingIndicator({required this.label, super.key});

  final String label;

  @override
  Widget build(BuildContext context) {
    return Semantics(
      container: true,
      liveRegion: true,
      label: label,
      excludeSemantics: true,
      child: const CircularProgressIndicator(),
    );
  }
}

class HistoryLoadMoreButton extends StatelessWidget {
  const HistoryLoadMoreButton({
    required this.onPressed,
    required this.loading,
    super.key,
  });

  final VoidCallback onPressed;
  final bool loading;

  @override
  Widget build(BuildContext context) {
    return Padding(
      padding: const EdgeInsets.symmetric(vertical: 8),
      child: Center(
        child: loading
            ? const HistoryLoadingIndicator(label: 'Loading more history')
            : OutlinedButton(
                onPressed: onPressed,
                child: const Text('Load more'),
              ),
      ),
    );
  }
}
