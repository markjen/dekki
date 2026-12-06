/// Accessibility guideline tests for every screen on main (#115).
///
/// Each screen is pumped in light and dark and checked against the
/// Flutter accessibility guidelines for 48dp tap targets and labelled
/// tap targets, plus a deterministic WCAG text-contrast check by colour
/// math (see `checkTextContrast` in `a11y_test_helpers.dart` — the stock
/// pixel-based `textContrastGuideline` gives false positives on this
/// app's 12px captions, so contrast is enforced from the effective text
/// colour against the effective background colour instead, at the same
/// 4.5:1 / 3:1 bar). The lobby screen joined main with PR #252 during
/// this work, so it is covered here in all four viewpoints.
///
/// The manual TalkBack / VoiceOver pass is out of scope for this file;
/// it is recorded on issue #115.
library;

import 'package:dekki/app_config.dart';
import 'package:dekki/core/core.dart';
import 'package:dekki/features/history/history_page.dart';
import 'package:dekki/features/history/history_source.dart';
import 'package:dekki/features/home/create_table_page.dart';
import 'package:dekki/features/home/recent_tables.dart';
import 'package:dekki/features/join/invite_resolution.dart';
import 'package:dekki/features/join/join_page.dart';
import 'package:dekki/features/join/share_invite_page.dart';
import 'package:dekki/features/settings/settings_controller.dart';
import 'package:dekki/features/settings/settings_page.dart';
import 'package:dekki/features/settings/settings_store.dart';
import 'package:dekki/features/table/table_screen.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../core/test_helpers.dart';
import '../games/bigtwo/bigtwo_test_fakes.dart';
import '../games/euchre/euchre_test_fakes.dart';
import '../games/hearts/hearts_test_fakes.dart';
import '../games/holdem/holdem_test_fakes.dart';
import 'a11y_test_helpers.dart';

