import 'dart:math' as math;

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../models/playing_card.dart';
import '../theme/dekki_theme.dart';
import 'drawn_marks.dart';
import 'suit_pip.dart';

/// Single-row, always-sorted hand fan matching `docs/ui-design.md`:
/// - Each card is a focusable checkbox (tap or keyboard Space/Enter toggles it).
/// - Automatically enables drag-to-select with a floating loupe when the
///   exposed strip per card is under 48dp (e.g. 7+ cards on a 328dp phone fan).
/// - Enforces [maxSelection] when selecting cards.
/// - Respects reduced motion preferences.
/// - When [onUnplayableTap] is set, unplayable cards explain themselves:
///   tapping one (or activating it from the keyboard) calls the callback
///   with the card, playable cards get a dashed outline, and unplayable
///   cards are struck through as well as dimmed. The legality visuals
///   render only while at least one card is unplayable, so a game that
///   passes no callback — or a phase where every card is playable, such
///   as a Hearts pass — keeps today's rendering exactly.
class DekkiHandFan extends StatefulWidget {
  const DekkiHandFan({
    required this.cards,
    required this.selectedCards,
    required this.onSelectionChanged,
    this.sortOrder = HandSortOrder.suitHighToLow,
    this.maxSelection,
    this.unplayableCards = const <PlayingCard>{},
    this.onUnplayableTap,
    this.cardWidth = defaultCardWidth,
    this.cardHeight = defaultCardHeight,
    this.semanticLabel = 'Your hand',
    super.key,
  });

  /// Default phone card width from `docs/ui-design.md`.
  static const double defaultCardWidth = 56.0;

  /// Default phone card height.
  static const double defaultCardHeight = 78.0;

  /// Minimum exposed strip width (in dp) for tap-only selection.
  static const double minTapStripWidth = 48.0;

  /// Key assigned to the floating loupe while visible during drag-to-select.
  static const Key loupeKey = ValueKey<String>('dekki_hand_fan_loupe');

  final List<PlayingCard> cards;
  final Set<PlayingCard> selectedCards;
  final ValueChanged<Set<PlayingCard>> onSelectionChanged;
  final HandSortOrder sortOrder;
  final int? maxSelection;
  final Set<PlayingCard> unplayableCards;

  /// Called with an unplayable card when the player taps it (or
  /// activates it from the keyboard). Games use it to explain why the
  /// card cannot be played; see [DekkiHandFan].
  final ValueChanged<PlayingCard>? onUnplayableTap;
  final double cardWidth;
  final double cardHeight;
  final String semanticLabel;

  /// Computes the exposed strip width per card for a given [fanWidth].
  static double exposedStripWidth({
    required int cardCount,
    required double fanWidth,
    double cardWidth = defaultCardWidth,
  }) {
    if (cardCount < 2) {
      return cardWidth;
    }
    return (fanWidth - cardWidth) / (cardCount - 1);
  }

  /// Returns whether drag-to-select is active for the given layout geometry.
  static bool usesDragToSelect({
    required int cardCount,
    required double fanWidth,
    double cardWidth = defaultCardWidth,
  }) {
    return cardCount >= 2 &&
        exposedStripWidth(
              cardCount: cardCount,
              fanWidth: fanWidth,
              cardWidth: cardWidth,
            ) <
            minTapStripWidth;
  }

  @override
  State<DekkiHandFan> createState() => _DekkiHandFanState();
}

class _DekkiHandFanState extends State<DekkiHandFan> {
  bool? _dragTargetSelected;
  int? _loupeIndex;
  late Set<PlayingCard> _workingSelection;

  @override
  void initState() {
    super.initState();
    _workingSelection = Set<PlayingCard>.of(widget.selectedCards);
  }

  @override
  void didUpdateWidget(DekkiHandFan oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (_dragTargetSelected == null) {
      _workingSelection = Set<PlayingCard>.of(widget.selectedCards);
    }
  }

  List<PlayingCard> get _sortedCards =>
      PlayingCard.sortHand(widget.cards, widget.sortOrder);

  void _applyCardState(PlayingCard card, bool select) {
    if (widget.unplayableCards.contains(card)) {
      return;
    }
    final next = Set<PlayingCard>.of(_workingSelection);
    if (select) {
      if (next.contains(card)) {
        return;
      }
      if (widget.maxSelection != null && next.length >= widget.maxSelection!) {
        return;
      }
      next.add(card);
    } else {
      if (!next.contains(card)) {
        return;
      }
      next.remove(card);
    }
    _workingSelection = next;
    widget.onSelectionChanged(Set<PlayingCard>.unmodifiable(next));
  }

