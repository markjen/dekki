import 'package:dekki/api/gen/dekki/card/v1/common.pb.dart' as wire;
import 'package:dekki/api/gen/dekki/card/v1/hearts.pb.dart';
import 'package:dekki/api/gen/dekki/card/v1/table.pb.dart';
import 'package:dekki/core/models/playing_card.dart';
import 'package:dekki/games/hearts/hearts_view_model.dart';
import 'package:flutter_test/flutter_test.dart';

wire.Card card(wire.Rank rank, wire.Suit suit) =>
    wire.Card(rank: rank, suit: suit);

void main() {
  group('seats and the pass', () {
    test('seat order walks clockwise and back', () {
      expect(heartsNextSeat(4), 1);
      expect(heartsNextSeat(1), 2);
      expect(heartsPrevSeat(1), 4);
      expect(heartsPrevSeat(2), 1);
      expect(heartsOppositeSeat(1), 3);
      expect(heartsOppositeSeat(4), 2);
    });

    test('pass targets follow the rotation from the viewer seat', () {
      // Viewer on seat 4: left is seat 1, right is seat 3, across is 2.
      expect(
        heartsPassTargetSeat(4, HeartsPassDirection.HEARTS_PASS_DIRECTION_LEFT),
        1,
      );
      expect(
        heartsPassTargetSeat(
          4,
          HeartsPassDirection.HEARTS_PASS_DIRECTION_RIGHT,
        ),
        3,
      );
      expect(
        heartsPassTargetSeat(
          4,
          HeartsPassDirection.HEARTS_PASS_DIRECTION_ACROSS,
        ),
        2,
      );
      expect(
        heartsPassTargetSeat(4, HeartsPassDirection.HEARTS_PASS_DIRECTION_HOLD),
        isNull,
      );
      expect(
        heartsPassTargetSeat(
          4,
          HeartsPassDirection.HEARTS_PASS_DIRECTION_UNSPECIFIED,
        ),
        isNull,
      );
    });

    test('pass direction names match the rules doc', () {
      expect(
        heartsPassDirectionName(HeartsPassDirection.HEARTS_PASS_DIRECTION_LEFT),
        'left',
      );
      expect(
        heartsPassDirectionName(
          HeartsPassDirection.HEARTS_PASS_DIRECTION_RIGHT,
        ),
        'right',
      );
      expect(
        heartsPassDirectionName(
          HeartsPassDirection.HEARTS_PASS_DIRECTION_ACROSS,
        ),
        'across',
      );
      expect(
        heartsPassDirectionName(HeartsPassDirection.HEARTS_PASS_DIRECTION_HOLD),
        'hold',
      );
    });
  });

  group('wire conversion', () {
    test('wire conversion round-trips a card through the wire', () {
      const playing = PlayingCard(CardRank.queen, CardSuit.spades);
      final wireCard = heartsPlayingCardToWire(playing);
      expect(wireCard.rank, wire.Rank.RANK_QUEEN);
      expect(wireCard.suit, wire.Suit.SUIT_SPADES);
      expect(heartsWireCard(wireCard), playing);
    });

    test('wire conversion rejects out-of-range cards', () {
      expect(heartsWireCard(wire.Card()), isNull);
      expect(heartsWireSuit(wire.Suit.SUIT_UNSPECIFIED), isNull);
      expect(heartsWireSuit(wire.Suit.SUIT_CLUBS), CardSuit.clubs);
    });
  });

  group('trick winner', () {
    HeartsView trickView(List<HeartsTrickCard> trick) =>
        HeartsView(phase: HeartsPhase.HEARTS_PHASE_PLAYING, trick: trick);

    test('highest card of the led suit wins; no trump', () {
      final plays = heartsTrickPlays(
        trickView([
          HeartsTrickCard(
            seat: 1,
            card: card(wire.Rank.RANK_TEN, wire.Suit.SUIT_CLUBS),
          ),
          HeartsTrickCard(
            seat: 2,
            card: card(wire.Rank.RANK_QUEEN, wire.Suit.SUIT_CLUBS),
          ),
          HeartsTrickCard(
            seat: 3,
            card: card(wire.Rank.RANK_ACE, wire.Suit.SUIT_HEARTS),
          ),
        ]),
      );
      expect(heartsLedSuit(trickView([])), isNull);
      expect(heartsTrickWinnerSeat(plays), 2);
    });

    test('empty trick has no winner and no led suit', () {
      expect(heartsTrickPlays(trickView([])), isEmpty);
      expect(heartsTrickWinnerSeat([]), 0);
    });

    test('a later card of another suit never wins', () {
      final plays = heartsTrickPlays(
        trickView([
          HeartsTrickCard(
            seat: 3,
            card: card(wire.Rank.RANK_FOUR, wire.Suit.SUIT_HEARTS),
          ),
          HeartsTrickCard(
            seat: 1,
            card: card(wire.Rank.RANK_JACK, wire.Suit.SUIT_HEARTS),
          ),
          HeartsTrickCard(
            seat: 4,
            card: card(wire.Rank.RANK_ACE, wire.Suit.SUIT_SPADES),
          ),
        ]),
      );
      expect(heartsTrickWinnerSeat(plays), 1);
    });
  });

  group('legality', () {
    HeartsView legalityView() => HeartsView(
      phase: HeartsPhase.HEARTS_PHASE_PLAYING,
      hand: [
        card(wire.Rank.RANK_THREE, wire.Suit.SUIT_CLUBS),
        card(wire.Rank.RANK_KING, wire.Suit.SUIT_HEARTS),
      ],
      cardLegality: [
        HeartsCardLegality(
          card: card(wire.Rank.RANK_THREE, wire.Suit.SUIT_CLUBS),
          legal: true,
        ),
        HeartsCardLegality(
          card: card(wire.Rank.RANK_KING, wire.Suit.SUIT_HEARTS),
          legal: false,
          illegalReason:
              HeartsIllegalReason.HEARTS_ILLEGAL_REASON_MUST_FOLLOW_SUIT,
          ledSuit: wire.Suit.SUIT_CLUBS,
          explanation: 'Must follow ♣',
        ),
      ],
    );

    test('legal cards and the module explanation for illegal ones', () {
      final view = legalityView();
      expect(heartsLegalCards(view), {
        const PlayingCard(CardRank.three, CardSuit.clubs),
      });
      expect(
        heartsIllegalExplanation(
          view,
          const PlayingCard(CardRank.king, CardSuit.hearts),
        ),
        'Must follow ♣',
      );
      expect(
        heartsIllegalExplanation(
          view,
          const PlayingCard(CardRank.three, CardSuit.clubs),
        ),
        isNull,
      );
      expect(
        heartsIllegalExplanation(
          view,
          const PlayingCard(CardRank.ace, CardSuit.spades),
        ),
        isNull,
      );
    });

    test('point cards are hearts and the queen of spades', () {
      expect(
        heartsIsPointCard(const PlayingCard(CardRank.two, CardSuit.hearts)),
        isTrue,
      );
      expect(
        heartsIsPointCard(const PlayingCard(CardRank.queen, CardSuit.spades)),
        isTrue,
      );
      expect(
        heartsIsPointCard(const PlayingCard(CardRank.queen, CardSuit.hearts)),
        isTrue,
      );
      expect(
        heartsIsPointCard(const PlayingCard(CardRank.ace, CardSuit.spades)),
        isFalse,
      );
    });
  });

  group('cards left and scores', () {
    test('cards left prefers the viewer hand and the seat sizes', () {
      final view = HeartsView(
        phase: HeartsPhase.HEARTS_PHASE_PLAYING,
        hand: [
          card(wire.Rank.RANK_THREE, wire.Suit.SUIT_CLUBS),
          card(wire.Rank.RANK_NINE, wire.Suit.SUIT_DIAMONDS),
        ],
        handSizes: [5, 5, 5, 6],
        trickNumber: 8,
        trick: [
          HeartsTrickCard(
            seat: 1,
            card: card(wire.Rank.RANK_TEN, wire.Suit.SUIT_CLUBS),
          ),
        ],
      );
      expect(heartsCardsLeftForSeat(view, 4, viewerSeat: 4), 2);
      expect(heartsCardsLeftForSeat(view, 1, viewerSeat: 4), 5);
      expect(heartsCardsLeftForSeat(view, 2, viewerSeat: 4), 5);
    });

    test('cards left falls back to tricks played without sizes', () {
      final view = HeartsView(
        phase: HeartsPhase.HEARTS_PHASE_PLAYING,
        hand: [card(wire.Rank.RANK_THREE, wire.Suit.SUIT_CLUBS)],
        trickNumber: 8,
        trick: [
          HeartsTrickCard(
            seat: 1,
            card: card(wire.Rank.RANK_TEN, wire.Suit.SUIT_CLUBS),
          ),
        ],
      );
      // Seven tricks complete, Priya played to the current trick.
      expect(heartsCardsLeftForSeat(view, 1, viewerSeat: 4), 5);
      expect(heartsCardsLeftForSeat(view, 2, viewerSeat: 4), 6);
    });

    test('target score defaults to 100', () {
      expect(heartsTargetScore(HeartsView(targetScore: 0)), 100);
      expect(heartsTargetScore(HeartsView(targetScore: 50)), 50);
    });

    test('names resolve from the session members', () {
      final session = SessionView(
        viewerMemberId: 'rowan',
        members: [
          MemberView(memberId: 'priya', displayName: 'Priya', seatNumber: 1),
          MemberView(memberId: 'rowan', displayName: 'Rowan', seatNumber: 4),
        ],
      );
      expect(heartsNameOnSeat(session, 1), 'Priya');
      expect(heartsNameOnSeat(session, 2), isNull);
      expect(heartsMemberIdOnSeat(session, 4), 'rowan');
    });

    test('computer seats resolve from computer_seats, members win', () {
      final session = SessionView(
        viewerMemberId: 'rowan',
        members: [
          MemberView(memberId: 'priya', displayName: 'Priya', seatNumber: 1),
          MemberView(memberId: 'rowan', displayName: 'Rowan', seatNumber: 4),
        ],
        // Seat 1 is stale in the list: Priya sits there, so it is a
        // human seat. Seat 3 is simply open.
        computerSeats: [1, 2],
      );
      expect(heartsIsComputerSeat(session, 1), isFalse);
      expect(heartsIsComputerSeat(session, 2), isTrue);
      expect(heartsIsComputerSeat(session, 3), isFalse);
      expect(heartsIsComputerSeat(session, 4), isFalse);
    });
  });
}
