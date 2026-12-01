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
      // commitment the fold is invisible until showdown.
      final scenario = holdemTableScenario();
      final view = scenario.view.deepCopy()..streetCommitments.clear();
      expect(holdemIsFolded(scenario.session, view, 'jo'), isFalse);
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
      final winners = holdemPotWinnersWithSeats(
        scenario.view,
        0,
        (seat) => holdemMemberIdOnSeat(scenario.session, seat),
      );
      expect(winners, [6]);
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
        holdemPotWinnersWithSeats(
          view,
          0,
          (seat) => holdemMemberIdOnSeat(scenario.session, seat),
        ),
        [4],
      );
      expect(
        holdemPotWinnersWithSeats(
          view,
          1,
          (seat) => holdemMemberIdOnSeat(scenario.session, seat),
        ),
        [1],
      );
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
