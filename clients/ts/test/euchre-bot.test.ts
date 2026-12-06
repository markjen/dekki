import assert from 'node:assert/strict';
import test from 'node:test';

import {
  Rank,
  Suit,
  card,
  chooseEuchreCard,
  chooseEuchreDiscard,
  chooseTrumpSuit,
  effectiveSuit,
  euchreDiscardValue,
  shouldOrderUp,
} from '../src/euchre-bot';

const nineClubs = card(Rank.NINE, Suit.CLUBS);
const tenHearts = card(Rank.TEN, Suit.HEARTS);
const jackDiamonds = card(Rank.JACK, Suit.DIAMONDS);
const jackHearts = card(Rank.JACK, Suit.HEARTS);
const queenSpades = card(Rank.QUEEN, Suit.SPADES);
const aceHearts = card(Rank.ACE, Suit.HEARTS);
const aceSpades = card(Rank.ACE, Suit.SPADES);

test('bowers count as trump for the effective suit', () => {
  assert.equal(effectiveSuit(jackDiamonds, Suit.HEARTS), Suit.HEARTS);
  assert.equal(effectiveSuit(jackHearts, Suit.HEARTS), Suit.HEARTS);
  assert.equal(effectiveSuit(queenSpades, Suit.HEARTS), Suit.SPADES);
});

test('discard value keeps bowers and trump over plain cards', () => {
  assert.ok(euchreDiscardValue(jackHearts, Suit.HEARTS) > euchreDiscardValue(aceHearts, Suit.HEARTS));
  assert.ok(euchreDiscardValue(jackDiamonds, Suit.HEARTS) > euchreDiscardValue(aceHearts, Suit.HEARTS));
  assert.ok(euchreDiscardValue(aceHearts, Suit.HEARTS) > euchreDiscardValue(aceSpades, Suit.HEARTS));
  assert.ok(euchreDiscardValue(aceSpades, Suit.HEARTS) > euchreDiscardValue(nineClubs, Suit.HEARTS));
});

test('ordering up needs two trump, counting the left bower', () => {
  assert.equal(
    shouldOrderUp([jackDiamonds, nineClubs, tenHearts, queenSpades, aceSpades], Suit.HEARTS),
    true,
  );
  assert.equal(
    shouldOrderUp([tenHearts, nineClubs, queenSpades, aceSpades, nineClubs], Suit.HEARTS),
    false,
  );
});

test('naming trump picks the longest suit, and passes when short', () => {
  const hand = [tenHearts, aceHearts, nineClubs, queenSpades, aceSpades];
  assert.equal(
    chooseTrumpSuit(hand, [Suit.CLUBS, Suit.DIAMONDS, Suit.SPADES], false),
    Suit.SPADES,
  );
  // One card in each eligible suit: nothing worth naming, so pass —
  // unless the dealer is forced, when the highest single card wins.
  const short = [
    nineClubs,
    card(Rank.TEN, Suit.DIAMONDS),
    aceHearts,
    card(Rank.NINE, Suit.SPADES),
    card(Rank.TEN, Suit.SPADES),
  ];
  assert.equal(
    chooseTrumpSuit(short, [Suit.CLUBS, Suit.DIAMONDS, Suit.HEARTS], false),
    undefined,
  );
  assert.equal(
    chooseTrumpSuit(short, [Suit.CLUBS, Suit.DIAMONDS, Suit.HEARTS], true),
    Suit.HEARTS,
  );
});

test('playing sheds the lowest plain card and keeps the bowers', () => {
  assert.equal(
    chooseEuchreCard([aceHearts, jackHearts, nineClubs], Suit.HEARTS),
    nineClubs,
  );
  assert.equal(
    chooseEuchreCard([aceSpades, queenSpades, jackDiamonds], Suit.HEARTS),
    queenSpades,
  );
});

test('discarding without a known trump sheds the lowest non-jack', () => {
  assert.equal(
    chooseEuchreDiscard([aceSpades, jackDiamonds, nineClubs]),
    nineClubs,
  );
  assert.equal(
    chooseEuchreDiscard([jackDiamonds, jackHearts]),
    jackDiamonds,
  );
});

test('empty eligible cards throws', () => {
  assert.throws(() => chooseEuchreCard([]), /no eligible cards/);
});
