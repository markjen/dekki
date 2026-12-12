// A trivial Big Two bot for the staging E2E suite (#191).
//
// It plays the obvious move and nothing more: on a fresh lead the lowest
// legal combination (a single 3 of diamonds when held, which also
// satisfies hand 1's opening-card rule), and when following the lowest
// legal combination that strictly beats the current play, else pass. It
// exists to show the shape of a play decision over the wire types, not
// to win. Card play itself is submitted through ApplyCommand; the
// example only submits a play once the hand view actually deals cards.
//
// The classifier and comparator mirror `crates/games/bigtwo/src/combo.rs`
// and `order.rs` exactly (the TLA+ model in `spec/BigTwo.tla` is the
// reference): rank order 3 low to 2 high, suit order diamonds < clubs <
// hearts < spades, five-card precedence straight < flush < full house <
// four of a kind < straight flush, and straights never contain a 2.

import { create } from '@bufbuild/protobuf';
import {
  CardSchema,
  Game,
  Rank,
  Suit,
  type Card,
} from './gen/dekki/card/v1/common_pb';
import { GameRulesSchema, type GameRules } from './gen/dekki/card/v1/table_pb';
import { BigTwoRulesSchema } from './gen/dekki/card/v1/big_two_pb';

export { Game, Rank, Suit, type Card, type GameRules };

/** Big Two rules for the suite: no configurable options, pinned ruleset. */
export function bigTwoRules(rulesVersion = '1'): GameRules {
  return create(GameRulesSchema, {
    game: Game.BIG_TWO,
    rulesVersion,
    settings: {
      case: 'bigTwo',
      value: create(BigTwoRulesSchema, {}),
    },
  });
}

/** Big Two rank value: 3 is 0, …, ace is 11, 2 is 12. */
export function bigTwoRankValue(rank: Rank): number {
  if (rank === Rank.TWO) {
    return 12;
  }
  return rank - Rank.THREE;
}

/** Big Two suit value: diamonds 0, clubs 1, hearts 2, spades 3. */
export function bigTwoSuitValue(suit: Suit): number {
  switch (suit) {
    case Suit.DIAMONDS:
      return 0;
    case Suit.CLUBS:
      return 1;
    case Suit.HEARTS:
      return 2;
    case Suit.SPADES:
      return 3;
    default:
      return 0;
  }
}

/** Single-card comparison key: rank first, then suit. 3♦ is 0, 2♠ is 51. */
export function bigTwoCardKey(cardValue: Card): number {
  return bigTwoRankValue(cardValue.rank) * 4 + bigTwoSuitValue(cardValue.suit);
}

/** Sort cards ascending by Big Two order (rank, then suit). */
export function sortBigTwoCards(cards: Card[]): Card[] {
  return [...cards].sort((a, b) => bigTwoCardKey(a) - bigTwoCardKey(b));
}

/** Build a card value, for example `card(Rank.TWO, Suit.CLUBS)`. */
export function card(rank: Rank, suit: Suit): Card {
  return create(CardSchema, { rank, suit });
}

/** The 3 of diamonds: the lowest card, and hand 1's opening card. */
export function openingCard(): Card {
  return card(Rank.THREE, Suit.DIAMONDS);
}

function isOpeningCard(cardValue: Card): boolean {
  return cardValue.rank === Rank.THREE && cardValue.suit === Suit.DIAMONDS;
}

export type BigTwoCombinationKind =
  | 'single'
  | 'pair'
  | 'triple'
  | 'straight'
  | 'flush'
  | 'full-house'
  | 'four-of-a-kind'
  | 'straight-flush';

export interface BigTwoCombination {
  kind: BigTwoCombinationKind;
  /** The cards, sorted ascending by Big Two order. */
  cards: Card[];
}

/** Five-card category, low to high: straight 1 … straight flush 5. */
export function bigTwoCategory(kind: BigTwoCombinationKind): number {
  switch (kind) {
    case 'straight':
      return 1;
    case 'flush':
      return 2;
    case 'full-house':
      return 3;
    case 'four-of-a-kind':
      return 4;
    case 'straight-flush':
      return 5;
    default:
      return 0;
  }
}

function sameCard(a: Card, b: Card): boolean {
  return a.rank === b.rank && a.suit === b.suit;
}

