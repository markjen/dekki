import 'package:dekki/api/gen/dekki/card/v1/common.pb.dart';
import 'package:dekki/api/gen/dekki/card/v1/history.pb.dart';

import 'home_shell.dart';

/// The source Home reads recent tables from.
///
/// This mirrors the `ListMySessions` RPC in `dekki.card.v1` history.
/// Staging/prod wire the live table-service client (#541); the dev
/// flavor uses [FakeRecentTablesSource], whose [SessionSummary] protos
/// are shaped exactly like a `ListMySessionsResponse`.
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
  return RecentTable(
    sessionId: summary.sessionId,
    name: summary.title,
    summary: action,
    status: status,
  );
}

/// A [RecentTablesSource] backed by canned [SessionSummary] values.
///
/// Dev flavor and tests. The summaries use the same titles the mockup
/// shows, so Home renders the same rows the real service returns.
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

/// A [RecentTablesSource] that returns no sessions, for tests and
/// shells wired without a live source.
final class EmptyRecentTablesSource implements RecentTablesSource {
  const EmptyRecentTablesSource();

  @override
  Future<ListMySessionsResponse> listMySessions({int pageSize = 50}) async {
    return ListMySessionsResponse();
  }
}
