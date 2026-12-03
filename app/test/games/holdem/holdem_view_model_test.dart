import 'package:dekki/api/gen/dekki/card/v1/holdem.pb.dart';
import 'package:dekki/games/holdem/holdem_view_model.dart';
import 'package:fixnum/fixnum.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:protobuf/protobuf.dart';

import 'holdem_test_fakes.dart';

void main() {
  group('wager range', () {
    test('comes from the server legal actions', () {
      final view = holdemYourTurnScenario().view;
      final range = holdemWagerRange(view);
      expect(range, isNotNull);
      expect(range!.min, 60);
      expect(range.max, 760);
      expect(range.allIn, 760);
    });

    test('is null when no wager or all-in is legal', () {
      expect(holdemWagerRange(holdemTableScenario().view), isNull);
    });

    test('is the all-in total when only an all-in is legal', () {
      final scenario = holdemYourTurnScenario();
      final view = scenario.view.deepCopy()
        ..legalActions.clear()
        ..legalActions.add(
          HoldEmLegalAction(allIn: AllInOption(streetTotal: Int64(300))),
        );
      final range = holdemWagerRange(view);
      expect(range, (min: 300, max: 300, allIn: 300));
    });

    test('amount legality is the server range, nothing more', () {
      const range = (min: 60, max: 760, allIn: 760);
      expect(holdemAmountLegal(range, 59), isFalse);
      expect(holdemAmountLegal(range, 60), isTrue);
      expect(holdemAmountLegal(range, 760), isTrue);
      expect(holdemAmountLegal(range, 761), isFalse);
    });
  });

  group('call and check', () {
    test('call amount is the additional chips', () {
      expect(holdemCallAmount(holdemYourTurnScenario().view), 30);
    });

    test('check is offered when the server lists it', () {
      final view = holdemCheckScenario().view;
      expect(holdemHasAction(view, HoldEmLegalAction_Action.check_1), isTrue);
      expect(holdemCallAmount(view), isNull);
    });
  });

  group('display-only amount math', () {
    test('adds and stack after', () {
      expect(holdemAdds(120, 0), 120);
      expect(holdemStackAfter(760, 120, 0), 640);
      expect(holdemAdds(120, 30), 90);
      expect(holdemStackAfter(760, 120, 30), 670);
    });

    test('pot-sized raise is call then raise the resulting pot', () {
      // Mockup he-bet: pot 210, call 30, bet 30 → pot raise 270.
      final scenario = holdemYourTurnScenario();
      final view = scenario.view.deepCopy()
        ..pots.clear()
        ..pots.add(Pot(amount: Int64(210), eligibleMemberIds: []));
      final range = holdemWagerRange(view)!;
      expect(holdemPotRaiseTarget(view, range, 30), 270);
    });

    test('pot-sized raise clamps to the server range', () {
      final view = holdemYourTurnScenario().view;
      final range = holdemWagerRange(view)!;
      // Pot 180 + call 30 + bet 30 = 240, inside the range.
      expect(holdemPotRaiseTarget(view, range, 30), 240);
    });
  });

  group('pots and seats', () {
    test('pot total sums the pots', () {
      expect(holdemPotTotal(holdemSidePotsScenario().view), 1695);
    });

    test('folded is pot-ineligible with a street commitment', () {
      final scenario = holdemTableScenario();
      expect(holdemIsFolded(scenario.session, scenario.view, 'jo'), isTrue);
      expect(holdemIsFolded(scenario.session, scenario.view, 'priya'), isFalse);
    });

    test('a seat that folded without committing reads as still in', () {
      // The view carries no folded-seat list: without a current-street
      // commitment — and no earlier view of the hand — the fold is
      // invisible until showdown.
      final scenario = holdemTableScenario();
      final view = scenario.view.deepCopy()..streetCommitments.clear();
      expect(holdemIsFolded(scenario.session, view, 'jo'), isFalse);
    });

    test('a seat eligible earlier in the hand reads as folded', () {
      // Jo was eligible for the pot in an earlier view of this hand
      // and is eligible for no pot now: mid-hand only a fold removes
      // eligibility, even with no current-street commitment.
      final scenario = holdemTableScenario();
      final view = scenario.view.deepCopy()..streetCommitments.clear();
      expect(
        holdemIsFolded(scenario.session, view, 'jo', everEligible: {'jo'}),
        isTrue,
      );
      expect(
        holdemIsFolded(scenario.session, view, 'priya', everEligible: {'jo'}),
        isFalse,
      );
    });

    test('a seat never seen eligible is not marked folded', () {
      // A seat the client never saw eligible — a fold before its
      // first view of the hand, or a seat never dealt in — still
      // reads as in, even when other seats were eligible.
      final scenario = holdemTableScenario();
      final view = scenario.view.deepCopy()..streetCommitments.clear();
      expect(
        holdemIsFolded(
          scenario.session,
          view,
          'jo',
          everEligible: {'priya', 'sam'},
        ),
        isFalse,
      );
    });

    test('at showdown an ineligible seat with no reveal has folded', () {
      final scenario = holdemShowdownScenario();
      expect(holdemIsFolded(scenario.session, scenario.view, 'mia'), isTrue);
      expect(holdemIsFolded(scenario.session, scenario.view, 'priya'), isFalse);
    });

    test('all-in is out of chips, committed and eligible', () {
      final scenario = holdemSidePotsScenario();
      expect(holdemIsAllIn(scenario.session, scenario.view, 'mia'), isTrue);
      expect(holdemIsAllIn(scenario.session, scenario.view, 'priya'), isFalse);
    });

    test('pots a seat can win', () {
      final view = holdemSidePotsScenario().view;
      expect(holdemPotsWonBy(view, 'mia'), ['Main pot']);
      expect(holdemPotsWonBy(view, 'priya'), ['Main pot', 'Side pot 1']);
      expect(holdemPotsWonBy(view, 'sam'), isEmpty);
    });
  });

  group('showdown attribution', () {
    test('single pot: every award seat won it', () {
      final scenario = holdemShowdownScenario();
      final shares = holdemPotShares(
        scenario.view,
        0,
        (seat) => holdemMemberIdOnSeat(scenario.session, seat),
      );
      expect(shares, [(seat: 6, amount: 510)]);
      expect(holdemAwardForSeat(scenario.view, 6)?.amount.toInt(), 510);
    });

    test('multi-pot: only single-pot winners are attributed', () {
      // Mia wins the main pot only (eligible for exactly it); Priya
      // wins the side pot only; a seat eligible for both pots with an
      // award is not attributed to either.
      final view = HoldEmView(
        phase: HoldEmPhase.HOLD_EM_PHASE_COMPLETE,
        pots: [
          Pot(amount: Int64(100), eligibleMemberIds: ['mia', 'sam']),
          Pot(amount: Int64(50), eligibleMemberIds: ['priya', 'sam']),
        ],
        awards: [
          HoldEmAward(seat: 4, amount: Int64(100)),
          HoldEmAward(seat: 1, amount: Int64(50)),
          HoldEmAward(seat: 2, amount: Int64.ZERO),
        ],
      );
      final scenario = holdemTableScenario();
      expect(
        holdemPotShares(
          view,
          0,
          (seat) => holdemMemberIdOnSeat(scenario.session, seat),
        ),
        [(seat: 4, amount: 100)],
      );
      expect(
        holdemPotShares(
          view,
          1,
          (seat) => holdemMemberIdOnSeat(scenario.session, seat),
        ),
        [(seat: 1, amount: 50)],
      );
    });

    test('amounts force a winner eligible for both pots', () {
      // Priya is eligible for both pots, Mia for the main only. Mia's
      // 50 can only come from the main, so the rest of the main and
      // the whole side are forced to Priya — even though Priya is
      // eligible for both.
      final view = HoldEmView(
        phase: HoldEmPhase.HOLD_EM_PHASE_COMPLETE,
        pots: [
          Pot(amount: Int64(200), eligibleMemberIds: ['priya', 'mia']),
          Pot(amount: Int64(100), eligibleMemberIds: ['priya']),
        ],
        awards: [
          HoldEmAward(seat: 1, amount: Int64(250)),
          HoldEmAward(seat: 4, amount: Int64(50)),
        ],
      );
      final scenario = holdemTableScenario();
      expect(
        holdemPotShares(
          view,
          0,
          (seat) => holdemMemberIdOnSeat(scenario.session, seat),
        ),
        [(seat: 1, amount: 150), (seat: 4, amount: 50)],
      );
      expect(
        holdemPotShares(
          view,
          1,
          (seat) => holdemMemberIdOnSeat(scenario.session, seat),
        ),
        [(seat: 1, amount: 100)],
      );
    });

    test('an undetermined split attributes nothing', () {
      // Both winners are eligible for both pots and the amounts admit
      // more than one split, so no winner line is shown for either.
      final view = HoldEmView(
        phase: HoldEmPhase.HOLD_EM_PHASE_COMPLETE,
        pots: [
          Pot(amount: Int64(400), eligibleMemberIds: ['priya', 'mia']),
          Pot(amount: Int64(240), eligibleMemberIds: ['priya', 'mia']),
        ],
        awards: [
          HoldEmAward(seat: 1, amount: Int64(340)),
          HoldEmAward(seat: 4, amount: Int64(300)),
        ],
      );
      final scenario = holdemTableScenario();
      for (var i = 0; i < 2; i++) {
        expect(
          holdemPotShares(
            view,
            i,
            (seat) => holdemMemberIdOnSeat(scenario.session, seat),
          ),
          isEmpty,
        );
      }
    });

    test('a partially-forced split attributes only the forced share', () {
      // Rowan's 300 can only come from the main pot (Rowan is not
      // eligible for either side pot), so the main pot shows Rowan's
      // forced 300 even though the priya/mia split of the remaining
      // 300 main + 300 side is undetermined and shows no line. The
      // small side pot is forced to Priya: she is its only eligible
      // winner, so she takes the whole 100.
      final view = HoldEmView(
        phase: HoldEmPhase.HOLD_EM_PHASE_COMPLETE,
        pots: [
          Pot(amount: Int64(600), eligibleMemberIds: ['priya', 'mia', 'rowan']),
          Pot(amount: Int64(300), eligibleMemberIds: ['priya', 'mia']),
          Pot(amount: Int64(100), eligibleMemberIds: ['priya']),
        ],
        awards: [
          HoldEmAward(seat: 1, amount: Int64(400)),
          HoldEmAward(seat: 4, amount: Int64(300)),
          HoldEmAward(seat: 6, amount: Int64(300)),
        ],
      );
      final scenario = holdemTableScenario();
      expect(
        holdemPotShares(
          view,
          0,
          (seat) => holdemMemberIdOnSeat(scenario.session, seat),
        ),
        [(seat: 6, amount: 300)],
      );
      expect(
        holdemPotShares(
          view,
          1,
          (seat) => holdemMemberIdOnSeat(scenario.session, seat),
        ),
        isEmpty,
      );
      expect(
        holdemPotShares(
          view,
          2,
          (seat) => holdemMemberIdOnSeat(scenario.session, seat),
        ),
        [(seat: 1, amount: 100)],
      );
    });

    test('a refund pot is never attributed', () {
      // The side pot has no eligible seats: it refunded to a folded
      // sole contributor the view does not name. The main pot still
      // attributes exactly; the refund winner's award is not attached
      // to any pot.
      final view = HoldEmView(
        phase: HoldEmPhase.HOLD_EM_PHASE_COMPLETE,
        pots: [
          Pot(amount: Int64(200), eligibleMemberIds: ['priya', 'mia']),
          Pot(amount: Int64(50), eligibleMemberIds: []),
        ],
        awards: [
          HoldEmAward(seat: 1, amount: Int64(150)),
          HoldEmAward(seat: 4, amount: Int64(50)),
          HoldEmAward(seat: 3, amount: Int64(50)),
        ],
      );
      final scenario = holdemTableScenario();
      expect(
        holdemPotShares(
          view,
          0,
          (seat) => holdemMemberIdOnSeat(scenario.session, seat),
        ),
        [(seat: 1, amount: 150), (seat: 4, amount: 50)],
      );
      expect(
        holdemPotShares(
          view,
          1,
          (seat) => holdemMemberIdOnSeat(scenario.session, seat),
        ),
        isEmpty,
      );
    });

    test('awards that do not sum to the pots attribute nothing', () {
      // Awards not yet populated (or otherwise inconsistent with the
      // settlement model): attribute nothing rather than a share the
      // view does not determine.
      final view = HoldEmView(
        phase: HoldEmPhase.HOLD_EM_PHASE_SHOWDOWN,
        pots: [
          Pot(amount: Int64(510), eligibleMemberIds: ['rowan']),
        ],
        awards: const [],
      );
      final scenario = holdemShowdownScenario();
      expect(
        holdemPotShares(
          view,
          0,
          (seat) => holdemMemberIdOnSeat(scenario.session, seat),
        ),
        isEmpty,
      );
      expect(
        holdemPotShares(
          view,
          1,
          (seat) => holdemMemberIdOnSeat(scenario.session, seat),
        ),
        isEmpty,
      );
      expect(
        holdemPotShares(
          view,
          -1,
          (seat) => holdemMemberIdOnSeat(scenario.session, seat),
        ),
        isEmpty,
      );
    });

    group('settled winnings', () {
      test('a pot splits evenly in wire order, odd chips first', () {
        expect(
          holdemSettledPotShares(
            Pot(amount: Int64(201), winnerMemberIds: ['mia', 'priya']),
          ),
          [(memberId: 'mia', amount: 101), (memberId: 'priya', amount: 100)],
        );
      });

      test('a pot with no winners pays nobody', () {
        expect(holdemSettledPotShares(Pot(amount: Int64(100))), isEmpty);
      });

      test('winnings sum across pots per member', () {
        final scenario = holdemLiveSettled(holdemForcedShowdownScenario(), [
          Pot(
            amount: Int64(200),
            eligibleMemberIds: ['priya', 'mia'],
            winnerMemberIds: ['priya', 'mia'],
          ),
          Pot(
            amount: Int64(100),
            eligibleMemberIds: ['priya'],
            winnerMemberIds: ['priya'],
          ),
        ]);
        expect(holdemSettledWinnings(scenario.session), {
          'priya': 200,
          'mia': 100,
        });
      });

      test('winnings are empty without a live hand or winners', () {
        expect(
          holdemSettledWinnings(holdemShowdownScenario().session),
          isEmpty,
        );
        final scenario = holdemLiveSettled(holdemShowdownScenario(), [
          Pot(amount: Int64(510), eligibleMemberIds: ['rowan']),
        ]);
        expect(holdemSettledWinnings(scenario.session), isEmpty);
      });
    });

    test('reveals and awards by seat', () {
      final view = holdemShowdownScenario().view;
      expect(holdemRevealForSeat(view, 1)?.handName, 'Pair of Kings');
      expect(holdemRevealForSeat(view, 3), isNull);
      expect(holdemAwardForSeat(view, 2), isNull);
    });
  });

  group('stale raiser', () {
    test('names the one seat at the current bet', () {
      final scenario = holdemStaleScenario();
      final raiser = holdemStaleRaiser(scenario.session, scenario.view);
      expect(raiser?.name, 'Mia');
      expect(raiser?.amount, 60);
    });

    test('is null when the raiser cannot be identified', () {
      final scenario = holdemTableScenario();
      expect(holdemStaleRaiser(scenario.session, scenario.view), isNull);
    });
  });
}
