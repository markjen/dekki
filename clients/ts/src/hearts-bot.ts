// A trivial Hearts bot for the starter example (#96).
//
// It plays the obvious card and nothing more: lead low, follow suit low,
// shed points when void. It exists to show the shape of a play decision over
// the wire types, not to win. Card play itself is submitted through
// ApplyCommand; on current main the server answers `unimplemented` for the
// `act` command until the #73 game-flow slice lands, so the example only
// submits a play once the hand view actually deals cards.

import { create } from '@bufbuild/protobuf';
import {
  CardSchema,
  Game,
  Rank,
  Suit,
  type Card,
} from './gen/dekki/card/v1/common_pb';
import { GameRulesSchema, type GameRules } from './gen/dekki/card/v1/table_pb';
import { HeartsRulesSchema } from './gen/dekki/card/v1/hearts_pb';

export { Game, Rank, Suit, type Card, type GameRules };

/** Hearts rules for the example: first to 100 ends the game. */
export function heartsRules(targetScore = 100, rulesVersion = '1'): GameRules {
  return create(GameRulesSchema, {
    game: Game.HEARTS,
    rulesVersion,
    settings: {
      case: 'hearts',
      value: create(HeartsRulesSchema, { targetScore }),
    },
  });
}

/** Penalty points a card is worth in Hearts: hearts 1, queen of spades 13. */
export function heartsPoints(card: Card): number {
  if (card.suit === Suit.HEARTS) {
    return 1;
  }
  if (card.suit === Suit.SPADES && card.rank === Rank.QUEEN) {
    return 13;
  }
  return 0;
}

function compareRank(a: Card, b: Card): number {
  return a.rank - b.rank;
}

/**
 * Pick a card from `hand`.
 *
 * - Leading (`ledSuit` omitted): the lowest card that scores no points;
 *   when every card scores, the lowest card.
 * - Following: the lowest card of the led suit; when void in that suit,
 *   the highest-point card (queen of spades first), else the highest card.
 */
export function chooseHeartsCard(hand: Card[], ledSuit?: Suit): Card {
  if (hand.length === 0) {
    throw new Error('chooseHeartsCard: empty hand');
  }
  const sorted = [...hand].sort(compareRank);
  if (ledSuit === undefined) {
    return sorted.find((card) => heartsPoints(card) === 0) ?? sorted[0]!;
  }
  const follow = sorted.filter((card) => card.suit === ledSuit);
  if (follow.length > 0) {
    return follow[0]!;
  }
  const points = sorted.filter((card) => heartsPoints(card) > 0);
  if (points.length > 0) {
    return points.sort((a, b) => heartsPoints(b) - heartsPoints(a))[0]!;
  }
  return sorted[sorted.length - 1]!;
}

/** Build a card value, for example `card(Rank.TWO, Suit.CLUBS)`. */
export function card(rank: Rank, suit: Suit): Card {
  return create(CardSchema, { rank, suit });
}

const RANK_LABEL: Record<number, string> = {
  [Rank.TWO]: '2',
  [Rank.THREE]: '3',
  [Rank.FOUR]: '4',
  [Rank.FIVE]: '5',
  [Rank.SIX]: '6',
  [Rank.SEVEN]: '7',
  [Rank.EIGHT]: '8',
  [Rank.NINE]: '9',
  [Rank.TEN]: '10',
  [Rank.JACK]: 'J',
  [Rank.QUEEN]: 'Q',
  [Rank.KING]: 'K',
  [Rank.ACE]: 'A',
};

const SUIT_LABEL: Record<number, string> = {
  [Suit.CLUBS]: '♣',
  [Suit.DIAMONDS]: '♦',
  [Suit.HEARTS]: '♥',
  [Suit.SPADES]: '♠',
};

/** Render a card as `Q♠`. */
export function formatCard(cardValue: Card): string {
  return `${RANK_LABEL[cardValue.rank] ?? '?'}${SUIT_LABEL[cardValue.suit] ?? '?'}`;
}