function rankWithCount(sorted: Card[], count: number): Rank | undefined {
  let start = 0;
  while (start < sorted.length) {
    let end = start + 1;
    while (end < sorted.length && sorted[end]!.rank === sorted[start]!.rank) {
      end += 1;
    }
    if (end - start === count) {
      return sorted[start]!.rank;
    }
    start = end;
  }
  return undefined;
}

/** Whether five rank values form a legal straight: consecutive, no 2. */
function isStraightRanks(ranks: number[]): boolean {
  if (ranks.length !== 5) {
    return false;
  }
  return (
    ranks[4]! - ranks[0]! === 4 &&
    ranks.every((rank, index) => index === 0 || rank > ranks[index - 1]!) &&
    ranks[4]! <= 11
  );
}

function classifySortedFive(sorted: Card[]): BigTwoCombinationKind | undefined {
  const ranks = sorted.map((cardValue) => bigTwoRankValue(cardValue.rank));
  const flush = sorted.every((cardValue) => cardValue.suit === sorted[0]!.suit);
  const straight = isStraightRanks(ranks);
  if (straight && flush) {
    return 'straight-flush';
  }
  if (rankWithCount(sorted, 4) !== undefined) {
    return 'four-of-a-kind';
  }
  if (
    rankWithCount(sorted, 3) !== undefined &&
    rankWithCount(sorted, 2) !== undefined
  ) {
    return 'full-house';
  }
  if (flush) {
    return 'flush';
  }
  if (straight) {
    return 'straight';
  }
  return undefined;
}

/**
 * Classify `cards` as a legal Big Two combination, or `undefined` when
 * they are not one. Duplicate cards and 4-card plays are never legal.
 */
export function classifyBigTwo(cards: Card[]): BigTwoCombination | undefined {
  const sorted = sortBigTwoCards(cards);
  if (sorted.some((cardValue, index) => index > 0 && sameCard(cardValue, sorted[index - 1]!))) {
    return undefined;
  }
  let kind: BigTwoCombinationKind | undefined;
  switch (sorted.length) {
    case 1:
      kind = 'single';
      break;
    case 2:
      kind = sorted[0]!.rank === sorted[1]!.rank ? 'pair' : undefined;
      break;
    case 3:
      kind =
        sorted.every((cardValue) => cardValue.rank === sorted[0]!.rank)
          ? 'triple'
          : undefined;
      break;
    case 5:
      kind = classifySortedFive(sorted);
      break;
    default:
      kind = undefined;
      break;
  }
  return kind === undefined ? undefined : { kind, cards: sorted };
}

/**
 * The tie-break key within the category, mirroring `Combination::key` in
 * the engine: single, pair, triple, straight and straight flush compare
 * by the highest card's key; flush by the rank bitmask times 4 plus the
 * suit; full house by the triple's rank value; four of a kind by the
 * four's rank value.
 */
export function bigTwoCombinationKey(combination: BigTwoCombination): number {
  switch (combination.kind) {
    case 'single':
    case 'pair':
    case 'triple':
    case 'straight':
    case 'straight-flush':
      return Math.max(...combination.cards.map((cardValue) => bigTwoCardKey(cardValue)));
    case 'flush': {
      const bitmask = combination.cards.reduce(
        (mask, cardValue) => mask | (1 << bigTwoRankValue(cardValue.rank)),
        0,
      );
      return bitmask * 4 + bigTwoSuitValue(combination.cards[0]!.suit);
    }
    case 'full-house':
      return bigTwoRankValue(rankWithCount(combination.cards, 3) ?? Rank.THREE);
    case 'four-of-a-kind':
      return bigTwoRankValue(rankWithCount(combination.cards, 4) ?? Rank.THREE);
  }
}

/**
 * Whether combination `next` strictly beats `current`: same card count,
 * and a higher category, or the same category with a higher key.
 */
export function bigTwoBeats(next: BigTwoCombination, current: BigTwoCombination): boolean {
  if (next.cards.length !== current.cards.length) {
    return false;
  }
  if (next.cards.length === 5) {
    const nextCategory = bigTwoCategory(next.kind);
    const currentCategory = bigTwoCategory(current.kind);
    return (
      nextCategory > currentCategory ||
      (nextCategory === currentCategory &&
        bigTwoCombinationKey(next) > bigTwoCombinationKey(current))
    );
  }
  return bigTwoCombinationKey(next) > bigTwoCombinationKey(current);
}

