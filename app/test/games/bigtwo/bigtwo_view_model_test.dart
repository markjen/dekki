import 'package:dekki/api/gen/dekki/card/v1/big_two.pb.dart';
import 'package:dekki/api/gen/dekki/card/v1/common.pb.dart' as wire;
import 'package:dekki/api/gen/dekki/card/v1/table.pb.dart';
import 'package:dekki/core/core.dart';
import 'package:dekki/games/bigtwo/bigtwo_view_model.dart';
import 'package:flutter_test/flutter_test.dart';

PlayingCard card(CardRank rank, CardSuit suit) => PlayingCard(rank, suit);

BigTwoPatternGroup patternGroup(
  BigTwoCombination kind,
  List<List<PlayingCard>> options,
) => BigTwoPatternGroup(
  kind: kind,
  options: [
    for (final option in options)
      wire.CardList(cards: option.map(bigtwoPlayingCardToWire)),
  ],
);

void main() {
  group('bigtwoClassifySelection', () {
    test('classifies singles, pairs and triples', () {
      expect(
        bigtwoClassifySelection([card(CardRank.ace, CardSuit.spades)]),
        BigTwoCombination.BIG_TWO_COMBINATION_SINGLE,
      );
      expect(
        bigtwoClassifySelection([
          card(CardRank.three, CardSuit.diamonds),
          card(CardRank.three, CardSuit.clubs),
        ]),
        BigTwoCombination.BIG_TWO_COMBINATION_PAIR,
      );
      expect(
        bigtwoClassifySelection([
          card(CardRank.nine, CardSuit.diamonds),
          card(CardRank.nine, CardSuit.clubs),
          card(CardRank.nine, CardSuit.hearts),
        ]),
        BigTwoCombination.BIG_TWO_COMBINATION_TRIPLE,
      );
    });

    test('classifies the five-card categories', () {
      // Straight 3-4-5-6-7.
      expect(
        bigtwoClassifySelection([
          card(CardRank.three, CardSuit.diamonds),
          card(CardRank.four, CardSuit.clubs),
          card(CardRank.five, CardSuit.hearts),
          card(CardRank.six, CardSuit.spades),
          card(CardRank.seven, CardSuit.diamonds),
        ]),
        BigTwoCombination.BIG_TWO_COMBINATION_STRAIGHT,
      );
      // Flush 4♠ 5♠ 7♠ 8♠ 9♠.
      expect(
        bigtwoClassifySelection([
          card(CardRank.four, CardSuit.spades),
          card(CardRank.five, CardSuit.spades),
          card(CardRank.seven, CardSuit.spades),
          card(CardRank.eight, CardSuit.spades),
          card(CardRank.nine, CardSuit.spades),
        ]),
        BigTwoCombination.BIG_TWO_COMBINATION_FLUSH,
      );
      // Full house: 3s full of 9s.
      expect(
        bigtwoClassifySelection([
          card(CardRank.three, CardSuit.diamonds),
          card(CardRank.three, CardSuit.clubs),
          card(CardRank.three, CardSuit.hearts),
          card(CardRank.nine, CardSuit.diamonds),
          card(CardRank.nine, CardSuit.clubs),
        ]),
        BigTwoCombination.BIG_TWO_COMBINATION_FULL_HOUSE,
      );
      // Four of a kind: 3s + 2♠ kicker.
      expect(
        bigtwoClassifySelection([
          card(CardRank.three, CardSuit.diamonds),
          card(CardRank.three, CardSuit.clubs),
          card(CardRank.three, CardSuit.hearts),
          card(CardRank.three, CardSuit.spades),
          card(CardRank.two, CardSuit.spades),
        ]),
        BigTwoCombination.BIG_TWO_COMBINATION_FOUR_OF_A_KIND,
      );
      // Straight flush 3-4-5-6-7 of spades.
      expect(
        bigtwoClassifySelection([
          card(CardRank.three, CardSuit.spades),
          card(CardRank.four, CardSuit.spades),
          card(CardRank.five, CardSuit.spades),
          card(CardRank.six, CardSuit.spades),
          card(CardRank.seven, CardSuit.spades),
        ]),
        BigTwoCombination.BIG_TWO_COMBINATION_STRAIGHT_FLUSH,
      );
    });

    test('rejects illegal selections', () {
      // Four-card plays are never legal.
      expect(
        bigtwoClassifySelection([
          card(CardRank.three, CardSuit.diamonds),
          card(CardRank.three, CardSuit.clubs),
          card(CardRank.three, CardSuit.hearts),
          card(CardRank.three, CardSuit.spades),
        ]),
        isNull,
      );
      // Two pair is not a legal five-card combination.
      expect(
        bigtwoClassifySelection([
          card(CardRank.three, CardSuit.diamonds),
          card(CardRank.three, CardSuit.clubs),
          card(CardRank.five, CardSuit.hearts),
          card(CardRank.five, CardSuit.spades),
          card(CardRank.nine, CardSuit.diamonds),
        ]),
        isNull,
      );
      // Straights with a 2 are illegal: J-Q-K-A-2.
      expect(
        bigtwoClassifySelection([
          card(CardRank.jack, CardSuit.diamonds),
          card(CardRank.queen, CardSuit.clubs),
          card(CardRank.king, CardSuit.hearts),
          card(CardRank.ace, CardSuit.spades),
          card(CardRank.two, CardSuit.diamonds),
        ]),
        isNull,
      );
      // Mismatched pair, duplicate cards, empty and six cards.
      expect(
        bigtwoClassifySelection([
          card(CardRank.three, CardSuit.diamonds),
          card(CardRank.four, CardSuit.clubs),
        ]),
        isNull,
      );
      expect(
        bigtwoClassifySelection([
          card(CardRank.three, CardSuit.diamonds),
          card(CardRank.three, CardSuit.diamonds),
        ]),
        isNull,
      );
      expect(bigtwoClassifySelection([]), isNull);
      expect(
        bigtwoClassifySelection([
          card(CardRank.three, CardSuit.diamonds),
          card(CardRank.four, CardSuit.clubs),
          card(CardRank.five, CardSuit.hearts),
          card(CardRank.six, CardSuit.spades),
          card(CardRank.seven, CardSuit.diamonds),
          card(CardRank.eight, CardSuit.clubs),
        ]),
        isNull,
      );
    });
  });

  group('bigtwoBeats', () {
    test('five-card categories beat in precedence order', () {
      final straight = [
        card(CardRank.three, CardSuit.diamonds),
        card(CardRank.four, CardSuit.clubs),
        card(CardRank.five, CardSuit.hearts),
        card(CardRank.six, CardSuit.spades),
        card(CardRank.seven, CardSuit.diamonds),
      ];
      final flush = [
        card(CardRank.four, CardSuit.spades),
        card(CardRank.five, CardSuit.spades),
        card(CardRank.seven, CardSuit.spades),
        card(CardRank.eight, CardSuit.spades),
        card(CardRank.nine, CardSuit.spades),
      ];
      final house = [
        card(CardRank.three, CardSuit.diamonds),
        card(CardRank.three, CardSuit.clubs),
        card(CardRank.three, CardSuit.hearts),
        card(CardRank.nine, CardSuit.diamonds),
        card(CardRank.nine, CardSuit.clubs),
      ];
      final four = [
        card(CardRank.three, CardSuit.diamonds),
        card(CardRank.three, CardSuit.clubs),
        card(CardRank.three, CardSuit.hearts),
        card(CardRank.three, CardSuit.spades),
        card(CardRank.two, CardSuit.spades),
      ];
      final straightFlush = [
        card(CardRank.three, CardSuit.spades),
        card(CardRank.four, CardSuit.spades),
        card(CardRank.five, CardSuit.spades),
        card(CardRank.six, CardSuit.spades),
        card(CardRank.seven, CardSuit.spades),
      ];
      final categories = [straight, flush, house, four, straightFlush];
      for (var i = 0; i < categories.length; i++) {
        for (var j = 0; j < categories.length; j++) {
          expect(
            bigtwoBeats(categories[i], categories[j]),
            i > j,
            reason: 'category $i beats category $j',
          );
        }
      }
    });

    test('singles, pairs and triples compare by highest card', () {
      expect(
        bigtwoBeats(
          [card(CardRank.two, CardSuit.spades)],
          [card(CardRank.ace, CardSuit.spades)],
        ),
        isTrue,
      );
      expect(
        bigtwoBeats(
          [card(CardRank.three, CardSuit.diamonds)],
          [card(CardRank.three, CardSuit.clubs)],
        ),
        isFalse,
      );
      // Pair tie-break: rank, then highest suit in the pair.
      expect(
        bigtwoBeats(
          [
            card(CardRank.eight, CardSuit.hearts),
            card(CardRank.eight, CardSuit.spades),
          ],
          [
            card(CardRank.eight, CardSuit.diamonds),
            card(CardRank.eight, CardSuit.clubs),
          ],
        ),
        isTrue,
      );
      // Different counts never beat each other.
      expect(
        bigtwoBeats(
          [
            card(CardRank.two, CardSuit.diamonds),
            card(CardRank.two, CardSuit.clubs),
          ],
          [card(CardRank.two, CardSuit.spades)],
        ),
        isFalse,
      );
    });

    test('flush tie-break compares ranks high to low, then suit', () {
      final low = [
        card(CardRank.three, CardSuit.hearts),
        card(CardRank.four, CardSuit.hearts),
        card(CardRank.six, CardSuit.hearts),
        card(CardRank.nine, CardSuit.hearts),
        card(CardRank.king, CardSuit.hearts),
      ];
      final high = [
        card(CardRank.three, CardSuit.hearts),
        card(CardRank.four, CardSuit.hearts),
        card(CardRank.six, CardSuit.hearts),
        card(CardRank.nine, CardSuit.hearts),
        card(CardRank.ace, CardSuit.hearts),
      ];
      expect(bigtwoBeats(high, low), isTrue);
      expect(bigtwoBeats(low, high), isFalse);
      // Ranks compared high-to-low: a flush with a 2 beats one whose
      // second-highest card is lower, even if its top cards tie.
      final withTwo = [
        card(CardRank.two, CardSuit.clubs),
        card(CardRank.three, CardSuit.clubs),
        card(CardRank.five, CardSuit.clubs),
        card(CardRank.seven, CardSuit.clubs),
        card(CardRank.nine, CardSuit.clubs),
      ];
      final withoutTwo = [
        card(CardRank.ace, CardSuit.clubs),
        card(CardRank.three, CardSuit.clubs),
        card(CardRank.five, CardSuit.clubs),
        card(CardRank.seven, CardSuit.clubs),
        card(CardRank.nine, CardSuit.clubs),
      ];
      expect(bigtwoBeats(withTwo, withoutTwo), isTrue);
      expect(bigtwoBeats(withoutTwo, withTwo), isFalse);
      // Same ranks, different suits: spades beat diamonds.
      final diamonds = [
        card(CardRank.three, CardSuit.diamonds),
        card(CardRank.five, CardSuit.diamonds),
        card(CardRank.seven, CardSuit.diamonds),
        card(CardRank.nine, CardSuit.diamonds),
        card(CardRank.jack, CardSuit.diamonds),
      ];
      final spades = [
        card(CardRank.three, CardSuit.spades),
        card(CardRank.five, CardSuit.spades),
        card(CardRank.seven, CardSuit.spades),
        card(CardRank.nine, CardSuit.spades),
        card(CardRank.jack, CardSuit.spades),
      ];
      expect(bigtwoBeats(spades, diamonds), isTrue);
      expect(bigtwoBeats(diamonds, spades), isFalse);
    });
  });

  group('labels', () {
    test('combination and play labels name the type', () {
      expect(
        bigtwoCombinationLabel(BigTwoCombination.BIG_TWO_COMBINATION_SINGLE, [
          card(CardRank.king, CardSuit.clubs),
        ]),
        'Single K♣',
      );
      expect(
        bigtwoPlayLabel(BigTwoCombination.BIG_TWO_COMBINATION_SINGLE, [
          card(CardRank.ace, CardSuit.hearts),
        ]),
        'Play A♥',
      );
      expect(
        bigtwoPlayLabel(BigTwoCombination.BIG_TWO_COMBINATION_PAIR, [
          card(CardRank.three, CardSuit.diamonds),
          card(CardRank.three, CardSuit.clubs),
        ]),
        'Play pair of 3s',
      );
      expect(
        bigtwoPlayLabel(BigTwoCombination.BIG_TWO_COMBINATION_TRIPLE, [
          card(CardRank.nine, CardSuit.diamonds),
          card(CardRank.nine, CardSuit.clubs),
          card(CardRank.nine, CardSuit.hearts),
        ]),
        'Play triple of 9s',
      );
      expect(
        bigtwoCombinationLabel(BigTwoCombination.BIG_TWO_COMBINATION_STRAIGHT, [
          card(CardRank.eight, CardSuit.hearts),
          card(CardRank.nine, CardSuit.diamonds),
          card(CardRank.ten, CardSuit.hearts),
          card(CardRank.jack, CardSuit.diamonds),
          card(CardRank.queen, CardSuit.clubs),
        ]),
        'Straight 8–Q',
      );
      expect(
        bigtwoPlayLabel(BigTwoCombination.BIG_TWO_COMBINATION_STRAIGHT_FLUSH, [
          card(CardRank.three, CardSuit.spades),
          card(CardRank.four, CardSuit.spades),
          card(CardRank.five, CardSuit.spades),
          card(CardRank.six, CardSuit.spades),
          card(CardRank.seven, CardSuit.spades),
        ]),
        'Play straight flush',
      );
      expect(
        bigtwoCombinationLabel(
          BigTwoCombination.BIG_TWO_COMBINATION_FULL_HOUSE,
          [
            card(CardRank.three, CardSuit.diamonds),
            card(CardRank.three, CardSuit.clubs),
            card(CardRank.three, CardSuit.hearts),
            card(CardRank.nine, CardSuit.diamonds),
            card(CardRank.nine, CardSuit.clubs),
          ],
        ),
        'Full house',
      );
    });

    test('pattern group names and cards lines match the mockup', () {
      final pair3s = patternGroup(BigTwoCombination.BIG_TWO_COMBINATION_PAIR, [
        [
          card(CardRank.three, CardSuit.diamonds),
          card(CardRank.three, CardSuit.clubs),
        ],
      ]);
      expect(bigtwoPatternGroupName(pair3s), 'Pair of 3s');
      expect(bigtwoPatternGroupCardsLabel(pair3s), '3♦ 3♣');

      final straight8Q = patternGroup(
        BigTwoCombination.BIG_TWO_COMBINATION_STRAIGHT,
        [
          [
            card(CardRank.eight, CardSuit.hearts),
            card(CardRank.nine, CardSuit.diamonds),
            card(CardRank.ten, CardSuit.hearts),
            card(CardRank.jack, CardSuit.diamonds),
            card(CardRank.queen, CardSuit.clubs),
          ],
          [
            card(CardRank.eight, CardSuit.spades),
            card(CardRank.nine, CardSuit.diamonds),
            card(CardRank.ten, CardSuit.hearts),
            card(CardRank.jack, CardSuit.diamonds),
            card(CardRank.queen, CardSuit.clubs),
          ],
        ],
      );
      expect(bigtwoPatternGroupName(straight8Q), 'Straight · 8–Q');
      expect(
        bigtwoPatternGroupCardsLabel(straight8Q),
        '8♥ or 8♠ · 9♦ 10♥ J♦ Q♣',
      );
    });
  });

  group('bigtwoApplyGrouping', () {
    // The mockup hand's groups: pair of 3s (0), pair of 8s (1),
    // straight 8–Q (2), straight 9–K (3), straight 10–A (4).
    final groups = [
      patternGroup(BigTwoCombination.BIG_TWO_COMBINATION_PAIR, [
        [
          card(CardRank.three, CardSuit.diamonds),
          card(CardRank.three, CardSuit.clubs),
        ],
      ]),
      patternGroup(BigTwoCombination.BIG_TWO_COMBINATION_PAIR, [
        [
          card(CardRank.eight, CardSuit.hearts),
          card(CardRank.eight, CardSuit.spades),
        ],
      ]),
      patternGroup(BigTwoCombination.BIG_TWO_COMBINATION_STRAIGHT, [
        [
          card(CardRank.eight, CardSuit.hearts),
          card(CardRank.nine, CardSuit.diamonds),
          card(CardRank.ten, CardSuit.hearts),
          card(CardRank.jack, CardSuit.diamonds),
          card(CardRank.queen, CardSuit.clubs),
        ],
      ]),
      patternGroup(BigTwoCombination.BIG_TWO_COMBINATION_STRAIGHT, [
        [
          card(CardRank.nine, CardSuit.diamonds),
          card(CardRank.ten, CardSuit.hearts),
          card(CardRank.jack, CardSuit.diamonds),
          card(CardRank.queen, CardSuit.clubs),
          card(CardRank.king, CardSuit.spades),
        ],
      ]),
      patternGroup(BigTwoCombination.BIG_TWO_COMBINATION_STRAIGHT, [
        [
          card(CardRank.ten, CardSuit.hearts),
          card(CardRank.jack, CardSuit.diamonds),
          card(CardRank.queen, CardSuit.clubs),
          card(CardRank.king, CardSuit.spades),
          card(CardRank.ace, CardSuit.hearts),
        ],
      ]),
    ];

    test('grouping disjoint groups keeps both', () {
      final grouped = bigtwoApplyGrouping(
        bigtwoApplyGrouping({}, 0, groups),
        4,
        groups,
      );
      expect(grouped, {0, 4});
      expect(bigtwoGroupedCards(grouped, groups), [
        card(CardRank.three, CardSuit.diamonds),
        card(CardRank.three, CardSuit.clubs),
        card(CardRank.ten, CardSuit.hearts),
        card(CardRank.jack, CardSuit.diamonds),
        card(CardRank.queen, CardSuit.clubs),
        card(CardRank.king, CardSuit.spades),
        card(CardRank.ace, CardSuit.hearts),
      ]);
    });

    test('grouping a sharing group drops the earlier group', () {
      // Straight 9–K shares 10♥ J♦ Q♣ K♠ with straight 10–A.
      final grouped = bigtwoApplyGrouping({0, 4}, 3, groups);
      expect(grouped, {0, 3});
      // Pair of 8s shares both 8s with straight 8–Q (first option 8♥).
      final afterPair = bigtwoApplyGrouping({1}, 2, groups);
      expect(afterPair, {2});
    });

    test('toggling a grouped group off removes it', () {
      expect(bigtwoApplyGrouping({0, 4}, 0, groups), {4});
    });

    test('an out-of-range index leaves the set unchanged', () {
      expect(bigtwoApplyGrouping({0}, 9, groups), {0});
      expect(bigtwoApplyGrouping({0}, -1, groups), {0});
    });
  });

  group('wire conversion and seats', () {
    test('wire conversion round-trips a card through the wire', () {
      const original = PlayingCard(CardRank.queen, CardSuit.spades);
      expect(bigtwoWireCard(bigtwoPlayingCardToWire(original)), original);
      expect(
        bigtwoWireCard(
          wire.Card(rank: wire.Rank.RANK_TWO, suit: wire.Suit.SUIT_DIAMONDS),
        ),
        const PlayingCard(CardRank.two, CardSuit.diamonds),
      );
      expect(
        bigtwoWireCard(
          wire.Card(
            rank: wire.Rank.RANK_UNSPECIFIED,
            suit: wire.Suit.SUIT_CLUBS,
          ),
        ),
        isNull,
      );
    });

    test('seat mapping, names, cards left and finish places', () {
      expect(bigtwoSessionSeat(0), 1);
      expect(bigtwoSessionSeat(3), 4);
      expect(bigtwoViewSeat(1), 0);
      expect(bigtwoViewSeat(4), 3);
      expect(bigtwoFinishPlace(1), '1st');
      expect(bigtwoFinishPlace(2), '2nd');
      expect(bigtwoFinishPlace(3), '3rd');
      expect(bigtwoFinishPlace(4), '4th');

      final session = SessionView(
        viewerMemberId: 'rowan',
        members: [
          MemberView(memberId: 'priya', displayName: 'Priya', seatNumber: 1),
          MemberView(memberId: 'sam', displayName: 'Sam', seatNumber: 2),
          MemberView(memberId: 'jo', displayName: 'Jo', seatNumber: 3),
          MemberView(memberId: 'rowan', displayName: 'Rowan', seatNumber: 4),
        ],
      );
      expect(bigtwoViewerSeat(session), 4);
      expect(bigtwoNameOnSeat(session, 0), 'Priya');
      expect(bigtwoNameOnSeat(session, 2), 'Jo');
      expect(bigtwoSeatName(session, 3), 'You');
      expect(bigtwoSeatName(session, 0), 'Priya');
      expect(bigtwoPossessive(session, 3), 'your');
      expect(bigtwoPossessive(session, 0), "Priya's");

      final view = BigTwoView(passedSeats: [1, 2], cardsLeft: [9, 11, 4, 5]);
      expect(bigtwoCardsLeftForSeat(view, 0), 9);
      expect(bigtwoCardsLeftForSeat(view, 3), 5);
      expect(bigtwoCardsLeftForSeat(view, 9), 0);
      expect(bigtwoPassedLine(session, view), 'Sam and Jo passed');
      expect(
        bigtwoPassedLine(session, BigTwoView(passedSeats: [0])),
        'Priya passed',
      );
      expect(bigtwoPassedLine(session, BigTwoView()), isNull);
    });

    test('computer seats are named as computer players in game', () {
      // #1564: a solo human against three computers. Computer seats
      // hold no member, so the centre lines name them
      // `Seat N · Computer`, matching the lobby marking, instead of
      // the empty-seat `Seat N`.
      final session = SessionView(
        viewerMemberId: 'rowan',
        members: [
          MemberView(memberId: 'rowan', displayName: 'Rowan', seatNumber: 1),
        ],
        computerSeats: [2, 3, 4],
      );
      expect(bigtwoIsComputerSeat(session, 0), isFalse);
      expect(bigtwoIsComputerSeat(session, 1), isTrue);
      expect(bigtwoSeatName(session, 0), 'You');
      expect(bigtwoSeatName(session, 1), 'Seat 2 · Computer');
      expect(bigtwoSeatName(session, 3), 'Seat 4 · Computer');
      expect(bigtwoPossessive(session, 1), "the computer in seat 2's");
      expect(
        bigtwoPassedLine(session, BigTwoView(passedSeats: [1])),
        'Seat 2 · Computer passed',
      );
      expect(
        bigtwoPassedLine(session, BigTwoView(passedSeats: [1, 2])),
        'Seat 2 · Computer and Seat 3 · Computer passed',
      );

      // A member seated at the same number wins over a stale
      // computer-seat entry, as in the lobby; a seat with neither a
      // member nor a computer stays the empty `Seat N`.
      final stale = SessionView(
        viewerMemberId: 'rowan',
        members: [
          MemberView(memberId: 'rowan', displayName: 'Rowan', seatNumber: 1),
          MemberView(memberId: 'sam', displayName: 'Sam', seatNumber: 2),
        ],
        computerSeats: [2],
      );
      expect(bigtwoIsComputerSeat(stale, 1), isFalse);
      expect(bigtwoSeatName(stale, 1), 'Sam');
      expect(bigtwoSeatName(stale, 2), 'Seat 3');
      expect(bigtwoPossessive(stale, 2), 'their');
    });
  });
}