void main() {
  setUpAll(loadBundledFonts);

  group('history details', () {
    for (final brightness in Brightness.values) {
      testWidgets('table ledger and hand replay (${brightness.name})', (
        tester,
      ) async {
        setPhoneSize(tester);
        await tester.pumpWidget(
          buildDekkiTestApp(
            brightness: brightness,
            child: HistoryPage(source: FakeHistorySource()),
          ),
        );
        await tester.pumpAndSettle();
        await tester.tap(find.text('Friday cards'));
        await tester.pumpAndSettle();
        expect(find.text('Hand 12'), findsOneWidget);
        await checkA11yGuidelines(tester);

        await tester.tap(find.text('Chips'));
        await tester.pumpAndSettle();
        expect(find.text('Pot award · Hand 12'), findsOneWidget);
        await checkA11yGuidelines(tester);

        await tester.tap(find.text('Pot award · Hand 12'));
        await tester.pumpAndSettle();
        expect(find.text('Step 0 of 16'), findsOneWidget);
        await checkA11yGuidelines(tester);

        final semantics = tester.ensureSemantics();
        try {
          await tester.tap(find.widgetWithText(FilledButton, 'Next'));
          await tester.pumpAndSettle();
          const step = 'Step 1 of 16';
          expect(
            tester.getSemantics(find.text(step)),
            isSemantics(label: step, isLiveRegion: true),
          );
          await checkA11yGuidelines(tester);
        } finally {
          semantics.dispose();
        }
        expect(tester.takeException(), isNull);
      });
    }
  });

  group('home shell', () {
    for (final brightness in Brightness.values) {
      testWidgets('empty state (${brightness.name})', (tester) async {
        setPhoneSize(tester);
        await showHome(
          tester,
          const EmptyRecentTablesSource(),
          brightness: brightness,
        );
        expect(find.text('No recent tables'), findsOneWidget);
        await checkA11yGuidelines(tester);
        expect(tester.takeException(), isNull);
      });

      testWidgets('recent tables (${brightness.name})', (tester) async {
        setPhoneSize(tester);
        await showHome(
          tester,
          FakeRecentTablesSource(),
          brightness: brightness,
        );
        expect(find.text('Friday cards'), findsOneWidget);
        await checkA11yGuidelines(tester);
        expect(tester.takeException(), isNull);
      });

      testWidgets('load failure has a live region (${brightness.name})', (
        tester,
      ) async {
        setPhoneSize(tester);
        final semantics = tester.ensureSemantics();
        try {
          await showHome(
            tester,
            const FailingRecentTablesSource(),
            brightness: brightness,
          );
          const message = "Couldn't load your recent tables.";
          expect(
            tester.getSemantics(find.bySemanticsLabel(message)),
            isSemantics(label: message, isLiveRegion: true),
          );
          final retry = find.widgetWithText(FilledButton, 'Retry');
          expect(
            tester.getSemantics(retry),
            isSemantics(label: 'Retry', isButton: true, hasTapAction: true),
          );
          await checkA11yGuidelines(tester);
          expect(tester.takeException(), isNull);
        } finally {
          semantics.dispose();
        }
      });
    }

    testWidgets('recent tables at desktop width', (tester) async {
      setWideSize(tester);
      await showHome(tester, FakeRecentTablesSource());
      expect(find.text('Friday cards'), findsOneWidget);
      // Wide layout uses a NavigationRail instead of a bottom bar.
      expect(find.byType(NavigationRail), findsOneWidget);
      await checkA11yGuidelines(tester);
      expect(tester.takeException(), isNull);
    });

    testWidgets('history destination lists finished tables', (tester) async {
      setPhoneSize(tester);
      await showHome(tester, FakeRecentTablesSource());
      await tester.tap(find.text('History'));
      await tester.pumpAndSettle();
      expect(find.text('Family Big Two'), findsOneWidget);
      await checkA11yGuidelines(tester);
      expect(tester.takeException(), isNull);
    });
  });

  group('create table', () {
    for (final brightness in Brightness.values) {
      testWidgets('form (${brightness.name})', (tester) async {
        setPhoneSize(tester);
        await tester.pumpWidget(
          buildDekkiTestApp(
            brightness: brightness,
            child: const CreateTablePage(tableCreator: FakeInviteServices()),
          ),
        );
        await tester.pumpAndSettle();
        expect(find.text('Table name'), findsOneWidget);
        await checkA11yGuidelines(tester);
        expect(tester.takeException(), isNull);
      });

      testWidgets('online failure has a live region (${brightness.name})', (
        tester,
      ) async {
        setPhoneSize(tester);
        final semantics = tester.ensureSemantics();
        try {
          await tester.pumpWidget(
            buildDekkiTestApp(
              brightness: brightness,
              child: const CreateTablePage(),
            ),
          );
          await tester.pumpAndSettle();
          // The AppBar title is also 'Create table'; tap the button.
          await tester.tap(find.widgetWithText(FilledButton, 'Create table'));
          await tester.pumpAndSettle();

          const message =
              'Couldn’t reach Dekki. Your table name and choices are saved — '
              'try again.';
          expect(
            tester.getSemantics(find.bySemanticsLabel(message)),
            isSemantics(label: message, isLiveRegion: true),
          );
          final retry = find.widgetWithText(FilledButton, 'Try again');
          expect(
            tester.getSemantics(retry),
            isSemantics(label: 'Try again', isButton: true, hasTapAction: true),
          );
          await checkA11yGuidelines(tester);
          expect(tester.takeException(), isNull);
        } finally {
          semantics.dispose();
        }
      });

      testWidgets('nearby guidance has a live region (${brightness.name})', (
        tester,
      ) async {
        setPhoneSize(tester);
        final semantics = tester.ensureSemantics();
        try {
          await tester.pumpWidget(
            buildDekkiTestApp(
              brightness: brightness,
              child: const CreateTablePage(),
            ),
          );
          await tester.pumpAndSettle();
          await tester.tap(find.text('Nearby'));
          await tester.pumpAndSettle();
          // The AppBar title is also 'Create table'; tap the button.
          await tester.tap(find.widgetWithText(FilledButton, 'Create table'));
          await tester.pumpAndSettle();

          const message =
              'Nearby tables aren\u2019t available yet. Choose Online to '
              'play with anyone who has the link.';
          expect(
            tester.getSemantics(find.bySemanticsLabel(message)),
            isSemantics(label: message, isLiveRegion: true),
          );
          await checkA11yGuidelines(tester);
          expect(tester.takeException(), isNull);
        } finally {
          semantics.dispose();
        }
      });
    }
  });

  group('join with code', () {
    for (final brightness in Brightness.values) {
      testWidgets('code step (${brightness.name})', (tester) async {
        setPhoneSize(tester);
        await tester.pumpWidget(
          buildDekkiTestApp(brightness: brightness, child: const JoinPage()),
        );
        await tester.pumpAndSettle();
        expect(find.text('Enter the invite code'), findsOneWidget);
        await checkA11yGuidelines(tester);
        expect(tester.takeException(), isNull);
      });

      testWidgets('bad code format (${brightness.name})', (tester) async {
        setPhoneSize(tester);
        await tester.pumpWidget(
          buildDekkiTestApp(
            brightness: brightness,
            child: const JoinPage(initialCode: 'BAD'),
          ),
        );
        await tester.pumpAndSettle();
        expect(find.text('Enter an 8-character invite code.'), findsOneWidget);
        await checkA11yGuidelines(tester);
        expect(tester.takeException(), isNull);
      });

      for (final (name, resolver, message) in [
        (
          'inactive code',
          const FakeInviteServices(),
          'This code isn’t active. It may be mistyped, rotated '
              'or expired. Ask the host for a new link.',
        ),
        (
          'network failure',
          const UnavailableInviteServices(),
          'Couldn’t reach Dekki. Your code is saved — try again.',
        ),
      ]) {
        testWidgets('$name has a live region (${brightness.name})', (
          tester,
        ) async {
          setPhoneSize(tester);
          final semantics = tester.ensureSemantics();
          try {
            await tester.pumpWidget(
              buildDekkiTestApp(
                brightness: brightness,
                textScaleFactor: 2,
                child: JoinPage(inviteResolver: resolver),
              ),
            );
            await tester.pumpAndSettle();
            await tester.enterText(find.byType(TextField), 'K7QX-4MNB');
            await tester.tap(find.text('Preview invite'));
            await tester.pumpAndSettle();

            final banner = find.bySemanticsLabel(message);
            expect(banner, findsOneWidget);
            expect(
              tester.getSemantics(banner),
              matchesSemantics(label: message, isLiveRegion: true),
            );
            expect(find.text('Try again'), findsOneWidget);
            await checkA11yGuidelines(tester);
            expect(tester.takeException(), isNull);
          } finally {
            semantics.dispose();
          }
        });
      }

      testWidgets('join failure has a live region (${brightness.name})', (
        tester,
      ) async {
        setPhoneSize(tester);
        final semantics = tester.ensureSemantics();
        try {
          await tester.pumpWidget(
            buildDekkiTestApp(
              brightness: brightness,
              textScaleFactor: 2,
              child: const JoinPage(
                initialCode: FakeInviteServices.mockupCode,
                inviteResolver: FakeInviteServices(),
              ),
            ),
          );
          await tester.pumpAndSettle();
          expect(find.text('Friday cards'), findsOneWidget);
          await tester.enterText(find.byType(TextField), 'Jordan');
          await tester.tap(find.text('Join table'));
          await tester.pumpAndSettle();

          const message =
              'Couldn’t reach Dekki. Your code and name are saved — '
              'try again.';
          final banner = find.bySemanticsLabel(message);
          expect(banner, findsOneWidget);
          expect(
            tester.getSemantics(banner),
            matchesSemantics(label: message, isLiveRegion: true),
          );
          // The failed join keeps the entered name for retry.
          final field = tester.widget<TextField>(find.byType(TextField));
          expect(field.controller?.text, 'Jordan');
          await checkA11yGuidelines(tester);
          expect(tester.takeException(), isNull);
        } finally {
          semantics.dispose();
        }
      });

      testWidgets('preview step (${brightness.name})', (tester) async {
        setPhoneSize(tester);
        await tester.pumpWidget(
          buildDekkiTestApp(
            brightness: brightness,
            child: const JoinPage(
              initialCode: FakeInviteServices.mockupCode,
              inviteResolver: FakeInviteServices(),
              tableJoiner: FakeInviteServices(),
            ),
          ),
        );
        await tester.pumpAndSettle();
        expect(find.text('Friday cards'), findsOneWidget);
        expect(find.text('Join table'), findsOneWidget);
        await checkA11yGuidelines(tester);
        expect(tester.takeException(), isNull);
      });

      testWidgets('joined step (${brightness.name})', (tester) async {
        setPhoneSize(tester);
        await tester.pumpWidget(
          buildDekkiTestApp(
            brightness: brightness,
            child: const JoinPage(
              initialCode: FakeInviteServices.mockupCode,
              inviteResolver: FakeInviteServices(),
              tableJoiner: FakeInviteServices(),
            ),
          ),
        );
        await tester.pumpAndSettle();
        await tester.enterText(find.byType(TextField), 'Jordan');
        await tester.tap(find.text('Join table'));
        await tester.pumpAndSettle();
        expect(find.text('You’re at the table'), findsOneWidget);
        await checkA11yGuidelines(tester);
        expect(tester.takeException(), isNull);
      });
    }
  });

  group('share invite', () {
    for (final brightness in Brightness.values) {
      testWidgets('invite (${brightness.name})', (tester) async {
        setPhoneSize(tester);
        await tester.pumpWidget(
          buildDekkiTestApp(
            brightness: brightness,
            child: const ShareInvitePage(
              tableTitle: 'Friday cards',
              canonicalCode: FakeInviteServices.mockupCode,
              hostName: 'Priya',
            ),
          ),
        );
        await tester.pumpAndSettle();
        expect(find.text('Share link'), findsOneWidget);
        expect(find.text('Copy code'), findsOneWidget);
        await checkA11yGuidelines(tester);
        expect(tester.takeException(), isNull);
      });
    }
  });

  group('settings', () {
    for (final brightness in Brightness.values) {
      testWidgets('page (${brightness.name})', (tester) async {
        setPhoneSize(tester);
        final controller = SettingsController(InMemorySettingsStore());
        await tester.pumpWidget(
          buildDekkiTestApp(
            brightness: brightness,
            disableAnimations: true,
            child: SettingsPage(
              controller: controller,
              config: AppConfig.forFlavor(AppFlavor.dev),
              onAccountTap: () {},
              loadAppVersion: () async => '1.0.0+1',
            ),
          ),
        );
        await tester.pumpAndSettle();
        expect(find.text('Appearance'), findsOneWidget);
        expect(find.text('Version'), findsOneWidget);
        await checkA11yGuidelines(tester);
        expect(tester.takeException(), isNull);
      });
    }
  });

  group('lobby', () {
    for (final viewpoint in LobbyViewpoint.values) {
      for (final brightness in Brightness.values) {
        testWidgets('${viewpoint.name} (${brightness.name})', (tester) async {
          await showLobby(tester, viewpoint, brightness: brightness);
          expect(find.text('Friday cards'), findsOneWidget);
          await checkA11yGuidelines(tester);
          expect(tester.takeException(), isNull);
        });
      }
    }

    testWidgets('owner at phone size (light)', (tester) async {
      await showLobby(tester, LobbyViewpoint.owner, size: const Size(390, 844));
      expect(find.text('Friday cards'), findsOneWidget);
      await checkA11yGuidelines(tester);
      expect(tester.takeException(), isNull);
    });
  });

  group('table screen', () {
    for (final brightness in Brightness.values) {
      for (final capacity in [TableSeatCount.four, TableSeatCount.six]) {
        testWidgets('${capacity.value} seats (${brightness.name})', (
          tester,
        ) async {
          setPhoneSize(tester);
          final transport = TableTestTransport();
          final sync = tableSync(transport);
          await showTableScreen(
            tester,
            sync,
            TableTestAdapter(),
            capacity,
            brightness: brightness,
          );
          expect(find.text('Scripted table'), findsOneWidget);
          await checkA11yGuidelines(tester);
          expect(tester.takeException(), isNull);
          await tester.pumpWidget(const SizedBox.shrink());
          await sync.dispose();
        });
      }
    }

    testWidgets('table at desktop width', (tester) async {
      setWideSize(tester);
      final transport = TableTestTransport();
      final sync = tableSync(transport);
      await showTableScreen(
        tester,
        sync,
        TableTestAdapter(),
        TableSeatCount.six,
      );
      expect(find.text('Scripted table'), findsOneWidget);
      await checkA11yGuidelines(tester);
      expect(tester.takeException(), isNull);
      await tester.pumpWidget(const SizedBox.shrink());
      await sync.dispose();
    });

    testWidgets('player details sheet', (tester) async {
      setPhoneSize(tester);
      final transport = TableTestTransport();
      final sync = tableSync(transport);
      await showTableScreen(
        tester,
        sync,
        TableTestAdapter(),
        TableSeatCount.four,
      );
      await tester.tap(find.byKey(const ValueKey('table-seat-1')));
      await tester.pumpAndSettle();
      expect(find.text('Score'), findsOneWidget);
      await checkA11yGuidelines(tester);
      expect(tester.takeException(), isNull);
      await tester.tap(find.byTooltip('Close'));
      await tester.pumpAndSettle();
      await tester.pumpWidget(const SizedBox.shrink());
      await sync.dispose();
    });

    testWidgets('waiting-for-host banner', (tester) async {
      setPhoneSize(tester);
      final transport = TableTestTransport()..waitingForHost = true;
      final sync = tableSync(transport);
      await showTableScreen(
        tester,
        sync,
        TableTestAdapter(),
        TableSeatCount.four,
      );
      await sync.refresh();
      await tester.pumpAndSettle();
      expect(find.text('Waiting for host'), findsOneWidget);
      await checkA11yGuidelines(tester);
      expect(tester.takeException(), isNull);
      await tester.pumpWidget(const SizedBox.shrink());
      await sync.dispose();
    });
  });

  group('game tables', () {
    for (final brightness in Brightness.values) {
      testWidgets('hearts pass (${brightness.name})', (tester) async {
        setPhoneSize(tester);
        final scenario = heartsPassScenario();
        await showHeartsTable(
          tester,
          HeartsFakeServer(session: scenario.session, hearts: scenario.view),
          brightness: brightness,
        );
        expect(find.text('Pass 3 cards (0/3)'), findsOneWidget);
        await checkA11yGuidelines(tester);
        expect(tester.takeException(), isNull);
      });

      testWidgets('hearts play (${brightness.name})', (tester) async {
        setPhoneSize(tester);
        final scenario = heartsPlayScenario();
        await showHeartsTable(
          tester,
          HeartsFakeServer(session: scenario.session, hearts: scenario.view),
          brightness: brightness,
        );
        await checkA11yGuidelines(tester);
        expect(tester.takeException(), isNull);
      });

      testWidgets('big two play (${brightness.name})', (tester) async {
        setPhoneSize(tester);
        final scenario = bigtwoPlayScenario();
        await showBigTwoTable(
          tester,
          BigTwoFakeServer(session: scenario.session, bigtwo: scenario.view),
          brightness: brightness,
        );
        await checkA11yGuidelines(tester);
        expect(tester.takeException(), isNull);
      });

      testWidgets('euchre bidding (${brightness.name})', (tester) async {
        setPhoneSize(tester);
        final scenario = euchreRoundOneScenario();
        await showEuchreTable(
          tester,
          EuchreFakeServer(session: scenario.session, euchre: scenario.view),
          brightness: brightness,
        );
        await checkA11yGuidelines(tester);
        expect(tester.takeException(), isNull);
      });

      testWidgets('euchre dealer discard (${brightness.name})', (tester) async {
        setPhoneSize(tester);
        // The discard screen names the picked-up upcard, which the
        // adapter only knows if it saw the upcard on the table first,
        // so show the bidding round and then swap in the discard view
        // (same sequence as the golden test).
        final bidding = euchreRoundOneScenario();
        final server = EuchreFakeServer(
          session: bidding.session,
          euchre: bidding.view,
        );
        final harness = await showEuchreTable(
          tester,
          server,
          brightness: brightness,
        );
        final discard = euchreDiscardScenario();
        server.session = discard.session;
        server.euchre = discard.view;
        await harness.reads.refresh();
        await tester.pumpAndSettle();
        await checkA11yGuidelines(tester);
        expect(tester.takeException(), isNull);
      });

      testWidgets('holdem your turn (${brightness.name})', (tester) async {
        setPhoneSize(tester);
        final scenario = holdemYourTurnScenario();
        await showHoldemTable(
          tester,
          HoldemFakeServer(session: scenario.session, holdem: scenario.view),
          brightness: brightness,
        );
        await checkA11yGuidelines(tester);
        expect(tester.takeException(), isNull);
      });

      testWidgets('holdem side pots (${brightness.name})', (tester) async {
        setPhoneSize(tester);
        final scenario = holdemSidePotsScenario();
        await showHoldemTable(
          tester,
          HoldemFakeServer(session: scenario.session, holdem: scenario.view),
          brightness: brightness,
        );
        await checkA11yGuidelines(tester);
        expect(tester.takeException(), isNull);
      });

      testWidgets('holdem showdown (${brightness.name})', (tester) async {
        setPhoneSize(tester);
        final scenario = holdemShowdownScenario();
        await showHoldemTable(
          tester,
          HoldemFakeServer(session: scenario.session, holdem: scenario.view),
          brightness: brightness,
        );
        await checkA11yGuidelines(tester);
        expect(tester.takeException(), isNull);
      });

      testWidgets('holdem nine seats, compact (${brightness.name})', (
        tester,
      ) async {
        setPhoneSize(tester);
        final scenario = holdemNineTableScenario();
        await showHoldemTable(
          tester,
          HoldemFakeServer(session: scenario.session, holdem: scenario.view),
          brightness: brightness,
          seatCount: TableSeatCount.nine,
        );
        await checkA11yGuidelines(tester);
        expect(tester.takeException(), isNull);
      });
    }
  });

  group('core widgets', () {
    for (final status in SeatStatus.values) {
      testWidgets('seat $status', (tester) async {
        setPhoneSize(tester);
        await tester.pumpWidget(
          buildDekkiTestApp(
            child: Center(
              child: DekkiSeat(
                playerName: 'Jordan',
                initials: 'JO',
                cardCount: 5,
                status: status,
                isDealer: status == SeatStatus.toAct,
                betAmount: status == SeatStatus.toAct ? 100 : null,
              ),
            ),
          ),
        );
        await tester.pumpAndSettle();
        // State is text and shape, never colour alone: the visible tag
        // and the screen-reader label carry the same state.
        final spoken = status.spokenName;
        if (spoken != null) {
          expect(find.text(status.tagText!), findsOneWidget);
          expect(
            find.bySemanticsLabel(RegExp('Jordan, $spoken')),
            findsOneWidget,
          );
        }
        await checkA11yGuidelines(tester);
        expect(tester.takeException(), isNull);
      });

      testWidgets('seat $status compact', (tester) async {
        setPhoneSize(tester);
        await tester.pumpWidget(
          buildDekkiTestApp(
            child: Center(
              child: DekkiSeat(
                playerName: 'Jordan',
                initials: 'JO',
                cardCount: 5,
                status: status,
                compact: true,
              ),
            ),
          ),
        );
        await tester.pumpAndSettle();
        await checkA11yGuidelines(tester);
        expect(tester.takeException(), isNull);
      });
    }

    testWidgets('hand fan, 13 cards (drag-to-select)', (tester) async {
      setPhoneSize(tester);
      final cards = [
        for (final rank in CardRank.values) PlayingCard(rank, CardSuit.spades),
      ];
      await tester.pumpWidget(
        buildDekkiTestApp(
          child: Center(
            child: SizedBox(
              width: 360,
              child: DekkiHandFan(
                cards: cards,
                selectedCards: const {},
                onSelectionChanged: (_) {},
              ),
            ),
          ),
        ),
      );
      await tester.pumpAndSettle();
      // Every card is a labelled checkbox for keyboard and
      // screen-reader users, even in drag-to-select mode.
      expect(find.bySemanticsLabel(RegExp('of spades')), findsNWidgets(13));
      await checkA11yGuidelines(tester);
      expect(tester.takeException(), isNull);
    });

    testWidgets('hand fan with legality explanations', (tester) async {
      setPhoneSize(tester);
      final cards = [
        const PlayingCard(CardRank.ace, CardSuit.spades),
        const PlayingCard(CardRank.king, CardSuit.hearts),
        const PlayingCard(CardRank.queen, CardSuit.hearts),
      ];
      await tester.pumpWidget(
        buildDekkiTestApp(
          child: Center(
            child: SizedBox(
              width: 360,
              child: DekkiHandFan(
                cards: cards,
                selectedCards: const {},
                unplayableCards: {
                  const PlayingCard(CardRank.king, CardSuit.hearts),
                },
                onUnplayableTap: (_) {},
                onSelectionChanged: (_) {},
              ),
            ),
          ),
        ),
      );
      await tester.pumpAndSettle();
      expect(
        find.bySemanticsLabel('King of hearts, not playable'),
        findsOneWidget,
      );
      await checkA11yGuidelines(tester);
      expect(tester.takeException(), isNull);
    });

    testWidgets('action bar with help', (tester) async {
      setPhoneSize(tester);
      await tester.pumpWidget(
        buildDekkiTestApp(
          child: const Center(
            child: SizedBox(
              width: 360,
              child: DekkiActionBar(
                actions: [
                  DekkiActionSpec(label: 'Play', onPressed: null),
                  DekkiActionSpec(
                    label: 'Pass',
                    variant: DekkiActionVariant.outlined,
                    onPressed: null,
                  ),
                ],
                help: DekkiHelpSpec(
                  shortText: 'Why can’t I play?',
                  sheetTitle: 'Why some cards can’t be played',
                  sheetBody: 'Only cards that follow suit are playable.',
                ),
              ),
            ),
          ),
        ),
      );
      await tester.pumpAndSettle();
      await checkA11yGuidelines(tester);
      // The help text is a button that opens a sheet with the full
      // explanation; the sheet itself must pass too.
      await tester.tap(find.text('Why can’t I play?'));
      await tester.pumpAndSettle();
      expect(find.text('Why some cards can’t be played'), findsOneWidget);
      await checkA11yGuidelines(tester);
      expect(tester.takeException(), isNull);
    });

    testWidgets('status banners', (tester) async {
      setPhoneSize(tester);
      await tester.pumpWidget(
        buildDekkiTestApp(
          child: const Column(
            mainAxisSize: MainAxisSize.min,
            children: [
              DekkiStatusBanner.sending(),
              SizedBox(height: 8),
              DekkiStatusBanner.stale(),
              SizedBox(height: 8),
              DekkiStatusBanner.waitingForHost(),
            ],
          ),
        ),
      );
      // No pumpAndSettle: the sending banner's spinner animates forever.
      await tester.pump();
      await checkA11yGuidelines(tester);
      expect(tester.takeException(), isNull);
    });

    testWidgets('details sheet', (tester) async {
      setPhoneSize(tester);
      await tester.pumpWidget(
        buildDekkiTestApp(
          child: Builder(
            builder: (context) => FilledButton(
              onPressed: () => showDekkiDetailsSheet(
                context: context,
                playerName: 'Jordan',
                initials: 'JO',
                statusSummary: 'to act',
                rows: const [DekkiDetailRow(label: 'Score', value: '12')],
              ),
              child: const Text('Open sheet'),
            ),
          ),
        ),
      );
      await tester.pumpAndSettle();
      await tester.tap(find.text('Open sheet'));
      await tester.pumpAndSettle();
      expect(find.text('Jordan'), findsWidgets);
      await checkA11yGuidelines(tester);
      expect(tester.takeException(), isNull);
    });

    testWidgets('playing cards, face up and face down', (tester) async {
      setPhoneSize(tester);
      await tester.pumpWidget(
        buildDekkiTestApp(
          child: Row(
            mainAxisSize: MainAxisSize.min,
            children: [
              DekkiPlayingCard(
                size: PlayingCardSize.large,
                card: const PlayingCard(CardRank.ace, CardSuit.clubs),
                onTap: () {},
              ),
              const SizedBox(width: 8),
              const DekkiPlayingCard(
                size: PlayingCardSize.large,
                faceDown: true,
              ),
            ],
          ),
        ),
      );
      await tester.pumpAndSettle();
      expect(find.bySemanticsLabel('Ace of clubs'), findsOneWidget);
      expect(find.bySemanticsLabel('Face-down card'), findsOneWidget);
      await checkA11yGuidelines(tester);
      expect(tester.takeException(), isNull);
    });
  });
}
