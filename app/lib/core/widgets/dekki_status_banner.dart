import 'package:material_ui/material_ui.dart';

import '../theme/dekki_theme.dart';

/// Visual tone for [DekkiStatusBanner].
enum DekkiBannerTone {
  /// Neutral status banner (`surfaceContainerHigh` / `onSurface`).
  info,

  /// Warning/stale banner (`errorContainer` / `onErrorContainer`).
  warning,
}

/// Reusable table status banner for transient or degraded states
/// (`Sending…`, `Stale`, `Waiting for host`, etc.).
class DekkiStatusBanner extends StatelessWidget {
  const DekkiStatusBanner({
    required this.message,
    this.tone = DekkiBannerTone.info,
    this.leadingIcon,
    this.showProgress = false,
    this.trailingLabel,
    super.key,
  });

  /// Banner shown while a player command or wager is in flight.
  const DekkiStatusBanner.sending({
    this.message = 'Sending…',
    this.trailingLabel,
    super.key,
  }) : tone = DekkiBannerTone.info,
       leadingIcon = Icons.sync,
       showProgress = true;

  /// Banner shown when the connection is reconnecting and state is stale.
  const DekkiStatusBanner.stale({
    this.message = 'Reconnecting… actions paused',
    this.trailingLabel = 'Stale',
    super.key,
  }) : tone = DekkiBannerTone.warning,
       leadingIcon = Icons.sync_problem,
       showProgress = false;

  /// Banner shown on a Nearby/local table when the host device is unreachable.
  const DekkiStatusBanner.waitingForHost({
    this.message = 'Waiting for host',
    this.trailingLabel,
    super.key,
  }) : tone = DekkiBannerTone.info,
       leadingIcon = Icons.hourglass_top,
       showProgress = false;

  final String message;
  final DekkiBannerTone tone;
  final IconData? leadingIcon;
  final bool showProgress;
  final String? trailingLabel;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final reduceMotion = context.reduceMotion;

    final backgroundColor = tone == DekkiBannerTone.warning
        ? scheme.errorContainer
        : scheme.surfaceContainerHigh;
    final foregroundColor = tone == DekkiBannerTone.warning
        ? scheme.onErrorContainer
        : scheme.onSurface;

    Widget? leading;
    if (showProgress && !reduceMotion) {
      leading = SizedBox(
        width: 14,
        height: 14,
        child: CircularProgressIndicator(
          strokeWidth: 2,
          color: foregroundColor,
        ),
      );
    } else if (leadingIcon != null) {
      leading = Icon(leadingIcon, size: 16, color: foregroundColor);
    }

    final semanticText = trailingLabel == null
        ? message
        : '$message, $trailingLabel';

    return Semantics(
      liveRegion: true,
      label: semanticText,
      excludeSemantics: true,
      child: Container(
        width: double.infinity,
        color: backgroundColor,
        padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 8),
        child: Row(
          children: [
            if (leading != null) ...[leading, const SizedBox(width: 8)],
            Expanded(
              child: Text(
                message,
                style: TextStyle(
                  fontFamily: DekkiTheme.fontFamily,
                  fontSize: 12,
                  fontWeight: FontWeight.w500,
                  color: foregroundColor,
                ),
              ),
            ),
            if (trailingLabel != null) ...[
              const SizedBox(width: 8),
              Text(
                trailingLabel!,
                style: TextStyle(
                  fontFamily: DekkiTheme.fontFamily,
                  fontSize: 12,
                  fontWeight: FontWeight.w700,
                  color: foregroundColor,
                ),
              ),
            ],
          ],
        ),
      ),
    );
  }
}
