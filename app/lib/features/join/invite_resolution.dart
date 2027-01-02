/// Invite resolution, table creation and joining for #81.
///
/// These interfaces mirror the `dekki.card.v1` RPCs (`ResolveInvite`,
/// `CreateSession`, `JoinSession`) so the create/share/join screens work
/// against fakes today and swap in the table-service client (#73) without
/// changing a widget. The service binding is a #73 follow-up; see
/// [FakeInviteResolver], [FakeTableCreator] and [FakeTableJoiner].
///
/// The `ResolveInvite` response carries only the table title and authority
/// today, so the host name, game and seat counts in [TablePreview] are
/// optional and shown only when the resolver can supply them.
library;

import '../lobby/report_name_validation.dart';

/// What a resolved invite shows before joining.
final class TablePreview {
  const TablePreview({
    required this.code,
    required this.title,
    this.hostName,
    this.gameLabel,
    this.seatedCount,
    this.seatTotal,
  });

  /// Canonical `XXXX-XXXX` code this preview was resolved from.
  final String code;

  /// Table title from `ResolveInviteResponse`.
  final String title;

  /// Host display name, when the resolver knows it.
  final String? hostName;

  /// Game label (for example `Hold'em`), when the resolver knows it.
  final String? gameLabel;

  /// Seated players, when the resolver knows it.
  final int? seatedCount;

  /// Total seats, when the resolver knows it.
  final int? seatTotal;

  /// `Hosted by Priya · Hold'em · 5 of 6 seated`, omitting unknown parts.
  String get subtitle {
    final parts = <String>[];
    if (hostName != null) parts.add('Hosted by $hostName');
    if (gameLabel != null) parts.add(gameLabel!);
    if (seatedCount != null && seatTotal != null) {
      parts.add('$seatedCount of $seatTotal seated');
    }
    return parts.join(' · ');
  }
}

/// Why an invite could not be resolved or joined.
///
/// `inactive` deliberately covers invalid, rotated and expired codes with
/// one message: the UI must not tell a guesser which codes once existed.
/// `rateLimited` is the same user-facing outcome (ask the host for a new
/// link) after too many wrong tries lock a code for an hour.
/// `invalidName` is a name the server rejected (#71): the exception
/// carries which name and why, so the screen can show the rejection on
/// the field itself instead of a connectivity error (#579).
enum InviteFailure { inactive, rateLimited, unavailable, invalidName }

/// The outcome of resolving an invite code.
sealed class InviteResolution {
  const InviteResolution();
}

/// The code resolved to a table preview.
final class InviteResolved extends InviteResolution {
  const InviteResolved(this.preview);

  final TablePreview preview;
}

/// The code could not be resolved; see [InviteFailure].
final class InviteNotResolved extends InviteResolution {
  const InviteNotResolved(this.failure);

  final InviteFailure failure;
}

/// Resolves an invite code to a table preview (`ResolveInvite`).
abstract interface class InviteResolver {
  Future<InviteResolution> resolveInvite(String canonicalCode);
}

/// Creates a table (`CreateSession`).
///
/// [requestId] is the idempotency key for this create attempt: the
/// caller mints one per user attempt and reuses it across retries
/// whose outcome is unknown (a lost response replays the original
/// receipt instead of creating a second table). Null mints a fresh
/// ID for this call.
abstract interface class TableCreator {
  Future<CreatedTable> createTable({
    required String title,
    required TableMode mode,
    required String displayName,
    String? requestId,
  });
}

/// Where a new table lives.
enum TableMode { online, nearby }

/// A table the creator just made, with its invite code.
final class CreatedTable {
  const CreatedTable({
    required this.sessionId,
    required this.title,
    required this.joinCode,
    required this.mode,
  });

  final String sessionId;
  final String title;

  /// Canonical `XXXX-XXXX` code for the share sheet.
  final String joinCode;
  final TableMode mode;
}

/// Joins a table with a code and a guest display name (`JoinSession`).
///
/// [requestId] is the idempotency key for this join attempt: the
/// caller mints one per user attempt and reuses it across retries
/// whose outcome is unknown, so a lost response replays the original
/// receipt instead of joining a second time. Null mints a fresh ID
/// for this call.
abstract interface class TableJoiner {
  Future<JoinedTable> joinTable({
    required String canonicalCode,
    required String displayName,
    String? requestId,
  });
}

