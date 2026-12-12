import assert from 'node:assert/strict';
import test from 'node:test';

import {
  Rank,
  Suit,
  bigTwoBeats,
  bigTwoCategory,
  bigTwoRules,
  card,
  chooseBigTwoPlay,
  classifyBigTwo,
  enumerateBigTwoCombinations,
} from '../src/bigtwo-bot';

const threeDiamonds = card(Rank.THREE, Suit.DIAMONDS);
const threeClubs = card(Rank.THREE, Suit.CLUBS);
const threeHearts = card(Rank.THREE, Suit.HEARTS);
const threeSpades = card(Rank.THREE, Suit.SPADES);
const fourSpades = card(Rank.FOUR, Suit.SPADES);
const fiveHearts = card(Rank.FIVE, Suit.HEARTS);
const sixSpades = card(Rank.SIX, Suit.SPADES);
const sevenDiamonds = card(Rank.SEVEN, Suit.DIAMONDS);
const eightDiamonds = card(Rank.EIGHT, Suit.DIAMONDS);
const nineClubs = card(Rank.NINE, Suit.CLUBS);
const twoSpades = card(Rank.TWO, Suit.SPADES);
const aceSpades = card(Rank.ACE, Suit.SPADES);

test('rules select Big Two with no settings', () => {
  const rules = bigTwoRules();
  assert.equal(rules.game, 3);
  assert.equal(rules.settings.case, 'bigTwo');
});

test('five-card categories run in precedence order', () => {
  const cats = [
    // Straight: 3♦ 4♣ 5♥ 6♠ 7♦.
    [threeDiamonds, card(Rank.FOUR, Suit.CLUBS), fiveHearts, sixSpades, sevenDiamonds],
    // Flush: 4♠ 5♠ 7♠ 8♠ 9♠.
    [
      fourSpades,
      card(Rank.FIVE, Suit.SPADES),
      card(Rank.SEVEN, Suit.SPADES),
      card(Rank.EIGHT, Suit.SPADES),
      card(Rank.NINE, Suit.SPADES),
    ],
    // Full house: 3s full of 9s.
    [threeDiamonds, threeClubs, threeHearts, nineClubs, card(Rank.NINE, Suit.DIAMONDS)],
    // Four of a kind: 3s + 2♠ kicker.
    [threeDiamonds, threeClubs, threeHearts, threeSpades, twoSpades],
    // Straight flush: 3-4-5-6-7 of spades.
    [
      threeSpades,
      fourSpades,
      card(Rank.FIVE, Suit.SPADES),
      sixSpades,
      card(Rank.SEVEN, Suit.SPADES),
    ],
  ];
  for (const [index, hand] of cats.entries()) {
    const combination = classifyBigTwo(hand);
    assert.ok(combination);
    assert.equal(bigTwoCategory(combination.kind), index + 1);
  }
  for (let i = 0; i < cats.length; i++) {
    for (let j = 0; j < cats.length; j++) {
      assert.equal(
        bigTwoBeats(classifyBigTwo(cats[i]!)!, classifyBigTwo(cats[j]!)!),
        i > j,
        `${i} beats ${j}`,
      );
    }
  }
});

test('singles, pairs and triples compare by highest card', () => {
  assert.ok(bigTwoBeats(classifyBigTwo([twoSpades])!, classifyBigTwo([aceSpades])!));
  assert.ok(!bigTwoBeats(classifyBigTwo([threeDiamonds])!, classifyBigTwo([threeClubs])!));
  const lowPair = [card(Rank.EIGHT, Suit.DIAMONDS), card(Rank.EIGHT, Suit.CLUBS)];
  const highPair = [card(Rank.EIGHT, Suit.HEARTS), card(Rank.EIGHT, Suit.SPADES)];
  assert.ok(bigTwoBeats(classifyBigTwo(highPair)!, classifyBigTwo(lowPair)!));
  assert.ok(!bigTwoBeats(classifyBigTwo(lowPair)!, classifyBigTwo(highPair)!));
  const lowTriple = [card(Rank.FIVE, Suit.DIAMONDS), card(Rank.FIVE, Suit.CLUBS), fiveHearts];
  const highTriple = [
    card(Rank.FIVE, Suit.DIAMONDS),
    card(Rank.FIVE, Suit.CLUBS),
    card(Rank.FIVE, Suit.SPADES),
  ];
  assert.ok(bigTwoBeats(classifyBigTwo(highTriple)!, classifyBigTwo(lowTriple)!));
  assert.ok(!bigTwoBeats(classifyBigTwo(lowTriple)!, classifyBigTwo(highTriple)!));
  // Different counts never beat each other.
  assert.ok(!bigTwoBeats(classifyBigTwo(lowPair)!, classifyBigTwo([twoSpades])!));
});

