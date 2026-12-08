import 'package:dekki/api/gen/dekki/card/v1/account.pb.dart';
import 'package:dekki/core/core.dart';
import 'package:dekki/features/account/account.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../../core/test_helpers.dart';

class _GoldenAuthClient implements AccountAuthClient {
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

class _GoldenLinkClient implements AccountLinkClient {
  _GoldenLinkClient(this.status);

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

enum _Case { idle, midHand }

void main() {
  setUpAll(loadTestFonts);

  final cases = <({_Case kind, Brightness brightness, double scale})>[
    for (final brightness in Brightness.values)
      for (final scale in [1.0, 2.0])
        (kind: _Case.idle, brightness: brightness, scale: scale),
    (kind: _Case.midHand, brightness: Brightness.light, scale: 1.0),
  ];

  for (final tc in cases) {
    testWidgets(
      'account collision golden (${tc.kind.name}, ${tc.brightness.name}, '
      '${tc.scale}x text)',
      (tester) async {
        tester.view.physicalSize = const Size(390, 960);
        tester.view.devicePixelRatio = 1.0;
        addTearDown(tester.view.reset);

        final status = AccountLinkStatus(
          linkId: 'link-golden',
          phase: AccountLinkPhase.ACCOUNT_LINK_PHASE_NEEDS_RESOLUTION,
          conflicts: [
            AccountLinkConflict(
              sessionId: 'friday-holdem',
              guestMemberId: 'g1',
              accountMemberId: 'a1',
              canResolve: tc.kind == _Case.idle,
            ),
          ],
        );
        final controller = AccountController(
          authClient: _GoldenAuthClient(),
          linkClient: _GoldenLinkClient(status),
        );
        await controller.signInWith(AccountProvider.google);

        await tester.pumpWidget(
          MaterialApp(
            debugShowCheckedModeBanner: false,
            theme: tc.brightness == Brightness.dark
                ? DekkiTheme.dark()
                : DekkiTheme.light(),
            builder: (context, inner) {
              final media = MediaQuery.of(context);
              return MediaQuery(
                data: media.copyWith(textScaler: TextScaler.linear(tc.scale)),
                child: inner!,
              );
            },
            home: AccountCollisionScreen(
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

        final scaleTag = tc.scale == 1.0 ? '1x' : '2x';
        await expectLater(
          find.byType(AccountCollisionScreen),
          matchesGoldenFile(
            'goldens/account_collision_${tc.kind.name}_'
            '${tc.brightness.name}_$scaleTag.png',
          ),
        );
      },
    );
  }
}