  void _toggleCard(PlayingCard card) {
    _workingSelection = Set<PlayingCard>.of(widget.selectedCards);
    _applyCardState(card, !_workingSelection.contains(card));
  }

  int? _cardIndexAt({
    required double localX,
    required double startX,
    required double stepX,
    required double cardWidth,
    required int count,
  }) {
    if (count == 0) {
      return null;
    }
    // Check from rightmost (topmost in z-order) to leftmost.
    for (var i = count - 1; i >= 0; i--) {
      final left = startX + i * stepX;
      if (localX >= left && localX <= left + cardWidth) {
        return i;
      }
    }
    return null;
  }

  void _endDrag() {
    if (_dragTargetSelected != null || _loupeIndex != null) {
      setState(() {
        _dragTargetSelected = null;
        _loupeIndex = null;
      });
    }
  }

  @override
  Widget build(BuildContext context) {
    final sorted = _sortedCards;
    final colors = context.dekkiColors;
    final reduceMotion = context.reduceMotion;

    return Semantics(
      container: true,
      label: widget.semanticLabel,
      child: LayoutBuilder(
        builder: (context, constraints) {
          final maxWidth = constraints.hasBoundedWidth
              ? constraints.maxWidth
              : 328.0;
          final count = sorted.length;
          final cardWidth = widget.cardWidth;
          final cardHeight = widget.cardHeight;

          final rawStrip = DekkiHandFan.exposedStripWidth(
            cardCount: count,
            fanWidth: maxWidth,
            cardWidth: cardWidth,
          );
          final isDrag = DekkiHandFan.usesDragToSelect(
            cardCount: count,
            fanWidth: maxWidth,
            cardWidth: cardWidth,
          );

          // Cap spacing to cardWidth + 4dp gap when cards fit comfortably.
          final stepX = count < 2
              ? 0.0
              : math.max(8.0, math.min(rawStrip, cardWidth + 4.0));
          final totalRowWidth = count == 0
              ? 0.0
              : cardWidth + (count - 1) * stepX;
          final startX = math.max(0.0, (maxWidth - totalRowWidth) / 2);

          // Legality visuals (dashed playable outline, struck-through
          // unplayable cards) render only for a game that explains
          // unplayable taps and while some card is unplayable.
          final showLegality =
              widget.onUnplayableTap != null &&
              widget.unplayableCards.isNotEmpty;

          final stack = SizedBox(
            width: maxWidth,
            height: cardHeight + 12,
            child: Stack(
              clipBehavior: Clip.none,
              children: [
                for (var i = 0; i < count; i++)
                  Positioned(
                    left: startX + i * stepX,
                    top: 10,
                    child: _FanCardTile(
                      card: sorted[i],
                      width: cardWidth,
                      height: cardHeight,
                      selected: widget.selectedCards.contains(sorted[i]),
                      unplayable: widget.unplayableCards.contains(sorted[i]),
                      showLegality: showLegality,
                      reduceMotion: reduceMotion,
                      enableTap: !isDrag,
                      onToggle: () => _toggleCard(sorted[i]),
                      onUnplayableTap: widget.onUnplayableTap == null
                          ? null
                          : () => widget.onUnplayableTap!(sorted[i]),
                    ),
                  ),
                if (_loupeIndex != null &&
                    _loupeIndex! >= 0 &&
                    _loupeIndex! < count)
                  Positioned(
                    left: math.max(
                      0,
                      math.min(
                        maxWidth - 48,
                        startX + _loupeIndex! * stepX + 12 - 24,
                      ),
                    ),
                    top: -58,
                    child: IgnorePointer(
                      child: ExcludeSemantics(
                        child: _FanLoupe(
                          key: DekkiHandFan.loupeKey,
                          card: sorted[_loupeIndex!],
                          colors: colors,
                        ),
                      ),
                    ),
                  ),
              ],
            ),
          );

          if (!isDrag) {
            return stack;
          }

          return Listener(
            behavior: HitTestBehavior.opaque,
            onPointerDown: (event) {
              final hit = _cardIndexAt(
                localX: event.localPosition.dx,
                startX: startX,
                stepX: stepX,
                cardWidth: cardWidth,
                count: count,
              );
              if (hit == null) {
                return;
              }
              _workingSelection = Set<PlayingCard>.of(widget.selectedCards);
              final card = sorted[hit];
              // An unplayable card explains itself instead of starting
              // a drag selection.
              if (widget.unplayableCards.contains(card) &&
                  widget.onUnplayableTap != null) {
                widget.onUnplayableTap!(card);
                return;
              }
              final targetState = !_workingSelection.contains(card);
              setState(() {
                _dragTargetSelected = targetState;
                _loupeIndex = hit;
              });
              _applyCardState(card, targetState);
            },
            onPointerMove: (event) {
              final targetState = _dragTargetSelected;
              if (targetState == null) {
                return;
              }
              final hit = _cardIndexAt(
                localX: event.localPosition.dx,
                startX: startX,
                stepX: stepX,
                cardWidth: cardWidth,
                count: count,
              );
              if (hit == null) {
                return;
              }
              if (_loupeIndex != hit) {
                setState(() {
                  _loupeIndex = hit;
                });
              }
              _applyCardState(sorted[hit], targetState);
            },
            onPointerUp: (_) => _endDrag(),
            onPointerCancel: (_) => _endDrag(),
            child: stack,
          );
        },
      ),
    );
  }
}

