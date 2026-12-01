import '../../api/gen/dekki/card/v1/common.pb.dart' as wire;
import '../../api/gen/dekki/card/v1/holdem.pb.dart';
import '../../api/gen/dekki/card/v1/table.pb.dart';
import '../../core/models/playing_card.dart';

/// Pure derivations over a [HoldEmView] for the Hold'em table UI (#90).
///
/// These mirror the module's view (`crates/games/holdem`, #79) so the
/// adapter can render the view without re-deciding the rules. Nothing here
/// touches the widget tree, so it is unit-testable on its own.
///
/// The amount math here is display-only: every range comes from the
/// server's [HoldEmView.legalActions]. The client never computes legality
/// beyond that range — an amount outside it cannot submit.
///
/// Known view gaps (need #79 view fields; the UI infers what it can and
/// says so where it cannot):
/// - The view carries no folded-seat list. A seat is shown as folded when
///   it is ineligible for every pot and either committed chips on the
///   current street, the hand is at showdown (where every contender
///   still in is eligible, and mucked contenders still carry a reveal),
///   or it was eligible for a pot earlier in this hand: mid-hand a live
///   seat never loses eligibility without folding — contributions only
///   grow, and the virtually returned uncalled excess never empties a
///   live seat's eligibility — so eligibility lost mid-hand is a fold.
///   A fold is still invisible when the client's first view of the hand
///   is already after it (no earlier eligibility seen); that needs a
///   `folded_seats` field from #79.
/// - The view carries no per-pot winners, no per-player total hand
///   contributions and no uncalled-excess refund. A pot's winners are
///   attributed only when the view determines them exactly: the
///   [holdemPotShares] solver attributes forced shares from pot amounts,
///   eligibility and awards, and attributes nothing when the view leaves
///   the split undetermined. Refund pots (no eligible seats: the refund
///   went to a folded sole contributor) are never attributed — the view
///   does not say which pot refunded to whom. Awards and reveals are
///   always shown in full alongside the pots.
/// - Street commitments are current-street only, so "bet this street"
///   is exact but "in this hand" is not shown; total hand contributions
///   need a #79 view field.

/// The [CardSuit] for a wire [wire.Suit], or null when unspecified.
CardSuit? holdemWireSuit(wire.Suit suit) {
  final index = suit.value - wire.Suit.SUIT_CLUBS.value;
  if (index < 0 || index >= CardSuit.values.length) {
    return null;
  }
  return CardSuit.values[index];
}