/**
 * All legal combinations in `hand`, mirroring `BigTwo::combinations` in
 * the engine: singles, pairs and triples from same-rank runs, plus every
 * 5-card subset that classifies. Sorted by (card count, highest card
 * key), as the engine sorts them.
 */
export function enumerateBigTwoCombinations(hand: Card[]): BigTwoCombination[] {
  const sorted = sortBigTwoCards(hand);
  const out: BigTwoCombination[] = [];
  let index = 0;
  while (index < sorted.length) {
    let end = index + 1;
    while (end < sorted.length && sorted[end]!.rank === sorted[index]!.rank) {
      end += 1;
    }
    const run = sorted.slice(index, end);
    for (const cardValue of run) {
      out.push({ kind: 'single', cards: [cardValue] });
    }
    for (let first = 0; first < run.length; first++) {
      for (let second = first + 1; second < run.length; second++) {
        out.push({ kind: 'pair', cards: [run[first]!, run[second]!] });
      }
    }
    for (let first = 0; first < run.length; first++) {
      for (let second = first + 1; second < run.length; second++) {
        for (let third = second + 1; third < run.length; third++) {
          out.push({
            kind: 'triple',
            cards: [run[first]!, run[second]!, run[third]!],
          });
        }
      }
    }
    index = end;
  }
  if (sorted.length >= 5) {
    const idx = [0, 1, 2, 3, 4];
    for (;;) {
      const hand5 = idx.map((i) => sorted[i]!);
      const kind = classifySortedFive(sortBigTwoCards(hand5));
      if (kind !== undefined) {
        out.push({ kind, cards: sortBigTwoCards(hand5) });
      }
      let position = 5;
      let advanced = false;
      while (position > 0) {
        position -= 1;
        if (idx[position]! < sorted.length - 5 + position) {
          idx[position]! += 1;
          for (let next = position + 1; next < 5; next++) {
            idx[next]! = idx[next - 1]! + 1;
          }
          advanced = true;
          break;
        }
      }
      if (!advanced) {
        break;
      }
    }
  }
  out.sort((a, b) => {
    const count = a.cards.length - b.cards.length;
    if (count !== 0) {
      return count;
    }
    const aMax = Math.max(...a.cards.map((cardValue) => bigTwoCardKey(cardValue)));
    const bMax = Math.max(...b.cards.map((cardValue) => bigTwoCardKey(cardValue)));
    return aMax - bMax;
  });
  return out;
}

/**
 * Pick the bot's play from `hand` against `currentPlay` (the combination
 * on the table, empty on a fresh lead). Returns the combination to play,
 * or `undefined` when the bot must pass (no legal combination beats the
 * current play).
 *
 * - Fresh lead: the lowest legal combination; when the hand still holds
 *   the 3 of diamonds, only combinations containing it — that is hand
 *   1's opening play, and the 3♦ holder always leads it, so a later
 *   fresh lead never still holds the card.
 * - Following: the lowest legal combination that strictly beats the
 *   current play — lowest category, then lowest tie-break key, mirroring
 *   the engine's turn-timer fallback order.
 */
export function chooseBigTwoPlay(
  hand: Card[],
  currentPlay: Card[],
): BigTwoCombination | undefined {
  let candidates = enumerateBigTwoCombinations(hand);
  if (currentPlay.length === 0) {
    if (hand.some(isOpeningCard)) {
      candidates = candidates.filter((combination) =>
        combination.cards.some(isOpeningCard),
      );
    }
    return candidates[0];
  }
  const current = classifyBigTwo(currentPlay);
  if (current === undefined) {
    return undefined;
  }
  const beating = candidates.filter((combination) => bigTwoBeats(combination, current));
  beating.sort((a, b) => {
    const category = bigTwoCategory(a.kind) - bigTwoCategory(b.kind);
    if (category !== 0) {
      return category;
    }
    return bigTwoCombinationKey(a) - bigTwoCombinationKey(b);
  });
  return beating[0];
}
