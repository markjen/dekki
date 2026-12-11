/// Accessibility guideline coverage for the account-collision screen
/// (#115): the full-screen flow shown when signing in finds tables where
/// both the guest and the existing account are members.
///
/// The screen previously had golden tests only
/// (`test/features/account/account_collision_golden_test.dart`), so its
/// membership option cards, locked (owner-must-keep) card, mid-hand
/// deferral banner and confirm/cancel controls were never checked
/// against the tap-target, labelled-target and text-contrast guidelines
/// the rest of the app is held to in this suite.
library;

import 'dart:ui' as ui;

import 'package:dekki/api/gen/dekki/card/v1/account.pb.dart';
import 'package:dekki/features/account/account.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../core/test_helpers.dart';
import 'a11y_test_helpers.dart';

class _FakeAuthClient implements AccountAuthClient {
  @override
  AccountSession get currentSession => const AccountSession.guest();

  @override
  Future<SignInOutcome> signInOrUpgrade(AccountProvider provider) async =>
      const SignInExistingAccount(
        targetAccountId: 'uid-priya',
        targetIdentityToken: 'tok',
        targetSession: AccountSession.signedIn(
          provider: AccountProvider.google,
          displayName: 'Priya',
        ),
      );

  @override
  Future<void> completeAccountLink(AccountSession targetSession) async {}

  @override
  Future<void> signOut() async {}
}

class _FakeLinkClient implements AccountLinkClient {
  _FakeLinkClient(this.status);

  final AccountLinkStatus status;

  @override
  Future<AccountLinkStatus> beginLink({
    required String requestId,
    required String targetIdentityToken,
  }) async => status;

  @override
  Future<AccountLinkStatus> resolveConflict({
    required String linkId,
    required String requestId,
    required String sessionId,
    required String expectedGuestMemberId,
    required String expectedAccountMemberId,
    required KeepAccountLinkMembership keep,
  }) async => status;

  @override
  Future<AccountLinkStatus> getStatus({required String linkId}) async => status;
}

Future<void> _showCollision(
  WidgetTester tester, {
  required Brightness brightness,
  required AccountLinkConflict conflict,
}) async {
  setPhoneSize(tester);
  final controller = AccountController(
    authClient: _FakeAuthClient(),
    linkClient: _FakeLinkClient(
      AccountLinkStatus(
        linkId: 'link-a11y',
        phase: AccountLinkPhase.ACCOUNT_LINK_PHASE_NEEDS_RESOLUTION,
        conflicts: [conflict],
      ),
    ),
  );
  addTearDown(controller.dispose);
  await controller.signInWith(AccountProvider.google);

  await tester.pumpWidget(
    buildDekkiTestApp(
      brightness: brightness,
      disableAnimations: true,
      child: AccountCollisionScreen(
        controller: controller,
        conflictInfo: (_) => const ConflictDisplayInfo(
          tableTitle: 'Friday Night Hold’em',
          guestMemberName: 'Priya (Phone)',
          accountMemberName: 'Priya',
          guestStack: 1450,
          accountStack: 900,
          guestHandsPlayed: 12,
          accountHandsPlayed: 40,
        ),
      ),
    ),
  );
  await tester.pumpAndSettle();
  expect(find.text('Choose which seat to keep'), findsOneWidget);
  expect(find.text('Friday Night Hold’em'), findsOneWidget);
}

AccountLinkConflict _conflict({
  bool canResolve = true,
  KeepAccountLinkMembership? requiredChoice,
}) => AccountLinkConflict(
  sessionId: 'friday-holdem',
  guestMemberId: 'g1',
  accountMemberId: 'a1',
  canResolve: canResolve,
  requiredChoice: requiredChoice,
);

void main() {
  setUpAll(loadBundledFonts);

  group('account collision', () {
    for (final brightness in Brightness.values) {
      testWidgets('resolvable conflict (${brightness.name})', (tester) async {
        await _showCollision(
          tester,
          brightness: brightness,
          conflict: _conflict(),
        );
        await checkA11yGuidelines(tester);

        // Each membership card is one labelled, selectable button whose
        // label carries the badge, member name and stack/history line,
        // not three separately focusable text fragments.
        final guestCard = tester.getSemantics(find.text('Priya (Phone)'));
        expect(guestCard.label, contains('Guest on this phone'));
        expect(guestCard.label, contains('Priya (Phone)'));
        expect(guestCard.label, contains('1,450 chips'));
        expect(guestCard.flagsCollection.isButton, isTrue);
        expect(guestCard.flagsCollection.isSelected, ui.Tristate.isFalse);

        await tester.tap(find.text('Priya (Phone)'));
        await tester.pumpAndSettle();
        final selectedCard = tester.getSemantics(find.text('Priya (Phone)'));
        expect(selectedCard.flagsCollection.isSelected, ui.Tristate.isTrue);
        await checkA11yGuidelines(tester);

        // The confirm/cancel controls sit below the fold at phone size;
        // check them once scrolled into view, with confirm now enabled.
        await tester.scrollUntilVisible(
          find.text('Cancel and return to table'),
          200,
        );
        await tester.pumpAndSettle();
        expect(find.text('Keep selected membership'), findsOneWidget);
        await checkA11yGuidelines(tester);
        expect(tester.takeException(), isNull);
      });

      testWidgets('mid-hand deferral (${brightness.name})', (tester) async {
        await _showCollision(
          tester,
          brightness: brightness,
          conflict: _conflict(canResolve: false),
        );
        expect(find.text('Hand in progress'), findsOneWidget);
        await checkA11yGuidelines(tester);

        await tester.scrollUntilVisible(
          find.text('Cancel and return to table'),
          200,
        );
        await tester.pumpAndSettle();
        expect(find.text('Check again'), findsOneWidget);
        await checkA11yGuidelines(tester);
        expect(tester.takeException(), isNull);
      });

      testWidgets('owner-locked choice (${brightness.name})', (tester) async {
        await _showCollision(
          tester,
          brightness: brightness,
          conflict: _conflict(
            requiredChoice:
                KeepAccountLinkMembership.KEEP_ACCOUNT_LINK_MEMBERSHIP_GUEST,
          ),
        );
        expect(find.text('Table owner must be kept.'), findsOneWidget);
        await checkA11yGuidelines(tester);

        // The locked-out account card is announced as a disabled button,
        // and the required guest card as the selected one.
        final guestCard = tester.getSemantics(find.text('Priya (Phone)'));
        expect(guestCard.flagsCollection.isSelected, ui.Tristate.isTrue);
        final accountCard = tester.getSemantics(find.text('Existing Google'));
        expect(accountCard.flagsCollection.isButton, isTrue);
        expect(accountCard.flagsCollection.isEnabled, ui.Tristate.isFalse);
        expect(tester.takeException(), isNull);
      });
    }
  });
}
