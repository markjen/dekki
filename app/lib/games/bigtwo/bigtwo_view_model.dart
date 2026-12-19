import '../../api/gen/dekki/card/v1/big_two.pb.dart';
import '../../api/gen/dekki/card/v1/common.pb.dart' as wire;
import '../../api/gen/dekki/card/v1/table.pb.dart';
import '../../core/models/playing_card.dart';

/// Pure derivations over a [BigTwoView] for the Big Two table UI (#91).
///
/// These mirror the Rust module (`crates/games/bigtwo/src/combo.rs`,
/// `grouping.rs`, `order.rs`: combination classifier and comparator,
/// rank-pattern grouping, Big Two card order) so the adapter can render
/// the view without re-deciding the rules. Nothing here touches the
/// widget tree, so it is unit-testable on its own.
///
/// Seat numbering: the module numbers seats 0–3 (`BigTwoView`); the
/// session and the table framework number them 1–4, as in Euchre. The
/// service projection that delivers a live view alongside the session
/// (game-flow slice, #73) must assign session seats [bigtwoSessionSeat].
/// The adapter maps through [bigtwoSessionSeat]/[bigtwoViewSeat] at every
/// boundary and never mixes the two numberings.

/// The session seat (1–4) for a Big Two view seat (0–3).
int bigtwoSessionSeat(int viewSeat) => viewSeat + 1;

/// The Big Two view seat (0–3) for a session seat (1–4).
int bigtwoViewSeat(int sessionSeat) => sessionSeat - 1;

