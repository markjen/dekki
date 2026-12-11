import 'package:material_ui/material_ui.dart';

import '../features/join/invite_resolution.dart';
import '../features/join/join_page.dart';
import '../features/table/live_table.dart';

/// Builds the `/j/<code>` deep-link route onto the join flow (#81).
///
/// The invite services default to [UnavailableInviteServices]; the app
/// wires the dev fakes in the dev flavor and the table-service client
/// in staging/prod. A successful join lands in the lobby (#541) when
/// [liveTableBuilder] is wired.
Route<void>? buildInviteRoute(
  RouteSettings settings, {
  InviteResolver inviteResolver = const UnavailableInviteServices(),
  TableJoiner tableJoiner = const UnavailableInviteServices(),
  LiveTableBuilder? liveTableBuilder,
  LiveTableOpened? onTableOpened,
  VoidCallback? onTableClosed,
}) {
  final uri = Uri.tryParse(settings.name ?? '');
  final segments = uri?.pathSegments;
  if (segments == null || segments.length != 2 || segments.first != 'j') {
    return null;
  }
  return MaterialPageRoute<void>(
    settings: settings,
    builder: (context) => JoinPage(
      initialCode: segments.last,
      inviteResolver: inviteResolver,
      tableJoiner: tableJoiner,
      liveTableBuilder: liveTableBuilder,
      onTableOpened: onTableOpened,
      onTableClosed: onTableClosed,
    ),
  );
}
