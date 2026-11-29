import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../models/playing_card.dart';
import '../theme/dekki_theme.dart';

/// Visual size presets matching `docs/ui-mockups/index.html`.
enum PlayingCardSize {
  small(width: 33, height: 46, rankFontSize: 11, suitFontSize: 10),
  medium(width: 42, height: 58, rankFontSize: 14, suitFontSize: 13),
  large(width: 56, height: 78, rankFontSize: 18, suitFontSize: 16);

  const PlayingCardSize({
    required this.width,
    required this.height,
    required this.rankFontSize,
    required this.suitFontSize,
  });

  final double width;
  final double height;
  final double rankFontSize;
  final double suitFontSize;
}

/// Interactive/playability visual states for a playing card.
enum PlayingCardVisualState {
  /// Default visible card.
  normal,

  /// Legal card to play: dashed primary outline.
  playable,

  /// Illegal/unplayable card: dimmed and diagonally struck through.
  unplayable,

  /// Selected card: lifted with a gold outline.
  selected,
}

/// Reusable playing card widget supporting face-up, face-down, playable,
/// unplayable (dimmed + struck-through), and selected states.
class DekkiPlayingCard extends StatelessWidget {
  const DekkiPlayingCard({
    this.card,
    this.faceDown = false,
    this.size = PlayingCardSize.medium,
    this.state = PlayingCardVisualState.normal,
    this.showSelectedCheck = false,
    this.onTap,
    super.key,
  }) : assert(
         faceDown || card != null,
         'A face-up DekkiPlayingCard requires a non-null card.',
       );

  final PlayingCard? card;
  final bool faceDown;
  final PlayingCardSize size;
  final PlayingCardVisualState state;
  final bool showSelectedCheck;
  final VoidCallback? onTap;

  /// Computes the screen-reader label matching `docs/ui-mockups/index.html`.
  String get semanticLabel {
    if (faceDown || card == null) {
      return 'Face-down card';
    }
    final base = card!.accessibleName;
    switch (state) {
      case PlayingCardVisualState.normal:
        return base;
      case PlayingCardVisualState.playable:
        return '$base, playable';
      case PlayingCardVisualState.unplayable:
        return '$base, not playable';
      case PlayingCardVisualState.selected:
        return '$base, selected';
    }
  }

  @override
  Widget build(BuildContext context) {
    final colors = context.dekkiColors;
    final scheme = Theme.of(context).colorScheme;
    final reduceMotion = context.reduceMotion;

    final isSelected = state == PlayingCardVisualState.selected;
    final isPlayable = state == PlayingCardVisualState.playable;
    final isUnplayable = state == PlayingCardVisualState.unplayable;

    Widget cardBody;
    if (faceDown) {
      cardBody = CustomPaint(
        painter: _CardBackPainter(
          primary: colors.cardBackPrimary,
          secondary: colors.cardBackSecondary,
        ),
        child: Container(
          width: size.width,
          height: size.height,
          decoration: BoxDecoration(
            borderRadius: BorderRadius.circular(7),
            border: Border.all(color: colors.cardBackBorder),
          ),
        ),
      );
    } else {
      final resolvedCard = card!;
      final inkColor = resolvedCard.suit.isRed
          ? colors.cardRed
          : colors.cardInk;
      cardBody = Container(
        width: size.width,
        height: size.height,
        decoration: BoxDecoration(
          color: colors.cardFace,
          borderRadius: BorderRadius.circular(7),
          border: Border.all(color: colors.cardBorder),
          boxShadow: const [
            BoxShadow(
              color: Color(0x47000000),
              blurRadius: 5,
              offset: Offset(0, 2),
            ),
          ],
        ),
        child: Stack(
          children: [
            Center(
              child: FittedBox(
                fit: BoxFit.scaleDown,
                child: Padding(
                  padding: const EdgeInsets.all(2),
                  child: Column(
                    mainAxisSize: MainAxisSize.min,
                    children: [
                      Text(
                        resolvedCard.rank.label,
                        style: TextStyle(
                          fontFamily: DekkiTheme.fontFamily,
                          fontSize: size.rankFontSize,
                          fontWeight: FontWeight.w700,
                          height: 1,
                          color: inkColor,
                        ),
                      ),
                      Text(
                        resolvedCard.suit.symbol,
                        style: TextStyle(
                          fontFamily: DekkiTheme.fontFamily,
                          fontSize: size.suitFontSize,
                          fontWeight: FontWeight.w700,
                          height: 1,
                          color: inkColor,
                        ),
                      ),
                    ],
                  ),
                ),
              ),
            ),
            if (isUnplayable)
              Positioned.fill(
                child: CustomPaint(
                  painter: _StrikeThroughPainter(
                    color: colors.cardInk.withValues(alpha: 0.55),
                  ),
                ),
              ),
            if (isSelected && showSelectedCheck)
              Positioned(
                left: 3,
                bottom: 3,
                child: Container(
                  width: 14,
                  height: 14,
                  decoration: BoxDecoration(
                    color: colors.gold,
                    shape: BoxShape.circle,
                  ),
                  alignment: Alignment.center,
                  child: Text(
                    '✓',
                    style: TextStyle(
                      fontFamily: DekkiTheme.fontFamily,
                      fontSize: 9,
                      fontWeight: FontWeight.w800,
                      color: colors.onGold,
                      height: 1,
                    ),
                  ),
                ),
              ),
          ],
        ),
      );
    }

    if (isUnplayable) {
      cardBody = Opacity(opacity: 0.4, child: cardBody);
    }

    if (isPlayable) {
      cardBody = CustomPaint(
        foregroundPainter: _DashedRRectPainter(
          color: scheme.primary,
          strokeWidth: 2,
          radius: 9,
          outset: 2,
        ),
        child: cardBody,
      );
    } else if (isSelected) {
      cardBody = Container(
        decoration: BoxDecoration(
          borderRadius: BorderRadius.circular(10),
          border: Border.all(color: colors.gold, width: 3),
        ),
        padding: const EdgeInsets.all(1),
        child: cardBody,
      );
    }

    final liftOffset = isSelected ? -6.0 : 0.0;
    Widget result = AnimatedContainer(
      duration: reduceMotion
          ? Duration.zero
          : const Duration(milliseconds: 140),
      curve: Curves.easeOut,
      transform: Matrix4.translationValues(0, liftOffset, 0),
      child: cardBody,
    );

    if (onTap != null) {
      result = GestureDetector(
        onTap: onTap,
        behavior: HitTestBehavior.opaque,
        child: result,
      );
    }

    return Semantics(
      image: onTap == null,
      button: onTap != null,
      selected: isSelected,
      label: semanticLabel,
      excludeSemantics: true,
      child: result,
    );
  }
}

