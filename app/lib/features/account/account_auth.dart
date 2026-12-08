/// Auth and account-linking contracts for the Accounts UI (#88).
///
/// The UI talks to [AccountAuthClient] (Identity Platform providers, #69)
/// and [AccountLinkClient] (`AccountLinkService` RPCs, #66) through
/// [AccountController]. Tests inject fakes for both.
library;

import 'dart:convert';
import 'dart:math';

import 'package:flutter/foundation.dart';
import 'package:http/http.dart' as http;
import 'package:protobuf/protobuf.dart' show InvalidProtocolBufferException;

import '../../api/gen/dekki/card/v1/account.pb.dart';
import '../../api/gen/dekki/card/v1/common.pb.dart';

/// Supported sign-in providers (#69).
enum AccountProvider {
  google,
  apple;

  String get label => switch (this) {
    AccountProvider.google => 'Google',
    AccountProvider.apple => 'Apple',
  };

  String get buttonLabel => switch (this) {
    AccountProvider.google => 'Continue with Google',
    AccountProvider.apple => 'Continue with Apple',
  };
}

/// Where the player opened sign-in from (`docs/user-flows.md`).
enum SignInEntryPoint {
  home,
  history,
  postHandPrompt,
  settings;

  String get subtitle => switch (this) {
    SignInEntryPoint.home =>
      'Keep your tables, stacks, and history across devices.',
    SignInEntryPoint.history =>
      'Sign in to keep your table and hand history on every device.',
    SignInEntryPoint.postHandPrompt =>
      'Save this table and your history. Your current seat stays intact.',
    SignInEntryPoint.settings =>
      'Upgrade this guest session or sign in to an existing account.',
  };
}

/// The caller's current account state.
@immutable
class AccountSession {
  const AccountSession.guest({this.displayName})
    : isGuest = true,
      provider = null,
      email = null;

  const AccountSession.signedIn({
    required AccountProvider this.provider,
    this.displayName,
    this.email,
  }) : isGuest = false;

  final bool isGuest;
  final AccountProvider? provider;
  final String? displayName;
  final String? email;

  /// One-line status shown in Settings.
  String get statusLabel {
    if (isGuest) return 'Guest on this phone';
    final providerName = provider?.label ?? 'Account';
    if (displayName != null && displayName!.isNotEmpty) {
      return '$displayName · $providerName';
    }
    if (email != null && email!.isNotEmpty) {
      return '$email · $providerName';
    }
    return 'Signed in with $providerName';
  }

  @override
  bool operator ==(Object other) =>
      other is AccountSession &&
      other.isGuest == isGuest &&
      other.provider == provider &&
      other.displayName == displayName &&
      other.email == email;

  @override
  int get hashCode => Object.hash(isGuest, provider, displayName, email);
}

/// Result of attempting to sign in or upgrade a guest with [AccountProvider].
sealed class SignInOutcome {
  const SignInOutcome();
}

/// Sign-in or in-place guest upgrade completed without needing a link flow.
final class SignInCompleted extends SignInOutcome {
  const SignInCompleted(this.session);

  final AccountSession session;
}

/// The user cancelled the provider prompt; current session and table stay intact.
final class SignInCancelled extends SignInOutcome {
  const SignInCancelled();
}

/// The chosen credential already belongs to an existing account: open the
/// `#66` `AccountLinkService` flow using [targetIdentityToken].
///
/// [targetAccountId] is a stable identifier for the target account (such as the
/// Firebase UID or `issuer:subject`) used to key idempotent `BeginAccountLink`
/// retries even when the provider issues a fresh ID token on retry.
final class SignInExistingAccount extends SignInOutcome {
  const SignInExistingAccount({
    required this.targetAccountId,
    required this.targetIdentityToken,
    required this.targetSession,
  });

  final String targetAccountId;
  final String targetIdentityToken;
  final AccountSession targetSession;
}

/// The provider attempt failed with a player-facing message.
final class SignInFailed extends SignInOutcome {
  const SignInFailed(this.message);

  final String message;
}

/// Provider sign-in / guest-upgrade client.
abstract interface class AccountAuthClient {
  AccountSession get currentSession;

  /// Sign in with [provider], or upgrade the current guest in place.
  Future<SignInOutcome> signInOrUpgrade(AccountProvider provider);

  /// Complete switching to [targetSession] after an account link finishes.
  Future<void> completeAccountLink(AccountSession targetSession);

  /// Sign out of the current account and return to a guest session.
  Future<void> signOut();
}

/// RPC client for `dekki.card.v1.AccountLinkService` (#66).
abstract interface class AccountLinkClient {
  Future<AccountLinkStatus> beginLink({
    required String requestId,
    required String targetIdentityToken,
  });

