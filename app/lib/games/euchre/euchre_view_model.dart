import '../../api/gen/dekki/card/v1/common.pb.dart' as wire;
import '../../api/gen/dekki/card/v1/euchre.pb.dart';
import '../../api/gen/dekki/card/v1/table.pb.dart';
import '../../core/models/playing_card.dart';

/// Pure derivations over an [EuchreView] for the Euchre table UI (#92).
///
/// These mirror the Rust module's helpers (`crates/games/euchre/src/rules.rs`:
/// fixed opposite teams, clockwise seat order, same-colour suits, bowers) so
/// the adapter can render the view without re-deciding the rules. Nothing
/// here touches the widget tree, so it is unit-testable on its own.

/// Team index for a seat: seats 1 and 3 are team 0, seats 2 and 4 team 1.
int euchreTeamOfSeat(int seat) => seat % 2 == 1 ? 0 : 1;

/// The seat opposite [seat]: the partner on the same team.
int euchrePartnerSeat(int seat) => seat <= 2 ? seat + 2 : seat - 2;

/// The next seat clockwise from [seat].
int euchreNextSeat(int seat) => seat % 4 + 1;

/// The previous seat clockwise from [seat].
int euchrePrevSeat(int seat) => (seat + 2) % 4 + 1;

/// Seats sitting out this hand: the partner of a maker who went alone and
/// the partner of a defender who defends alone.
Set<int> euchreSittingOutSeats(EuchreView view) {
  return {
    if (view.aloneSeat >= 1 && view.aloneSeat <= 4)
      euchrePartnerSeat(view.aloneSeat),
    if (view.defendAloneSeat >= 1 && view.defendAloneSeat <= 4)
      euchrePartnerSeat(view.defendAloneSeat),
  };
}

/// The suit of the same colour: clubs <-> spades, diamonds <-> hearts.
CardSuit euchreSameColorSuit(CardSuit suit) {
  return switch (suit) {
    CardSuit.clubs => CardSuit.spades,
    CardSuit.spades => CardSuit.clubs,
    CardSuit.diamonds => CardSuit.hearts,
    CardSuit.hearts => CardSuit.diamonds,
  };
}

/// The [CardSuit] for a wire [wire.Suit], or null when unspecified.
CardSuit? euchreWireSuit(wire.Suit suit) {
  final index = suit.value - wire.Suit.SUIT_CLUBS.value;
  if (index < 0 || index >= CardSuit.values.length) {
    return null;
  }
  return CardSuit.values[index];
}

/// The [PlayingCard] for a wire [wire.Card], or null when out of range.
///
/// Mirrors `tablePlayingCard` in `features/table/table_private_hand.dart`;
/// kept local so this file stays widget-free.
PlayingCard? euchreWireCard(wire.Card card) {
  final rank = card.rank.value - wire.Rank.RANK_TWO.value;
  final suit = card.suit.value - wire.Suit.SUIT_CLUBS.value;
  if (rank < 0 ||
      rank >= CardRank.values.length ||
      suit < 0 ||
      suit >= CardSuit.values.length) {
    return null;
  }
  return PlayingCard(CardRank.values[rank], CardSuit.values[suit]);
}

/// The wire [wire.Card] for a [PlayingCard].
wire.Card euchrePlayingCardToWire(PlayingCard card) {
  return wire.Card(
    rank: wire.Rank.valueOf(card.rank.index + wire.Rank.RANK_TWO.value)!,
    suit: wire.Suit.valueOf(card.suit.index + wire.Suit.SUIT_CLUBS.value)!,
  );
}

/// Whether [card] is the left bower under [trump]: the jack of the
/// same-colour suit. It counts as trump, not as its printed suit.
bool euchreIsLeftBower(PlayingCard card, CardSuit trump) {
  return card.rank == CardRank.jack && card.suit == euchreSameColorSuit(trump);
}

/// Whether [card] counts as trump under [trump]: either bower, or a card
/// of the trump suit.
bool euchreCountsAsTrump(PlayingCard card, CardSuit trump) {
  if (card.suit == trump) {
    return true;
  }
  return euchreIsLeftBower(card, trump);
}

/// One play of the current trick, attributed to its seat.
typedef EuchreTrickPlay = ({int seat, PlayingCard card});

