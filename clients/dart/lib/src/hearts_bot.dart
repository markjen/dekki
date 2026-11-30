// A trivial Hearts bot for the starter example (#96).
//
// It plays the obvious card and nothing more: lead low, follow suit low,
// shed points when void. It exists to show the shape of a play decision over
// the wire types, not to win. Card play itself is submitted through
// ApplyCommand; on current main the server answers `unimplemented` for the
// `act` command until the #73 game-flow slice lands, so the example only
// submits a play once the hand view actually deals cards.

import 'gen/dekki/card/v1/common.pb.dart';
import 'gen/dekki/card/v1/hearts.pb.dart';
import 'gen/dekki/card/v1/table.pb.dart';

/// Hearts rules for the example: first to 100 ends the game.
GameRules heartsRules({int targetScore = 100, String rulesVersion = '1'}) {
  return GameRules(
    game: Game.GAME_HEARTS,
    rulesVersion: rulesVersion,
    hearts: HeartsRules(targetScore: targetScore),
  );
}

/// Penalty points a card is worth in Hearts: hearts 1, queen of spades 13.
int heartsPoints(Card card) {
  if (card.suit == Suit.SUIT_HEARTS) {
    return 1;
  }
  if (card.suit == Suit.SUIT_SPADES && card.rank == Rank.RANK_QUEEN) {
    return 13;
  }
  return 0;
}

/// Pick a card from [hand].
///
/// - Leading ([ledSuit] omitted): the lowest card that scores no points;
///   when every card scores, the lowest card.
/// - Following: the lowest card of the led suit; when void in that suit,
///   the highest-point card (queen of spades first), else the highest card.
Card chooseHeartsCard(List<Card> hand, [Suit? ledSuit]) {
  if (hand.isEmpty) {
    throw ArgumentError('chooseHeartsCard: empty hand');
  }
  final sorted = List<Card>.of(hand)
    ..sort((a, b) => a.rank.value.compareTo(b.rank.value));
  if (ledSuit == null) {
    return sorted.firstWhere(
      (card) => heartsPoints(card) == 0,
      orElse: () => sorted.first,
    );
  }
  final follow = sorted.where((card) => card.suit == ledSuit).toList();
  if (follow.isNotEmpty) {
    return follow.first;
  }
  final points = sorted.where((card) => heartsPoints(card) > 0).toList();
  if (points.isNotEmpty) {
    points.sort((a, b) => heartsPoints(b).compareTo(heartsPoints(a)));
    return points.first;
  }
  return sorted.last;
}

/// Build a card value, for example `card(Rank.RANK_TWO, Suit.SUIT_CLUBS)`.
Card card(Rank rank, Suit suit) => Card(rank: rank, suit: suit);

const Map<int, String> _rankLabels = {
  2: '2',
  3: '3',
  4: '4',
  5: '5',
  6: '6',
  7: '7',
  8: '8',
  9: '9',
  10: '10',
  11: 'J',
  12: 'Q',
  13: 'K',
  14: 'A',
};

const Map<int, String> _suitLabels = {1: '♣', 2: '♦', 3: '♥', 4: '♠'};

/// Render a card as `Q♠`.
String formatCard(Card cardValue) {
  final rank = _rankLabels[cardValue.rank.value] ?? '?';
  final suit = _suitLabels[cardValue.suit.value] ?? '?';
  return '$rank$suit';
}
