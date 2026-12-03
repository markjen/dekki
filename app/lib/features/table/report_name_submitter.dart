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
/// shows the failure inline and keeps the report for retry. Each call
/// mints a fresh `request_id`: retrying the same submission files a
/// second report, while the transport's idempotency only dedupes an
/// identical `request_id`.
final class ReportNameSubmitter {
  ReportNameSubmitter({
    required this.client,
    required this.base,
    required this.tokens,
  });

  final http.Client client;
  final Uri base;
  final TableTokenProvider tokens;

  /// File [submission] over `ReportName`.
  ///
  /// An `unauthenticated` failure retries once with a refreshed token,
  /// mirroring the table syncs' auth handling; any other failure, or a
  /// second `unauthenticated`, propagates to the dialog.
  Future<void> call(ReportNameSubmission submission) async {
    final request = ReportNameRequest(
      requestId: newReportRequestId(),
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
  }
}
