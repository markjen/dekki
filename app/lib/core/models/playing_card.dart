import 'package:flutter/foundation.dart';

/// Standard 52-card suits in canonical order (`♣ ♦ ♥ ♠`).
enum CardSuit {
  clubs(symbol: '♣', spokenName: 'clubs', isRed: false),
  diamonds(symbol: '♦', spokenName: 'diamonds', isRed: true),
  hearts(symbol: '♥', spokenName: 'hearts', isRed: true),
  spades(symbol: '♠', spokenName: 'spades', isRed: false);

  const CardSuit({
    required this.symbol,
    required this.spokenName,
    required this.isRed,
  });

  final String symbol;
  final String spokenName;
  final bool isRed;

  /// Big Two suit precedence within a rank: `♦ < ♣ < ♥ < ♠`.
  int get bigTwoOrder {
    switch (this) {
      case CardSuit.diamonds:
        return 0;
      case CardSuit.clubs:
        return 1;
      case CardSuit.hearts:
        return 2;
      case CardSuit.spades:
        return 3;
    }
  }
}

/// Standard 52-card ranks from 2 through Ace.
enum CardRank {
  two(label: '2', spokenName: '2'),
  three(label: '3', spokenName: '3'),
  four(label: '4', spokenName: '4'),
  five(label: '5', spokenName: '5'),
  six(label: '6', spokenName: '6'),
  seven(label: '7', spokenName: '7'),
  eight(label: '8', spokenName: '8'),
  nine(label: '9', spokenName: '9'),
  ten(label: '10', spokenName: '10'),
  jack(label: 'J', spokenName: 'Jack'),
  queen(label: 'Q', spokenName: 'Queen'),
  king(label: 'K', spokenName: 'King'),
  ace(label: 'A', spokenName: 'Ace');

  const CardRank({required this.label, required this.spokenName});

  final String label;
  final String spokenName;

  /// Big Two rank precedence: `3` lowest (`0`) through `2` highest (`12`).
  int get bigTwoOrder => this == CardRank.two ? 12 : index - 1;
}

/// Canonical hand sorting orders from `docs/ui-design.md`.
enum HandSortOrder {
  /// Suits `♣ ♦ ♥ ♠`, rank high to low within each suit (Hearts and Euchre).
  suitHighToLow,

  /// Rank `3` low to `2` high, suit `♦ ♣ ♥ ♠` within a rank (Big Two).
  bigTwoRank,
}

/// Immutable playing card value with accessible naming and canonical sort comparators.
@immutable
class PlayingCard {
  const PlayingCard(this.rank, this.suit);

  final CardRank rank;
  final CardSuit suit;

  /// Accessible card name matching `docs/ui-mockups/index.html` (e.g. `"Ace of clubs"`).
  String get accessibleName => '${rank.spokenName} of ${suit.spokenName}';

  /// Short visual text (e.g. `"A♣"`).
  String get shortLabel => '${rank.label}${suit.symbol}';

  /// Returns a new sorted list of [cards] in the requested [order].
  static List<PlayingCard> sortHand(
    Iterable<PlayingCard> cards,
    HandSortOrder order,
  ) {
    final sorted = List<PlayingCard>.of(cards);
    sorted.sort((a, b) => compare(a, b, order));
    return sorted;
  }

  /// Compares two cards according to [order].
  static int compare(PlayingCard a, PlayingCard b, HandSortOrder order) {
    switch (order) {
      case HandSortOrder.suitHighToLow:
        final suitDiff = a.suit.index.compareTo(b.suit.index);
        if (suitDiff != 0) {
          return suitDiff;
        }
        return b.rank.index.compareTo(a.rank.index);
      case HandSortOrder.bigTwoRank:
        final rankDiff = a.rank.bigTwoOrder.compareTo(b.rank.bigTwoOrder);
        if (rankDiff != 0) {
          return rankDiff;
        }
        return a.suit.bigTwoOrder.compareTo(b.suit.bigTwoOrder);
    }
  }

  @override
  bool operator ==(Object other) {
    return identical(this, other) ||
        (other is PlayingCard && other.rank == rank && other.suit == suit);
  }

  @override
  int get hashCode => Object.hash(rank, suit);

  @override
  String toString() => shortLabel;
}
