import 'dart:async';

import 'package:dekki/api/gen/dekki/card/v1/account.pb.dart';
import 'package:dekki/app_config.dart';
import 'package:dekki/core/core.dart';
import 'package:dekki/features/account/account.dart';
import 'package:dekki/features/settings/settings.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

class _FakeAuthClient implements AccountAuthClient {
  _FakeAuthClient({required this.onSignIn, AccountSession? initial})
    : _session = initial ?? const AccountSession.guest(displayName: 'Guest');

  AccountSession _session;
  final Future<SignInOutcome> Function(AccountProvider provider) onSignIn;
  final List<AccountProvider> signInCalls = [];
  int completeLinkCalls = 0;
  int signOutCalls = 0;

  @override
  AccountSession get currentSession => _session;

  @override
  Future<SignInOutcome> signInOrUpgrade(AccountProvider provider) async {
    signInCalls.add(provider);
    final outcome = await onSignIn(provider);
    if (outcome is SignInCompleted) {
      _session = outcome.session;
    }
    return outcome;
  }

  @override
  Future<void> completeAccountLink(AccountSession targetSession) async {
    completeLinkCalls++;
    _session = targetSession;
  }

  @override
  Future<void> signOut() async {
    signOutCalls++;
    _session = const AccountSession.guest();
  }
}

class _ResolveCall {
  const _ResolveCall({
    required this.linkId,
    required this.requestId,
    required this.sessionId,
    required this.expectedGuestMemberId,
    required this.expectedAccountMemberId,
    required this.keep,
  });

  final String linkId;
  final String requestId;
  final String sessionId;
  final String expectedGuestMemberId;
  final String expectedAccountMemberId;
  final KeepAccountLinkMembership keep;
}

class _FakeLinkClient implements AccountLinkClient {
  _FakeLinkClient({
    this.beginResult,
    this.resolveResult,
    this.statusResult,
    this.beginFailuresRemaining = 0,
    this.resolveFailuresRemaining = 0,
  });

  AccountLinkStatus? beginResult;
  AccountLinkStatus? resolveResult;
  AccountLinkStatus? statusResult;

  /// When set, resolveConflict waits for this gate before answering.
  Completer<AccountLinkStatus>? resolveGate;
  int beginFailuresRemaining;
  int resolveFailuresRemaining;

  final List<String> beginTokens = [];
  final List<String> beginRequestIds = [];
  final List<_ResolveCall> resolveCalls = [];
  final List<String> statusCalls = [];

  @override
  Future<AccountLinkStatus> beginLink({
    required String requestId,
    required String targetIdentityToken,
  }) async {
    beginTokens.add(targetIdentityToken);
    beginRequestIds.add(requestId);
    if (beginFailuresRemaining > 0) {
      beginFailuresRemaining--;
      throw StateError('network timeout');
    }
    return beginResult ??
        AccountLinkStatus(
          linkId: 'link-1',
          phase: AccountLinkPhase.ACCOUNT_LINK_PHASE_COMPLETE,
        );
  }

  @override
  Future<AccountLinkStatus> resolveConflict({
    required String linkId,
    required String requestId,
    required String sessionId,
    required String expectedGuestMemberId,
    required String expectedAccountMemberId,
    required KeepAccountLinkMembership keep,
  }) async {
    resolveCalls.add(
      _ResolveCall(
        linkId: linkId,
        requestId: requestId,
        sessionId: sessionId,
        expectedGuestMemberId: expectedGuestMemberId,
        expectedAccountMemberId: expectedAccountMemberId,
        keep: keep,
      ),
    );
    if (resolveFailuresRemaining > 0) {
      resolveFailuresRemaining--;
      throw StateError('network timeout');
    }
    final gate = resolveGate;
    if (gate != null) return gate.future;
    return resolveResult ??
        AccountLinkStatus(
          linkId: linkId,
          phase: AccountLinkPhase.ACCOUNT_LINK_PHASE_COMPLETE,
        );
  }

  @override
  Future<AccountLinkStatus> getStatus({required String linkId}) async {
    statusCalls.add(linkId);
    return statusResult ??
        AccountLinkStatus(
          linkId: linkId,
          phase: AccountLinkPhase.ACCOUNT_LINK_PHASE_COMPLETE,
        );
  }
}

