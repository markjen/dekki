/// The share sheet for a table invite (#81).
///
/// The system share sheet carries a short message with the table name, an
/// HTTPS join link and the manual code, per `docs/user-flows.md`. Sharing
/// is an explicit user action, so it is the one place a code may leave the
/// app besides the join/create RPCs; codes are never logged.
library;

import 'package:share_plus/share_plus.dart';

import 'invite_code.dart';

/// Builds the share-sheet text: table name, HTTPS link and manual code.
String inviteShareMessage({
  required String tableTitle,
  required String canonicalCode,
  Uri? linkBase,
}) {
  final link = joinLinkForCode(canonicalCode, base: linkBase);
  return "Join my Dekki table '$tableTitle': $link "
      'or enter code $canonicalCode in the app.';
}

/// Opens the system share sheet with an invite.
abstract interface class InviteSharer {
  Future<void> shareInvite({
    required String tableTitle,
    required String canonicalCode,
    Uri? linkBase,
  });
}

/// The real share sheet, via `share_plus`.
final class SystemInviteSharer implements InviteSharer {
  const SystemInviteSharer();

  @override
  Future<void> shareInvite({
    required String tableTitle,
    required String canonicalCode,
    Uri? linkBase,
  }) async {
    await SharePlus.instance.share(
      ShareParams(
        text: inviteShareMessage(
          tableTitle: tableTitle,
          canonicalCode: canonicalCode,
          linkBase: linkBase,
        ),
        subject: "Join '$tableTitle' on Dekki",
      ),
    );
  }
}
