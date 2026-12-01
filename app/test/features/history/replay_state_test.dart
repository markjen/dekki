import 'package:dekki/api/gen/dekki/card/v1/common.pb.dart';
import 'package:dekki/api/gen/dekki/card/v1/history.pb.dart';
import 'package:dekki/api/gen/dekki/card/v1/holdem.pb.dart';
import 'package:dekki/api/gen/dekki/card/v1/table.pb.dart';
import 'package:dekki/features/history/replay_state.dart';
import 'package:fixnum/fixnum.dart';
import 'package:flutter_test/flutter_test.dart';

void main() {
  test('fold applies board, own cards, counts and reveals in order', () {
    final holdem = GameRules(game: Game.GAME_TEXAS_HOLD_EM);
    final events = [
      EventView(
        cursor: Int64(1),
        handStarted: HandStarted(rules: holdem),
      ),
      EventView(
        cursor: Int64(2),
        cardsDealt: CardsDealt(
          memberId: 'rowan',
          count: 2,
          visibleCards: [
            Card(rank: Rank.RANK_ACE, suit: Suit.SUIT_SPADES),
            Card(rank: Rank.RANK_KING, suit: Suit.SUIT_SPADES),
          ],
        ),
      ),
      EventView(
        cursor: Int64(3),
        cardsDealt: CardsDealt(memberId: 'priya', count: 2),
      ),
      EventView(
        cursor: Int64(4),
        boardRevealed: CardList(
          cards: [Card(rank: Rank.RANK_ACE, suit: Suit.SUIT_CLUBS)],
        ),
      ),
      EventView(
        cursor: Int64(5),
        cardsRevealed: CardsRevealed(
          memberId: 'priya',
          cards: [Card(rank: Rank.RANK_QUEEN, suit: Suit.SUIT_HEARTS)],
        ),
      ),
    ];

    // Before any step: empty felt.
    var state = ReplayState.fold(events, 0);
    expect(state.boardCards, isEmpty);
    expect(state.ownCards, isEmpty);
    expect(state.dealtCounts, isEmpty);

    // After the deals: own faces kept, other member counted only.
    state = ReplayState.fold(events, 3);
    expect(state.ownCards.map((card) => card.shortLabel), ['A♠', 'K♠']);
    expect(state.dealtCounts, {'rowan': 2, 'priya': 2});
    expect(state.boardCards, isEmpty);

    // After the board and reveal: faces only where the API gave them.
    state = ReplayState.fold(events, 5);
    expect(state.boardCards.map((card) => card.shortLabel), ['A♣']);
    expect(state.revealedCards['priya']!.map((card) => card.shortLabel), [
      'Q♥',
    ]);
    expect(state.revealedCards.containsKey('rowan'), isFalse);
    expect(state.completed, isNull);
  });

  test('fold never adopts another member\'s dealt faces as own cards', () {
    final events = [
      EventView(
        cursor: Int64(1),
        cardsDealt: CardsDealt(
          memberId: 'rowan',
          count: 2,
          visibleCards: [
            Card(rank: Rank.RANK_ACE, suit: Suit.SUIT_SPADES),
            Card(rank: Rank.RANK_KING, suit: Suit.SUIT_SPADES),
          ],
        ),
      ),
      EventView(
        cursor: Int64(2),
        cardsDealt: CardsDealt(
          memberId: 'priya',
          count: 2,
          visibleCards: [
            Card(rank: Rank.RANK_QUEEN, suit: Suit.SUIT_HEARTS),
            Card(rank: Rank.RANK_JACK, suit: Suit.SUIT_HEARTS),
          ],
        ),
      ),
    ];

    // The viewer is the member of the first faces-carrying deal; faces
    // on any later member's deal stay out of ownCards.
    final state = ReplayState.fold(events, 2);
    expect(state.viewerMemberId, 'rowan');
    expect(state.ownCards.map((card) => card.shortLabel), ['A♠', 'K♠']);
    expect(state.dealtCounts, {'rowan': 2, 'priya': 2});
  });

  test('fold records completion from HandCompleted', () {
    final summary = HandSummary(
      handId: 'hand-12',
      handNumber: Int64(12),
      rules: GameRules(game: Game.GAME_TEXAS_HOLD_EM),
      outcome: HandOutcome.HAND_OUTCOME_PLAYED,
      awards: [MemberAmount(memberId: 'rowan', amount: Int64(510))],
    );
    final state = ReplayState.fold([
      EventView(
        cursor: Int64(1),
        handCompleted: HandCompleted(summary: summary),
      ),
    ], 1);
    expect(state.completed, same(summary));
  });

  test('fold ignores wager and progress events for the felt', () {
    final events = [
      EventView(
        cursor: Int64(1),
        wager: BettingEvent(
          memberId: 'priya',
          kind: BetKind.BET_KIND_BET,
          additionalChips: Int64(30),
          streetTotal: Int64(30),
        ),
      ),
      EventView(
        cursor: Int64(2),
        ruleProgress: RuleProgress(stage: 'flop'),
      ),
    ];
    final state = ReplayState.fold(events, 2);
    expect(state.boardCards, isEmpty);
    expect(state.ownCards, isEmpty);
    expect(state.dealtCounts, isEmpty);
  });
}
