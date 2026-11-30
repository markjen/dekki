import 'package:dekki/api/gen/dekki/card/v1/common.pb.dart';
import 'package:dekki/api/gen/dekki/card/v1/history.pb.dart';
import 'package:dekki/features/home/home_shell.dart';
import 'package:dekki/features/home/recent_tables.dart';
import 'package:flutter_test/flutter_test.dart';

void main() {
  test('maps ListMySessions phases onto Home row states', () {
    expect(
      recentTableFromSummary(
        SessionSummary(
          sessionId: 'a',
          title: 'Friday cards',
          phase: Phase.PHASE_PLAYING,
        ),
      ),
      isA<RecentTable>()
          .having((t) => t.name, 'name', 'Friday cards')
          .having((t) => t.status, 'status', RecentTableStatus.inHand),
    );
    expect(
      recentTableFromSummary(
        SessionSummary(
          sessionId: 'b',
          title: 'Sunday Hearts',
          phase: Phase.PHASE_BETWEEN_HANDS,
        ),
      ).status,
      RecentTableStatus.waiting,
    );
    expect(
      recentTableFromSummary(
        SessionSummary(
          sessionId: 'c',
          title: 'Family Big Two',
          phase: Phase.PHASE_ARCHIVED,
        ),
      ).status,
      RecentTableStatus.finished,
    );
    // An unspecified phase has no known state; treat it as waiting.
    expect(
      recentTableFromSummary(SessionSummary(sessionId: 'd', title: 'Unknown'))
          .status,
      RecentTableStatus.waiting,
    );
  });

  test('fake source returns ListMySessions-shaped example sessions', () async {
    final response = await FakeRecentTablesSource().listMySessions();
    expect(response.sessions.map((s) => s.title), [
      'Friday cards',
      'Sunday Hearts',
      'Family Big Two',
    ]);
    expect(response.sessions.map((s) => s.phase), [
      Phase.PHASE_PLAYING,
      Phase.PHASE_BETWEEN_HANDS,
      Phase.PHASE_ARCHIVED,
    ]);
  });

  test('fake source honours pageSize', () async {
    final response = await FakeRecentTablesSource().listMySessions(pageSize: 2);
    expect(response.sessions, hasLength(2));
  });

  test('empty source returns no sessions', () async {
    final response = await const EmptyRecentTablesSource().listMySessions();
    expect(response.sessions, isEmpty);
  });
}
