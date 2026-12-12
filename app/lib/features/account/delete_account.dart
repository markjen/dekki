import 'dart:convert';
import 'dart:math';

import 'package:http/http.dart' as http;
import 'package:protobuf/protobuf.dart' show InvalidProtocolBufferException;

import '../../api/gen/dekki/card/v1/account.pb.dart';
import '../../api/gen/dekki/card/v1/common.pb.dart';

/// Error returned by the account-deletion endpoint.
final class DeleteAccountConnectError implements Exception {
  DeleteAccountConnectError._(
    this.status,
    this.code,
    this.message,
    this.details,
  );

  final int status;
  final String code;
  final String message;
  final List<ErrorInfo> details;

  static DeleteAccountConnectError _fromResponse(http.Response response) {
    try {
      final Object? body = jsonDecode(utf8.decode(response.bodyBytes));
      if (body is Map<String, Object?>) {
        final code = body['code'];
        final message = body['message'];
        final details = body['details'];
        if (code is String) {
          return DeleteAccountConnectError._(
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
      // A malformed response still exposes its HTTP status to callers.
    }
    return DeleteAccountConnectError._(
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

/// A new request ID for a deletion request, as a version 4 UUID. The
/// server replays an exact retry under the same ID instead of retiring
/// twice, so the caller keeps the ID for the request's lifetime.
String newDeleteAccountRequestId() {
  final random = Random.secure();
  final bytes = List<int>.generate(16, (_) => random.nextInt(256));
  bytes[6] = (bytes[6] & 0x0f) | 0x40;
  bytes[8] = (bytes[8] & 0x3f) | 0x80;
  final hex = bytes
      .map((byte) => byte.toRadixString(16).padLeft(2, '0'))
      .join();
  return '${hex.substring(0, 8)}-${hex.substring(8, 12)}-'
      '${hex.substring(12, 16)}-${hex.substring(16, 20)}-${hex.substring(20)}';
}

/// Delete the signed-in account, using Connect unary binary protobuf.
/// The caller owns the HTTP client and closes it after use. [idToken]
/// is the signed-in account's Identity Platform ID token, supplied by
/// the accounts flow (#88); [requestId] is a fresh ID from
/// [newDeleteAccountRequestId], kept for retries of this request.
Future<DeleteAccountResponse> deleteAccount(
  http.Client client,
  Uri base, {
  required String idToken,
  required String requestId,
}) async {
  final request = DeleteAccountRequest(requestId: requestId);
  final response = await client.post(
    base.resolve('/dekki.card.v1.AccountDeletionService/DeleteAccount'),
    headers: {
      'Content-Type': 'application/proto',
      'Connect-Protocol-Version': '1',
      'Authorization': 'Bearer $idToken',
    },
    body: request.writeToBuffer(),
  );
  if (response.statusCode != 200) {
    throw DeleteAccountConnectError._fromResponse(response);
  }
  return DeleteAccountResponse.fromBuffer(response.bodyBytes);
}

/// Coordinates one signed-in player's account deletion from Settings
/// (#97): retains the request ID across retries, so a retry after a
/// failure — or a second tap while the deletion is still pending or
/// retired — is the exact retry the server re-drives instead of a
/// second deletion request it would refuse.
///
/// The retained ID lives only in memory, so a coordinator that holds
/// none — the app restarted while a deletion was pending or retired,
/// or another device started it — first reads the recorded status
/// and adopts that request ID, minting a fresh one only when no
/// deletion is recorded. Minting blindly would strand the player:
/// the server refuses a different request ID while a deletion is
/// recorded, so the recorded deletion could never be driven to
/// completion from the app.
///
/// The player stays signed in while the phase is pending or retired:
/// the identity still exists then, and staying signed in is what lets
/// them retry to drive the deletion to completion (for example once a
/// hand settles). Only a complete phase — memberships retired and the
/// Identity Platform user deleted — runs [onComplete], which signs
/// the player out locally and drops the now-dead credential.
final class AccountDeletionCoordinator {
  AccountDeletionCoordinator({
    required this.baseUrl,
    required this.bearerToken,
    required this.onComplete,
    http.Client? httpClient,
    String Function()? requestIdGenerator,
  }) : _client = httpClient ?? http.Client(),
       _newRequestId = requestIdGenerator ?? newDeleteAccountRequestId;

  /// Table-service base URL the deletion RPC is posted to.
  final Uri baseUrl;

  /// The signed-in account's current Identity Platform ID token, or
  /// null when none is available.
  final Future<String?> Function() bearerToken;

  /// Local sign-out, run once the deletion completes server-side.
  final Future<void> Function() onComplete;

  final http.Client _client;
  final String Function() _newRequestId;

  /// The in-flight deletion's request ID, retained until it completes.
  String? _requestId;

  /// Request deletion (or re-drive the recorded request) and answer
  /// the phase the server recorded. Throws when no signed-in token is
  /// available or an RPC fails. A failed status read mints nothing,
  /// so the next call retries the recovery instead of guessing an ID
  /// the server would refuse; a failed drive retains its request ID,
  /// so the next call is an exact retry.
  Future<AccountDeletionPhase> requestDeletion() async {
    final token = await bearerToken();
    if (token == null || token.isEmpty) {
      throw StateError('No signed-in token available for account deletion.');
    }
    final requestId = _requestId ??= await _recoverOrMint(token);
    try {
      return await _drive(token, requestId);
    } on DeleteAccountConnectError catch (error) {
      if (!_isAlreadyInProgress(error)) rethrow;
      // A different request was recorded first — another device won
      // the race between the status read and this drive. Drop the
      // losing ID, adopt the recorded one, and re-drive it once:
      // the player already confirmed, so no second tap is needed.
      _requestId = null;
      try {
        return await _drive(token, _requestId ??= await _recoverOrMint(token));
      } on DeleteAccountConnectError catch (recoveryError) {
        // Refused again: the retained ID is not the recorded one,
        // so drop it — the next call re-reads the status instead of
        // exact-retrying an ID the server will always refuse.
        if (_isAlreadyInProgress(recoveryError)) _requestId = null;
        rethrow;
      }
    }
  }

  /// The recorded deletion's request ID, or a fresh one when no
  /// deletion is recorded for this account.
  Future<String> _recoverOrMint(String token) async {
    final status = await getAccountDeletionStatus(
      _client,
      baseUrl,
      idToken: token,
    );
    final recorded = status.status.requestId;
    return recorded.isNotEmpty ? recorded : _newRequestId();
  }

  /// One `DeleteAccount` drive under [requestId]; a complete phase
  /// clears the retained ID and runs [onComplete].
  Future<AccountDeletionPhase> _drive(String token, String requestId) async {
    final response = await deleteAccount(
      _client,
      baseUrl,
      idToken: token,
      requestId: requestId,
    );
    final phase = response.status.phase;
    if (phase == AccountDeletionPhase.ACCOUNT_DELETION_PHASE_COMPLETE) {
      _requestId = null;
      await onComplete();
    }
    return phase;
  }

  /// Whether [error] is the server's refusal of a second deletion
  /// request while one is already recorded (the message
  /// `delete_account` / `drive_deletion` send with
  /// `invalid_argument`).
  static bool _isAlreadyInProgress(DeleteAccountConnectError error) =>
      error.code == 'invalid_argument' &&
      error.message.contains('already in progress');
}

/// Read the recorded deletion status for the signed-in account.
Future<GetAccountDeletionStatusResponse> getAccountDeletionStatus(
  http.Client client,
  Uri base, {
  required String idToken,
}) async {
  final request = GetAccountDeletionStatusRequest();
  final response = await client.post(
    base.resolve(
      '/dekki.card.v1.AccountDeletionService/GetAccountDeletionStatus',
    ),
    headers: {
      'Content-Type': 'application/proto',
      'Connect-Protocol-Version': '1',
      'Authorization': 'Bearer $idToken',
    },
    body: request.writeToBuffer(),
  );
  if (response.statusCode != 200) {
    throw DeleteAccountConnectError._fromResponse(response);
  }
  return GetAccountDeletionStatusResponse.fromBuffer(response.bodyBytes);
}
