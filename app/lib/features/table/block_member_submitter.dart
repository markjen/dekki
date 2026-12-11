/// Live-app wiring for the player details sheet's Block / Unblock
/// entry (#71).
///
/// The table screen takes its block handler as an injected callback
/// (`onBlockPlayer`); [BlockMemberSubmitter] is the handler the table
/// page passes there. It files the block or unblock over the Connect
/// `BlockMember` / `UnblockMember` RPCs (see
/// `app/lib/api/transport/block_member_client.dart`), so a block from
/// the sheet actually reaches the service: the member is hidden from
/// the caller's Recent tables and shared new tables are refused in
/// either direction, without removing anyone already seated.
library;

import 'package:http/http.dart' as http;

import '../../api/gen/dekki/card/v1/table.pb.dart';
import '../../api/table_read_sync.dart';
import '../../api/transport/block_member_client.dart';

/// Files block and unblock requests over the block RPCs.
///
/// The table page constructs one of these from its HTTP client, the
/// service base URL and its token provider, then passes [call] as the
/// screen's block handler. The caller owns the HTTP client and closes
/// it after use; the submitter never closes it.
///
/// A [BlockMemberConnectError] propagates to the caller, so the sheet
/// can show the failure and keep the entry for retry. Both operations
/// are naturally idempotent on the server, so a retry after a lost
/// response or a token refresh lands on the same resulting state.
final class BlockMemberSubmitter {
  BlockMemberSubmitter({
    required this.client,
    required this.base,
    required this.tokens,
  });

  final http.Client client;
  final Uri base;
  final TableTokenProvider tokens;

  /// Block ([blocked] true) or unblock ([blocked] false) [memberId]
  /// of [sessionId] for the signed-in caller.
  ///
  /// An `unauthenticated` failure retries once with a refreshed
  /// token, mirroring the report submitter's auth handling; any other
  /// failure, or a second `unauthenticated`, propagates to the sheet.
  Future<void> call({
    required String sessionId,
    required String memberId,
    required bool blocked,
  }) async {
    try {
      await _submit(sessionId, memberId, blocked, refresh: false);
    } on BlockMemberConnectError catch (error) {
      if (error.code != 'unauthenticated') rethrow;
      await _submit(sessionId, memberId, blocked, refresh: true);
    }
  }

  Future<void> _submit(
    String sessionId,
    String memberId,
    bool blocked, {
    required bool refresh,
  }) async {
    final token = await tokens.token(refresh: refresh);
    if (blocked) {
      await blockMember(
        client,
        base,
        request: BlockMemberRequest(
          requestId: newBlockRequestId(),
          sessionId: sessionId,
          memberId: memberId,
        ),
        token: token,
      );
    } else {
      await unblockMember(
        client,
        base,
        request: UnblockMemberRequest(
          requestId: newBlockRequestId(),
          sessionId: sessionId,
          memberId: memberId,
        ),
        token: token,
      );
    }
  }
}
