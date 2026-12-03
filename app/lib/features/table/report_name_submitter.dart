/// Live-app wiring for the report dialog's submit path (#71).
///
/// The lobby and table screens take their report handler as an injected
/// callback (`onReportTableName` / `onReportPlayer`); [ReportNameSubmitter]
/// is the handler the table page passes there. It turns a
/// [ReportNameSubmission] into a `ReportNameRequest` and files it over
/// the Connect `ReportName` RPC (see
/// `app/lib/api/transport/report_name_client.dart`), so a report
/// submitted from the lobby table menu or a player's details sheet
/// actually reaches the service.
library;

import 'package:http/http.dart' as http;

import '../../api/gen/dekki/card/v1/table.pb.dart';
import '../../api/table_read_sync.dart';
import '../../api/transport/report_name_client.dart';
import 'report_name_dialog.dart';

/// Files a [ReportNameSubmission] over the `ReportName` RPC.
///
/// The table page constructs one of these from its HTTP client, the
/// service base URL and its token provider, then passes [call] as the
/// screens' report handler. The caller owns the HTTP client and closes
/// it after use; the submitter never closes it.
///
/// A [ReportNameConnectError] propagates to the caller, so the dialog
/// shows the failure inline and keeps the report for retry. A retry of
/// the same submission reuses its `request_id` — including after a lost
/// response and across a token refresh — so the server returns the
/// original report instead of filing a second one and spending another
/// quota slot. The ID stays bound to the reported player/table, reason
/// and (dialog-normalized) detail for the lifetime of that attempt: an
/// edited reason or detail mints a fresh ID, and a completed attempt
/// drops its ID, so the next submission — including from a new dialog —
/// mints a fresh one. A reopened dialog retrying an attempt that is
/// still outstanding reuses that attempt's ID, which is what lets the
/// server return the same confirmation instead of a duplicate.
final class ReportNameSubmitter {
  ReportNameSubmitter({
    required this.client,
    required this.base,
    required this.tokens,
  });

  final http.Client client;
  final Uri base;
  final TableTokenProvider tokens;

  /// `request_id`s minted for submission attempts that have not
  /// completed yet, keyed by the submission they belong to. An entry is
  /// dropped once its attempt succeeds; while it is outstanding, every
  /// retry of the same submission reuses the same ID.
  final Map<_SubmissionKey, String> _pendingRequestIds = {};

  /// File [submission] over `ReportName`.
  ///
  /// An `unauthenticated` failure retries once with a refreshed token,
  /// mirroring the table syncs' auth handling; any other failure, or a
  /// second `unauthenticated`, propagates to the dialog. A failed call
  /// keeps its `request_id`, so retrying the same submission — in the
  /// same dialog or a reopened one — replays it under that ID. A
  /// successful call drops the ID, so the next submission mints a
  /// fresh one.
  Future<void> call(ReportNameSubmission submission) async {
    final key = _submissionKeyOf(submission);
    final request = ReportNameRequest(
      requestId: _pendingRequestIds.putIfAbsent(key, newReportRequestId),
      sessionId: submission.sessionId,
      reportedMemberId: submission.reportedMemberId,
      reason: submission.reason,
      detail: submission.detail,
    );
    try {
      await reportName(
        client,
        base,
        request: request,
        token: await tokens.token(refresh: false),
      );
    } on ReportNameConnectError catch (error) {
      if (error.code != 'unauthenticated') rethrow;
      await reportName(
        client,
        base,
        request: request,
        token: await tokens.token(refresh: true),
      );
    }
    _pendingRequestIds.remove(key);
  }
}

/// What identifies one submission attempt: the reported player/table,
/// the reason and the normalized detail. The reported name is display
/// only and is not part of the filed request, so it is not part of the
/// key either.
typedef _SubmissionKey = ({
  String sessionId,
  String reportedMemberId,
  ReportReason reason,
  String detail,
});

_SubmissionKey _submissionKeyOf(ReportNameSubmission submission) => (
  sessionId: submission.sessionId,
  reportedMemberId: submission.reportedMemberId,
  reason: submission.reason,
  detail: submission.detail,
);
