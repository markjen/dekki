/// Report a player display name or table title (#71).
///
/// The caller hands the dialog the reported name; the dialog collects a
/// reason and optional detail, then hands a [ReportNameSubmission] to the
/// screen's report handler. The handler files the report (see
/// `app/lib/api/transport/report_name_client.dart`) and throws when
/// filing fails; the dialog shows that failure inline and keeps the
/// report for retry. Reports carry no game state: identifiers, the
/// reason and free text only.
library;

import 'package:material_ui/material_ui.dart';

import '../../api/gen/dekki/card/v1/table.pb.dart';
import '../../api/transport/report_name_client.dart';

/// Longest report detail, in characters. Matches the server
/// (`MAX_REPORT_DETAIL_CHARS`).
const maxReportDetailChars = 500;

/// What the report dialog hands to its report handler.
///
/// The dialog mints [requestId] for this dialog's attempt: retrying an
/// unchanged submission in the same dialog reuses it, so the server
/// returns the original report instead of filing a second one. An
/// edited reason or detail mints a fresh ID, and a new dialog mints a
/// fresh ID even for identical content — so a report abandoned by
/// dismissing its dialog is never replayed as a retry of the new one.
final class ReportNameSubmission {
  const ReportNameSubmission({
    required this.sessionId,
    required this.reportedMemberId,
    required this.reportedName,
    required this.reason,
    required this.detail,
    required this.requestId,
  });

  /// The reported table.
  final String sessionId;

  /// The reported member, or an empty string for a table-title report.
  final String reportedMemberId;

  /// The reported name as it read when the sheet opened.
  final String reportedName;

  /// Why it was reported.
  final ReportReason reason;

  /// The reporter's free text, at most [maxReportDetailChars] characters.
  final String detail;

  /// The idempotency key for this dialog's attempt, minted with
  /// [newReportRequestId]. Retries of the same submission reuse it; a
  /// new dialog or an edited submission carries a fresh one.
  final String requestId;
}

/// The report reasons, in the order the dialog offers them, with the
/// label the player sees.
const reportReasonLabels = <ReportReason, String>{
  ReportReason.REPORT_REASON_OFFENSIVE_NAME: 'Offensive name',
  ReportReason.REPORT_REASON_IMPERSONATION: 'Pretending to be someone else',
  ReportReason.REPORT_REASON_SPAM: 'Spam',
  ReportReason.REPORT_REASON_OTHER: 'Something else',
};

/// Shows the report-name dialog for [reportedName].
///
/// Returns true when a report was filed. [onSubmit] files the report
/// and throws when filing fails.
Future<bool> showReportNameDialog({
  required BuildContext context,
  required String sessionId,
  required String reportedMemberId,
  required String reportedName,
  required Future<void> Function(ReportNameSubmission submission) onSubmit,
}) async {
  final submitted = await showDialog<bool>(
    context: context,
    builder: (dialogContext) => _ReportNameDialog(
      sessionId: sessionId,
      reportedMemberId: reportedMemberId,
      reportedName: reportedName,
      onSubmit: onSubmit,
    ),
  );
  return submitted ?? false;
}

class _ReportNameDialog extends StatefulWidget {
  const _ReportNameDialog({
    required this.sessionId,
    required this.reportedMemberId,
    required this.reportedName,
    required this.onSubmit,
  });

  final String sessionId;
  final String reportedMemberId;
  final String reportedName;
  final Future<void> Function(ReportNameSubmission submission) onSubmit;

  @override
  State<_ReportNameDialog> createState() => _ReportNameDialogState();
}

class _ReportNameDialogState extends State<_ReportNameDialog> {
  ReportReason _reason = ReportReason.REPORT_REASON_OFFENSIVE_NAME;
  final _detailController = TextEditingController();
  bool _busy = false;
  String? _error;

  /// The idempotency key for this dialog's attempt, plus the reason and
  /// detail it was minted for. The ID lives here — not in the submitter
  /// — so dismissing this dialog drops it with the dialog: a new dialog
  /// never replays an abandoned attempt. An unchanged retry reuses it;
  /// an edited reason or detail mints a fresh one.
  String? _requestId;
  ReportReason? _submittedReason;
  String? _submittedDetail;

  @override
  void dispose() {
    _detailController.dispose();
    super.dispose();
  }

  Future<void> _submit() async {
    if (_busy) return;
    final reason = _reason;
    final detail = _detailController.text.trim();
    final requestId =
        _requestId != null &&
            _submittedReason == reason &&
            _submittedDetail == detail
        ? _requestId!
        : newReportRequestId();
    _requestId = requestId;
    _submittedReason = reason;
    _submittedDetail = detail;
    setState(() {
      _busy = true;
      _error = null;
    });
    try {
      await widget.onSubmit(
        ReportNameSubmission(
          sessionId: widget.sessionId,
          reportedMemberId: widget.reportedMemberId,
          reportedName: widget.reportedName,
          reason: reason,
          detail: detail,
          requestId: requestId,
        ),
      );
    } catch (error) {
      if (!mounted) return;
      setState(() {
        _busy = false;
        _error = 'Couldn\u2019t send the report. $error';
      });
      return;
    }
    if (!mounted) return;
    Navigator.of(context).pop(true);
  }

  @override
  Widget build(BuildContext context) {
    return AlertDialog(
      title: Semantics(
        header: true,
        child: Text('Report ${widget.reportedName}'),
      ),
      content: SingleChildScrollView(
        child: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            const Text('Why are you reporting this name?'),
            RadioGroup<ReportReason>(
              groupValue: _reason,
              onChanged: (next) {
                if (!_busy && next != null) {
                  setState(() => _reason = next);
                }
              },
              child: Column(
                mainAxisSize: MainAxisSize.min,
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  for (final reason in reportReasonLabels.keys)
                    RadioListTile<ReportReason>(
                      title: Text(reportReasonLabels[reason]!),
                      value: reason,
                    ),
                ],
              ),
            ),
            const SizedBox(height: 8),
            TextField(
              controller: _detailController,
              decoration: const InputDecoration(
                labelText: 'Detail (optional)',
                hintText: 'What makes this name a problem?',
              ),
              maxLength: maxReportDetailChars,
              maxLines: 3,
              enabled: !_busy,
            ),
            if (_error != null) ...[
              const SizedBox(height: 8),
              Semantics(
                container: true,
                liveRegion: true,
                child: Text(
                  _error!,
                  style: TextStyle(color: Theme.of(context).colorScheme.error),
                ),
              ),
            ],
          ],
        ),
      ),
      actions: [
        TextButton(
          onPressed: _busy ? null : () => Navigator.of(context).pop(false),
          child: const Text('Cancel'),
        ),
        FilledButton(
          onPressed: _busy ? null : _submit,
          child: _busy ? const Text('Sending\u2026') : const Text('Report'),
        ),
      ],
    );
  }
}