class _FanCardTile extends StatefulWidget {
  const _FanCardTile({
    required this.card,
    required this.width,
    required this.height,
    required this.selected,
    required this.unplayable,
    required this.showLegality,
    required this.reduceMotion,
    required this.enableTap,
    required this.onToggle,
    required this.onUnplayableTap,
  });

  final PlayingCard card;
  final double width;
  final double height;
  final bool selected;
  final bool unplayable;

  /// Whether legality visuals render: dashed outline on playable
  /// cards, strike-through on unplayable ones.
  final bool showLegality;
  final bool reduceMotion;
  final bool enableTap;
  final VoidCallback onToggle;

  /// Explains the unplayable card; null when the game does not explain
  /// unplayable taps, in which case the card stays inert.
  final VoidCallback? onUnplayableTap;

  @override
  State<_FanCardTile> createState() => _FanCardTileState();
}

class _FanCardTileState extends State<_FanCardTile> {
  bool _focused = false;

  static const Map<ShortcutActivator, Intent> _shortcuts =
      <ShortcutActivator, Intent>{
        SingleActivator(LogicalKeyboardKey.space): ActivateIntent(),
        SingleActivator(LogicalKeyboardKey.enter): ActivateIntent(),
      };

  @override
  Widget build(BuildContext context) {
    final colors = context.dekkiColors;
    final scheme = Theme.of(context).colorScheme;
    final inkColor = widget.card.suit.isRed ? colors.cardRed : colors.cardInk;

    Widget cardBox = Container(
      width: widget.width,
      height: widget.height,
      decoration: BoxDecoration(
        color: colors.cardFace,
        borderRadius: BorderRadius.circular(7),
        border: Border.all(
          color: widget.selected
              ? colors.gold
              : _focused
              ? scheme.primary
              : colors.cardBorder,
          width: widget.selected
              ? 3
              : _focused
              ? 2
              : 1,
        ),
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
          Positioned(
            top: 4,
            left: 5,
            child: Column(
              mainAxisSize: MainAxisSize.min,
              children: [
                Text(
                  widget.card.rank.label,
                  style: TextStyle(
                    fontFamily: DekkiTheme.fontFamily,
                    fontSize: 13,
                    fontWeight: FontWeight.w700,
                    height: 1.05,
                    color: inkColor,
                  ),
                ),
                // Drawn pip: the bundled Roboto lacks the suit glyphs
                // (see #230), so a text pip renders as tofu.
                SuitPip(suit: widget.card.suit, size: 12, color: inkColor),
              ],
            ),
          ),
          if (widget.selected)
            Positioned(
              left: 4,
              bottom: 4,
              child: Container(
                width: 15,
                height: 15,
                decoration: BoxDecoration(
                  color: colors.gold,
                  shape: BoxShape.circle,
                ),
                alignment: Alignment.center,
                child: DrawnCheck(size: 10, color: colors.onGold),
              ),
            ),
          // Struck through, as well as dimmed, when the game explains
          // legality (mirrors DekkiPlayingCard's unplayable state).
          if (widget.unplayable && widget.showLegality)
            Positioned.fill(
              child: CustomPaint(
                painter: _FanStrikeThroughPainter(
                  color: colors.cardInk.withValues(alpha: 0.55),
                ),
              ),
            ),
        ],
      ),
    );

