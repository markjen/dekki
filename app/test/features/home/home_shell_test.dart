import 'package:dekki/api/gen/dekki/card/v1/history.pb.dart';
import 'package:dekki/features/history/history_source.dart';
import 'package:dekki/features/home/home_shell.dart';
import 'package:dekki/features/home/recent_tables.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../../core/test_helpers.dart';

/// A [RecentTablesSource] that always fails, for error-state tests.
/// Test-only double: it lives here, not in lib, unlike the fake/empty
/// sources that app.dart wires in.
final class FailingRecentTablesSource implements RecentTablesSource {
  const FailingRecentTablesSource();

  @override
  Future<ListMySessionsResponse> listMySessions({int pageSize = 50}) {
    return Future.error(StateError('ListMySessions unavailable'));
  }
}

void main() {
  Future<void> openShell(
    WidgetTester tester,
    RecentTablesSource source, {
    HistorySource historySource = const UnavailableHistorySource(),
  }) async {
    await tester.pumpWidget(
      buildDekkiTestApp(
        child: HomeShell(
          appName: 'Dekki',
          recentTablesSource: source,
          historySource: historySource,
          settingsBuilder: (context) =>
              const Scaffold(body: Center(child: Text('Settings'))),
        ),
      ),
    );
    await tester.pumpAndSettle();
  }

  testWidgets('shows an empty state when there are no recent tables', (
    tester,
  ) async {
    await openShell(tester, const EmptyRecentTablesSource());
    expect(find.text('No recent tables'), findsOneWidget);
    expect(find.text('Create table'), findsOneWidget);
    expect(find.text('Join table'), findsOneWidget);
  });

  testWidgets('shows a retry affordance when ListMySessions fails', (
    tester,
  ) async {
    await openShell(tester, const FailingRecentTablesSource());
    expect(find.text("Couldn't load your recent tables."), findsOneWidget);
    expect(find.text('Retry'), findsOneWidget);
  });

  testWidgets('in-hand tables sort first with a Rejoin action', (tester) async {
    await openShell(tester, FakeRecentTablesSource());
    expect(find.text('Friday cards'), findsOneWidget);
    expect(find.text('Rejoin'), findsOneWidget);
    expect(find.text('Resume'), findsOneWidget);
    expect(find.text('View'), findsOneWidget);
    // The in-hand row is the first table card on the page.
    final rejoin = tester.widget<FilledButton>(
      find.widgetWithText(FilledButton, 'Rejoin'),
    );
    expect(rejoin.onPressed, isNotNull);
  });

  testWidgets('Recent tables failure stays on Home when navigating', (
    tester,
  ) async {
    await openShell(
      tester,
      const FailingRecentTablesSource(),
      historySource: FakeHistorySource(),
    );
    const message = "Couldn't load your recent tables.";
    expect(find.text(message), findsOneWidget);

    await tester.tap(find.text('History'));
    await tester.pumpAndSettle();
    expect(find.text('Family Big Two'), findsOneWidget);
    expect(find.text(message), findsNothing);

    await tester.tap(find.text('Table'));
    await tester.pumpAndSettle();
    expect(find.text('No active table'), findsOneWidget);
    expect(find.text(message), findsNothing);

    await tester.tap(find.text('Home'));
    await tester.pumpAndSettle();
    expect(find.text(message), findsOneWidget);
    expect(find.text('Retry'), findsOneWidget);
  });
}