/// The [PlayingCard] for a wire [wire.Card], or null when out of range.
///
/// Mirrors `tablePlayingCard` in `features/table/table_private_hand.dart`;
/// kept local so this file stays widget-free.
PlayingCard? bigtwoWireCard(wire.Card card) {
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
wire.Card bigtwoPlayingCardToWire(PlayingCard card) {
  return wire.Card(
    rank: wire.Rank.valueOf(card.rank.index + wire.Rank.RANK_TWO.value)!,
    suit: wire.Suit.valueOf(card.suit.index + wire.Suit.SUIT_CLUBS.value)!,
  );
}

/// The [PlayingCard]s in a wire [wire.CardList], in Big Two order.
List<PlayingCard> bigtwoWireCards(wire.CardList list) {
  return PlayingCard.sortHand(
    list.cards.map(bigtwoWireCard).whereType<PlayingCard>(),
    HandSortOrder.bigTwoRank,
  );
}

/// Big Two single-card comparison key: rank first, then suit. `3♦` is 0,
/// `2♠` is 51. Mirrors `card_key` in `crates/games/bigtwo/src/order.rs`.
int bigtwoCardKey(PlayingCard card) {
  return card.rank.bigTwoOrder * 4 + card.suit.bigTwoOrder;
}

/// The kind of [cards] when they form a legal Big Two combination, or
/// null. Mirrors `classify_selection` in
/// `crates/games/bigtwo/src/combo.rs`: singles, pairs, triples and the
/// five-card hands; four-card plays and duplicates are never legal, and
/// the 2 never appears in a straight.
BigTwoCombination? bigtwoClassifySelection(Iterable<PlayingCard> cards) {
  final sorted = PlayingCard.sortHand(cards, HandSortOrder.bigTwoRank);
  for (var i = 1; i < sorted.length; i++) {
    if (sorted[i] == sorted[i - 1]) {
      return null;
    }
  }
  switch (sorted.length) {
    case 1:
      return BigTwoCombination.BIG_TWO_COMBINATION_SINGLE;
    case 2:
      return sorted[0].rank == sorted[1].rank
          ? BigTwoCombination.BIG_TWO_COMBINATION_PAIR
          : null;
    case 3:
      return sorted.every((card) => card.rank == sorted[0].rank)
          ? BigTwoCombination.BIG_TWO_COMBINATION_TRIPLE
          : null;
    case 5:
      return _classifyFive(sorted);
    default:
      return null;
  }
}

BigTwoCombination? _classifyFive(List<PlayingCard> sorted) {
  final ranks = sorted.map((card) => card.rank.bigTwoOrder).toList();
  final flush = sorted.every((card) => card.suit == sorted[0].suit);
  final straight = _isStraightRanks(ranks);
  if (straight && flush) {
    return BigTwoCombination.BIG_TWO_COMBINATION_STRAIGHT_FLUSH;
  }
  if (_rankWithCount(sorted, 4) != null) {
    return BigTwoCombination.BIG_TWO_COMBINATION_FOUR_OF_A_KIND;
  }
  if (_rankWithCount(sorted, 3) != null && _rankWithCount(sorted, 2) != null) {
    return BigTwoCombination.BIG_TWO_COMBINATION_FULL_HOUSE;
  }
  if (flush) {
    return BigTwoCombination.BIG_TWO_COMBINATION_FLUSH;
  }
  if (straight) {
    return BigTwoCombination.BIG_TWO_COMBINATION_STRAIGHT;
  }
  return null;
}

/// Whether five rank values form a legal straight: five distinct ranks,
/// consecutive, none of them a 2 (rank value 12).
bool _isStraightRanks(List<int> ranks) {
  if (ranks.length != 5) {
    return false;
  }
  return ranks[4] - ranks[0] == 4 &&
      ranks[4] <= 11 &&
      List.generate(4, (i) => ranks[i + 1] > ranks[i]).every((ok) => ok);
}

/// The rank appearing exactly [count] times in a sorted hand, if any.
CardRank? _rankWithCount(List<PlayingCard> sorted, int count) {
  var start = 0;
  while (start < sorted.length) {
    var end = start + 1;
    while (end < sorted.length && sorted[end].rank == sorted[start].rank) {
      end++;
    }
    if (end - start == count) {
      return sorted[start].rank;
    }
    start = end;
  }
  return null;
}

/// Five-card category, low to high: straight 1, flush 2, full house 3,
/// four of a kind 4, straight flush 5. Zero for 1-, 2- and 3-card
/// combinations. Matches `FiveCardCategory` in `spec/BigTwo.tla`.
int _fiveCardCategory(BigTwoCombination kind) {
  return switch (kind) {
    BigTwoCombination.BIG_TWO_COMBINATION_STRAIGHT => 1,
    BigTwoCombination.BIG_TWO_COMBINATION_FLUSH => 2,
    BigTwoCombination.BIG_TWO_COMBINATION_FULL_HOUSE => 3,
    BigTwoCombination.BIG_TWO_COMBINATION_FOUR_OF_A_KIND => 4,
    BigTwoCombination.BIG_TWO_COMBINATION_STRAIGHT_FLUSH => 5,
    _ => 0,
  };
}

/// The tie-break key within the category. Matches `FiveCardKey` (and
/// `MaxVal` for 1-, 2- and 3-card combinations) in `spec/BigTwo.tla`:
/// single, pair, triple, straight and straight flush use the highest
/// card's key; a flush uses the rank bitmask times 4 plus the suit; a
/// full house uses the triple's rank value; four of a kind uses the
/// four's rank value.
int _fiveCardKey(BigTwoCombination kind, List<PlayingCard> sorted) {
  switch (kind) {
    case BigTwoCombination.BIG_TWO_COMBINATION_FLUSH:
      final bitmask = sorted.fold(
        0,
        (mask, card) => mask | (1 << card.rank.bigTwoOrder),
      );
      return bitmask * 4 + sorted[0].suit.bigTwoOrder;
    case BigTwoCombination.BIG_TWO_COMBINATION_FULL_HOUSE:
      return _rankWithCount(sorted, 3)?.bigTwoOrder ?? 0;
    case BigTwoCombination.BIG_TWO_COMBINATION_FOUR_OF_A_KIND:
      return _rankWithCount(sorted, 4)?.bigTwoOrder ?? 0;
    default:
      return sorted
          .map(bigtwoCardKey)
          .fold(0, (max, key) => key > max ? key : max);
  }
}

/// Whether [next] strictly beats [current] as Big Two combinations:
/// same card count, and a higher category, or the same category with a
/// higher key. Mirrors `beats` in `crates/games/bigtwo/src/combo.rs`.
bool bigtwoBeats(Iterable<PlayingCard> next, Iterable<PlayingCard> current) {
  final nextKind = bigtwoClassifySelection(next);
  final currentKind = bigtwoClassifySelection(current);
  if (nextKind == null || currentKind == null) {
    return false;
  }
  final nextCards = PlayingCard.sortHand(next, HandSortOrder.bigTwoRank);
  final currentCards = PlayingCard.sortHand(current, HandSortOrder.bigTwoRank);
  if (nextCards.length != currentCards.length) {
    return false;
  }
  if (nextCards.length == 5) {
    final nextCategory = _fiveCardCategory(nextKind);
    final currentCategory = _fiveCardCategory(currentKind);
    if (nextCategory != currentCategory) {
      return nextCategory > currentCategory;
    }
    return _fiveCardKey(nextKind, nextCards) >
        _fiveCardKey(currentKind, currentCards);
  }
  return _fiveCardKey(nextKind, nextCards) >
      _fiveCardKey(currentKind, currentCards);
}

/// The plural of a rank for combination names: `3s`, `10s`, `Jacks`,
/// `Queens`, `Kings`, `Aces`, `2s`.
String _rankPlural(CardRank rank) {
  return switch (rank) {
    CardRank.jack => 'Jacks',
    CardRank.queen => 'Queens',
    CardRank.king => 'Kings',
    CardRank.ace => 'Aces',
    _ => '${rank.label}s',
  };
}

/// The low–high range of a straight, for example `8–Q`.
String _straightRange(List<PlayingCard> sorted) {
  return '${sorted.first.rank.label}–${sorted.last.rank.label}';
}

/// The display name of a combination: `Single K♣`, `Pair of 3s`,
/// `Straight 8–Q`, `Flush`, `Full house`, `Four of a kind`,
/// `Straight flush`. [cards] is sorted into Big Two order first.
String bigtwoCombinationLabel(
  BigTwoCombination kind,
  Iterable<PlayingCard> cards,
) {
  final sorted = PlayingCard.sortHand(cards, HandSortOrder.bigTwoRank);
  return switch (kind) {
    BigTwoCombination.BIG_TWO_COMBINATION_SINGLE =>
      sorted.isEmpty ? 'Single' : 'Single ${sorted.single.shortLabel}',
    BigTwoCombination.BIG_TWO_COMBINATION_PAIR =>
      sorted.isEmpty ? 'Pair' : 'Pair of ${_rankPlural(sorted.first.rank)}',
    BigTwoCombination.BIG_TWO_COMBINATION_TRIPLE =>
      sorted.isEmpty ? 'Triple' : 'Triple of ${_rankPlural(sorted.first.rank)}',
    BigTwoCombination.BIG_TWO_COMBINATION_STRAIGHT =>
      'Straight ${_straightRange(sorted)}',
    BigTwoCombination.BIG_TWO_COMBINATION_FLUSH => 'Flush',
    BigTwoCombination.BIG_TWO_COMBINATION_FULL_HOUSE => 'Full house',
    BigTwoCombination.BIG_TWO_COMBINATION_FOUR_OF_A_KIND => 'Four of a kind',
    BigTwoCombination.BIG_TWO_COMBINATION_STRAIGHT_FLUSH => 'Straight flush',
    _ => 'Combination',
  };
}

/// The Play button label for a combination: `Play A♥`, `Play pair of 3s`,
/// `Play straight 8–Q`, `Play flush`.
String bigtwoPlayLabel(BigTwoCombination kind, Iterable<PlayingCard> cards) {
  final sorted = PlayingCard.sortHand(cards, HandSortOrder.bigTwoRank);
  if (kind == BigTwoCombination.BIG_TWO_COMBINATION_SINGLE &&
      sorted.isNotEmpty) {
    return 'Play ${sorted.single.shortLabel}';
  }
  final label = bigtwoCombinationLabel(kind, sorted);
  return 'Play ${label[0].toLowerCase()}${label.substring(1)}';
}

/// The display name of a rank-pattern group: `Pair of 3s`,
/// `Straight · 8–Q`. Mirrors the mockup list
/// (`docs/ui-mockups/index.html`, `b2-groups`).
String bigtwoPatternGroupName(BigTwoPatternGroup group) {
  final first = group.options.isEmpty
      ? null
      : bigtwoWireCards(group.options.first);
  if (first == null || first.isEmpty) {
    return switch (group.kind) {
      BigTwoCombination.BIG_TWO_COMBINATION_PAIR => 'Pair',
      BigTwoCombination.BIG_TWO_COMBINATION_TRIPLE => 'Triple',
      BigTwoCombination.BIG_TWO_COMBINATION_FOUR_OF_A_KIND => 'Four of a kind',
      BigTwoCombination.BIG_TWO_COMBINATION_STRAIGHT => 'Straight',
      _ => 'Pattern',
    };
  }
  return switch (group.kind) {
    BigTwoCombination.BIG_TWO_COMBINATION_PAIR =>
      'Pair of ${_rankPlural(first.first.rank)}',
    BigTwoCombination.BIG_TWO_COMBINATION_TRIPLE =>
      'Triple of ${_rankPlural(first.first.rank)}',
    BigTwoCombination.BIG_TWO_COMBINATION_FOUR_OF_A_KIND =>
      'Four of ${_rankPlural(first.first.rank)}',
    BigTwoCombination.BIG_TWO_COMBINATION_STRAIGHT =>
      'Straight · ${_straightRange(first)}',
    _ => 'Pattern',
  };
}

/// The cards of a pattern group, from its first option, in Big Two order.
/// A straight with several options plays its first option when grouped;
/// the options label names the choice.
List<PlayingCard> bigtwoPatternGroupCards(BigTwoPatternGroup group) {
  if (group.options.isEmpty) {
    return const [];
  }
  return bigtwoWireCards(group.options.first);
}

/// The cards line for a pattern group: `3♦ 3♣`, or `8♥ or 8♠ · 9♦ 10♥
/// J♦ Q♣` when a straight has more than one way to play it. Mirrors the
/// mockup list (`docs/ui-mockups/index.html`, `b2-groups`).
String bigtwoPatternGroupCardsLabel(BigTwoPatternGroup group) {
  if (group.options.isEmpty) {
    return '';
  }
  final options = group.options
      .map(bigtwoWireCards)
      .where((cards) => cards.isNotEmpty)
      .toList();
  if (options.isEmpty) {
    return '';
  }
  if (options.length == 1) {
    return options.first.map((card) => card.shortLabel).join(' ');
  }
  final positions = <List<String>>[];
  for (var i = 0; i < options.first.length; i++) {
    final labels = <String>{
      for (final option in options)
        if (i < option.length) option[i].shortLabel,
    }.toList();
    positions.add(labels);
  }
  if (positions.length > 1 &&
      positions[0].length > 1 &&
      positions.skip(1).every((labels) => labels.length == 1)) {
    return '${positions[0].join(' or ')} · '
        '${positions.skip(1).map((labels) => labels.single).join(' ')}';
  }
  return positions
      .map((labels) => labels.length == 1 ? labels.single : labels.join(' or '))
      .join(' ');
}

/// Applies toggling [toggleIndex] to the grouped set, enforcing "one
/// card, one group" (`docs/ui-design.md`): grouping a group drops any
/// grouped group sharing a card with it — the earlier group is dropped,
/// never split. Toggling a grouped group off just removes it. An
/// out-of-range index leaves the set unchanged.
Set<int> bigtwoApplyGrouping(
  Set<int> grouped,
  int toggleIndex,
  List<BigTwoPatternGroup> groups,
) {
  if (toggleIndex < 0 || toggleIndex >= groups.length) {
    return Set.of(grouped);
  }
  if (grouped.contains(toggleIndex)) {
    return Set.of(grouped)..remove(toggleIndex);
  }
  final chosen = bigtwoPatternGroupCards(groups[toggleIndex]).toSet();
  final next = {
    for (final index in grouped)
      if (index >= 0 &&
          index < groups.length &&
          bigtwoPatternGroupCards(groups[index])
              .toSet()
              .intersection(chosen)
              .isEmpty)
        index,
  }..add(toggleIndex);
  return next;
}

/// The grouped groups' cards, in Big Two order: the pending play when
/// the fan selection is empty.
List<PlayingCard> bigtwoGroupedCards(
  Set<int> grouped,
  List<BigTwoPatternGroup> groups,
) {
  final cards = <PlayingCard>{
    for (final index in grouped)
      if (index >= 0 && index < groups.length)
        ...bigtwoPatternGroupCards(groups[index]),
  };
  return PlayingCard.sortHand(cards, HandSortOrder.bigTwoRank);
}

/// The session seat (1–4) of the viewer, or 0 when the viewer is not
/// seated.
int bigtwoViewerSeat(SessionView session) {
  for (final member in session.members) {
    if (member.memberId == session.viewerMemberId && member.hasSeatNumber()) {
      return member.seatNumber;
    }
  }
  return 0;
}

/// The display name of the member on a Big Two view seat (0–3), or null
/// when no member sits there.
String? bigtwoNameOnSeat(SessionView session, int viewSeat) {
  final sessionSeat = bigtwoSessionSeat(viewSeat);
  for (final member in session.members) {
    if (member.hasSeatNumber() && member.seatNumber == sessionSeat) {
      return member.displayName;
    }
  }
  return null;
}

/// The member id of the member on a Big Two view seat (0–3), or null
/// when no member sits there.
String? bigtwoMemberIdOnSeat(SessionView session, int viewSeat) {
  final sessionSeat = bigtwoSessionSeat(viewSeat);
  for (final member in session.members) {
    if (member.hasSeatNumber() && member.seatNumber == sessionSeat) {
      return member.memberId;
    }
  }
  return null;
}

/// Whether a computer player holds a Big Two view seat (0–3) (#1564):
/// the seat is listed in `SessionView.computer_seats` and no member
/// sits there. A member seated at the same number wins over a stale
/// computer-seat entry, as in the lobby.
bool bigtwoIsComputerSeat(SessionView session, int viewSeat) {
  return bigtwoNameOnSeat(session, viewSeat) == null &&
      session.computerSeats.contains(bigtwoSessionSeat(viewSeat));
}

/// The name for a Big Two view seat held by someone other than the
/// viewer: the display name, `Seat N · Computer` for a computer
/// player (#1564, matching the lobby marking), `Seat N` when empty.
String _bigtwoOtherSeatName(SessionView session, int viewSeat) {
  final name = bigtwoNameOnSeat(session, viewSeat);
  if (name != null) {
    return name;
  }
  final sessionSeat = bigtwoSessionSeat(viewSeat);
  return bigtwoIsComputerSeat(session, viewSeat)
      ? 'Seat $sessionSeat · Computer'
      : 'Seat $sessionSeat';
}

/// The viewer-relative name for a Big Two view seat: `You` for the
/// viewer's own seat, the display name otherwise,
/// `Seat N · Computer` for a computer player, `Seat N` when empty.
String bigtwoSeatName(SessionView session, int viewSeat) {
  final viewerSeat = bigtwoViewerSeat(session);
  if (viewerSeat != 0 && bigtwoViewSeat(viewerSeat) == viewSeat) {
    return 'You';
  }
  return _bigtwoOtherSeatName(session, viewSeat);
}

/// The possessive for a Big Two view seat in the lead-reset line: `your`
/// for the viewer, `Priya's` for a member,
/// `the computer in seat N's` for a computer player (#1564).
String bigtwoPossessive(SessionView session, int viewSeat) {
  final viewerSeat = bigtwoViewerSeat(session);
  if (viewerSeat != 0 && bigtwoViewSeat(viewerSeat) == viewSeat) {
    return 'your';
  }
  final name = bigtwoNameOnSeat(session, viewSeat);
  if (name != null) {
    return "$name's";
  }
  return bigtwoIsComputerSeat(session, viewSeat)
      ? "the computer in seat ${bigtwoSessionSeat(viewSeat)}'s"
      : 'their';
}

/// Cards left in a Big Two view seat's hand, or 0 when the view does not
/// carry a count for it.
int bigtwoCardsLeftForSeat(BigTwoView view, int viewSeat) {
  if (viewSeat < 0 || viewSeat >= view.cardsLeft.length) {
    return 0;
  }
  return view.cardsLeft[viewSeat];
}

/// The ordinal for a finishing position: `1st`, `2nd`, `3rd`, `4th`.
String bigtwoFinishPlace(int position) {
  return switch (position) {
    1 => '1st',
    2 => '2nd',
    3 => '3rd',
    _ => '${position}th',
  };
}

/// The passed-players line for the centre: `Sam passed`,
/// `Sam and Jo passed`, `Seat 2 · Computer passed` for a computer
/// player (#1564), or null when nobody has passed on the current
/// combination.
String? bigtwoPassedLine(SessionView session, BigTwoView view) {
  final names = [
    for (final seat in view.passedSeats) _bigtwoOtherSeatName(session, seat),
  ];
  if (names.isEmpty) {
    return null;
  }
  if (names.length == 1) {
    return '${names.single} passed';
  }
  if (names.length == 2) {
    return '${names[0]} and ${names[1]} passed';
  }
  return '${names.sublist(0, names.length - 1).join(', ')}'
      ' and ${names.last} passed';
}
