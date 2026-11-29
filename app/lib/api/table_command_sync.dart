import 'dart:math';

import 'package:protobuf/protobuf.dart';

import 'gen/dekki/card/v1/commands.pb.dart';
import 'table_read_sync.dart';

/// The transport maps definitive server failures separately from lost responses.
enum TableCommandFailure implements Exception {
  responseLost,
  authExpired,
  aborted,
  rejected,
}

abstract interface class TableCommandTransport {
  /// Send the serialized ApplyCommandRequest without changing its bytes.
  Future<ApplyCommandResponse> applyCommand(List<int> payload, String? token);
}

enum TableCommandOutcome { committed, retryable, conflict, rejected }

final class TableCommandResult {
  const TableCommandResult._(this.outcome, {this.receipt, this.draft});

  final TableCommandOutcome outcome;
  final ApplyCommandResponse? receipt;
  final ApplyCommandRequest? draft;

  String? get message =>
      outcome == TableCommandOutcome.conflict ? 'The table changed' : null;
}

/// Tracks one unresolved write for a table and keeps its wire bytes on retry.
final class TableCommandSync {
  TableCommandSync({
    required this._reads,
    required this._transport,
    required this._tokens,
  });

  final TableReadSync _reads;
  final TableCommandTransport _transport;
  final TableTokenProvider _tokens;
  final _random = Random.secure();

  ({List<int> payload, ApplyCommandRequest draft})? _pending;
  Future<TableCommandResult>? _sending;

  bool get hasPending => _pending != null;

  /// Stamp a new request from the current view. Callers supply the command
  /// intent and any expected turn token in [draft].
  Future<TableCommandResult> submit(ApplyCommandRequest draft) {
    if (_pending != null || _sending != null) {
      throw StateError('A command is still unresolved');
    }
    final state = _reads.current;
    if (!state.canAct) throw StateError('The table view is stale');
    if (draft.whichCommand() == ApplyCommandRequest_Command.notSet) {
      throw ArgumentError.value(draft, 'draft', 'A command is required');
    }

    final session = state.session!;
    final request = draft.deepCopy()
      ..sessionId = session.sessionId
      ..requestId = List.generate(
        16,
        (_) => _random.nextInt(256).toRadixString(16).padLeft(2, '0'),
      ).join()
      ..expectedStateVersion = session.stateVersion
      ..authorityEpoch = session.authorityEpoch;
    _pending = (
      payload: List.unmodifiable(request.writeToBuffer()),
      draft: draft.deepCopy()..freeze(),
    );
    return retryPending();
  }

  /// Resend the same payload to resolve an uncertain response.
  Future<TableCommandResult> retryPending() {
    final pending = _pending;
    if (pending == null) throw StateError('There is no unresolved command');
    return _sending ??= _send(pending).whenComplete(() {
      _sending = null;
    });
  }

  Future<ApplyCommandResponse> _apply(List<int> payload) async {
    final token = await _tokens.token(refresh: false);
    try {
      return await _transport.applyCommand(payload, token);
    } on TableCommandFailure catch (failure) {
      if (failure != TableCommandFailure.authExpired) rethrow;
      final renewed = await _tokens.token(refresh: true);
      return _transport.applyCommand(payload, renewed);
    }
  }

  Future<TableCommandResult> _send(
    ({List<int> payload, ApplyCommandRequest draft}) pending,
  ) async {
    try {
      final receipt = await _apply(pending.payload);
      _pending = null;
      return TableCommandResult._(
        TableCommandOutcome.committed,
        receipt: receipt.deepCopy()..freeze(),
      );
    } on TableCommandFailure catch (failure) {
      switch (failure) {
        case TableCommandFailure.responseLost:
        case TableCommandFailure.authExpired:
          return const TableCommandResult._(TableCommandOutcome.retryable);
        case TableCommandFailure.aborted:
          _pending = null;
          await _reads.refetchSnapshot();
          return TableCommandResult._(
            TableCommandOutcome.conflict,
            draft: pending.draft,
          );
        case TableCommandFailure.rejected:
          _pending = null;
          return const TableCommandResult._(TableCommandOutcome.rejected);
      }
    }
  }
}