/// The current trick's plays in play order, attributed to seats.
///
/// The view carries the cards in play order but not the seats. Plays go
/// clockwise from the trick leader, skipping the sitting-out partner, and
/// [EuchreView.turnSeat] is the next seat to act, so the leader is found by
/// walking back over the plays already made. Returns an empty list when the
/// trick is empty or the turn seat is unknown (for example after the hand
/// completes).
List<EuchreTrickPlay> euchreTrickPlaysBySeat(EuchreView view) {
  final cards = view.currentTrick
      .map(euchreWireCard)
      .whereType<PlayingCard>()
      .toList();
  if (cards.isEmpty) {
    return const [];
  }
  final turnSeat = view.turnSeat;
  if (turnSeat < 1 || turnSeat > 4) {
    return const [];
  }
  final out = euchreSittingOutSeats(view);
  var seat = turnSeat;
  final seats = List<int>.filled(cards.length, 0);
  for (var i = cards.length - 1; i >= 0; i--) {
    do {
      seat = euchrePrevSeat(seat);
    } while (out.contains(seat));
    seats[i] = seat;
  }
  return [
    for (var i = 0; i < cards.length; i++) (seat: seats[i], card: cards[i]),
  ];
}

/// Seats that have passed in the current bidding round, in bidding order.
///
/// Bidding starts left of the dealer and goes clockwise; each seat acts
/// once per round. While the phase is still a bidding round, every seat
/// before the turn seat in that order has passed. In the forced
/// stick-the-dealer case the turn seat is the dealer and the other three
/// seats have passed.
List<int> euchrePassedSeats(EuchreView view) {
  if (view.phase != EuchrePhase.EUCHRE_PHASE_BID_ROUND_ONE &&
      view.phase != EuchrePhase.EUCHRE_PHASE_BID_ROUND_TWO) {
    return const [];
  }
  final dealer = view.dealerSeat;
  final turn = view.turnSeat;
  if (dealer < 1 || dealer > 4 || turn < 1 || turn > 4) {
    return const [];
  }
  final passed = <int>[];
  var seat = euchreNextSeat(dealer);
  while (seat != turn) {
    passed.add(seat);
    seat = euchreNextSeat(seat);
  }
  return passed;
}

/// Tricks completed so far this hand, from the per-team counts.
int euchreCompletedTricks(EuchreView view) {
  return view.teamTricks.fold(0, (sum, tricks) => sum + tricks);
}

/// Cards left in [seat]'s hand.
///
/// During the bidding rounds everyone holds five; while the dealer
/// discards, the dealer holds six. Once play starts each player sheds one
/// card per completed trick, plus one more if they have played to the
/// current trick; a sitting-out partner keeps five. The viewer's own
/// hand length is authoritative where the view carries it, so callers
/// should prefer `view.hand.length` for the viewing seat.
int euchreCardsLeftForSeat(EuchreView view, int seat) {
  switch (view.phase) {
    case EuchrePhase.EUCHRE_PHASE_BID_ROUND_ONE:
    case EuchrePhase.EUCHRE_PHASE_BID_ROUND_TWO:
    case EuchrePhase.EUCHRE_PHASE_DECLARE_ALONE:
    case EuchrePhase.EUCHRE_PHASE_DECLARE_DEFEND_ALONE:
      return 5;
    case EuchrePhase.EUCHRE_PHASE_DEALER_DISCARD:
      return seat == view.dealerSeat ? 6 : 5;
    case EuchrePhase.EUCHRE_PHASE_PLAY:
    case EuchrePhase.EUCHRE_PHASE_COMPLETE:
    case EuchrePhase.EUCHRE_PHASE_UNSPECIFIED:
      if (euchreSittingOutSeats(view).contains(seat)) {
        return 5;
      }
      final played = euchreTrickPlaysBySeat(view)
          .any((play) => play.seat == seat);
      return 5 - euchreCompletedTricks(view) - (played ? 1 : 0);
    default:
      // Unknown wire phase: no tricks have been played yet.
      return 5;
  }
}

