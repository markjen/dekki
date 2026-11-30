import 'package:flutter/widgets.dart';

import '../models/playing_card.dart';

/// Painted suit pip.
///
/// The bundled Roboto lacks the suit glyphs (♣ ♦ ♥ ♠), so rendering
/// [CardSuit.symbol] as text shows tofu boxes on device and in the goldens
/// (see #230). Draw the pip instead — no font glyph involved — so the card
/// face looks the same everywhere. [CardSuit.symbol] stays for logs,
/// [PlayingCard.shortLabel], and other plain-text uses.
class SuitPip extends StatelessWidget {
  const SuitPip({
    required this.suit,
    required this.size,
    required this.color,
    super.key,
  });

  /// The suit to draw.
  final CardSuit suit;

  /// Side of the square box the pip is drawn in.
  final double size;

  /// Fill color of the pip.
  final Color color;

  @override
  Widget build(BuildContext context) {
    return SizedBox.square(
      dimension: size,
      child: CustomPaint(
        painter: _SuitPipPainter(suit: suit, color: color),
      ),
    );
  }
}

class _SuitPipPainter extends CustomPainter {
  const _SuitPipPainter({required this.suit, required this.color});

  final CardSuit suit;
  final Color color;

  @override
  void paint(Canvas canvas, Size size) {
    final paint = Paint()
      ..color = color
      ..style = PaintingStyle.fill;
    // All paths are authored in a 100x100 viewBox and scaled to fit.
    final scale = size.width / 100;
    canvas.save();
    canvas.scale(scale, scale);
    switch (suit) {
      case CardSuit.diamonds:
        canvas.drawPath(
          Path()
            ..moveTo(50, 4)
            ..lineTo(96, 50)
            ..lineTo(50, 96)
            ..lineTo(4, 50)
            ..close(),
          paint,
        );
      case CardSuit.hearts:
        canvas.drawPath(_heartPath(), paint);
      case CardSuit.spades:
        // A spade is a heart flipped vertically, plus a stem.
        canvas.save();
        canvas.translate(0, 100);
        canvas.scale(1, -1);
        canvas.drawPath(_heartPath(), paint);
        canvas.restore();
        canvas.drawPath(
          Path()
            ..moveTo(44, 76)
            ..lineTo(56, 76)
            ..lineTo(62, 97)
            ..lineTo(38, 97)
            ..close(),
          paint,
        );
      case CardSuit.clubs:
        canvas.drawCircle(const Offset(50, 30), 18, paint);
        canvas.drawCircle(const Offset(29, 60), 18, paint);
        canvas.drawCircle(const Offset(71, 60), 18, paint);
        canvas.drawPath(
          Path()
            ..moveTo(44, 66)
            ..lineTo(56, 66)
            ..lineTo(62, 97)
            ..lineTo(38, 97)
            ..close(),
          paint,
        );
    }
    canvas.restore();
  }

  /// Heart shape in the 100x100 viewBox: two lobes on top, point at the
  /// bottom. Also the basis for the spade (flipped).
  Path _heartPath() {
    return Path()
      ..moveTo(50, 92)
      ..cubicTo(28, 72, 8, 58, 8, 38)
      ..cubicTo(8, 22, 20, 10, 33, 10)
      ..cubicTo(42, 10, 48, 16, 50, 24)
      ..cubicTo(52, 16, 58, 10, 67, 10)
      ..cubicTo(80, 10, 92, 22, 92, 38)
      ..cubicTo(92, 58, 72, 72, 50, 92)
      ..close();
  }

  @override
  bool shouldRepaint(_SuitPipPainter oldDelegate) {
    return oldDelegate.suit != suit || oldDelegate.color != color;
  }
}
