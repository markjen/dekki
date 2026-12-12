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
    required this.eligibleCards,
    required this.selectedCards,
    required this.maxSelection,
    required this.onSelectionChanged,
    this.onUnplayableTap,
    super.key,
  });

  final List<wire.Card> cards;
  final HandSortOrder sortOrder;
  final bool holdToPeek;
  final bool revealAllowed;
  final Set<PlayingCard> eligibleCards;
  final Set<PlayingCard> selectedCards;
  final int maxSelection;
  final ValueChanged<Set<PlayingCard>> onSelectionChanged;

  /// Called with a card the player cannot select, when the game
  /// explains why (Hearts #89). Null keeps unplayable cards inert, as
  /// before.
  final ValueChanged<PlayingCard>? onUnplayableTap;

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

  void _toggle(PlayingCard card) {
    final next = Set<PlayingCard>.of(widget.selectedCards);
    if (!next.remove(card)) {
      if (next.length >= widget.maxSelection) return;
      next.add(card);
    }
    widget.onSelectionChanged(next);
  }

  /// [showFace] draws the face; [named] announces the card by name,
  /// which a screen reader gets even while the face stays down.
  Widget _privateCard(
    PlayingCard card, {
    required bool showFace,
    required bool named,
  }) {
    final selected = widget.selectedCards.contains(card);
    final canSelect = widget.eligibleCards.contains(card);
    final tile = DekkiPlayingCard(
      size: PlayingCardSize.large,
      card: showFace ? card : null,
      faceDown: !showFace,
      state: selected
          ? PlayingCardVisualState.selected
          : PlayingCardVisualState.normal,
    );
    if (!canSelect) {
      // Face-down cards have nothing to explain. Face-up unplayable
      // cards explain themselves when the game supplies the callback.
      final explain = named ? widget.onUnplayableTap : null;
      if (explain == null) {
        // A face drawn down but announced by name: the tile alone
        // would say "Face-down card".
        if (named && !showFace) {
          return Semantics(
            // Its own node, so each card is reached alone, as the
            // selectable cards are, instead of merging into the hand.
            container: true,
            label: card.accessibleName,
            excludeSemantics: true,
            child: tile,
          );
        }
        return tile;
      }
      return Semantics(
        // Its own node, so each card is reached and chosen alone
        // instead of merging into the hand's label.
        container: true,
        label: '${card.accessibleName}, not playable',
        excludeSemantics: true,
        onTap: () => explain(card),
        child: GestureDetector(
          behavior: HitTestBehavior.opaque,
          onTap: () => explain(card),
          child: tile,
        ),
      );
    }

    return Semantics(
      // Its own node, so each card is reached and chosen alone
      // instead of merging into the hand's label.
      container: true,
      checked: selected,
      label: named ? card.accessibleName : 'Face-down card',
      onTap: () => _toggle(card),
      excludeSemantics: true,
      child: Focus(
        onKeyEvent: (node, event) {
          if (event is KeyDownEvent &&
              event.logicalKey == LogicalKeyboardKey.enter) {
            _toggle(card);
            return KeyEventResult.handled;
          }
          return KeyEventResult.ignored;
        },
        child: GestureDetector(
          behavior: HitTestBehavior.opaque,
          onTap: () => _toggle(card),
          child: tile,
        ),
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final cards = PlayingCard.sortHand(
      widget.cards.map(tablePlayingCard).whereType<PlayingCard>(),
      widget.sortOrder,
    );
    if (cards.isEmpty) return const SizedBox.shrink();

    // Hold to peek keeps the screen private. A screen reader's long
    // press fires press and release back to back, so it can never hold
    // the faces up; with one on, the cards are announced by name
    // instead while the faces stay down. Speech reaches only the
    // player, so the screen stays as private as before.
    final screenReader = MediaQuery.accessibleNavigationOf(context);
    final canPeek = widget.holdToPeek && widget.revealAllowed && !screenReader;
    final showFaces =
        widget.revealAllowed &&
        (!widget.holdToPeek || _touchHeld || _spaceHeld);
    if (showFaces && !widget.holdToPeek && widget.eligibleCards.isNotEmpty) {
      return Padding(
        padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 8),
        child: DekkiHandFan(
          cards: cards,
          selectedCards: widget.selectedCards,
          sortOrder: widget.sortOrder,
          maxSelection: widget.maxSelection,
          unplayableCards: cards.toSet().difference(widget.eligibleCards),
          onUnplayableTap: widget.onUnplayableTap,
          onSelectionChanged: widget.onSelectionChanged,
        ),
      );
    }
    final named = showFaces || (screenReader && widget.revealAllowed);
    final content = Padding(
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
                      child: _privateCard(
                        cards[i],
                        showFace: showFaces,
                        named: named,
                      ),
                    ),
                ],
              ),
            ),
          );
        },
      ),
    );
    if (!canPeek) {
      return Semantics(container: true, label: 'Your hand', child: content);
    }

    // The label sits on the press-and-hold target itself, so its
    // long-press action is announced with what it does.
    final peek = Focus(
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
          child: content,
        ),
      ),
    );
    return Semantics(
      container: true,
      label: 'Your hand. Press and hold to peek',
      child: peek,
    );
  }
}

PlayingCard? tablePlayingCard(wire.Card card) {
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
