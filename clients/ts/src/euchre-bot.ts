// A trivial Euchre bot for the staging E2E suite (#191).
//
// It plays the obvious move and nothing more: order up the upcard's
// suit with two or more trump in hand, name the longest suit in the
// second round (the dealer must name one when forced), discard and
// play the lowest-value card by the engine's own ordering (plain low
// cards first, trump kept, bowers kept most — cf. `discard_value` in
// crates/games/euchre/src/rules.rs), and always decline to go alone.
// The service view never offers go-alone as a legal action, so the
// bot passes at declare-alone. It exists to show the shape of a play
// decision over the wire types, not to win. Card play itself is
// submitted through ApplyCommand; the example only submits a play
// once the hand view actually deals cards.

import { create } from '@bufbuild/protobuf';
import {
  CardSchema,
  Game,
  Rank,
  Suit,
  type Card,
} from './gen/dekki/card/v1/common_pb';
import { GameRulesSchema, type GameRules } from './gen/dekki/card/v1/table_pb';
import { EuchreRulesSchema } from './gen/dekki/card/v1/euchre_pb';

export { Game, Rank, Suit, type Card, type GameRules };

/**
 * Euchre rules for the suite: first to 10, stick-the-dealer on.
 * Stick-the-dealer is the module default (`EuchreConfig::default`);
 * without it a second round that passes out throws the hand in and
 * the suite would have to redeal instead of playing one hand.
 */
export function euchreRules(targetScore = 10, rulesVersion = '1'): GameRules {
  return create(GameRulesSchema, {
    game: Game.EUCHRE,
    rulesVersion,
    settings: {
      case: 'euchre',
      value: create(EuchreRulesSchema, { targetScore, stickTheDealer: true }),
    },
  });
}

/** The suit of the same colour: clubs <-> spades, diamonds <-> hearts. */
export function sameColorSuit(suit: Suit): Suit {
  switch (suit) {
    case Suit.CLUBS:
      return Suit.SPADES;
    case Suit.SPADES:
      return Suit.CLUBS;
    case Suit.DIAMONDS:
      return Suit.HEARTS;
    case Suit.HEARTS:
      return Suit.DIAMONDS;
    default:
      return suit;
  }
}

/** Whether `cardValue` is the right bower: the jack of the trump suit. */
export function isRightBower(cardValue: Card, trump: Suit): boolean {
  return cardValue.rank === Rank.JACK && cardValue.suit === trump;
}

/** Whether `cardValue` is the left bower: the jack of the same-colour suit. */
export function isLeftBower(cardValue: Card, trump: Suit): boolean {
  return cardValue.rank === Rank.JACK && cardValue.suit === sameColorSuit(trump);
}

/** Whether `cardValue` is either bower under `trump`. */
export function isBower(cardValue: Card, trump: Suit): boolean {
  return isRightBower(cardValue, trump) || isLeftBower(cardValue, trump);
}

/** The suit `cardValue` counts as under `trump`: both bowers count as trump. */
export function effectiveSuit(cardValue: Card, trump: Suit): Suit {
  return isBower(cardValue, trump) ? trump : cardValue.suit;
}

/** Plain rank strength, nine low to ace high; below nine scores 0. */
function rankScore(rank: Rank): number {
  switch (rank) {
    case Rank.NINE:
      return 1;
    case Rank.TEN:
      return 2;
    case Rank.JACK:
      return 3;
    case Rank.QUEEN:
      return 4;
    case Rank.KING:
      return 5;
    case Rank.ACE:
      return 6;
    default:
      return 0;
  }
}

/**
 * How safe `cardValue` is to discard: lower is safer. Trump is kept
 * over plain cards, the bowers over every other trump card, and
 * within a class the lower rank goes first. Mirrors `discard_value`
 * in crates/games/euchre/src/rules.rs.
 */
export function euchreDiscardValue(cardValue: Card, trump: Suit): number {
  if (isRightBower(cardValue, trump)) {
    return 20;
  }
  if (isLeftBower(cardValue, trump)) {
    return 19;
  }
  if (cardValue.suit === trump) {
    switch (cardValue.rank) {
      case Rank.ACE:
        return 18;
      case Rank.KING:
        return 17;
      case Rank.QUEEN:
        return 16;
      case Rank.TEN:
        return 15;
      case Rank.NINE:
        return 14;
      default:
        return 13;
    }
  }
  return rankScore(cardValue.rank);
}

/** How many cards in `hand` count as `suit` (bowers included). */
export function countSuit(hand: Card[], suit: Suit): number {
  return hand.filter((cardValue) => effectiveSuit(cardValue, suit) === suit).length;
}

/**
 * Whether to order up the upcard's suit in the first trump round:
 * two or more trump in hand, counting the left bower as trump.
 */
export function shouldOrderUp(hand: Card[], upcardSuit: Suit): boolean {
  return countSuit(hand, upcardSuit) >= 2;
}

/**
 * Pick a trump suit to name in the second trump round, from the
 * eligible suits (every suit except the upcard's). The longest suit
 * wins; ties break on the highest card, then on eligible order. A
 * suit needs two or more cards to be named voluntarily; when the
 * dealer is forced to name trump (`forced`), the longest suit is
 * named whatever its length. Returns `undefined` when no suit is
 * worth naming and the player may pass.
 */
export function chooseTrumpSuit(
  hand: Card[],
  eligibleSuits: Suit[],
  forced: boolean,
): Suit | undefined {
  let best: Suit | undefined;
  let bestCount = -1;
  let bestRank = -1;
  for (const suit of eligibleSuits) {
    let count = 0;
    let maxRank = -1;
    for (const cardValue of hand) {
      if (effectiveSuit(cardValue, suit) === suit) {
        count += 1;
        maxRank = Math.max(maxRank, cardValue.rank);
      }
    }
    if (count > bestCount || (count === bestCount && maxRank > bestRank)) {
      best = suit;
      bestCount = count;
      bestRank = maxRank;
    }
  }
  if (best === undefined) {
    return undefined;
  }
  if (!forced && bestCount < 2) {
    return undefined;
  }
  return best;
}

/**
 * Pick a card from `eligible` (already legal: the discard choice, or
 * a trick play). Sheds the lowest-value card by
 * [`euchreDiscardValue`] when `trump` is known; without trump, sheds
 * the lowest-rank card and keeps jacks (either may be a bower) for
 * last. Ties break on rank, then suit, so the choice is deterministic.
 */
export function chooseEuchreCard(eligible: Card[], trump?: Suit): Card {
  if (eligible.length === 0) {
    throw new Error('chooseEuchreCard: no eligible cards');
  }
  const valueOf = (cardValue: Card): number =>
    trump === undefined
      ? cardValue.rank === Rank.JACK
        ? 100 + cardValue.rank
        : cardValue.rank
      : euchreDiscardValue(cardValue, trump);
  return [...eligible].sort(
    (a, b) =>
      valueOf(a) - valueOf(b) || a.rank - b.rank || a.suit - b.suit,
  )[0]!;
}

/** Pick the dealer's discard: same ordering as playing a card. */
export function chooseEuchreDiscard(eligible: Card[], trump?: Suit): Card {
  return chooseEuchreCard(eligible, trump);
}

/** Build a card value, for example `card(Rank.NINE, Suit.CLUBS)`. */
export function card(rank: Rank, suit: Suit): Card {
  return create(CardSchema, { rank, suit });
}
