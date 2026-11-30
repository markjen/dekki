import 'package:flutter/widgets.dart';

/// Small drawn marks used where the bundled Roboto lacks the glyph
/// (see #230): the selected-card check, and the seat-tag marks
/// (▶ to act, ✕ folded, 🂠 card count). Drawing them keeps the goldens and
/// the device rendering identical without a new font asset.

/// A check mark drawn with two strokes, in a square box of [size].
class DrawnCheck extends StatelessWidget {
  const DrawnCheck({
    required this.size,
    required this.color,
    this.strokeWidth = 2.5,
    super.key,
  });

  final double size;
  final Color color;
  final double strokeWidth;

  @override
  Widget build(BuildContext context) {
    return SizedBox.square(
      dimension: size,
      child: CustomPaint(
        painter: _CheckPainter(color: color, strokeWidth: strokeWidth),
      ),
    );
  }
}

class _CheckPainter extends CustomPainter {
  const _CheckPainter({required this.color, required this.strokeWidth});

  final Color color;
  final double strokeWidth;

  @override
  void paint(Canvas canvas, Size size) {
    final paint = Paint()
      ..color = color
      ..style = PaintingStyle.stroke
      ..strokeWidth = strokeWidth
      ..strokeCap = StrokeCap.round
      ..strokeJoin = StrokeJoin.round;
    final path = Path()
      ..moveTo(size.width * 0.16, size.height * 0.54)
      ..lineTo(size.width * 0.40, size.height * 0.78)
      ..lineTo(size.width * 0.86, size.height * 0.22);
    canvas.drawPath(path, paint);
  }

  @override
  bool shouldRepaint(_CheckPainter oldDelegate) {
    return oldDelegate.color != color || oldDelegate.strokeWidth != strokeWidth;
  }
}

/// A right-pointing triangle (the "to act" mark) in a square box of [size].
class DrawnTriangle extends StatelessWidget {
  const DrawnTriangle({required this.size, required this.color, super.key});

  final double size;
  final Color color;

  @override
  Widget build(BuildContext context) {
    return SizedBox.square(
      dimension: size,
      child: CustomPaint(painter: _TrianglePainter(color: color)),
    );
  }
}

class _TrianglePainter extends CustomPainter {
  const _TrianglePainter({required this.color});

  final Color color;

  @override
  void paint(Canvas canvas, Size size) {
    final paint = Paint()
      ..color = color
      ..style = PaintingStyle.fill;
    canvas.drawPath(
      Path()
        ..moveTo(size.width * 0.18, size.height * 0.12)
        ..lineTo(size.width * 0.88, size.height * 0.5)
        ..lineTo(size.width * 0.18, size.height * 0.88)
        ..close(),
      paint,
    );
  }

  @override
  bool shouldRepaint(_TrianglePainter oldDelegate) {
    return oldDelegate.color != color;
  }
}

/// A cross mark (the "folded" mark) drawn with two strokes.
class DrawnCross extends StatelessWidget {
  const DrawnCross({
    required this.size,
    required this.color,
    this.strokeWidth = 2,
    super.key,
  });

  final double size;
  final Color color;
  final double strokeWidth;

  @override
  Widget build(BuildContext context) {
    return SizedBox.square(
      dimension: size,
      child: CustomPaint(
        painter: _CrossPainter(color: color, strokeWidth: strokeWidth),
      ),
    );
  }
}

class _CrossPainter extends CustomPainter {
  const _CrossPainter({required this.color, required this.strokeWidth});

  final Color color;
  final double strokeWidth;

  @override
  void paint(Canvas canvas, Size size) {
    final paint = Paint()
      ..color = color
      ..style = PaintingStyle.stroke
      ..strokeWidth = strokeWidth
      ..strokeCap = StrokeCap.round;
    final inset = size.width * 0.18;
    canvas.drawLine(
      Offset(inset, inset),
      Offset(size.width - inset, size.height - inset),
      paint,
    );
    canvas.drawLine(
      Offset(size.width - inset, inset),
      Offset(inset, size.height - inset),
      paint,
    );
  }

  @override
  bool shouldRepaint(_CrossPainter oldDelegate) {
    return oldDelegate.color != color || oldDelegate.strokeWidth != strokeWidth;
  }
}

/// A miniature card back (the card-count mark): a small rounded rectangle
/// outline, matching the mini card-back strip on [DekkiSeat].
class DrawnCardBack extends StatelessWidget {
  const DrawnCardBack({
    required this.width,
    required this.height,
    required this.color,
    super.key,
  });

  final double width;
  final double height;
  final Color color;

  @override
  Widget build(BuildContext context) {
    return SizedBox(
      width: width,
      height: height,
      child: CustomPaint(painter: _CardBackPainter(color: color)),
    );
  }
}

class _CardBackPainter extends CustomPainter {
  const _CardBackPainter({required this.color});

  final Color color;

  @override
  void paint(Canvas canvas, Size size) {
    final paint = Paint()
      ..color = color
      ..style = PaintingStyle.stroke
      ..strokeWidth = 1.2;
    canvas.drawRRect(
      RRect.fromRectAndRadius(Offset.zero & size, const Radius.circular(2)),
      paint,
    );
  }

  @override
  bool shouldRepaint(_CardBackPainter oldDelegate) {
    return oldDelegate.color != color;
  }
}