class _CardBackPainter extends CustomPainter {
  const _CardBackPainter({required this.primary, required this.secondary});

  final Color primary;
  final Color secondary;

  @override
  void paint(Canvas canvas, Size size) {
    final rect = Offset.zero & size;
    final rrect = RRect.fromRectAndRadius(rect, const Radius.circular(7));
    canvas.save();
    canvas.clipRRect(rrect);
    canvas.drawRect(rect, Paint()..color = primary);

    final stripePaint = Paint()
      ..color = secondary
      ..strokeWidth = 5;
    final maxDim = size.width + size.height;
    for (var offset = -size.height; offset < maxDim; offset += 10) {
      canvas.drawLine(
        Offset(offset, 0),
        Offset(offset + size.height, size.height),
        stripePaint,
      );
    }
    canvas.restore();
  }

  @override
  bool shouldRepaint(_CardBackPainter oldDelegate) {
    return oldDelegate.primary != primary || oldDelegate.secondary != secondary;
  }
}

class _StrikeThroughPainter extends CustomPainter {
  const _StrikeThroughPainter({required this.color});

  final Color color;

  @override
  void paint(Canvas canvas, Size size) {
    final paint = Paint()
      ..color = color
      ..strokeWidth = 2
      ..strokeCap = StrokeCap.round;
    canvas.drawLine(
      Offset(4, size.height - 4),
      Offset(size.width - 4, 4),
      paint,
    );
  }

  @override
  bool shouldRepaint(_StrikeThroughPainter oldDelegate) {
    return oldDelegate.color != color;
  }
}

class _DashedRRectPainter extends CustomPainter {
  const _DashedRRectPainter({
    required this.color,
    required this.strokeWidth,
    required this.radius,
    required this.outset,
  });

  final Color color;
  final double strokeWidth;
  final double radius;
  final double outset;

  @override
  void paint(Canvas canvas, Size size) {
    final rect = Rect.fromLTWH(
      -outset,
      -outset,
      size.width + outset * 2,
      size.height + outset * 2,
    );
    final path = Path()
      ..addRRect(RRect.fromRectAndRadius(rect, Radius.circular(radius)));
    final paint = Paint()
      ..color = color
      ..style = PaintingStyle.stroke
      ..strokeWidth = strokeWidth;

    const dashLength = 5.0;
    const gapLength = 3.0;
    for (final metric in path.computeMetrics()) {
      var distance = 0.0;
      while (distance < metric.length) {
        final end = math.min(distance + dashLength, metric.length);
        canvas.drawPath(metric.extractPath(distance, end), paint);
        distance += dashLength + gapLength;
      }
    }
  }

  @override
  bool shouldRepaint(_DashedRRectPainter oldDelegate) {
    return oldDelegate.color != color ||
        oldDelegate.strokeWidth != strokeWidth ||
        oldDelegate.radius != radius ||
        oldDelegate.outset != outset;
  }
}
