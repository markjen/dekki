import 'package:dekki/api/gen/dekki/card/v1/common.pb.dart';
import 'package:dekki/api/gen/dekki/card/v1/history.pb.dart';

import 'home_shell.dart';

/// The source Home reads recent tables from.
///
/// This mirrors the `ListMySessions` RPC in `dekki.card.v1` history: the
/// sync layer (#67) owns the transport, so until the table service (#73)
/// lands, features use a fake implementation of this interface. The fake
/// returns [SessionSummary] protos shaped exactly like a
/// `ListMySessionsResponse`, so swapping in the real call is a one-line
/// change in [DekkiApp].
abstract interface class RecentTablesSource {
  Future<ListMySessionsResponse> listMySessions({int pageSize = 50});
}

/// Maps a [SessionSummary] from `ListMySessions` onto the Home row model.
///
/// The service summary carries no game or hand detail, so the row subtitle
/// is derived from the session phase only.
RecentTable recentTableFromSummary(SessionSummary summary) {
  final status = switch (summary.phase) {
    Phase.PHASE_PLAYING => RecentTableStatus.inHand,
    Phase.PHASE_ARCHIVED => RecentTableStatus.finished,
    _ => RecentTableStatus.waiting,
  };
  final action = switch (status) {
    RecentTableStatus.inHand => 'In progress',
    RecentTableStatus.waiting => 'Waiting for host',
    RecentTableStatus.finished => 'Finished',
  };
  return RecentTable(name: summary.title, summary: action, status: status);
}

/// A [RecentTablesSource] backed by canned [SessionSummary] values.
///
/// Used until the table service lands (#73). The summaries use the same
/// titles the mockup shows, so Home renders the same rows the real service
/// will return once it is wired in.
final class FakeRecentTablesSource implements RecentTablesSource {
  FakeRecentTablesSource([List<SessionSummary>? sessions])
    : _sessions = sessions ?? _exampleSessions;

  final List<SessionSummary> _sessions;

  static final _exampleSessions = [
    SessionSummary(
      sessionId: 'friday-cards',
      title: 'Friday cards',
      phase: Phase.PHASE_PLAYING,
    ),
    SessionSummary(
      sessionId: 'sunday-hearts',
      title: 'Sunday Hearts',
      phase: Phase.PHASE_BETWEEN_HANDS,
    ),
    SessionSummary(
      sessionId: 'family-big-two',
      title: 'Family Big Two',
      phase: Phase.PHASE_ARCHIVED,
    ),
  ];

  @override
  Future<ListMySessionsResponse> listMySessions({int pageSize = 50}) async {
    return ListMySessionsResponse(sessions: _sessions.take(pageSize));
  }
}

/// A [RecentTablesSource] that returns no sessions.
///
/// Used outside the dev flavor until the table service lands: Home must not
/// show fake tables in production builds.
final class EmptyRecentTablesSource implements RecentTablesSource {
  const EmptyRecentTablesSource();

  @override
  Future<ListMySessionsResponse> listMySessions({int pageSize = 50}) async {
    return ListMySessionsResponse();
  }
}

/// A [RecentTablesSource] that always fails, for error-state tests.
final class FailingRecentTablesSource implements RecentTablesSource {
  const FailingRecentTablesSource();

  @override
  Future<ListMySessionsResponse> listMySessions({int pageSize = 50}) {
    return Future.error(StateError('ListMySessions unavailable'));
  }
}