Widget _hostApp({
  required String screenLabel,
  required AccountController controller,
  required SignInEntryPoint entryPoint,
  required ValueChanged<AccountFlowResult> onResult,
  ConflictDisplayResolver? conflictInfo,
}) {
  return MaterialApp(
    theme: DekkiTheme.light(),
    home: Scaffold(
      appBar: AppBar(title: Text(screenLabel)),
      body: Builder(
        builder: (context) => Center(
          child: FilledButton(
            onPressed: () async {
              final result = await showSignInFlow(
                context,
                controller: controller,
                entryPoint: entryPoint,
                conflictInfo: conflictInfo,
              );
              onResult(result);
            },
            child: const Text('Open sign in'),
          ),
        ),
      ),
    ),
  );
}

void main() {
  testWidgets('sign in from Home upgrades guest and returns to Home', (
    tester,
  ) async {
    const signedIn = AccountSession.signedIn(
      provider: AccountProvider.google,
      displayName: 'Priya',
    );
    final auth = _FakeAuthClient(
      onSignIn: (_) async => const SignInCompleted(signedIn),
    );
    final link = _FakeLinkClient();
    final controller = AccountController(authClient: auth, linkClient: link);
    AccountFlowResult? result;

    await tester.pumpWidget(
      _hostApp(
        screenLabel: 'Home',
        controller: controller,
        entryPoint: SignInEntryPoint.home,
        onResult: (r) => result = r,
      ),
    );

    await tester.tap(find.text('Open sign in'));
    await tester.pumpAndSettle();
    expect(find.text('Sign in to Dekki'), findsOneWidget);
    expect(
      find.text('Keep your tables, stacks, and history across devices.'),
      findsOneWidget,
    );

    await tester.tap(find.text('Continue with Google'));
    await tester.pumpAndSettle();

    expect(result, AccountFlowResult.signedIn);
    expect(controller.isSignedIn, isTrue);
    expect(controller.session, signedIn);
    expect(controller.session.statusLabel, 'Priya · Google');
    expect(find.text('Home'), findsOneWidget);
    expect(link.beginTokens, isEmpty);
  });

  testWidgets('sign in from History returns to History when done', (
    tester,
  ) async {
    const signedIn = AccountSession.signedIn(
      provider: AccountProvider.apple,
      displayName: 'Leo',
    );
    final auth = _FakeAuthClient(
      onSignIn: (_) async => const SignInCompleted(signedIn),
    );
    final controller = AccountController(
      authClient: auth,
      linkClient: _FakeLinkClient(),
    );
    AccountFlowResult? result;

    await tester.pumpWidget(
      _hostApp(
        screenLabel: 'History',
        controller: controller,
        entryPoint: SignInEntryPoint.history,
        onResult: (r) => result = r,
      ),
    );

    await tester.tap(find.text('Open sign in'));
    await tester.pumpAndSettle();
    expect(
      find.text('Sign in to keep your table and hand history on every device.'),
      findsOneWidget,
    );

    await tester.tap(find.text('Continue with Apple'));
    await tester.pumpAndSettle();

    expect(result, AccountFlowResult.signedIn);
    expect(controller.session.provider, AccountProvider.apple);
    expect(find.text('History'), findsOneWidget);
  });

  testWidgets('quiet post-hand prompt dismisses or opens sign-in', (
    tester,
  ) async {
    var dismissed = false;
    var tappedSignIn = false;

    await tester.pumpWidget(
      MaterialApp(
        theme: DekkiTheme.light(),
        home: Scaffold(
          body: PostHandSignInPrompt(
            onSignIn: () => tappedSignIn = true,
            onDismiss: () => dismissed = true,
          ),
        ),
      ),
    );

    await tester.tap(find.text('Sign in'));
    expect(tappedSignIn, isTrue);

    await tester.tap(find.byTooltip('Dismiss'));
    expect(dismissed, isTrue);
  });

  testWidgets(
    'existing-account collision opens resolution screen, keeps memberships intact until confirmed, and resolves choice',
    (tester) async {
      const target = AccountSession.signedIn(
        provider: AccountProvider.google,
        displayName: 'Priya',
      );
      final auth = _FakeAuthClient(
        onSignIn: (_) async => const SignInExistingAccount(
          targetAccountId: 'uid-priya',
          targetIdentityToken: 'tok-target',
          targetSession: target,
        ),
      );
      final conflict = AccountLinkConflict(
        sessionId: 'friday-table',
        guestMemberId: 'guest-m1',
        accountMemberId: 'acct-m2',
        canResolve: true,
      );
      final link = _FakeLinkClient(
        beginResult: AccountLinkStatus(
          linkId: 'link-99',
          phase: AccountLinkPhase.ACCOUNT_LINK_PHASE_NEEDS_RESOLUTION,
          conflicts: [conflict],
        ),
        resolveResult: AccountLinkStatus(
          linkId: 'link-99',
          phase: AccountLinkPhase.ACCOUNT_LINK_PHASE_COMPLETE,
        ),
      );
      final controller = AccountController(authClient: auth, linkClient: link);
      AccountFlowResult? result;

      await tester.pumpWidget(
        _hostApp(
          screenLabel: 'Friday Table',
          controller: controller,
          entryPoint: SignInEntryPoint.postHandPrompt,
          onResult: (r) => result = r,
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
      );

      await tester.tap(find.text('Open sign in'));
      await tester.pumpAndSettle();
      await tester.tap(find.text('Continue with Google'));
      await tester.pumpAndSettle();

      // Collision screen is visible; session is still guest until resolved.
      expect(find.text('Choose which seat to keep'), findsOneWidget);
      expect(find.text('Friday Night Hold’em'), findsOneWidget);
      expect(find.text('Priya (Phone)'), findsOneWidget);
      expect(find.text('Priya'), findsOneWidget);
      expect(
        find.text('1,450 chips · 12 hands in table history'),
        findsOneWidget,
      );
      expect(
        find.text('900 chips · 40 hands in table history'),
        findsOneWidget,
      );
      expect(controller.isSignedIn, isFalse);
      expect(auth.completeLinkCalls, 0);

      // Select the guest membership and confirm.
      await tester.tap(find.text('Priya (Phone)'));
      await tester.pumpAndSettle();
      await tester.tap(find.text('Keep selected membership'));
      await tester.pumpAndSettle();

      expect(result, AccountFlowResult.linked);
      expect(controller.isSignedIn, isTrue);
      expect(controller.session, target);
      expect(auth.completeLinkCalls, 1);
      expect(link.resolveCalls, hasLength(1));
      final call = link.resolveCalls.single;
      expect(call.linkId, 'link-99');
      expect(call.sessionId, 'friday-table');
      expect(call.expectedGuestMemberId, 'guest-m1');
      expect(call.expectedAccountMemberId, 'acct-m2');
      expect(
        call.keep,
        KeepAccountLinkMembership.KEEP_ACCOUNT_LINK_MEMBERSHIP_GUEST,
      );
      expect(find.text('Friday Table'), findsOneWidget);
    },
  );

  testWidgets(
    'cancelling collision resolution returns to current table with session and memberships intact',
    (tester) async {
      const target = AccountSession.signedIn(
        provider: AccountProvider.google,
        displayName: 'Priya',
      );
      final auth = _FakeAuthClient(
        onSignIn: (_) async => const SignInExistingAccount(
          targetAccountId: 'uid-priya',
          targetIdentityToken: 'tok-target',
          targetSession: target,
        ),
      );
      final link = _FakeLinkClient(
        beginResult: AccountLinkStatus(
          linkId: 'link-cancel',
          phase: AccountLinkPhase.ACCOUNT_LINK_PHASE_NEEDS_RESOLUTION,
          conflicts: [
            AccountLinkConflict(
              sessionId: 'table-1',
              guestMemberId: 'g1',
              accountMemberId: 'a1',
              canResolve: true,
            ),
          ],
        ),
      );
      final controller = AccountController(authClient: auth, linkClient: link);
      AccountFlowResult? result;

      await tester.pumpWidget(
        _hostApp(
          screenLabel: 'Current Table',
          controller: controller,
          entryPoint: SignInEntryPoint.postHandPrompt,
          onResult: (r) => result = r,
        ),
      );

      await tester.tap(find.text('Open sign in'));
      await tester.pumpAndSettle();
      await tester.tap(find.text('Continue with Google'));
      await tester.pumpAndSettle();
      expect(find.text('Choose which seat to keep'), findsOneWidget);

      await tester.tap(find.text('Cancel and return to table'));
      await tester.pumpAndSettle();

      expect(result, AccountFlowResult.cancelled);
      expect(controller.isSignedIn, isFalse);
      expect(controller.pendingLink, isNull);
      expect(auth.completeLinkCalls, 0);
      expect(link.resolveCalls, isEmpty);
      expect(find.text('Current Table'), findsOneWidget);
    },
  );

  testWidgets(
    'active-hand collision blocks resolution and respects owner required_choice',
    (tester) async {
      const target = AccountSession.signedIn(
        provider: AccountProvider.apple,
        displayName: 'Sam',
      );
      final auth = _FakeAuthClient(
        onSignIn: (_) async => const SignInExistingAccount(
          targetAccountId: 'uid-sam',
          targetIdentityToken: 'tok-sam',
          targetSession: target,
        ),
      );
      final link = _FakeLinkClient(
        beginResult: AccountLinkStatus(
          linkId: 'link-hand',
          phase: AccountLinkPhase.ACCOUNT_LINK_PHASE_NEEDS_RESOLUTION,
          conflicts: [
            AccountLinkConflict(
              sessionId: 'hearts-1',
              guestMemberId: 'g1',
              accountMemberId: 'a1',
              canResolve: false,
              requiredChoice: KeepAccountLinkMembership
                  .KEEP_ACCOUNT_LINK_MEMBERSHIP_ACCOUNT,
            ),
          ],
        ),
        statusResult: AccountLinkStatus(
          linkId: 'link-hand',
          phase: AccountLinkPhase.ACCOUNT_LINK_PHASE_NEEDS_RESOLUTION,
          conflicts: [
            AccountLinkConflict(
              sessionId: 'hearts-1',
              guestMemberId: 'g1',
              accountMemberId: 'a1',
              canResolve: true,
              requiredChoice: KeepAccountLinkMembership
                  .KEEP_ACCOUNT_LINK_MEMBERSHIP_ACCOUNT,
            ),
          ],
        ),
      );
      final controller = AccountController(authClient: auth, linkClient: link);

      await tester.pumpWidget(
        _hostApp(
          screenLabel: 'Hearts Table',
          controller: controller,
          entryPoint: SignInEntryPoint.postHandPrompt,
          onResult: (_) {},
          conflictInfo: (_) => const ConflictDisplayInfo(
            tableTitle: 'Sunday Hearts',
            guestMemberName: 'Sam (Guest)',
            accountMemberName: 'Sam',
          ),
        ),
      );

      await tester.tap(find.text('Open sign in'));
      await tester.pumpAndSettle();
      await tester.tap(find.text('Continue with Apple'));
      await tester.pumpAndSettle();

      expect(find.text('Hand in progress'), findsOneWidget);
      expect(find.text('Table owner must be kept.'), findsOneWidget);
      await tester.scrollUntilVisible(find.text('Check again'), 100);
      expect(find.text('Check again'), findsOneWidget);
      expect(find.text('Keep selected membership'), findsNothing);
      expect(controller.isSignedIn, isFalse);

      // Hand finishes; Check again refreshes status and enables confirm with
      // owner choice pre-selected.
      await tester.tap(find.text('Check again'));
      await tester.pumpAndSettle();
      expect(link.statusCalls, ['link-hand']);
      await tester.scrollUntilVisible(
        find.text('Keep selected membership'),
        100,
      );
      expect(find.text('Keep selected membership'), findsOneWidget);

      await tester.tap(find.text('Keep selected membership'));
      await tester.pumpAndSettle();
      expect(
        link.resolveCalls.single.keep,
        KeepAccountLinkMembership.KEEP_ACCOUNT_LINK_MEMBERSHIP_ACCOUNT,
      );
      expect(controller.isSignedIn, isTrue);
    },
  );

  testWidgets('Settings shows signed-in provider and Sign out action', (
    tester,
  ) async {
    final prefs = SettingsController(InMemorySettingsStore());
    var signedOut = false;

    await tester.pumpWidget(
      MaterialApp(
        theme: DekkiTheme.light(),
        home: SettingsPage(
          controller: prefs,
          config: AppConfig.forFlavor(AppFlavor.prod),
          accountStatus: 'Priya · Google',
          onAccountTap: () {},
          onSignOut: () async => signedOut = true,
          loadAppVersion: () async => '1.0.0+1',
        ),
      ),
    );
    await tester.pumpAndSettle();

    expect(find.text('Priya · Google'), findsOneWidget);
    expect(find.text('Sign out'), findsOneWidget);
    expect(find.text('Sign in'), findsNothing);

    await tester.tap(find.text('Sign out'));
    await tester.pumpAndSettle();
    expect(signedOut, isTrue);
  });

  testWidgets(
    'retries after an unknown outcome reuse the same request_id for beginLink and resolveConflict',
    (tester) async {
      const target = AccountSession.signedIn(
        provider: AccountProvider.google,
        displayName: 'Priya',
      );
      var tokenCounter = 0;
      final auth = _FakeAuthClient(
        onSignIn: (_) async => SignInExistingAccount(
          targetAccountId: 'uid-priya',
          targetIdentityToken: 'tok-retry-${++tokenCounter}',
          targetSession: target,
        ),
      );
      final conflict = AccountLinkConflict(
        sessionId: 'table-raw-id',
        guestMemberId: 'member-guest-raw',
        accountMemberId: 'member-acct-raw',
        canResolve: true,
      );
      final link = _FakeLinkClient(
        beginFailuresRemaining: 1,
        resolveFailuresRemaining: 1,
        beginResult: AccountLinkStatus(
          linkId: 'link-retry',
          phase: AccountLinkPhase.ACCOUNT_LINK_PHASE_NEEDS_RESOLUTION,
          conflicts: [conflict],
        ),
        resolveResult: AccountLinkStatus(
          linkId: 'link-retry',
          phase: AccountLinkPhase.ACCOUNT_LINK_PHASE_COMPLETE,
        ),
      );
      var counter = 0;
      final controller = AccountController(
        authClient: auth,
        linkClient: link,
        requestIdGenerator: () => 'req-${++counter}',
      );
      AccountFlowResult? result;

      await tester.pumpWidget(
        _hostApp(
          screenLabel: 'Retry Table',
          controller: controller,
          entryPoint: SignInEntryPoint.home,
          onResult: (r) => result = r,
        ),
      );

      // First beginLink throws; retry gets a fresh provider token for the same
      // account and must still reuse the exact same request_id.
      await tester.tap(find.text('Open sign in'));
      await tester.pumpAndSettle();
      await tester.tap(find.text('Continue with Google'));
      await tester.pumpAndSettle();
      expect(
        find.text('Could not start account linking. Try again.'),
        findsOneWidget,
      );

      await tester.tap(find.text('Continue with Google'));
      await tester.pumpAndSettle();
      expect(tokenCounter, 2);
      expect(link.beginRequestIds, ['req-1', 'req-1']);

      // Fallback labels when conflictInfo is absent must not expose raw IDs.
      expect(find.text('This table'), findsOneWidget);
      expect(find.text('Guest seat'), findsOneWidget);
      expect(find.text('Account seat'), findsOneWidget);
      expect(find.textContaining('table-raw-id'), findsNothing);
      expect(find.textContaining('member-guest-raw'), findsNothing);

      // First resolveConflict throws; retry must reuse the exact same request_id.
      await tester.tap(find.text('Guest seat'));
      await tester.pumpAndSettle();
      await tester.tap(find.text('Keep selected membership'));
      await tester.pumpAndSettle();
      expect(
        find.text('Could not save your choice. Try again.'),
        findsOneWidget,
      );

      await tester.tap(find.text('Keep selected membership'));
      await tester.pumpAndSettle();
      expect(link.resolveCalls, hasLength(2));
      expect(link.resolveCalls[0].requestId, 'req-2');
      expect(link.resolveCalls[1].requestId, 'req-2');
      expect(result, AccountFlowResult.linked);
      expect(controller.isSignedIn, isTrue);
    },
  );

  testWidgets(
    'pending link with no conflicts offers Check again and completes once server finishes',
    (tester) async {
      const target = AccountSession.signedIn(
        provider: AccountProvider.google,
        displayName: 'Priya',
      );
      final auth = _FakeAuthClient(
        onSignIn: (_) async => const SignInExistingAccount(
          targetAccountId: 'uid-priya',
          targetIdentityToken: 'tok-pending',
          targetSession: target,
        ),
      );
      final link = _FakeLinkClient(
        beginResult: AccountLinkStatus(
          linkId: 'link-pending',
          phase: AccountLinkPhase.ACCOUNT_LINK_PHASE_PENDING,
        ),
        statusResult: AccountLinkStatus(
          linkId: 'link-pending',
          phase: AccountLinkPhase.ACCOUNT_LINK_PHASE_COMPLETE,
        ),
      );
      final controller = AccountController(authClient: auth, linkClient: link);
      AccountFlowResult? result;

      await tester.pumpWidget(
        _hostApp(
          screenLabel: 'Home',
          controller: controller,
          entryPoint: SignInEntryPoint.home,
          onResult: (r) => result = r,
        ),
      );

      await tester.tap(find.text('Open sign in'));
      await tester.pumpAndSettle();
      await tester.tap(find.text('Continue with Google'));
      await tester.pumpAndSettle();

      expect(find.text('Finishing account link'), findsOneWidget);
      expect(find.text('Check again'), findsOneWidget);
      expect(controller.isSignedIn, isFalse);

      await tester.tap(find.text('Check again'));
      await tester.pumpAndSettle();

      expect(link.statusCalls, ['link-pending']);
      expect(result, AccountFlowResult.linked);
      expect(controller.isSignedIn, isTrue);
      expect(find.text('Home'), findsOneWidget);
    },
  );

  testWidgets(
    'dismissing the sheet mid-sign-in still opens collision resolution',
    (tester) async {
      const target = AccountSession.signedIn(
        provider: AccountProvider.google,
        displayName: 'Priya',
      );
      final signInGate = Completer<SignInOutcome>();
      final auth = _FakeAuthClient(onSignIn: (_) => signInGate.future);
      final link = _FakeLinkClient(
        beginResult: AccountLinkStatus(
          linkId: 'link-dismissed',
          phase: AccountLinkPhase.ACCOUNT_LINK_PHASE_NEEDS_RESOLUTION,
          conflicts: [
            AccountLinkConflict(
              sessionId: 'table-1',
              guestMemberId: 'g1',
              accountMemberId: 'a1',
              canResolve: true,
            ),
          ],
        ),
      );
      final controller = AccountController(authClient: auth, linkClient: link);
      AccountFlowResult? result;

      await tester.pumpWidget(
        _hostApp(
          screenLabel: 'Current Table',
          controller: controller,
          entryPoint: SignInEntryPoint.postHandPrompt,
          onResult: (r) => result = r,
        ),
      );

      await tester.tap(find.text('Open sign in'));
      await tester.pumpAndSettle();
      await tester.tap(find.text('Continue with Google'));
      await tester.pump();
      expect(find.text('Signing in…'), findsOneWidget);

      // Dismiss the sheet while the provider sign-in is in flight.
      // The flow must not report a cancellation yet: the link the
      // sign-in starts still needs its resolution screen.
      await tester.tap(find.byTooltip('Close'));
      await tester.pumpAndSettle();
      expect(find.text('Current Table'), findsOneWidget);
      expect(result, isNull);

      signInGate.complete(
        const SignInExistingAccount(
          targetAccountId: 'uid-priya',
          targetIdentityToken: 'tok-priya',
          targetSession: target,
        ),
      );
      await tester.pumpAndSettle();

      expect(find.text('Choose which seat to keep'), findsOneWidget);
      expect(controller.isSignedIn, isFalse);
      expect(controller.pendingLink, isNotNull);
      expect(result, isNull);

      await tester.tap(find.text('Cancel and return to table'));
      await tester.pumpAndSettle();

      expect(result, AccountFlowResult.cancelled);
      expect(controller.isSignedIn, isFalse);
      expect(controller.pendingLink, isNull);
      expect(find.text('Current Table'), findsOneWidget);
    },
  );

  testWidgets(
    'dismissing the sheet mid-sign-in reports the completed sign-in',
    (tester) async {
      const signedIn = AccountSession.signedIn(
        provider: AccountProvider.google,
        displayName: 'Priya',
      );
      final signInGate = Completer<SignInOutcome>();
      final auth = _FakeAuthClient(onSignIn: (_) => signInGate.future);
      final controller = AccountController(
        authClient: auth,
        linkClient: _FakeLinkClient(),
      );
      AccountFlowResult? result;

      await tester.pumpWidget(
        _hostApp(
          screenLabel: 'Home',
          controller: controller,
          entryPoint: SignInEntryPoint.home,
          onResult: (r) => result = r,
        ),
      );

      await tester.tap(find.text('Open sign in'));
      await tester.pumpAndSettle();
      await tester.tap(find.text('Continue with Google'));
      await tester.pump();
      expect(find.text('Signing in…'), findsOneWidget);

      await tester.tap(find.byTooltip('Close'));
      await tester.pumpAndSettle();
      expect(find.text('Home'), findsOneWidget);
      expect(result, isNull);

      signInGate.complete(const SignInCompleted(signedIn));
      await tester.pumpAndSettle();

      // The guest upgrade completed, so the flow reports signedIn,
      // not the cancellation the dismissal looked like.
      expect(result, AccountFlowResult.signedIn);
      expect(controller.isSignedIn, isTrue);
      expect(find.text('Home'), findsOneWidget);
    },
  );

  testWidgets('back during collision resolve does not cancel the submission', (
    tester,
  ) async {
    const target = AccountSession.signedIn(
      provider: AccountProvider.google,
      displayName: 'Priya',
    );
    final auth = _FakeAuthClient(
      onSignIn: (_) async => const SignInExistingAccount(
        targetAccountId: 'uid-priya',
        targetIdentityToken: 'tok-priya',
        targetSession: target,
      ),
    );
    final link = _FakeLinkClient(
      beginResult: AccountLinkStatus(
        linkId: 'link-back',
        phase: AccountLinkPhase.ACCOUNT_LINK_PHASE_NEEDS_RESOLUTION,
        conflicts: [
          AccountLinkConflict(
            sessionId: 'table-1',
            guestMemberId: 'g1',
            accountMemberId: 'a1',
            canResolve: true,
          ),
        ],
      ),
    );
    final controller = AccountController(authClient: auth, linkClient: link);
    AccountFlowResult? result;

    await tester.pumpWidget(
      _hostApp(
        screenLabel: 'Current Table',
        controller: controller,
        entryPoint: SignInEntryPoint.postHandPrompt,
        onResult: (r) => result = r,
      ),
    );

    await tester.tap(find.text('Open sign in'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Continue with Google'));
    await tester.pumpAndSettle();
    expect(find.text('Choose which seat to keep'), findsOneWidget);

    await tester.tap(find.text('Guest seat'));
    await tester.pumpAndSettle();
    link.resolveGate = Completer<AccountLinkStatus>();
    await tester.tap(find.text('Keep selected membership'));
    await tester.pump();
    expect(link.resolveCalls, hasLength(1));

    // System back while the resolve is in flight must not cancel:
    // the server may already have applied the choice.
    final navigator = tester.state<NavigatorState>(
      find.byType(Navigator).first,
    );
    await navigator.maybePop();
    await tester.pumpAndSettle();
    expect(find.text('Choose which seat to keep'), findsOneWidget);
    expect(result, isNull);
    expect(controller.pendingLink, isNotNull);

    link.resolveGate!.complete(
      AccountLinkStatus(
        linkId: 'link-back',
        phase: AccountLinkPhase.ACCOUNT_LINK_PHASE_COMPLETE,
      ),
    );
    await tester.pumpAndSettle();

    expect(result, AccountFlowResult.linked);
    expect(controller.isSignedIn, isTrue);
    expect(find.text('Current Table'), findsOneWidget);
  });
}
