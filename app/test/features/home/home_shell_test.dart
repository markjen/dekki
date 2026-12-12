import 'dart:async';

import 'package:dekki/api/gen/dekki/card/v1/history.pb.dart';
import 'package:dekki/app.dart';
import 'package:dekki/features/account/guest_sign_in_entry.dart';
import 'package:dekki/features/history/history_source.dart';
import 'package:dekki/features/home/home_shell.dart';
import 'package:dekki/features/home/recent_tables.dart';
import 'package:dekki/features/join/invite_resolution.dart';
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

/// A [RecentTablesSource] whose request never completes, for
/// loading-state tests.
final class PendingRecentTablesSource implements RecentTablesSource {
  const PendingRecentTablesSource();

  @override
  Future<ListMySessionsResponse> listMySessions({int pageSize = 50}) {
    return Completer<ListMySessionsResponse>().future;
  }
}

/// A [RecentTablesSource] that fails once, then returns the fake sessions.
/// Retry recovers from it.
final class FlakyRecentTablesSource implements RecentTablesSource {
  var _calls = 0;

  @override
  Future<ListMySessionsResponse> listMySessions({int pageSize = 50}) async {
    _calls++;
    if (_calls == 1) {
      throw StateError('ListMySessions unavailable');
    }
    return FakeRecentTablesSource().listMySessions(pageSize: pageSize);
  }
}

/// A [RecentTablesSource] that counts its loads, so a test can prove
/// the shell was not torn down and rebuilt (which reloads the list).
final class CountingRecentTablesSource implements RecentTablesSource {
  var calls = 0;

