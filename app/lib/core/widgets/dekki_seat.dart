import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../theme/dekki_theme.dart';
import 'drawn_marks.dart';

/// Seat states from `docs/ui-design.md`, each combining a text tag and ring shape.
enum SeatStatus {
  normal,
  toAct,
  folded,
  allIn,
  away;

  /// Visible tag text shown below the avatar. Plain words only — the
  /// leading mark is drawn (see [_buildPrimaryTag]): the bundled Roboto
  /// lacks ▶/✕/🂠, so those glyphs rendered as tofu (see #230).
  String? get tagText {
    switch (this) {
      case SeatStatus.normal:
        return null;
      case SeatStatus.toAct:
        return 'To act';
      case SeatStatus.folded:
        return 'Folded';
      case SeatStatus.allIn:
        return 'All-in';
      case SeatStatus.away:
        return 'Away';
    }
  }

  /// Screen-reader status phrase matching `docs/ui-mockups/index.html`.
  String? get spokenName {
    switch (this) {
      case SeatStatus.normal:
        return null;
      case SeatStatus.toAct:
        return 'to act';
      case SeatStatus.folded:
        return 'folded';
      case SeatStatus.allIn:
        return 'all-in';
      case SeatStatus.away:
        return 'away';
    }
  }
}

/// Reusable table seat widget matching `docs/ui-design.md`:
/// - Avatar with state ring (To act / Folded / All-in / Away) and optional `D` dealer disc.
/// - Mini card-back strip (up to 5, omitted when folded or compact).
/// - Single tag row (status tag or card-back count + optional bet chip).
/// - Guaranteed >= 48×48dp tap target even in compact 9–10 seat mode.
class DekkiSeat extends StatelessWidget {
  const DekkiSeat({
    required this.playerName,
    required this.initials,
    this.avatarColorIndex = 0,
    this.cardCount = 0,
    this.status = SeatStatus.normal,
    this.isDealer = false,
    this.betAmount,
    this.compact = false,
    this.customTag,
    this.extraSemantics,
    this.onTap,
    this.focusNode,
    super.key,
  });

  final String playerName;
  final String initials;
  final int avatarColorIndex;
  final int cardCount;
  final SeatStatus status;
  final bool isDealer;
  final int? betAmount;
  final bool compact;
  final String? customTag;
  final String? extraSemantics;
  final VoidCallback? onTap;
  final FocusNode? focusNode;

  /// Accessible seat label matching `docs/ui-mockups/index.html`.
  String get semanticLabel {
    final parts = <String>[playerName];
    final spokenStatus = status.spokenName;
    if (spokenStatus != null) {
      parts.add(spokenStatus);
    }
    // A zero count means the caller carries no count for this seat
    // (the table screen, and computer seats with no member, #1564),
    // not that the seat holds no cards: omit it rather than
    // announcing a false "0 cards".
    if (status != SeatStatus.folded && cardCount > 0) {
      parts.add('$cardCount ${cardCount == 1 ? 'card' : 'cards'}');
    }
    if (betAmount != null) {
      parts.add('bet $betAmount');
    }
    if (isDealer) {
      parts.add('dealer');
    }
    if (extraSemantics != null && extraSemantics!.isNotEmpty) {
      parts.add(extraSemantics!);
    }
    return parts.join(', ');
  }

