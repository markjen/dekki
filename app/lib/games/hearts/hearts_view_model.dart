import '../../api/gen/dekki/card/v1/common.pb.dart' as wire;
import '../../api/gen/dekki/card/v1/hearts.pb.dart';
import '../../api/gen/dekki/card/v1/table.pb.dart';
import '../../core/models/playing_card.dart';

/// Pure derivations over a [HeartsView] for the Hearts table UI (#89).
///
/// These mirror the Rust module's helpers (`crates/games/hearts/src`:
/// fixed four seats, clockwise seat order, the pass rotation in
/// `docs/rules/hearts.md`, and the no-trump trick winner in
/// `rules.rs`) so the adapter can render the view without re-deciding
/// the rules. Nothing here touches the widget tree, so it is
/// unit-testable on its own. The per-card explanations come straight
/// from the view's `card_legality`, which the engine fills in from
/// `crates/games/hearts/src/state.rs` (`explain`).

/// The next seat clockwise from [seat].
int heartsNextSeat(int seat) => seat % 4 + 1;

/// The previous seat clockwise from [seat].
int heartsPrevSeat(int seat) => (seat + 2) % 4 + 1;

/// The seat opposite [seat].
int heartsOppositeSeat(int seat) => seat <= 2 ? seat + 2 : seat - 2;

/// The seat [viewerSeat] passes to under [direction], or null on a hold
/// hand (or an unspecified direction), where there is no pass.
int? heartsPassTargetSeat(int viewerSeat, HeartsPassDirection direction) {
  return switch (direction) {
    HeartsPassDirection.HEARTS_PASS_DIRECTION_LEFT => heartsNextSeat(
      viewerSeat,
    ),
    HeartsPassDirection.HEARTS_PASS_DIRECTION_RIGHT => heartsPrevSeat(
      viewerSeat,
    ),
    HeartsPassDirection.HEARTS_PASS_DIRECTION_ACROSS => heartsOppositeSeat(
      viewerSeat,
    ),
    _ => null,
  };
}

/// The plain-language direction word for [direction]: left / right /
/// across / hold.
String heartsPassDirectionName(HeartsPassDirection direction) {
  return switch (direction) {
    HeartsPassDirection.HEARTS_PASS_DIRECTION_LEFT => 'left',
    HeartsPassDirection.HEARTS_PASS_DIRECTION_RIGHT => 'right',
    HeartsPassDirection.HEARTS_PASS_DIRECTION_ACROSS => 'across',
    HeartsPassDirection.HEARTS_PASS_DIRECTION_HOLD => 'hold',
    _ => 'hold',
  };
}

/// The [CardSuit] for a wire [wire.Suit], or null when unspecified.
CardSuit? heartsWireSuit(wire.Suit suit) {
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
PlayingCard? heartsWireCard(wire.Card card) {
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
wire.Card heartsPlayingCardToWire(PlayingCard card) {
  return wire.Card(
    rank: wire.Rank.valueOf(card.rank.index + wire.Rank.RANK_TWO.value)!,
    suit: wire.Suit.valueOf(card.suit.index + wire.Suit.SUIT_CLUBS.value)!,
  );
}

/// The display name of the member on [seat], or null when no member sits
/// there.
String? heartsNameOnSeat(SessionView session, int seat) {
  for (final member in session.members) {
    if (member.hasSeatNumber() && member.seatNumber == seat) {
      return member.displayName;
    }
  }
  return null;
}

/// The member id of the member on [seat], or null when no member sits
/// there.
String? heartsMemberIdOnSeat(SessionView session, int seat) {
  for (final member in session.members) {
    if (member.hasSeatNumber() && member.seatNumber == seat) {
      return member.memberId;
    }
  }
  return null;
}

/// Whether [seat] is held by a computer player (#1563).
///
/// Computer seats hold no member, so [heartsNameOnSeat] cannot name
/// them; the session lists them in `computer_seats` instead. A member
/// seated at the same number wins, mirroring the lobby marking: the
/// seat is then a human seat, whatever a stale list says.
bool heartsIsComputerSeat(SessionView session, int seat) {
  return heartsNameOnSeat(session, seat) == null &&
      session.computerSeats.contains(seat);
}

/// One play of the current trick, attributed to its seat.
typedef HeartsTrickPlay = ({int seat, PlayingCard card});

/// The current trick's plays in play order, attributed to seats.
///
/// Unlike Euchre, the Hearts view carries the seat with each trick
/// card, so this is a straight conversion.
List<HeartsTrickPlay> heartsTrickPlays(HeartsView view) {
  return [
    for (final play in view.trick)
      if (heartsWireCard(play.card) case final card?)
        (seat: play.seat, card: card),
  ];
}

/// The suit led in the current trick, or null when the trick is empty.
CardSuit? heartsLedSuit(HeartsView view) {
  final plays = heartsTrickPlays(view);
  if (plays.isEmpty) {
    return null;
  }
  return plays.first.card.suit;
}

/// The seat winning the trick in [plays] — the highest card of the led
/// suit wins; there is no trump in Hearts — or 0 when the trick is
/// empty.
int heartsTrickWinnerSeat(List<HeartsTrickPlay> plays) {
  if (plays.isEmpty) {
    return 0;
  }
  final led = plays.first.card.suit;
  var best = plays.first;
  for (final play in plays.skip(1)) {
    if (play.card.suit == led && play.card.rank.index > best.card.rank.index) {
      best = play;
    }
  }
  return best.seat;
}

/// The cards the viewer may legally play now, from the view's
/// per-card legality.
Set<PlayingCard> heartsLegalCards(HeartsView view) {
  final legal = <PlayingCard>{};
  for (final entry in view.cardLegality) {
    final card = heartsWireCard(entry.card);
    if (entry.legal && card != null) {
      legal.add(card);
    }
  }
  return legal;
}

/// The module's explanation for why [card] may not be played, or null
/// when the card is legal (or the view carries no legality for it).
String? heartsIllegalExplanation(HeartsView view, PlayingCard card) {
  for (final entry in view.cardLegality) {
    if (heartsWireCard(entry.card) == card) {
      if (entry.legal) {
        return null;
      }
      return entry.explanation.isNotEmpty ? entry.explanation : null;
    }
  }
  return null;
}

/// Whether [card] is a point card: a heart, or the queen of spades.
bool heartsIsPointCard(PlayingCard card) {
  return card.suit == CardSuit.hearts ||
      (card.rank == CardRank.queen && card.suit == CardSuit.spades);
}

/// Cards left in [seat]'s hand.
///
/// The viewer's own hand length is authoritative where the view
/// carries it; other seats report through `hand_sizes`. The fallback
/// (a view without sizes) sheds one card per completed trick, plus one
/// more for a card played to the current trick.
int heartsCardsLeftForSeat(
  HeartsView view,
  int seat, {
  required int viewerSeat,
}) {
  if (seat == viewerSeat) {
    return view.hand.length;
  }
  if (seat >= 1 && seat <= view.handSizes.length) {
    return view.handSizes[seat - 1];
  }
  final completed = view.trickNumber > 0 ? view.trickNumber - 1 : 0;
  final played = heartsTrickPlays(view).any((play) => play.seat == seat);
  return 13 - completed - (played ? 1 : 0);
}

/// The match target score, defaulting to 100 when the view carries 0
/// (`docs/rules/hearts.md`: the match target defaults to 100).
int heartsTargetScore(HeartsView view) {
  return view.targetScore == 0 ? 100 : view.targetScore;
}