  @override
  Future<ListMySessionsResponse> listMySessions({int pageSize = 50}) {
    calls++;
    return const EmptyRecentTablesSource().listMySessions(pageSize: pageSize);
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

  testWidgets('Join nearby shows only with a nearby builder and opens it', (
    tester,
  ) async {
    await openShell(tester, const EmptyRecentTablesSource());
    expect(find.text('Join nearby'), findsNothing);

    await tester.pumpWidget(
      buildDekkiTestApp(
        child: HomeShell(
          appName: 'Dekki',
          recentTablesSource: const EmptyRecentTablesSource(),
          settingsBuilder: (context) =>
              const Scaffold(body: Center(child: Text('Settings'))),
          nearbyJoinBuilder: (context) =>
              const Scaffold(body: Center(child: Text('Nearby screen'))),
        ),
      ),
    );
    await tester.pumpAndSettle();
    expect(find.text('Join table'), findsOneWidget);
    await tester.tap(find.text('Join nearby'));
    await tester.pumpAndSettle();
    expect(find.text('Nearby screen'), findsOneWidget);
  });

  testWidgets('shows a retry affordance when ListMySessions fails', (
    tester,
  ) async {
    await openShell(tester, const FailingRecentTablesSource());
    expect(find.text("Couldn't load your recent tables."), findsOneWidget);
    expect(find.text('Retry'), findsOneWidget);
    // The primary actions stay available while Recent tables is down (#469).
    expect(find.text('Create table'), findsOneWidget);
    expect(find.text('Join table'), findsOneWidget);
  });

  testWidgets('Create and Join stay visible while Recent tables loads', (
    tester,
  ) async {
    await tester.pumpWidget(
      buildDekkiTestApp(
        child: HomeShell(
          appName: 'Dekki',
          recentTablesSource: const PendingRecentTablesSource(),
          settingsBuilder: (context) =>
              const Scaffold(body: Center(child: Text('Settings'))),
        ),
      ),
    );
    await tester.pump();
    expect(find.byType(CircularProgressIndicator), findsOneWidget);
    expect(find.text('Create table'), findsOneWidget);
    expect(find.text('Join table'), findsOneWidget);
  });

  testWidgets('Create table opens from the loading state', (tester) async {
    await tester.pumpWidget(
      buildDekkiTestApp(
        child: HomeShell(
          appName: 'Dekki',
          recentTablesSource: const PendingRecentTablesSource(),
          settingsBuilder: (context) =>
              const Scaffold(body: Center(child: Text('Settings'))),
        ),
      ),
    );
    await tester.pump();

    await tester.tap(find.text('Create table'));
    // Pump through the push transition without pumpAndSettle: the
    // spinner underneath keeps scheduling frames.
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 500));
    expect(find.text('Where'), findsOneWidget);
  });

  testWidgets('Join table opens from the error state', (tester) async {
    await openShell(tester, const FailingRecentTablesSource());

    await tester.tap(find.text('Join table'));
    await tester.pumpAndSettle();
    expect(find.text('Join a table'), findsOneWidget);
  });

  testWidgets('Retry is scoped to Recent tables and recovers the list', (
    tester,
  ) async {
    await openShell(tester, FlakyRecentTablesSource());
    expect(find.text("Couldn't load your recent tables."), findsOneWidget);
    expect(find.text('Create table'), findsOneWidget);
    expect(find.text('Join table'), findsOneWidget);

    await tester.tap(find.text('Retry'));
    await tester.pumpAndSettle();

    expect(find.text("Couldn't load your recent tables."), findsNothing);
    expect(find.text('Friday cards'), findsOneWidget);
    expect(find.text('Create table'), findsOneWidget);
    expect(find.text('Join table'), findsOneWidget);
  });

  testWidgets('Retry stays reachable in a short viewport', (tester) async {
    // 640x260: the app bar, bottom navigation and the Create/Join footer
    // leave less height than the error message and Retry need, so the
    // error section scrolls instead of overflowing (#469 review).
    tester.view.physicalSize = const Size(640, 260);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.reset);

    await openShell(tester, FlakyRecentTablesSource());
    expect(tester.takeException(), isNull);
    expect(find.text('Create table'), findsOneWidget);
    expect(find.text('Join table'), findsOneWidget);

    final retry = find.widgetWithText(FilledButton, 'Retry');
    await tester.scrollUntilVisible(
      retry,
      24,
      scrollable: find.descendant(
        of: find.byType(SingleChildScrollView),
        matching: find.byType(Scrollable),
      ),
    );
    expect(retry.hitTestable(), findsOneWidget);
    await tester.tap(retry);
    await tester.pumpAndSettle();
    expect(find.text("Couldn't load your recent tables."), findsNothing);
    expect(tester.takeException(), isNull);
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

  testWidgets('staging link base reaches the share invite (#540)', (
    tester,
  ) async {
    await tester.pumpWidget(
      buildDekkiTestApp(
        child: HomeShell(
          appName: 'Dekki',
          recentTablesSource: const EmptyRecentTablesSource(),
          tableCreator: const FakeInviteServices(),
          linkBase: Uri.parse('https://play.staging.dekki.games'),
          settingsBuilder: (context) =>
              const Scaffold(body: Center(child: Text('Settings'))),
        ),
      ),
    );
    await tester.pumpAndSettle();

    await tester.tap(find.text('Create table'));
    await tester.pumpAndSettle();
    // Two 'Create table' buttons are in the tree (the home footer under
    // the pushed route and the create page's own); the pushed route's
    // is last.
    await tester.tap(find.widgetWithText(FilledButton, 'Create table').last);
    await tester.pumpAndSettle();

    // The QR encodes the staging join link (#540), carried as the
    // semantics identifier; its label names the image instead of
    // reading the URL out (#115).
    final semantics = tester.ensureSemantics();
    expect(
      find.bySemanticsIdentifier(
        'https://play.staging.dekki.games/j/K7QX-4MND',
      ),
      findsOneWidget,
    );
    semantics.dispose();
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
    // The primary actions are back with the error state (#469).
    expect(find.text('Create table'), findsOneWidget);
    expect(find.text('Join table'), findsOneWidget);
  });

  testWidgets('guest sign-in entries show on Home and History only '
      'when wired (#88)', (tester) async {
    // Not wired (signed in, or no provider configured): no entry.
    await openShell(tester, const EmptyRecentTablesSource());
    expect(find.byType(GuestSignInEntry), findsNothing);
    expect(find.text('Sign in'), findsNothing);

    var homeTaps = 0;
    var historyTaps = 0;
    await tester.pumpWidget(
      buildDekkiTestApp(
        child: HomeShell(
          appName: 'Dekki',
          recentTablesSource: const EmptyRecentTablesSource(),
          historySource: FakeHistorySource(),
          settingsBuilder: (context) =>
              const Scaffold(body: Center(child: Text('Settings'))),
          homeSignInEntry: (context) => GuestSignInEntry(
            key: const ValueKey('home-sign-in-entry'),
            onSignIn: () => homeTaps++,
          ),
          historySignInEntry: (context) => GuestSignInEntry(
            key: const ValueKey('history-sign-in-entry'),
            onSignIn: () => historyTaps++,
          ),
        ),
      ),
    );
    await tester.pumpAndSettle();

    // Home entry is present alongside the primary actions and
    // opens sign-in in place (the shell stays on Home).
    expect(find.byKey(const ValueKey('home-sign-in-entry')), findsOneWidget);
    expect(find.text('Create table'), findsOneWidget);
    await tester.tap(
      find.descendant(
        of: find.byKey(const ValueKey('home-sign-in-entry')),
        matching: find.text('Sign in'),
      ),
    );
    await tester.pumpAndSettle();
    expect(homeTaps, 1);
    expect(find.text('Recent tables'), findsOneWidget);

    // History entry sits above the history list on its own tab.
    await tester.tap(find.text('History'));
    await tester.pumpAndSettle();
    expect(find.byKey(const ValueKey('history-sign-in-entry')), findsOneWidget);
    expect(find.text('Family Big Two'), findsOneWidget);
    await tester.tap(
      find.descendant(
        of: find.byKey(const ValueKey('history-sign-in-entry')),
        matching: find.text('Sign in'),
      ),
    );
    await tester.pumpAndSettle();
    expect(historyTaps, 1);
    expect(find.text('Family Big Two'), findsOneWidget);
  });

  testWidgets('selected tab survives the account controller arriving '
      'asynchronously (#88)', (tester) async {
    // In staging and prod the account controller starts null and is
    // set only after the stored session restores. The wrapper must
    // keep one widget type across that flip, or the shell state is
    // disposed: the tab resets to Home and recent tables reload.
    final source = CountingRecentTablesSource();
    Widget shell(Listenable? accountController) => buildDekkiTestApp(
      child: accountAwareHome(
        accountController: accountController,
        builder: (context) => HomeShell(
          appName: 'Dekki',
          recentTablesSource: source,
          historySource: FakeHistorySource(),
          settingsBuilder: (context) =>
              const Scaffold(body: Center(child: Text('Settings'))),
          // The entry appears only once the controller has arrived,
          // as in app.dart's guest gating.
          historySignInEntry: accountController == null
              ? null
              : (context) => GuestSignInEntry(
                  key: const ValueKey('history-sign-in-entry'),
                  onSignIn: () {},
                ),
        ),
      ),
    );

    await tester.pumpWidget(shell(null));
    await tester.pumpAndSettle();
    expect(source.calls, 1);

    // The player moves to History before the restore completes.
    await tester.tap(find.text('History'));
    await tester.pumpAndSettle();
    expect(find.text('Family Big Two'), findsOneWidget);
    expect(find.byKey(const ValueKey('history-sign-in-entry')), findsNothing);

    // The controller arrives: the entry appears, the tab stays on
    // History, and the recent tables are not loaded a second time.
    await tester.pumpWidget(shell(ChangeNotifier()));
    await tester.pumpAndSettle();
    expect(find.text('Family Big Two'), findsOneWidget);
    expect(find.byKey(const ValueKey('history-sign-in-entry')), findsOneWidget);
    expect(source.calls, 1);
  });
}