  @override
  Widget build(BuildContext context) {
    final colors = context.dekkiColors;
    final avatarDiameter = compact ? 29.0 : 36.0;
    final avatarFontSize = compact ? 10.0 : 12.0;
    final tagFontSize = compact ? 9.0 : 10.0;
    final isDimmed = status == SeatStatus.folded || status == SeatStatus.away;
    final avatarOpacity = status == SeatStatus.folded
        ? 0.5
        : status == SeatStatus.away
        ? 0.6
        : 1.0;

    final avatarFill = colors.avatarColorAt(avatarColorIndex);

    Widget avatarCircle = Container(
      width: avatarDiameter,
      height: avatarDiameter,
      decoration: BoxDecoration(
        color: avatarFill,
        shape: BoxShape.circle,
        boxShadow: const [
          BoxShadow(
            color: Color(0x59000000),
            blurRadius: 6,
            offset: Offset(0, 2),
          ),
        ],
      ),
      alignment: Alignment.center,
      child: Text(
        initials,
        maxLines: 1,
        overflow: TextOverflow.clip,
        style: TextStyle(
          fontFamily: DekkiTheme.fontFamily,
          fontSize: avatarFontSize,
          fontWeight: FontWeight.w700,
          color: Colors.white,
          height: 1,
        ),
      ),
    );

    if (isDimmed) {
      avatarCircle = Opacity(opacity: avatarOpacity, child: avatarCircle);
    }

    final avatarWithRing = SizedBox(
      width: avatarDiameter + 12,
      height: avatarDiameter + 12,
      child: Stack(
        clipBehavior: Clip.none,
        alignment: Alignment.center,
        children: [
          CustomPaint(
            size: Size.square(avatarDiameter + 10),
            painter: _SeatRingPainter(
              status: status,
              goldColor: colors.gold,
              feltDeep: colors.feltDeep,
              compact: compact,
            ),
            child: Center(child: avatarCircle),
          ),
          if (isDealer)
            Positioned(
              right: 0,
              bottom: 0,
              child: Container(
                width: compact ? 14 : 16,
                height: compact ? 14 : 16,
                decoration: BoxDecoration(
                  color: Colors.white,
                  shape: BoxShape.circle,
                  border: Border.all(color: const Color(0xFF999999)),
                ),
                alignment: Alignment.center,
                child: Text(
                  'D',
                  style: TextStyle(
                    fontFamily: DekkiTheme.fontFamily,
                    fontSize: compact ? 8 : 9,
                    fontWeight: FontWeight.w800,
                    color: const Color(0xFF111111),
                    height: 1,
                  ),
                ),
              ),
            ),
        ],
      ),
    );

    final primaryTag = _buildPrimaryTag(colors, tagFontSize);

    final content = ConstrainedBox(
      constraints: const BoxConstraints(minWidth: 48, minHeight: 48),
      child: Padding(
        padding: const EdgeInsets.all(2),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            avatarWithRing,
            if (!compact && status != SeatStatus.folded && cardCount > 0) ...[
              const SizedBox(height: 2),
              _MiniCardBacks(count: cardCount, colors: colors),
            ],
            const SizedBox(height: 2),
            Row(
              mainAxisSize: MainAxisSize.min,
              children: [
                primaryTag,
                if (betAmount != null) ...[
                  const SizedBox(width: 3),
                  _SeatPill(
                    label: '$betAmount',
                    backgroundColor: colors.gold,
                    foregroundColor: colors.onGold,
                    fontSize: tagFontSize,
                    tabular: true,
                  ),
                ],
              ],
            ),
          ],
        ),
      ),
    );

    return Semantics(
      button: onTap != null,
      label: semanticLabel,
      // excludeSemantics hides the InkWell's own semantics node, so the
      // tap action must live here or a screen-reader tap does nothing
      // (#115). This fires only for the semantics tap action; a physical
      // tap still goes through the InkWell alone, so one gesture cannot
      // activate the seat twice.
      onTap: onTap,
      excludeSemantics: true,
      child: InkWell(
        onTap: onTap,
        focusNode: focusNode,
        borderRadius: BorderRadius.circular(14),
        child: content,
      ),
    );
  }

  Widget _buildPrimaryTag(DekkiColors colors, double fontSize) {
    if (customTag != null) {
      return _SeatPill(
        label: customTag!,
        backgroundColor: const Color(0x73000000),
        foregroundColor: colors.feltInk,
        fontSize: fontSize,
      );
    }

    switch (status) {
      case SeatStatus.toAct:
        return _SeatPill(
          label: status.tagText!,
          leading: DrawnTriangle(size: 8, color: colors.onGold),
          backgroundColor: colors.gold,
          foregroundColor: colors.onGold,
          fontSize: fontSize,
        );
      case SeatStatus.folded:
      case SeatStatus.away:
        return _SeatPill(
          label: status.tagText!,
          leading: status == SeatStatus.folded
              ? const DrawnCross(size: 8, color: Colors.white)
              : null,
          backgroundColor: const Color(0x99000000),
          foregroundColor: Colors.white,
          fontSize: fontSize,
        );
      case SeatStatus.allIn:
        return _SeatPill(
          label: status.tagText!,
          backgroundColor: Colors.white,
          foregroundColor: const Color(0xFF8C1D18),
          fontSize: fontSize,
        );
      case SeatStatus.normal:
        return _SeatPill(
          label: '$cardCount',
          leading: DrawnCardBack(width: 7, height: 10, color: colors.feltInk),
          backgroundColor: const Color(0x73000000),
          foregroundColor: colors.feltInk,
          fontSize: fontSize,
          tabular: true,
        );
    }
  }
}

class _SeatPill extends StatelessWidget {
  const _SeatPill({
    required this.label,
    required this.backgroundColor,
    required this.foregroundColor,
    required this.fontSize,
    this.leading,
    this.tabular = false,
  });

  final String label;
  final Color backgroundColor;
  final Color foregroundColor;
  final double fontSize;

  /// Drawn mark shown before the label (see #230), if any.
  final Widget? leading;
  final bool tabular;