/// The [PlayingCard] for a wire [wire.Card], or null when out of range.
PlayingCard? holdemWireCard(wire.Card card) {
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

/// The viewer's seat number (1-based), or 0 when the viewer is not seated.
int holdemViewerSeat(SessionView session) {
  for (final member in session.members) {
    if (member.memberId == session.viewerMemberId && member.hasSeatNumber()) {
      return member.seatNumber;
    }
  }
  return 0;
}

/// The display name of the member on [seat], or null when no member sits
/// there.
String? holdemNameOnSeat(SessionView session, int seat) {
  for (final member in session.members) {
    if (member.hasSeatNumber() && member.seatNumber == seat) {
      return member.displayName;
    }
  }
  return null;
}

/// The member id of the member on [seat], or null when no member sits
/// there.
String? holdemMemberIdOnSeat(SessionView session, int seat) {
  for (final member in session.members) {
    if (member.hasSeatNumber() && member.seatNumber == seat) {
      return member.memberId;
    }
  }
  return null;
}

/// The member with [memberId], or null when they are not at the table.
MemberView? holdemMember(SessionView session, String memberId) {
  for (final member in session.members) {
    if (member.memberId == memberId) {
      return member;
    }
  }
  return null;
}

/// The member's seat number (1-based), or 0 when they are not seated.
int holdemSeatOfMember(SessionView session, String memberId) {
  return holdemMember(session, memberId)?.seatNumber ?? 0;
}

/// The member's stack in chips, or 0 when they are not at the table.
int holdemStackOf(SessionView session, String memberId) {
  return holdemMember(session, memberId)?.stack.toInt() ?? 0;
}

/// The member's current-street commitment in chips, or 0 when none.
int holdemCommitmentOf(HoldEmView view, String memberId) {
  for (final commitment in view.streetCommitments) {
    if (commitment.memberId == memberId) {
      return commitment.amount.toInt();
    }
  }
  return 0;
}

/// Total chips in all pots.
int holdemPotTotal(HoldEmView view) {
  return view.pots.fold(0, (sum, pot) => sum + pot.amount.toInt());
}

/// Whether [memberId] can win [pot]: their id is in its eligibility list.
bool holdemPotEligible(Pot pot, String memberId) {
  return pot.eligibleMemberIds.contains(memberId);
}

/// Whether [memberId] can win any pot.
bool holdemIsEligible(HoldEmView view, String memberId) {
  return view.pots.any((pot) => holdemPotEligible(pot, memberId));
}

/// Whether [memberId] has folded, as far as the view can tell (see the
/// file doc comment). Folded players keep their committed chips in the
/// pots but lose eligibility for all of them.
///
/// [everEligible] is the set of member ids seen eligible for a pot
/// earlier in this hand (the adapter accumulates it across views of
/// the same hand). A seat in it that is eligible for no pot now has
/// folded, even with no current-street commitment: mid-hand a live
/// seat never loses eligibility without folding. A seat never seen
/// eligible — a fold before the client's first view of the hand, or a
/// seat never dealt in — still reads as in.
bool holdemIsFolded(
  SessionView session,
  HoldEmView view,
  String memberId, {
  Set<String> everEligible = const {},
}) {
  if (view.pots.isEmpty || holdemIsEligible(view, memberId)) {
    return false;
  }
  if (holdemCommitmentOf(view, memberId) > 0) {
    return true;
  }
  // At showdown every contender still in is eligible and carries a
  // reveal (shown or mucked), so an ineligible seat with no reveal has
  // folded.
  if (view.phase == HoldEmPhase.HOLD_EM_PHASE_SHOWDOWN ||
      view.phase == HoldEmPhase.HOLD_EM_PHASE_COMPLETE) {
    final seat = holdemSeatOfMember(session, memberId);
    return !view.reveals.any((reveal) => reveal.seat == seat);
  }
  return everEligible.contains(memberId);
}

/// Whether [memberId] is all-in: out of chips, committed this street,
/// and still eligible for a pot.
bool holdemIsAllIn(SessionView session, HoldEmView view, String memberId) {
  return holdemStackOf(session, memberId) == 0 &&
      holdemCommitmentOf(view, memberId) > 0 &&
      holdemIsEligible(view, memberId);
}

/// The pot names [memberId] can win, in pot order: `Main pot`,
/// `Side pot 1`, … Returns an empty list when they can win nothing.
List<String> holdemPotsWonBy(HoldEmView view, String memberId) {
  final names = <String>[];
  for (var i = 0; i < view.pots.length; i++) {
    if (holdemPotEligible(view.pots[i], memberId)) {
      names.add(i == 0 ? 'Main pot' : 'Side pot $i');
    }
  }
  return names;
}

/// The street label for a phase: `Preflop`, `Flop`, `Turn`, `River`,
/// `Showdown`, `Hand complete`, or `Waiting` when unspecified.
String holdemPhaseLabel(HoldEmPhase phase) {
  return switch (phase) {
    HoldEmPhase.HOLD_EM_PHASE_PREFLOP => 'Preflop',
    HoldEmPhase.HOLD_EM_PHASE_FLOP => 'Flop',
    HoldEmPhase.HOLD_EM_PHASE_TURN => 'Turn',
    HoldEmPhase.HOLD_EM_PHASE_RIVER => 'River',
    HoldEmPhase.HOLD_EM_PHASE_SHOWDOWN => 'Showdown',
    HoldEmPhase.HOLD_EM_PHASE_COMPLETE => 'Hand complete',
    _ => 'Waiting',
  };
}

/// Whether [action] is among the viewer's legal actions.
bool holdemHasAction(HoldEmView view, HoldEmLegalAction_Action action) {
  return view.legalActions.any((legal) => legal.whichAction() == action);
}

/// The additional chips a call costs the viewer, or null when calling
/// is not a legal action. Zero means the call is free — the viewer
/// checks instead.
int? holdemCallAmount(HoldEmView view) {
  for (final legal in view.legalActions) {
    if (legal.whichAction() == HoldEmLegalAction_Action.call) {
      return legal.call.additionalChips.toInt();
    }
  }
  return null;
}

/// The server's legal wager range as cumulative street totals, or null
/// when no wager or all-in is legal.
///
/// `min`/`max` come from the wager option; when only an all-in is
/// legal, both are the all-in street total. `allIn` is the all-in
/// street total when the server offers one.
typedef HoldemWagerRange = ({int min, int max, int? allIn});

HoldemWagerRange? holdemWagerRange(HoldEmView view) {
  int? min;
  int? max;
  int? allIn;
  for (final legal in view.legalActions) {
    switch (legal.whichAction()) {
      case HoldEmLegalAction_Action.wager:
        min = legal.wager.minStreetTotal.toInt();
        max = legal.wager.maxStreetTotal.toInt();
      case HoldEmLegalAction_Action.allIn:
        allIn = legal.allIn.streetTotal.toInt();
      default:
        break;
    }
  }
  if (min == null && allIn == null) {
    return null;
  }
  return (min: min ?? allIn!, max: max ?? allIn!, allIn: allIn);
}

/// Whether [target] is inside the server's legal wager range.
/// Display-only gate: the panel submits only amounts that pass this.
bool holdemAmountLegal(HoldemWagerRange range, int target) {
  return target >= range.min && target <= range.max;
}

/// Chips [target] adds on top of the viewer's current-street
/// commitment. Display-only.
int holdemAdds(int target, int ownCommitment) {
  return target - ownCommitment;
}

/// The viewer's stack after wagering to [target]. Display-only.
int holdemStackAfter(int stack, int target, int ownCommitment) {
  return stack - holdemAdds(target, ownCommitment);
}

/// A pot-sized raise target, per the mockup: call, then raise the pot
/// that would result. Clamped to the server's range for the quick
/// amount; clamping never makes an illegal amount submittable, it only
/// picks which legal amount the quick button sets. Display-only.
int holdemPotRaiseTarget(
  HoldEmView view,
  HoldemWagerRange range,
  int callAmount,
) {
  final target = view.currentBet.toInt() + holdemPotTotal(view) + callAmount;
  return target.clamp(range.min, range.max);
}

/// The reveal for [seat], or null when the seat did not reach showdown
/// or folded.
HoldEmReveal? holdemRevealForSeat(HoldEmView view, int seat) {
  for (final reveal in view.reveals) {
    if (reveal.seat == seat) {
      return reveal;
    }
  }
  return null;
}

/// The settlement award for [seat], or null when the seat won nothing.
HoldEmAward? holdemAwardForSeat(HoldEmView view, int seat) {
  for (final award in view.awards) {
    if (award.seat == seat) {
      return award;
    }
  }
  return null;
}

/// The forced shares of [potIndex] won by each seat, given
/// [memberIdOfSeat] mapping award seats to member ids. Attribution is
/// exact only: a share is listed only when pot amounts, eligibility
/// and awards force it, so the returned shares never invent a winner.
///
/// The solver works from what the settlement model guarantees — every
/// pot is paid in full to its eligible winners (a lone contributor's
/// uncalled excess refunds to them, and refunds are included in the
/// awards), so the awards sum to the pots — and propagates the two
/// forced moves to a fixpoint:
/// - a pot whose only remaining eligible winner takes the whole of
///   what is left of it (their remaining award covers it);
/// - a winner with only one pot left to draw from takes what they are
///   still owed from it.
///
/// A pot with no eligible seats is a refund to a folded sole
/// contributor: the view does not say which pot refunded to whom, so
/// it is never attributed and its amount never enters the solver.
/// When the awards do not sum to the pots the view is inconsistent
/// with the model (for example awards not yet populated) and nothing
/// is attributed. A zero award wins nothing and is ignored.
///
/// Returns an empty list when the winners cannot be attributed from
/// the view — the caller shows the pot without a winner line rather
/// than guessing.
List<({int seat, int amount})> holdemPotShares(
  HoldEmView view,
  int potIndex,
  String? Function(int seat) memberIdOfSeat,
) {
  if (potIndex < 0 || potIndex >= view.pots.length) {
    return const [];
  }
  // Awards by member id, positive amounts only; seats with no award
  // (or a zero one) won nothing.
  final awardByMember = <String, int>{};
  final seatByMember = <String, int>{};
  for (final award in view.awards) {
    final amount = award.amount.toInt();
    if (amount <= 0) {
      continue;
    }
    final memberId = memberIdOfSeat(award.seat);
    if (memberId == null) {
      continue;
    }
    awardByMember[memberId] = (awardByMember[memberId] ?? 0) + amount;
    seatByMember[memberId] = award.seat;
  }
  final potTotal = view.pots.fold(0, (sum, pot) => sum + pot.amount.toInt());
  final awardTotal = awardByMember.values.fold(
    0,
    (sum, amount) => sum + amount,
  );
  if (awardTotal != potTotal) {
    // Inconsistent with the settlement model: attribute nothing
    // rather than a share the view does not determine.
    return const [];
  }
  // Pots with no eligible seats are refunds; they pay a folded sole
  // contributor the view does not name, so they never attribute.
  final potRemaining = [
    for (final pot in view.pots)
      pot.eligibleMemberIds.isEmpty ? 0 : pot.amount.toInt(),
  ];
  final awardRemaining = Map<String, int>.of(awardByMember);
  // (pot index, seat) -> forced share.
  final shares = <(int, int), int>{};
  void take(int pot, String memberId, int amount) {
    if (amount <= 0) {
      return;
    }
    potRemaining[pot] -= amount;
    awardRemaining[memberId] = awardRemaining[memberId]! - amount;
    final seat = seatByMember[memberId]!;
    final key = (pot, seat);
    shares[key] = (shares[key] ?? 0) + amount;
  }

  var progress = true;
  while (progress) {
    progress = false;
    for (var i = 0; i < view.pots.length; i++) {
      if (potRemaining[i] <= 0) {
        continue;
      }
      final candidates = [
        for (final memberId in view.pots[i].eligibleMemberIds)
          if ((awardRemaining[memberId] ?? 0) > 0) memberId,
      ];
      if (candidates.length != 1) {
        continue;
      }
      final memberId = candidates.single;
      if (awardRemaining[memberId]! < potRemaining[i]) {
        // The pot cannot be paid in full to this seat alone, and
        // another eligible winner may still take part of it: not
        // forced, so leave the pot for the other move.
        continue;
      }
      take(i, memberId, potRemaining[i]);
      progress = true;
    }
    for (final memberId in awardRemaining.keys.toList()) {
      final owed = awardRemaining[memberId]!;
      if (owed <= 0) {
        continue;
      }
      final available = [
        for (var i = 0; i < view.pots.length; i++)
          if (potRemaining[i] > 0 && holdemPotEligible(view.pots[i], memberId))
            i,
      ];
      if (available.length != 1) {
        continue;
      }
      final pot = available.single;
      if (owed > potRemaining[pot]) {
        // More owed than this, their only remaining pot, holds:
        // inconsistent with the model, so attribute nothing more
        // for this seat.
        continue;
      }
      take(pot, memberId, owed);
      progress = true;
    }
  }
  final result = [
    for (final entry in shares.entries)
      if (entry.key.$1 == potIndex) (seat: entry.key.$2, amount: entry.value),
  ];
  result.sort((a, b) => a.seat.compareTo(b.seat));
  return result;
}

/// The member whose street commitment equals the current bet, when
/// exactly one other member (not [viewerMemberId]) holds that level:
/// the raiser named in a "table changed" notice. Returns null when the
/// raiser cannot be identified from the view.
({String name, int amount})? holdemStaleRaiser(
  SessionView session,
  HoldEmView view,
) {
  final currentBet = view.currentBet.toInt();
  if (currentBet <= 0) {
    return null;
  }
  final raisers = [
    for (final commitment in view.streetCommitments)
      if (commitment.amount.toInt() == currentBet &&
          commitment.memberId != session.viewerMemberId)
        commitment.memberId,
  ];
  if (raisers.length != 1) {
    return null;
  }
  final member = holdemMember(session, raisers.single);
  if (member == null) {
    return null;
  }
  return (name: member.displayName, amount: currentBet);
}

/// The wire [wire.Card] for a [PlayingCard], for building test views.
wire.Card holdemPlayingCardToWire(PlayingCard card) {
  return wire.Card(
    rank: wire.Rank.valueOf(card.rank.index + wire.Rank.RANK_TWO.value)!,
    suit: wire.Suit.valueOf(card.suit.index + wire.Suit.SUIT_CLUBS.value)!,
  );
}
