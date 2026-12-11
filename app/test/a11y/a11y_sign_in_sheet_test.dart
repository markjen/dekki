/// Accessibility guideline coverage for the sign-in sheet (#115): the
/// modal sheet opened from Home, History, Settings, or the post-hand
/// prompt to sign in or upgrade a guest session.
///
/// The sheet previously had feature tests only
/// (`test/features/account/account_flow_test.dart`), so its provider
/// buttons, busy state, inline error and dismiss control were never
/// checked against the tap-target, labelled-target and text-contrast
/// guidelines the rest of the app is held to in this suite.
library;

import 'dart:async';
import 'dart:ui' as ui;

import 'package:dekki/api/gen/dekki/card/v1/account.pb.dart';
import 'package:dekki/features/account/account.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../core/test_helpers.dart';
import 'a11y_test_helpers.dart';

class _FakeAuthClient implements AccountAuthClient {
  _FakeAuthClient({
    required this.onSignIn,
    this.session = const AccountSession.guest(),
  });

  final Future<SignInOutcome> Function(AccountProvider provider) onSignIn;
  final AccountSession session;

  @override
  AccountSession get currentSession => session;

  @override
  Future<SignInOutcome> signInOrUpgrade(AccountProvider provider) =>
      onSignIn(provider);

  @override
  Future<void> completeAccountLink(AccountSession targetSession) async {}

  @override
  Future<void> signOut() async {}
}

class _FakeLinkClient implements AccountLinkClient {
  @override
  Future<AccountLinkStatus> beginLink({
    required String requestId,
    required String targetIdentityToken,
  }) async => AccountLinkStatus(
    linkId: 'link-a11y',
    phase: AccountLinkPhase.ACCOUNT_LINK_PHASE_COMPLETE,
  );

  @override
  Future<AccountLinkStatus> resolveConflict({
    required String linkId,
    required String requestId,
    required String sessionId,
    required String expectedGuestMemberId,
    required String expectedAccountMemberId,
    required KeepAccountLinkMembership keep,
  }) async => AccountLinkStatus(
    linkId: linkId,
    phase: AccountLinkPhase.ACCOUNT_LINK_PHASE_COMPLETE,
  );

  @override
  Future<AccountLinkStatus> getStatus({required String linkId}) async =>
      AccountLinkStatus(
        linkId: linkId,
        phase: AccountLinkPhase.ACCOUNT_LINK_PHASE_COMPLETE,
      );
}

/// Pumps a host screen whose one button opens the sign-in sheet, taps it,
/// and leaves the sheet open for the guideline checks.
Future<void> _showSheet(
  WidgetTester tester, {
  required Brightness brightness,
  required _FakeAuthClient auth,
  SignInEntryPoint entryPoint = SignInEntryPoint.home,
}) async {
  setPhoneSize(tester);
  final controller = AccountController(
    authClient: auth,
    linkClient: _FakeLinkClient(),
  );
  addTearDown(controller.dispose);
  await tester.pumpWidget(
    buildDekkiTestApp(
      brightness: brightness,
      disableAnimations: true,
      child: Builder(
        builder: (context) => Center(
          child: FilledButton(
            onPressed: () => showSignInFlow(
              context,
              controller: controller,
              entryPoint: entryPoint,
            ),
            child: const Text('Open sign in'),
          ),
        ),
      ),
    ),
  );
  await tester.pumpAndSettle();
  await tester.tap(find.text('Open sign in'));
  await tester.pumpAndSettle();
}

void main() {
  setUpAll(loadBundledFonts);

  group('sign-in sheet', () {
    for (final brightness in Brightness.values) {
      testWidgets('guest idle (${brightness.name})', (tester) async {
        await _showSheet(
          tester,
          brightness: brightness,
          auth: _FakeAuthClient(onSignIn: (_) async => const SignInCancelled()),
        );
        expect(find.text('Sign in to Dekki'), findsOneWidget);
        expect(
          find.text('Keep your tables, stacks, and history across devices.'),
          findsOneWidget,
        );
        expect(
          find.text(
            'Upgrading from a guest keeps your current tables and seats.',
          ),
          findsOneWidget,
        );
        await checkA11yGuidelines(tester);

        // Each provider and the dismiss control is one labelled button,
        // not an icon plus a separate text fragment.
        for (final label in [
          'Continue with Google',
          'Continue with Apple',
          'Not now',
        ]) {
          expect(
            tester.getSemantics(find.text(label)),
            isSemantics(label: label, isButton: true, hasTapAction: true),
          );
        }
        expect(tester.takeException(), isNull);
      });

      testWidgets('signed-in settings entry (${brightness.name})', (
        tester,
      ) async {
        await _showSheet(
          tester,
          brightness: brightness,
          entryPoint: SignInEntryPoint.settings,
          auth: _FakeAuthClient(
            session: const AccountSession.signedIn(
              provider: AccountProvider.google,
              displayName: 'Priya',
            ),
            onSignIn: (_) async => const SignInCancelled(),
          ),
        );
        expect(find.text('Account'), findsOneWidget);
        expect(
          find.text(
            'Upgrade this guest session or sign in to an existing account.',
          ),
          findsOneWidget,
        );
        await checkA11yGuidelines(tester);
        expect(tester.takeException(), isNull);
      });

      testWidgets('busy while provider prompt is open (${brightness.name})', (
        tester,
      ) async {
        final pending = Completer<SignInOutcome>();
        await _showSheet(
          tester,
          brightness: brightness,
          auth: _FakeAuthClient(onSignIn: (_) => pending.future),
        );
        await tester.tap(find.text('Continue with Google'));
        await tester.pump();
        expect(find.text('Signing in…'), findsOneWidget);
        expect(find.text('Continue with Apple'), findsOneWidget);
        await checkA11yGuidelines(tester);

        // The other controls are disabled while a provider attempt is in
        // flight, so they cannot be activated a second time.
        final apple = tester.getSemantics(find.text('Continue with Apple'));
        expect(apple.flagsCollection.isEnabled, ui.Tristate.isFalse);
        final notNow = tester.getSemantics(find.text('Not now'));
        expect(notNow.flagsCollection.isEnabled, ui.Tristate.isFalse);

        pending.complete(const SignInCancelled());
        await tester.pumpAndSettle();
        expect(find.text('Sign in to Dekki'), findsNothing);
        expect(tester.takeException(), isNull);
      });

      testWidgets('provider error is announced (${brightness.name})', (
        tester,
      ) async {
        const message = 'Google sign-in is unavailable. Try again.';
        await _showSheet(
          tester,
          brightness: brightness,
          auth: _FakeAuthClient(
            onSignIn: (_) async => const SignInFailed(message),
          ),
        );
        await tester.tap(find.text('Continue with Google'));
        await tester.pumpAndSettle();
        expect(find.text(message), findsOneWidget);

        // The error appears in place without moving focus, so it must be
        // a live region for a screen reader to announce it (the pattern
        // the join and report-name errors already follow).
        final semantics = tester.ensureSemantics();
        try {
          expect(
            tester.getSemantics(find.bySemanticsLabel(message)),
            isSemantics(label: message, isLiveRegion: true),
          );
        } finally {
          semantics.dispose();
        }
        await checkA11yGuidelines(tester);

        // The sheet recovers: providers are enabled again for a retry.
        expect(
          tester.getSemantics(find.text('Continue with Google')),
          isSemantics(
            label: 'Continue with Google',
            isButton: true,
            hasTapAction: true,
            isEnabled: true,
          ),
        );
        expect(tester.takeException(), isNull);
      });
    }
  });
}
