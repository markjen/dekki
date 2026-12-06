/// The invite collaborators for a paired local host (#111).
///
/// After pairing, joining a nearby table is the same flow as joining
/// an online one: the player enters the table's invite code, sees the
/// preview and joins with a display name. [LocalInviteServices] lets
/// the existing join screen drive that flow against the paired host,
/// through [LocalJoinService] (the stored local credential over the
/// pinned connection), instead of the cloud table service.
library;

import '../../api/gen/dekki/card/v1/common.pb.dart';
import '../../api/transport/invite_client.dart';
import '../join/invite_resolution.dart';
import 'pairing/local_join.dart';

/// Display name sent when the player leaves the name blank, matching
/// the cloud join.
const _defaultGuestDisplayName = 'Guest';

/// [InviteResolver] and [TableJoiner] for one paired local host.
final class LocalInviteServices implements InviteResolver, TableJoiner {
  /// Creates the services over [join].
  const LocalInviteServices(this.join);

  /// The paired host's join client.
  final LocalJoinService join;

  @override
  Future<InviteResolution> resolveInvite(String canonicalCode) async {
    try {
      final response = await join.resolve(canonicalCode);
      return InviteResolved(
        TablePreview(code: canonicalCode, title: response.title),
      );
    } on Object catch (error) {
      return InviteNotResolved(localInviteFailure(error));
    }
  }

  @override
  Future<JoinedTable> joinTable({
    required String canonicalCode,
    required String displayName,
    String? requestId,
  }) async {
    try {
      final response = await join.join(
        canonicalCode,
        displayName: displayName.trim().isEmpty
            ? _defaultGuestDisplayName
            : displayName,
        requestId: requestId,
      );
      if (!response.hasSession() || response.session.sessionId.isEmpty) {
        throw const InviteException(InviteFailure.unavailable);
      }
      return JoinedTable(
        sessionId: response.session.sessionId,
        title: response.session.title,
      );
    } on InviteException {
      rethrow;
    } on Object catch (error) {
      throw InviteException(localInviteFailure(error));
    }
  }
}

/// Maps a local join failure to the outcome the join screen shows,
/// keyed on the host's `ErrorInfo` reason like the cloud client. A
/// malformed code is `inactive` (the screen keeps the code editable);
/// a missing pairing, a network failure and anything else are
/// `unavailable`.
InviteFailure localInviteFailure(Object error) {
  if (error is LocalJoinException) {
    return error.failure == LocalJoinFailure.invalidCode
        ? InviteFailure.inactive
        : InviteFailure.unavailable;
  }
  if (error is InviteConnectError) {
    final reason = error.errorInfo?.reason;
    if (reason == ErrorReason.ERROR_REASON_INVITE_INACTIVE ||
        (reason == null && error.code == 'failed_precondition')) {
      return InviteFailure.inactive;
    }
    if (reason == ErrorReason.ERROR_REASON_RATE_LIMITED ||
        (reason == null && error.code == 'resource_exhausted')) {
      return InviteFailure.rateLimited;
    }
  }
  return InviteFailure.unavailable;
}