/// A table the player just joined.
final class JoinedTable {
  const JoinedTable({required this.sessionId, required this.title});

  final String sessionId;
  final String title;
}

/// An [InviteFailure] thrown by a creator or joiner.
///
/// Resolution returns [InviteResolution] instead of throwing; creation and
/// joining throw because they have no preview to return.
///
/// For [InviteFailure.invalidName], [nameKind] and [nameRejection] carry
/// the server's `ErrorInfo` metadata (`name_kind`, `name_reason`) so the
/// screen can show the rejection on the field itself (#579). They are
/// null for the other failures, and also when the server omits the
/// metadata — the screen then falls back to a generic name message.
///
/// For [InviteFailure.unavailable], [diagnosticCode] names the step
/// that failed — `token-refresh`, `anonymous-sign-up`, `guest-config`
/// or `api-call` (#1750) — so the screen and the crash report can
/// distinguish a guest sign-in failure that never reached the API
/// from an API call that did. It is null when the step is unknown.
final class InviteException implements Exception {
  const InviteException(
    this.failure, {
    this.nameKind,
    this.nameRejection,
    this.diagnosticCode,
  });

  final InviteFailure failure;

  /// Which name the server rejected, for [InviteFailure.invalidName].
  final NameKind? nameKind;

  /// Why the server rejected it, for [InviteFailure.invalidName].
  final NameRejection? nameRejection;

  /// The failing step for [InviteFailure.unavailable] (#1750).
  final String? diagnosticCode;

  @override
  String toString() =>
      'InviteException(failure: ${failure.name}'
      '${diagnosticCode == null ? '' : ', diagnostic: $diagnosticCode'})';
}

/// The three invite collaborators together, for app wiring.
abstract class InviteServices
    implements InviteResolver, TableCreator, TableJoiner {
  const InviteServices();
}

/// A resolver/creator/joiner with no service behind it.
///
/// Used outside the dev flavor until the table service (#73) lands: the
/// flows must report "unavailable" rather than show fake tables.
final class UnavailableInviteServices extends InviteServices {
  const UnavailableInviteServices();

  @override
  Future<InviteResolution> resolveInvite(String canonicalCode) async =>
      const InviteNotResolved(InviteFailure.unavailable);

  @override
  Future<CreatedTable> createTable({
    required String title,
    required TableMode mode,
    required String displayName,
    String? requestId,
  }) async {
    throw const InviteException(InviteFailure.unavailable);
  }

  @override
  Future<JoinedTable> joinTable({
    required String canonicalCode,
    required String displayName,
    String? requestId,
  }) async {
    throw const InviteException(InviteFailure.unavailable);
  }
}

/// Canned invite services for the dev flavor and widget tests.
///
/// Resolves the mockup code `K7QX-4MND` to the mockup table
/// ("Friday cards", hosted by Priya, Hold'em, 5 of 6 seated) and reports
/// any other code inactive, matching the service's single-message rule
/// for unknown codes. Creation returns the same code for the new table.
final class FakeInviteServices extends InviteServices {
  const FakeInviteServices();

  static const mockupCode = 'K7QX-4MND';

  static const mockupPreview = TablePreview(
    code: mockupCode,
    title: 'Friday cards',
    hostName: 'Priya',
    gameLabel: 'Hold\'em',
    seatedCount: 5,
    seatTotal: 6,
  );

  @override
  Future<InviteResolution> resolveInvite(String canonicalCode) async {
    if (canonicalCode == mockupCode) {
      return const InviteResolved(mockupPreview);
    }
    return const InviteNotResolved(InviteFailure.inactive);
  }

  @override
  Future<CreatedTable> createTable({
    required String title,
    required TableMode mode,
    required String displayName,
    String? requestId,
  }) async {
    return CreatedTable(
      sessionId: 'friday-cards',
      title: title,
      joinCode: mockupCode,
      mode: mode,
    );
  }

  @override
  Future<JoinedTable> joinTable({
    required String canonicalCode,
    required String displayName,
    String? requestId,
  }) async {
    if (canonicalCode == mockupCode) {
      return const JoinedTable(
        sessionId: 'friday-cards',
        title: 'Friday cards',
      );
    }
    throw const InviteException(InviteFailure.inactive);
  }
}
