import assert from 'node:assert/strict';
import test from 'node:test';

import { Rank, Suit, card, chooseHeartsCard, formatCard, heartsPoints } from '../src/hearts-bot';

const twoClubs = card(Rank.TWO, Suit.CLUBS);
const queenSpades = card(Rank.QUEEN, Suit.SPADES);
const aceHearts = card(Rank.ACE, Suit.HEARTS);
const kingDiamonds = card(Rank.KING, Suit.DIAMONDS);
const fiveHearts = card(Rank.FIVE, Suit.HEARTS);

test('heartsPoints scores hearts and the queen of spades', () => {
  assert.equal(heartsPoints(twoClubs), 0);
  assert.equal(heartsPoints(aceHearts), 1);
  assert.equal(heartsPoints(queenSpades), 13);
});

test('formatCard renders rank and suit', () => {
  assert.equal(formatCard(queenSpades), 'Q♠');
  assert.equal(formatCard(twoClubs), '2♣');
  assert.equal(formatCard(card(Rank.TEN, Suit.DIAMONDS)), '10♦');
});

test('leading plays the lowest point-free card', () => {
  assert.equal(formatCard(chooseHeartsCard([aceHearts, kingDiamonds, twoClubs])), '2♣');
});

test('leading with only points plays the lowest card', () => {
  assert.equal(formatCard(chooseHeartsCard([aceHearts, fiveHearts])), '5♥');
});

test('following suit plays the lowest of the led suit', () => {
  assert.equal(
    formatCard(chooseHeartsCard([aceHearts, kingDiamonds, twoClubs], Suit.DIAMONDS)),
    'K♦',
  );
});

test('void in the led suit sheds the queen of spades first', () => {
  assert.equal(
    formatCard(chooseHeartsCard([queenSpades, aceHearts, twoClubs], Suit.DIAMONDS)),
    'Q♠',
  );
});

test('void with no points sheds the highest card', () => {
  assert.equal(
    formatCard(chooseHeartsCard([kingDiamonds, twoClubs], Suit.HEARTS)),
    'K♦',
  );
});

test('empty hand throws', () => {
  assert.throws(() => chooseHeartsCard([]), /empty hand/);
});
