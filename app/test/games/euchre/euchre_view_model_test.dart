import 'package:dekki/api/gen/dekki/card/v1/common.pb.dart' as wire;
import 'package:dekki/api/gen/dekki/card/v1/euchre.pb.dart';
import 'package:dekki/api/gen/dekki/card/v1/table.pb.dart';
import 'package:dekki/core/models/playing_card.dart';
import 'package:dekki/games/euchre/euchre_view_model.dart';
import 'package:flutter_test/flutter_test.dart';

void main() {
  group('seats and teams', () {
    test('fixed opposite teams: seats 1 and 3 against 2 and 4', () {
      expect(euchreTeamOfSeat(1), 0);
      expect(euchreTeamOfSeat(3), 0);
      expect(euchreTeamOfSeat(2), 1);
      expect(euchreTeamOfSeat(4), 1);
    });

    test('partner is the opposite seat', () {
      expect(euchrePartnerSeat(1), 3);
      expect(euchrePartnerSeat(3), 1);
      expect(euchrePartnerSeat(2), 4);
      expect(euchrePartnerSeat(4), 2);
    });

    test('clockwise seat order wraps from 4 to 1', () {
      expect(euchreNextSeat(1), 2);
      expect(euchreNextSeat(4), 1);
      expect(euchrePrevSeat(1), 4);
      expect(euchrePrevSeat(2), 1);
    });

    test('team names are viewer-relative', () {
      final session = SessionView(
        viewerMemberId: 'rowan',
        members: [
          MemberView(memberId: 'priya', displayName: 'Priya', seatNumber: 1),
          MemberView(memberId: 'sam', displayName: 'Sam', seatNumber: 2),
          MemberView(memberId: 'jo', displayName: 'Jo', seatNumber: 3),
          MemberView(memberId: 'rowan', displayName: 'Rowan', seatNumber: 4),
        ],
      );
      expect(euchreTeamName(session, 0), 'Priya + Jo');
      expect(euchreTeamName(session, 1), 'You + Sam');
    });
  });

  group('bowers', () {
    test('same-colour suits pair clubs with spades, diamonds with hearts', () {
      expect(euchreSameColorSuit(CardSuit.clubs), CardSuit.spades);
      expect(euchreSameColorSuit(CardSuit.spades), CardSuit.clubs);
      expect(euchreSameColorSuit(CardSuit.diamonds), CardSuit.hearts);
      expect(euchreSameColorSuit(CardSuit.hearts), CardSuit.diamonds);
    });

    test('left bower is the jack of the same-colour suit', () {
      const jackHearts = PlayingCard(CardRank.jack, CardSuit.hearts);
      const jackDiamonds = PlayingCard(CardRank.jack, CardSuit.diamonds);
      const jackClubs = PlayingCard(CardRank.jack, CardSuit.clubs);
      expect(euchreIsLeftBower(jackHearts, CardSuit.diamonds), isTrue);
      expect(euchreIsLeftBower(jackDiamonds, CardSuit.hearts), isTrue);
      expect(euchreIsLeftBower(jackClubs, CardSuit.diamonds), isFalse);
      expect(euchreIsLeftBower(jackDiamonds, CardSuit.diamonds), isFalse);
    });

    test('bowers and the trump suit count as trump', () {
      const leftBower = PlayingCard(CardRank.jack, CardSuit.hearts);
      const rightBower = PlayingCard(CardRank.jack, CardSuit.diamonds);
      const aceDiamonds = PlayingCard(CardRank.ace, CardSuit.diamonds);
      const tenHearts = PlayingCard(CardRank.ten, CardSuit.hearts);
      expect(euchreCountsAsTrump(leftBower, CardSuit.diamonds), isTrue);
      expect(euchreCountsAsTrump(rightBower, CardSuit.diamonds), isTrue);
      expect(euchreCountsAsTrump(aceDiamonds, CardSuit.diamonds), isTrue);
      expect(euchreCountsAsTrump(tenHearts, CardSuit.diamonds), isFalse);
    });

    test('left bower has trump as its effective suit', () {
      const leftBower = PlayingCard(CardRank.jack, CardSuit.hearts);
      expect(
        euchreEffectiveSuit(leftBower, CardSuit.diamonds),
        CardSuit.diamonds,
      );
      const tenHearts = PlayingCard(CardRank.ten, CardSuit.hearts);
      expect(
        euchreEffectiveSuit(tenHearts, CardSuit.diamonds),
        CardSuit.hearts,
      );
    });
  });

  group('trick strength and winner', () {
    test('trump outranks the led suit and bowers top trump', () {
      const trump = CardSuit.diamonds;
      const led = CardSuit.hearts;
      expect(
        euchreTrickStrength(
          const PlayingCard(CardRank.jack, CardSuit.diamonds),
          trump,
          led,
        ),
        14,
      );
      expect(
        euchreTrickStrength(
          const PlayingCard(CardRank.jack, CardSuit.hearts),
          trump,
          led,
        ),
        13,
      );
      expect(
        euchreTrickStrength(
          const PlayingCard(CardRank.ace, CardSuit.diamonds),
          trump,
          led,
        ),
        12,
      );
      expect(
        euchreTrickStrength(
          const PlayingCard(CardRank.ace, CardSuit.hearts),
          trump,
          led,
        ),
        7,
      );
      expect(
        euchreTrickStrength(
          const PlayingCard(CardRank.ace, CardSuit.spades),
          trump,
          led,
        ),
        0,
      );
    });

    test('the left bower wins a heart-led trick under diamonds', () {
      final plays = [
        (seat: 2, card: const PlayingCard(CardRank.nine, CardSuit.hearts)),
        (seat: 3, card: const PlayingCard(CardRank.jack, CardSuit.hearts)),
      ];
      expect(euchreTrickWinnerSeat(plays, CardSuit.diamonds), 3);
    });
  });

  group('trick attribution', () {
    test('plays attribute clockwise back from the turn seat', () {
      final view = EuchreView(
        phase: EuchrePhase.EUCHRE_PHASE_PLAY,
        trump: wire.Suit.SUIT_DIAMONDS,
        dealerSeat: 4,
        turnSeat: 4,
        currentTrick: [
          wire.Card(rank: wire.Rank.RANK_NINE, suit: wire.Suit.SUIT_HEARTS),
          wire.Card(rank: wire.Rank.RANK_JACK, suit: wire.Suit.SUIT_HEARTS),
        ],
      );
      final plays = euchreTrickPlaysBySeat(view);
      expect(plays.map((play) => play.seat), [2, 3]);
      expect(plays.map((play) => play.card.shortLabel), ['9♥', 'J♥']);
    });

    test('attribution skips the sitting-out partner when alone', () {
      final view = EuchreView(
        phase: EuchrePhase.EUCHRE_PHASE_PLAY,
        trump: wire.Suit.SUIT_DIAMONDS,
        dealerSeat: 4,
        turnSeat: 4,
        aloneSeat: 4,
        currentTrick: [
          wire.Card(rank: wire.Rank.RANK_ACE, suit: wire.Suit.SUIT_CLUBS),
          wire.Card(rank: wire.Rank.RANK_TEN, suit: wire.Suit.SUIT_CLUBS),
        ],
      );
      // Seats 1 and 3 played (seat 2, the maker's partner, sits out);
      // seat 4, the maker, is next to act.
      expect(euchreTrickPlaysBySeat(view).map((play) => play.seat), [1, 3]);
    });

    test('attribution skips both partners when a defender is alone', () {
      final view = EuchreView(
        phase: EuchrePhase.EUCHRE_PHASE_PLAY,
        trump: wire.Suit.SUIT_DIAMONDS,
        dealerSeat: 4,
        turnSeat: 4,
        aloneSeat: 4,
        defendAloneSeat: 1,
        currentTrick: [
          wire.Card(rank: wire.Rank.RANK_ACE, suit: wire.Suit.SUIT_CLUBS),
        ],
      );
      // Seats 2 and 3 sit out, so seat 1 led and seat 4 is next.
      expect(euchreTrickPlaysBySeat(view).map((play) => play.seat), [1]);
      expect(euchreSittingOutSeats(view), {2, 3});
      expect(euchreCardsLeftForSeat(view, 3), 5);
    });

    test('empty trick and unknown turn attribute nothing', () {
      final empty = EuchreView(
        phase: EuchrePhase.EUCHRE_PHASE_PLAY,
        trump: wire.Suit.SUIT_DIAMONDS,
        turnSeat: 1,
      );
      expect(euchreTrickPlaysBySeat(empty), isEmpty);
      final unknown = EuchreView(
        phase: EuchrePhase.EUCHRE_PHASE_COMPLETE,
        trump: wire.Suit.SUIT_DIAMONDS,
        currentTrick: [
          wire.Card(rank: wire.Rank.RANK_ACE, suit: wire.Suit.SUIT_CLUBS),
        ],
      );
      expect(euchreTrickPlaysBySeat(unknown), isEmpty);
    });
  });

  group('passed seats', () {
    test('round 1 with the dealer to act: the other three passed', () {
      final view = EuchreView(
        phase: EuchrePhase.EUCHRE_PHASE_BID_ROUND_ONE,
        dealerSeat: 4,
        turnSeat: 4,
      );
      expect(euchrePassedSeats(view), [1, 2, 3]);
    });

    test('round 1 with the second seat to act: only the first passed', () {
      final view = EuchreView(
        phase: EuchrePhase.EUCHRE_PHASE_BID_ROUND_ONE,
        dealerSeat: 4,
        turnSeat: 2,
      );
      expect(euchrePassedSeats(view), [1]);
    });

    test('no passes outside the bidding rounds', () {
      final view = EuchreView(
        phase: EuchrePhase.EUCHRE_PHASE_PLAY,
        dealerSeat: 4,
        turnSeat: 2,
      );
      expect(euchrePassedSeats(view), isEmpty);
    });
  });

  group('cards left', () {
    test('five during bidding, six for the dealer at the discard', () {
      final bidding = EuchreView(
        phase: EuchrePhase.EUCHRE_PHASE_BID_ROUND_ONE,
        dealerSeat: 4,
      );
      expect(euchreCardsLeftForSeat(bidding, 4), 5);
      final discard = EuchreView(
        phase: EuchrePhase.EUCHRE_PHASE_DEALER_DISCARD,
        dealerSeat: 4,
      );
      expect(euchreCardsLeftForSeat(discard, 4), 6);
      expect(euchreCardsLeftForSeat(discard, 1), 5);
    });

    test('play sheds one card per completed trick and one for the trick', () {
      final view = EuchreView(
        phase: EuchrePhase.EUCHRE_PHASE_PLAY,
        trump: wire.Suit.SUIT_DIAMONDS,
        dealerSeat: 4,
        turnSeat: 4,
        teamTricks: [2, 0],
        currentTrick: [
          wire.Card(rank: wire.Rank.RANK_NINE, suit: wire.Suit.SUIT_HEARTS),
          wire.Card(rank: wire.Rank.RANK_JACK, suit: wire.Suit.SUIT_HEARTS),
        ],
      );
      // Two tricks done; Sam (2) and Jo (3) have played to trick 3.
      expect(euchreCardsLeftForSeat(view, 1), 3);
      expect(euchreCardsLeftForSeat(view, 2), 2);
      expect(euchreCardsLeftForSeat(view, 3), 2);
      expect(euchreCardsLeftForSeat(view, 4), 3);
    });

    test('the sitting-out partner keeps five cards', () {
      final view = EuchreView(
        phase: EuchrePhase.EUCHRE_PHASE_PLAY,
        trump: wire.Suit.SUIT_DIAMONDS,
        dealerSeat: 4,
        turnSeat: 1,
        aloneSeat: 4,
        teamTricks: [2, 0],
      );
      expect(euchreCardsLeftForSeat(view, 2), 5);
    });

    test('no cards left when the hand completes', () {
      final view = EuchreView(
        phase: EuchrePhase.EUCHRE_PHASE_COMPLETE,
        trump: wire.Suit.SUIT_DIAMONDS,
        dealerSeat: 4,
        turnSeat: 0,
        teamTricks: [4, 1],
      );
      expect(euchreCardsLeftForSeat(view, 1), 0);
    });
  });

  group('wire conversion', () {
    test('round-trips a card through the wire', () {
      const card = PlayingCard(CardRank.jack, CardSuit.hearts);
      expect(euchreWireCard(euchrePlayingCardToWire(card)), card);
      expect(euchreWireSuit(wire.Suit.SUIT_DIAMONDS), CardSuit.diamonds);
      expect(euchreWireSuit(wire.Suit.SUIT_UNSPECIFIED), isNull);
      expect(
        euchreWireCard(
          wire.Card(
            rank: wire.Rank.RANK_UNSPECIFIED,
            suit: wire.Suit.SUIT_CLUBS,
          ),
        ),
        isNull,
      );
    });
  });
}