test('straights with a two are illegal; 10-J-Q-K-A is the highest', () => {
  for (const hand of [
    [aceSpades, card(Rank.TWO, Suit.CLUBS), threeHearts, card(Rank.FOUR, Suit.SPADES), fiveHearts],
    [card(Rank.TWO, Suit.DIAMONDS), threeClubs, card(Rank.FOUR, Suit.HEARTS), fiveHearts, sixSpades],
    [
      card(Rank.JACK, Suit.DIAMONDS),
      card(Rank.QUEEN, Suit.CLUBS),
      card(Rank.KING, Suit.HEARTS),
      aceSpades,
      card(Rank.TWO, Suit.DIAMONDS),
    ],
  ]) {
    assert.equal(classifyBigTwo(hand), undefined);
  }
  const high = [
    card(Rank.TEN, Suit.DIAMONDS),
    card(Rank.JACK, Suit.CLUBS),
    card(Rank.QUEEN, Suit.HEARTS),
    card(Rank.KING, Suit.SPADES),
    card(Rank.ACE, Suit.DIAMONDS),
  ];
  assert.equal(classifyBigTwo(high)?.kind, 'straight');
});

test('straight tie-break is highest card, then suit', () => {
  const low = [
    threeSpades,
    card(Rank.FOUR, Suit.SPADES),
    card(Rank.FIVE, Suit.CLUBS),
    card(Rank.SIX, Suit.HEARTS),
    sevenDiamonds,
  ];
  const high = [
    threeDiamonds,
    card(Rank.FOUR, Suit.CLUBS),
    fiveHearts,
    sixSpades,
    card(Rank.SEVEN, Suit.SPADES),
  ];
  assert.ok(bigTwoBeats(classifyBigTwo(high)!, classifyBigTwo(low)!));
  assert.ok(!bigTwoBeats(classifyBigTwo(low)!, classifyBigTwo(high)!));
});

test('flush tie-break compares ranks high-to-low, then suit', () => {
  const low = [
    card(Rank.THREE, Suit.HEARTS),
    card(Rank.FOUR, Suit.HEARTS),
    card(Rank.SIX, Suit.HEARTS),
    card(Rank.NINE, Suit.HEARTS),
    card(Rank.KING, Suit.HEARTS),
  ];
  const high = [
    card(Rank.THREE, Suit.HEARTS),
    card(Rank.FOUR, Suit.HEARTS),
    card(Rank.SIX, Suit.HEARTS),
    card(Rank.NINE, Suit.HEARTS),
    card(Rank.ACE, Suit.HEARTS),
  ];
  assert.ok(bigTwoBeats(classifyBigTwo(high)!, classifyBigTwo(low)!));
  const withTwo = [
    card(Rank.TWO, Suit.CLUBS),
    threeClubs,
    card(Rank.FIVE, Suit.CLUBS),
    card(Rank.SEVEN, Suit.CLUBS),
    nineClubs,
  ];
  const withoutTwo = [
    card(Rank.ACE, Suit.CLUBS),
    threeClubs,
    card(Rank.FIVE, Suit.CLUBS),
    card(Rank.SEVEN, Suit.CLUBS),
    nineClubs,
  ];
  assert.ok(bigTwoBeats(classifyBigTwo(withTwo)!, classifyBigTwo(withoutTwo)!));
  const diamonds = [
    threeDiamonds,
    card(Rank.FIVE, Suit.DIAMONDS),
    sevenDiamonds,
    card(Rank.NINE, Suit.DIAMONDS),
    card(Rank.JACK, Suit.DIAMONDS),
  ];
  const spades = [
    threeSpades,
    card(Rank.FIVE, Suit.SPADES),
    card(Rank.SEVEN, Suit.SPADES),
    card(Rank.NINE, Suit.SPADES),
    card(Rank.JACK, Suit.SPADES),
  ];
  assert.ok(bigTwoBeats(classifyBigTwo(spades)!, classifyBigTwo(diamonds)!));
  assert.ok(!bigTwoBeats(classifyBigTwo(diamonds)!, classifyBigTwo(spades)!));
});

