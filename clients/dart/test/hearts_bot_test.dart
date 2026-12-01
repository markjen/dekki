import 'package:dekki/dekki.dart';
import 'package:test/test.dart';

void main() {
  final twoClubs = card(Rank.RANK_TWO, Suit.SUIT_CLUBS);
  final queenSpades = card(Rank.RANK_QUEEN, Suit.SUIT_SPADES);
  final aceHearts = card(Rank.RANK_ACE, Suit.SUIT_HEARTS);
  final kingDiamonds = card(Rank.RANK_KING, Suit.SUIT_DIAMONDS);
  final fiveHearts = card(Rank.RANK_FIVE, Suit.SUIT_HEARTS);

  test('heartsPoints scores hearts and the queen of spades', () {
    expect(heartsPoints(twoClubs), 0);
    expect(heartsPoints(aceHearts), 1);
    expect(heartsPoints(queenSpades), 13);
  });

  test('formatCard renders rank and suit', () {
    expect(formatCard(queenSpades), 'Q♠');
    expect(formatCard(twoClubs), '2♣');
    expect(formatCard(card(Rank.RANK_TEN, Suit.SUIT_DIAMONDS)), '10♦');
  });

  test('leading plays the lowest point-free card', () {
    expect(
      formatCard(chooseHeartsCard([aceHearts, kingDiamonds, twoClubs])),
      '2♣',
    );
  });

  test('leading with only points plays the lowest card', () {
    expect(formatCard(chooseHeartsCard([aceHearts, fiveHearts])), '5♥');
  });

  test('following suit plays the lowest of the led suit', () {
    expect(
      formatCard(
        chooseHeartsCard([
          aceHearts,
          kingDiamonds,
          twoClubs,
        ], Suit.SUIT_DIAMONDS),
      ),
      'K♦',
    );
  });

  test('void in the led suit sheds the queen of spades first', () {
    expect(
      formatCard(
        chooseHeartsCard([
          queenSpades,
          aceHearts,
          twoClubs,
        ], Suit.SUIT_DIAMONDS),
      ),
      'Q♠',
    );
  });

  test('void with no points sheds the highest card', () {
    expect(
      formatCard(chooseHeartsCard([kingDiamonds, twoClubs], Suit.SUIT_HEARTS)),
      'K♦',
    );
  });

  test('empty hand throws', () {
    expect(() => chooseHeartsCard([]), throwsArgumentError);
  });
}