/// The suit [card] counts as under [trump]: both bowers count as trump.
CardSuit euchreEffectiveSuit(PlayingCard card, CardSuit trump) {
  if (card.rank == CardRank.jack &&
      (card.suit == trump || card.suit == euchreSameColorSuit(trump))) {
    return trump;
  }
  return card.suit;
}

/// Strength of [card] inside a trick led with effective suit [led],
/// mirroring `trick_strength` in `crates/games/euchre/src/rules.rs`:
/// trump 8..14, led suit 2..7, anything else 0.
int euchreTrickStrength(PlayingCard card, CardSuit trump, CardSuit led) {
  if (card.rank == CardRank.jack && card.suit == trump) {
    return 14;
  }
  if (euchreIsLeftBower(card, trump)) {
    return 13;
  }
  if (card.suit == trump) {
    return switch (card.rank) {
      CardRank.ace => 12,
      CardRank.king => 11,
      CardRank.queen => 10,
      CardRank.ten => 9,
      CardRank.nine => 8,
      _ => 0,
    };
  }
  if (card.suit == led) {
    return switch (card.rank) {
      CardRank.ace => 7,
      CardRank.king => 6,
      CardRank.queen => 5,
      CardRank.jack => 4,
      CardRank.ten => 3,
      CardRank.nine => 2,
      _ => 0,
    };
  }
  return 0;
}

/// The seat winning the trick in [plays] under [trump], or 0 when the
/// trick is empty.
int euchreTrickWinnerSeat(List<EuchreTrickPlay> plays, CardSuit trump) {
  if (plays.isEmpty) {
    return 0;
  }
  final led = euchreEffectiveSuit(plays.first.card, trump);
  var best = plays.first;
  var bestStrength = euchreTrickStrength(best.card, trump, led);
  for (final play in plays.skip(1)) {
    final strength = euchreTrickStrength(play.card, trump, led);
    if (strength > bestStrength) {
      best = play;
      bestStrength = strength;
    }
  }
  return best.seat;
}

/// The display name of the member on [seat], or null when no member sits
/// there.
String? euchreNameOnSeat(SessionView session, int seat) {
  for (final member in session.members) {
    if (member.hasSeatNumber() && member.seatNumber == seat) {
      return member.displayName;
    }
  }
  return null;
}

/// The member id of the member on [seat], or null when no member sits
/// there.
String? euchreMemberIdOnSeat(SessionView session, int seat) {
  for (final member in session.members) {
    if (member.hasSeatNumber() && member.seatNumber == seat) {
      return member.memberId;
    }
  }
  return null;
}

/// The viewer-relative name for a team: `You + Sam` for the viewer's team,
/// `Priya + Jo` for the other team. The viewer comes first on their own
/// team; the other team lists seats in order. Falls back to `Team 1` /
/// `Team 2` when both seats are empty.
String euchreTeamName(SessionView session, int team) {
  final firstSeat = team == 0 ? 1 : 2;
  final secondSeat = team == 0 ? 3 : 4;
  final first = euchreNameOnSeat(session, firstSeat);
  final second = euchreNameOnSeat(session, secondSeat);
  String name(int seat, String? displayName) {
    if (displayName == null || displayName.isEmpty) {
      return 'Seat $seat';
    }
    final memberId = euchreMemberIdOnSeat(session, seat);
    if (memberId != null && memberId == session.viewerMemberId) {
      return 'You';
    }
    return displayName;
  }

  if (first == null && second == null) {
    return 'Team ${team + 1}';
  }
  final viewerSeat = _seatOfMember(session, session.viewerMemberId);
  if (viewerSeat == secondSeat) {
    return '${name(secondSeat, second)} + ${name(firstSeat, first)}';
  }
  return '${name(firstSeat, first)} + ${name(secondSeat, second)}';
}

int _seatOfMember(SessionView session, String memberId) {
  for (final member in session.members) {
    if (member.memberId == memberId && member.hasSeatNumber()) {
      return member.seatNumber;
    }
  }
  return 0;
}

/// The trump cards in the viewer's hand, in fan order.
List<PlayingCard> euchreTrumpCardsInHand(EuchreView view) {
  return [
    for (final handCard in view.hand)
      if (handCard.countsAsTrump) euchreWireCard(handCard.card),
  ].whereType<PlayingCard>().toList();
}