  Future<AccountLinkStatus> resolveConflict({
    required String linkId,
    required String requestId,
    required String sessionId,
    required String expectedGuestMemberId,
    required String expectedAccountMemberId,
    required KeepAccountLinkMembership keep,
  });

  Future<AccountLinkStatus> getStatus({required String linkId});
}

/// Error returned by `AccountLinkService`.
final class AccountLinkConnectError implements Exception {
  AccountLinkConnectError._(this.status, this.code, this.message, this.details);

  final int status;
  final String code;
  final String message;
  final List<ErrorInfo> details;

  /// True when the server gave a definitive rejection (so a retry must mint
  /// a fresh `request_id` instead of replaying the rejected one). Network
  /// errors, timeouts, 5xx, and `unavailable`/`deadline_exceeded` have
  /// unknown outcomes and must reuse the same `request_id`.
  bool get isKnownRejection => switch (code) {
    'invalid_argument' ||
    'failed_precondition' ||
    'permission_denied' ||
    'unauthenticated' ||
    'not_found' ||
    'already_exists' => true,
    _ => status >= 400 && status < 500 && status != 408 && status != 429,
  };

  static AccountLinkConnectError fromResponse(http.Response response) {
    try {
      final Object? body = jsonDecode(utf8.decode(response.bodyBytes));
      if (body is Map<String, Object?>) {
        final code = body['code'];
        final message = body['message'];
        final details = body['details'];
        if (code is String) {
          return AccountLinkConnectError._(
            response.statusCode,
            code,
            message is String ? message : '',
            List.unmodifiable(
              details is List<Object?>
                  ? details.map(_decodeDetail).whereType<ErrorInfo>()
                  : const <ErrorInfo>[],
            ),
          );
        }
      }
    } on FormatException {
      // Malformed body still exposes HTTP status to callers.
    }
    return AccountLinkConnectError._(
      response.statusCode,
      'unknown',
      '',
      const [],
    );
  }

  static ErrorInfo? _decodeDetail(Object? detail) {
    if (detail is! Map<String, Object?> ||
        detail['type'] != 'dekki.card.v1.ErrorInfo') {
      return null;
    }
    final value = detail['value'];
    if (value is! String) return null;
    try {
      return ErrorInfo.fromBuffer(base64.decode(base64.normalize(value)));
    } on FormatException {
      return null;
    } on InvalidProtocolBufferException {
      return null;
    }
  }
}

/// Connect unary protobuf client for `dekki.card.v1.AccountLinkService`.
final class ConnectAccountLinkClient implements AccountLinkClient {
  ConnectAccountLinkClient({
    required this.baseUrl,
    required this.bearerToken,
    http.Client? httpClient,
  }) : _client = httpClient ?? http.Client();

  final Uri baseUrl;
  final Future<String?> Function() bearerToken;
  final http.Client _client;

  static const _servicePath = 'dekki.card.v1.AccountLinkService';

  @override
  Future<AccountLinkStatus> beginLink({
    required String requestId,
    required String targetIdentityToken,
  }) async {
    final request = BeginAccountLinkRequest(
      requestId: requestId,
      targetIdentityToken: targetIdentityToken,
    );
    final bytes = await _post('BeginAccountLink', request.writeToBuffer());
    return BeginAccountLinkResponse.fromBuffer(bytes).status;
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
    final request = ResolveAccountLinkConflictRequest(
      linkId: linkId,
      requestId: requestId,
      sessionId: sessionId,
      expectedGuestMemberId: expectedGuestMemberId,
      expectedAccountMemberId: expectedAccountMemberId,
      keep: keep,
    );
    final bytes = await _post(
      'ResolveAccountLinkConflict',
      request.writeToBuffer(),
    );
    return ResolveAccountLinkConflictResponse.fromBuffer(bytes).status;
  }

  @override
  Future<AccountLinkStatus> getStatus({required String linkId}) async {
    final request = GetAccountLinkStatusRequest(linkId: linkId);
    final bytes = await _post('GetAccountLinkStatus', request.writeToBuffer());
    return GetAccountLinkStatusResponse.fromBuffer(bytes).status;
  }

  Future<List<int>> _post(String method, List<int> body) async {
    final token = await bearerToken();
    final response = await _client.post(
      baseUrl.resolve('/$_servicePath/$method'),
      headers: {
        'Content-Type': 'application/proto',
        'Connect-Protocol-Version': '1',
        if (token != null && token.isNotEmpty) 'Authorization': 'Bearer $token',
      },
      body: body,
    );
    if (response.statusCode != 200) {
      throw AccountLinkConnectError.fromResponse(response);
    }
    return response.bodyBytes;
  }
}

