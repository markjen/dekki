import 'dart:math' as math;

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../api/gen/dekki/card/v1/common.pb.dart' as wire;
import '../../core/core.dart';

/// Controls when a viewer must hold down their hand to reveal it.
enum TablePeekMode { nearby, always, never }

class TablePrivateHand extends StatefulWidget {
  const TablePrivateHand({
    required this.cards,
    required this.sortOrder,
    required this.holdToPeek,
    required this.revealAllowed,
    super.key,
  });

  final List<wire.Card> cards;
  final HandSortOrder sortOrder;
  final bool holdToPeek;
  final bool revealAllowed;

  @override
  State<TablePrivateHand> createState() => _TablePrivateHandState();
}

class _TablePrivateHandState extends State<TablePrivateHand> {
  var _touchHeld = false;
  var _spaceHeld = false;

  @override
  void didUpdateWidget(TablePrivateHand oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (!widget.revealAllowed || oldWidget.holdToPeek != widget.holdToPeek) {
      _touchHeld = false;
      _spaceHeld = false;
    }
  }

  KeyEventResult _onKey(FocusNode node, KeyEvent event) {
    if (event.logicalKey != LogicalKeyboardKey.space) {
      return KeyEventResult.ignored;
    }
    if (event is KeyDownEvent || event is KeyUpEvent) {
      setState(() => _spaceHeld = event is KeyDownEvent);
    }
    return KeyEventResult.handled;
  }

  @override
  Widget build(BuildContext context) {
    final cards = PlayingCard.sortHand(
      widget.cards.map(_playingCard).whereType<PlayingCard>(),
      widget.sortOrder,
    );
    if (cards.isEmpty) return const SizedBox.shrink();

    final canPeek = widget.holdToPeek && widget.revealAllowed;
    final showFaces =
        widget.revealAllowed &&
        (!widget.holdToPeek || _touchHeld || _spaceHeld);
    final hand = Semantics(
      container: true,
      label: canPeek ? 'Your hand. Press and hold to peek' : 'Your hand',
      child: Padding(
        padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 8),
        child: LayoutBuilder(
          builder: (context, constraints) {
            const size = PlayingCardSize.large;
            final available = math.max(0.0, constraints.maxWidth - size.width);
            final step = cards.length == 1
                ? 0.0
                : math.min(size.width + 4, available / (cards.length - 1));
            return Center(
              child: SizedBox(
                width: size.width + step * (cards.length - 1),
                height: size.height,
                child: Stack(
                  children: [
                    for (var i = 0; i < cards.length; i++)
                      PositionedDirectional(
                        start: i * step,
                        child: DekkiPlayingCard(
                          size: size,
                          card: showFaces ? cards[i] : null,
                          faceDown: !showFaces,
                        ),
                      ),
                  ],
                ),
              ),
            );
          },
        ),
      ),
    );
    if (!canPeek) return hand;

    return Focus(
      onKeyEvent: _onKey,
      onFocusChange: (focused) {
        if (!focused && _spaceHeld) setState(() => _spaceHeld = false);
      },
      child: Listener(
        onPointerCancel: (_) {
          if (_touchHeld) setState(() => _touchHeld = false);
        },
        child: GestureDetector(
          behavior: HitTestBehavior.opaque,
          onLongPressStart: (_) => setState(() => _touchHeld = true),
          onLongPressEnd: (_) => setState(() => _touchHeld = false),
          child: hand,
        ),
      ),
    );
  }
}

PlayingCard? _playingCard(wire.Card card) {
  final rank = card.rank.value - wire.Rank.RANK_TWO.value;
  final suit = card.suit.value - wire.Suit.SUIT_CLUBS.value;
  if (rank < 0 ||
      rank >= CardRank.values.length ||
      suit < 0 ||
      suit >= CardSuit.values.length) {
    return null;
  }
  return PlayingCard(CardRank.values[rank], CardSuit.values[suit]);
}