    if (widget.unplayable) {
      cardBox = Opacity(opacity: 0.4, child: cardBox);
    }

    // A playable card gets a dashed outline when the game explains
    // legality; a selected card keeps its gold outline instead.
    final playable =
        widget.showLegality && !widget.unplayable && !widget.selected;
    if (playable) {
      cardBox = CustomPaint(
        foregroundPainter: _FanDashedRRectPainter(
          color: scheme.primary,
          strokeWidth: 2,
          radius: 9,
          outset: 2,
        ),
        child: cardBox,
      );
    }

    final lifted = AnimatedContainer(
      duration: widget.reduceMotion
          ? Duration.zero
          : const Duration(milliseconds: 140),
      curve: Curves.easeOut,
      transform: Matrix4.translationValues(0, widget.selected ? -8.0 : 0.0, 0),
      child: cardBox,
    );

    final semanticLabel = widget.unplayable
        ? '${widget.card.accessibleName}, not playable'
        : widget.card.accessibleName;

    // An unplayable card is focusable and tappable when the game
    // explains it; activating it explains why instead of toggling.
    final explain = widget.unplayable ? widget.onUnplayableTap : null;
    final semanticCard = Semantics(
      checked: widget.selected,
      enabled: !widget.unplayable || explain != null,
      label: semanticLabel,
      excludeSemantics: true,
      onTap: explain ?? (widget.unplayable ? null : widget.onToggle),
      child: widget.enableTap
          ? GestureDetector(
              onTap: explain ?? (widget.unplayable ? null : widget.onToggle),
              behavior: HitTestBehavior.opaque,
              child: lifted,
            )
          : lifted,
    );

    return FocusableActionDetector(
      enabled: !widget.unplayable || explain != null,
      shortcuts: _shortcuts,
      actions: <Type, Action<Intent>>{
        ActivateIntent: CallbackAction<ActivateIntent>(
          onInvoke: (_) {
            if (explain != null) {
              explain();
            } else {
              widget.onToggle();
            }
            return null;
          },
        ),
      },
      onShowFocusHighlight: (value) {
        if (_focused != value) {
          setState(() {
            _focused = value;
          });
        }
      },
      child: semanticCard,
    );
  }
}

class _FanLoupe extends StatelessWidget {
  const _FanLoupe({required this.card, required this.colors, super.key});

  final PlayingCard card;
  final DekkiColors colors;

  @override
  Widget build(BuildContext context) {
    final inkColor = card.suit.isRed ? colors.cardRed : colors.cardInk;
    return Container(
      width: 48,
      height: 64,
      decoration: BoxDecoration(
        color: colors.cardFace,
        borderRadius: BorderRadius.circular(8),
        border: Border.all(color: colors.gold, width: 2),
        boxShadow: const [
          BoxShadow(
            color: Color(0x40000000),
            blurRadius: 16,
            offset: Offset(0, 6),
          ),
        ],
      ),
      alignment: Alignment.center,
      child: Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          Text(
            card.rank.label,
            style: TextStyle(
              fontFamily: DekkiTheme.fontFamily,
              fontSize: 18,
              fontWeight: FontWeight.w800,
              height: 1,
              color: inkColor,
            ),
          ),
          // Drawn pip: the bundled Roboto lacks the suit glyphs
          // (see #230), so a text pip renders as tofu.
          SuitPip(suit: card.suit, size: 17, color: inkColor),
        ],
      ),
    );
  }
}

/// Diagonal strike-through for an unplayable fan card. Mirrors the
/// strike-through in `playing_card_widget.dart` (`_StrikeThroughPainter`);
/// kept local because that painter is private to its file.
class _FanStrikeThroughPainter extends CustomPainter {
  const _FanStrikeThroughPainter({required this.color});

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
  bool shouldRepaint(_FanStrikeThroughPainter oldDelegate) {
    return oldDelegate.color != color;
  }
}

/// Dashed rounded-rectangle outline for a playable fan card. Mirrors
/// the dashed outline in `playing_card_widget.dart`
/// (`_DashedRRectPainter`); kept local because that painter is private
/// to its file.
class _FanDashedRRectPainter extends CustomPainter {
  const _FanDashedRRectPainter({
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
  bool shouldRepaint(_FanDashedRRectPainter oldDelegate) {
    return oldDelegate.color != color ||
        oldDelegate.strokeWidth != strokeWidth ||
        oldDelegate.radius != radius ||
        oldDelegate.outset != outset;
  }
}