/// Display metadata for a conflicting table membership, supplied by the
/// caller (from the live session or history snapshot) so the collision
/// resolution screen shows both member names, stacks, and history impact.
@immutable
class ConflictDisplayInfo {
  const ConflictDisplayInfo({
    required this.tableTitle,
    required this.guestMemberName,
    required this.accountMemberName,
    this.guestStack,
    this.accountStack,
    this.guestHandsPlayed,
    this.accountHandsPlayed,
  });

  final String tableTitle;
  final String guestMemberName;
  final String accountMemberName;
  final int? guestStack;
  final int? accountStack;
  final int? guestHandsPlayed;
  final int? accountHandsPlayed;
}

typedef ConflictDisplayResolver = ConflictDisplayInfo? Function(
  AccountLinkConflict conflict,
);

/// Generates a version 4 UUID for idempotent account-link requests.
String newAccountLinkRequestId() {
  final random = Random.secure();
  final bytes = List<int>.generate(16, (_) => random.nextInt(256));
  bytes[6] = (bytes[6] & 0x0f) | 0x40;
  bytes[8] = (bytes[8] & 0x3f) | 0x80;
  final hex = bytes
      .map((byte) => byte.toRadixString(16).padLeft(2, '0'))
      .join();
  return '${hex.substring(0, 8)}-${hex.substring(8, 12)}-'
      '${hex.substring(12, 16)}-${hex.substring(16, 20)}-'
      '${hex.substring(20, 32)}';
}

/// Pending account-link state held while conflicts are being resolved.
@immutable
class PendingAccountLink {
  const PendingAccountLink({required this.status, required this.targetSession});

  final AccountLinkStatus status;
  final AccountSession targetSession;
}

/// Outcome returned when the sign-in or collision-resolution flow closes.
enum AccountFlowResult {
  /// Signed in or guest upgraded in place; memberships kept.
  signedIn,

  /// Existing-account link completed (after resolving any conflicts).
  linked,

  /// Cancelled; current table, hand, and memberships remain intact.
  cancelled,
}

/// Coordinates sign-in, guest upgrade, account-link conflict resolution,
/// and sign-out for the Accounts UI (#88).
class AccountController extends ChangeNotifier {
  AccountController({
    required AccountAuthClient authClient,
    required this.linkClient,
    String Function()? requestIdGenerator,
  }) : _authClient = authClient,
       _requestId = requestIdGenerator ?? newAccountLinkRequestId,
       _session = authClient.currentSession;

  final AccountAuthClient _authClient;
  final AccountLinkClient linkClient;
  final String Function() _requestId;

  AccountSession _session;
  PendingAccountLink? _pendingLink;

  // Idempotency keys held across retries whose outcome is unknown (#88 / #565).
  String? _pendingBeginTargetAccountId;
  String? _pendingBeginRequestId;
  ({
    String linkId,
    String sessionId,
    String guestMemberId,
    String accountMemberId,
    KeepAccountLinkMembership keep,
  })?
  _pendingResolveKey;
  String? _pendingResolveRequestId;

  AccountSession get session => _session;
  bool get isSignedIn => !_session.isGuest;
  PendingAccountLink? get pendingLink => _pendingLink;

  void _clearBeginAttempt() {
    _pendingBeginTargetAccountId = null;
    _pendingBeginRequestId = null;
  }

  void _clearResolveAttempt() {
    _pendingResolveKey = null;
    _pendingResolveRequestId = null;
  }

  /// Attempts sign-in or in-place guest upgrade with [provider].
  ///
  /// When the credential already belongs to an existing account, starts
  /// `BeginAccountLink`. The same `request_id` is reused across retries
  /// after an unknown outcome so the server replays the same link instead
  /// of starting a second one. If conflicts need resolution, [pendingLink]
  /// is populated while [session] stays untouched until resolution completes.
  Future<SignInStepResult> signInWith(AccountProvider provider) async {
    final outcome = await _authClient.signInOrUpgrade(provider);
    switch (outcome) {
      case SignInCompleted(:final session):
        _clearBeginAttempt();
        _clearResolveAttempt();
        _session = session;
        _pendingLink = null;
        notifyListeners();
        return const SignInStepCompleted(AccountFlowResult.signedIn);
      case SignInCancelled():
        return const SignInStepCancelled();
      case SignInFailed(:final message):
        return SignInStepError(message);
      case SignInExistingAccount(
        :final targetAccountId,
        :final targetIdentityToken,
        :final targetSession,
      ):
        if (_pendingBeginTargetAccountId != targetAccountId ||
            _pendingBeginRequestId == null) {
          _pendingBeginTargetAccountId = targetAccountId;
          _pendingBeginRequestId = _requestId();
        }
        final requestId = _pendingBeginRequestId!;
        try {
          final status = await linkClient.beginLink(
            requestId: requestId,
            targetIdentityToken: targetIdentityToken,
          );
          _clearBeginAttempt();
          return await _applyLinkStatus(status, targetSession);
        } on AccountLinkConnectError catch (error) {
          if (error.isKnownRejection) {
            // The server has recorded the definitive rejection for this
            // request_id, so replaying it would return the same rejection.
            _clearBeginAttempt();
          }
          return const SignInStepError(
            'Could not start account linking. Try again.',
          );
        } on Object {
          // Unknown outcome (network / timeout): keep requestId for retry.
          return const SignInStepError(
            'Could not start account linking. Try again.',
          );
        }
    }
  }