test('four-card plays, duplicates and two pair are illegal', () => {
  assert.equal(classifyBigTwo([]), undefined);
  assert.equal(classifyBigTwo([threeDiamonds, threeClubs, threeHearts, threeSpades]), undefined);
  assert.equal(classifyBigTwo([threeDiamonds, threeDiamonds]), undefined);
  assert.equal(
    classifyBigTwo([
      threeDiamonds,
      threeClubs,
      fiveHearts,
      card(Rank.FIVE, Suit.SPADES),
      nineClubs,
    ]),
    undefined,
  );
});

test('enumeration finds every legal combination in a hand', () => {
  const hand = [threeDiamonds, threeClubs, threeHearts, fourSpades, fiveHearts];
  const combos = enumerateBigTwoCombinations(hand);
  // 5 singles + 3 pairs + 1 triple + the 3-4-5 straight is not five
  // cards, so no five-card combination: 9 total.
  assert.equal(combos.length, 9);
  assert.ok(combos.every((combination) => classifyBigTwo(combination.cards) !== undefined));
  // Sorted lowest first: the lowest single is 3♦.
  assert.deepEqual(combos[0]!.cards, [threeDiamonds]);
});

test('fresh lead plays the lowest single, and the 3 of diamonds when held', () => {
  const hand = [threeDiamonds, card(Rank.FOUR, Suit.CLUBS), fiveHearts, sixSpades, sevenDiamonds];
  assert.deepEqual(chooseBigTwoPlay(hand, [])?.cards, [threeDiamonds]);
  const noThree = [card(Rank.FOUR, Suit.CLUBS), fiveHearts, sixSpades, sevenDiamonds, eightDiamonds];
  assert.deepEqual(chooseBigTwoPlay(noThree, [])?.cards, [card(Rank.FOUR, Suit.CLUBS)]);
});

test('following plays the lowest combination that beats the table', () => {
  const hand = [
    card(Rank.FOUR, Suit.CLUBS),
    fiveHearts,
    sixSpades,
    sevenDiamonds,
    eightDiamonds,
  ];
  // A 5♣ single on the table: the lowest beating single is 5♥.
  assert.deepEqual(chooseBigTwoPlay(hand, [card(Rank.FIVE, Suit.CLUBS)])?.cards, [fiveHearts]);
  // A 2♠ single on the table: nothing beats it, so the bot passes.
  assert.equal(chooseBigTwoPlay(hand, [twoSpades]), undefined);
  // A low pair on the table, with a higher pair in hand.
  const pairHand = [
    card(Rank.SIX, Suit.CLUBS),
    sixSpades,
    card(Rank.NINE, Suit.DIAMONDS),
    card(Rank.NINE, Suit.SPADES),
    aceSpades,
  ];
  assert.deepEqual(
    chooseBigTwoPlay(pairHand, [card(Rank.FIVE, Suit.DIAMONDS), card(Rank.FIVE, Suit.CLUBS)])
      ?.cards,
    [card(Rank.SIX, Suit.CLUBS), sixSpades],
  );
  // A straight on the table: the bot answers with a flush, not a higher
  // straight, because the lowest beating category wins.
  const fiveHand = [
    card(Rank.THREE, Suit.HEARTS),
    card(Rank.FOUR, Suit.HEARTS),
    card(Rank.FIVE, Suit.HEARTS),
    card(Rank.SIX, Suit.HEARTS),
    card(Rank.NINE, Suit.HEARTS),
    card(Rank.TEN, Suit.HEARTS),
    card(Rank.JACK, Suit.HEARTS),
  ];
  const tableStraight = [
    threeDiamonds,
    card(Rank.FOUR, Suit.CLUBS),
    fiveHearts,
    sixSpades,
    sevenDiamonds,
  ];
  const play = chooseBigTwoPlay(fiveHand, tableStraight);
  assert.ok(play);
  assert.equal(play.kind, 'flush');
});