  @override
  Widget build(BuildContext context) {
    final baseStyle = TextStyle(
      fontFamily: DekkiTheme.fontFamily,
      fontSize: fontSize,
      fontWeight: FontWeight.w700,
      color: foregroundColor,
      height: 1.15,
    );
    return Container(
      padding: const EdgeInsets.symmetric(horizontal: 6, vertical: 2),
      decoration: BoxDecoration(
        color: backgroundColor,
        borderRadius: BorderRadius.circular(999),
      ),
      child: Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          if (leading != null) ...[leading!, const SizedBox(width: 3)],
          Text(
            label,
            maxLines: 1,
            softWrap: false,
            style: tabular ? DekkiTheme.tabular(baseStyle) : baseStyle,
          ),
        ],
      ),
    );
  }
}

class _MiniCardBacks extends StatelessWidget {
  const _MiniCardBacks({required this.count, required this.colors});

  final int count;
  final DekkiColors colors;

  @override
  Widget build(BuildContext context) {
    final shown = math.min(count, 5);
    return Row(
      mainAxisSize: MainAxisSize.min,
      children: [
        for (var i = 0; i < shown; i++) ...[
          if (i > 0) const SizedBox(width: 2),
          Container(
            width: 11,
            height: 15,
            decoration: BoxDecoration(
              color: colors.cardBackPrimary,
              borderRadius: BorderRadius.circular(2),
              border: Border.all(color: const Color(0xB3FFFFFF)),
            ),
          ),
        ],
      ],
    );
  }
}

class _SeatRingPainter extends CustomPainter {
  const _SeatRingPainter({
    required this.status,
    required this.goldColor,
    required this.feltDeep,
    required this.compact,
  });

  final SeatStatus status;
  final Color goldColor;
  final Color feltDeep;
  final bool compact;

  @override
  void paint(Canvas canvas, Size size) {
    final center = size.center(Offset.zero);
    final innerRadius = (size.width - 10) / 2;
    final borderWidth = compact ? 1.5 : 2.0;

    switch (status) {
      case SeatStatus.normal:
        canvas.drawCircle(
          center,
          innerRadius,
          Paint()
            ..color = const Color(0xE6FFFFFF)
            ..style = PaintingStyle.stroke
            ..strokeWidth = borderWidth,
        );
      case SeatStatus.toAct:
        canvas.drawCircle(
          center,
          innerRadius,
          Paint()
            ..color = const Color(0xE6FFFFFF)
            ..style = PaintingStyle.stroke
            ..strokeWidth = borderWidth,
        );
        canvas.drawCircle(
          center,
          innerRadius + 3.5,
          Paint()
            ..color = goldColor
            ..style = PaintingStyle.stroke
            ..strokeWidth = 3,
        );
      case SeatStatus.folded:
        _drawDashedCircle(
          canvas,
          center,
          innerRadius,
          color: const Color(0xB3FFFFFF),
          strokeWidth: borderWidth,
          dashCount: 10,
          dashFraction: 0.55,
        );
      case SeatStatus.allIn:
        canvas.drawCircle(
          center,
          innerRadius + 1.5,
          Paint()
            ..color = feltDeep
            ..style = PaintingStyle.stroke
            ..strokeWidth = 2,
        );
        canvas.drawCircle(
          center,
          innerRadius + 3.5,
          Paint()
            ..color = Colors.white
            ..style = PaintingStyle.stroke
            ..strokeWidth = 2,
        );
      case SeatStatus.away:
        _drawDashedCircle(
          canvas,
          center,
          innerRadius,
          color: const Color(0xCCFFFFFF),
          strokeWidth: borderWidth,
          dashCount: 16,
          dashFraction: 0.25,
        );
    }
  }

  void _drawDashedCircle(
    Canvas canvas,
    Offset center,
    double radius, {
    required Color color,
    required double strokeWidth,
    required int dashCount,
    required double dashFraction,
  }) {
    final paint = Paint()
      ..color = color
      ..style = PaintingStyle.stroke
      ..strokeWidth = strokeWidth
      ..strokeCap = StrokeCap.round;
    final step = (2 * math.pi) / dashCount;
    final sweep = step * dashFraction;
    final rect = Rect.fromCircle(center: center, radius: radius);
    for (var i = 0; i < dashCount; i++) {
      canvas.drawArc(rect, i * step, sweep, false, paint);
    }
  }

  @override
  bool shouldRepaint(_SeatRingPainter oldDelegate) {
    return oldDelegate.status != status ||
        oldDelegate.goldColor != goldColor ||
        oldDelegate.feltDeep != feltDeep ||
        oldDelegate.compact != compact;
  }
}