  /// Submits the player's choice for one conflicting table. Reuses the same
  /// `request_id` if the previous attempt for the same conflict and choice
  /// failed with an unknown outcome.
  Future<SignInStepResult> resolveConflict({
    required AccountLinkConflict conflict,
    required KeepAccountLinkMembership keep,
  }) async {
    final pending = _pendingLink;
    if (pending == null) {
      return const SignInStepCancelled();
    }
    final key = (
      linkId: pending.status.linkId,
      sessionId: conflict.sessionId,
      guestMemberId: conflict.guestMemberId,
      accountMemberId: conflict.accountMemberId,
      keep: keep,
    );
    if (_pendingResolveKey != key || _pendingResolveRequestId == null) {
      _pendingResolveKey = key;
      _pendingResolveRequestId = _requestId();
    }
    final requestId = _pendingResolveRequestId!;
    try {
      final status = await linkClient.resolveConflict(
        linkId: pending.status.linkId,
        requestId: requestId,
        sessionId: conflict.sessionId,
        expectedGuestMemberId: conflict.guestMemberId,
        expectedAccountMemberId: conflict.accountMemberId,
        keep: keep,
      );
      _clearResolveAttempt();
      return await _applyLinkStatus(status, pending.targetSession);
    } on AccountLinkConnectError catch (error) {
      if (error.isKnownRejection) {
        // The server has recorded the definitive rejection for this
        // request_id, so replaying it would return the same rejection.
        _clearResolveAttempt();
      }
      return const SignInStepError('Could not save your choice. Try again.');
    } on Object {
      // Unknown outcome (network / timeout): keep requestId for retry.
      return const SignInStepError('Could not save your choice. Try again.');
    }
  }

  /// Refreshes the pending link status (for example after a hand settles).
  Future<SignInStepResult> refreshPendingLink() async {
    final pending = _pendingLink;
    if (pending == null) {
      return const SignInStepCancelled();
    }
    try {
      final status = await linkClient.getStatus(linkId: pending.status.linkId);
      return await _applyLinkStatus(status, pending.targetSession);
    } on Object {
      return const SignInStepError('Could not check table status. Try again.');
    }
  }

  /// Cancels an in-progress resolution UI without changing [session] or
  /// either membership.
  void cancelPendingLink() {
    _clearBeginAttempt();
    _clearResolveAttempt();
    if (_pendingLink != null) {
      _pendingLink = null;
      notifyListeners();
    }
  }

  /// Signs out and returns to a guest session.
  Future<void> signOut() async {
    await _authClient.signOut();
    _clearBeginAttempt();
    _clearResolveAttempt();
    _pendingLink = null;
    _session = _authClient.currentSession;
    notifyListeners();
  }

  Future<SignInStepResult> _applyLinkStatus(
    AccountLinkStatus status,
    AccountSession targetSession,
  ) async {
    if (status.phase == AccountLinkPhase.ACCOUNT_LINK_PHASE_COMPLETE) {
      await _authClient.completeAccountLink(targetSession);
      _session = _authClient.currentSession;
      _pendingLink = null;
      notifyListeners();
      return const SignInStepCompleted(AccountFlowResult.linked);
    }
    // Keep the current session (and any active hand / both memberships)
    // intact while resolution is pending.
    _pendingLink = PendingAccountLink(
      status: status,
      targetSession: targetSession,
    );
    notifyListeners();
    return SignInStepNeedsResolution(_pendingLink!);
  }
}

/// Result of a single [AccountController] sign-in or resolution step.
sealed class SignInStepResult {
  const SignInStepResult();
}

final class SignInStepCompleted extends SignInStepResult {
  const SignInStepCompleted(this.result);

  final AccountFlowResult result;
}

final class SignInStepNeedsResolution extends SignInStepResult {
  const SignInStepNeedsResolution(this.pending);

  final PendingAccountLink pending;
}

final class SignInStepCancelled extends SignInStepResult {
  const SignInStepCancelled();
}

final class SignInStepError extends SignInStepResult {
  const SignInStepError(this.message);

  final String message;
}
