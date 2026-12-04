/// Cross-game verification on one table (#116, phase-5 check in
/// `docs/architecture.md`): Hold'em at 6 seats → Hearts (four seated) →
/// Big Two → Euchre → Hold'em.
///
/// Stacks are preserved across the poker gap, each game's scores are kept
/// separately, and the rail and seats are correct after each switch.
/// Mirrors the engine walk in `crates/table/tests/switch.rs` (#84) at the
/// presentation layer — the app model a switch sheet is built from.
library;

import 'package:dekki/api/gen/dekki/card/v1/common.pb.dart' as wire;
import 'package:dekki/api/gen/dekki/card/v1/table.pb.dart';
import 'package:dekki/features/table/switch/switch_preview.dart';
import 'package:fixnum/fixnum.dart';
import 'package:flutter_test/flutter_test.dart';

const _holdEm = wire.Game.GAME_TEXAS_HOLD_EM;
const _hearts = wire.Game.GAME_HEARTS;
const _bigTwo = wire.Game.GAME_BIG_TWO;
const _euchre = wire.Game.GAME_EUCHRE;

List<String> _seatedIds(SwitchTableState state) => [
  for (final seat in state.seats)
    if (seat != null) seat.memberId,
];

List<String> _railIds(SwitchTableState state) => [
  for (final member in state.rail) member.memberId,
];

void main() {
  test('one table walks Hold’em → Hearts → Big Two → Euchre → Hold’em', () {
    const leader = 'priya';
    const stacks = <String, int>{
      'priya': 1000,
      'sam': 1050,
      'jo': 1100,
      'mia': 1150,
      'ana': 1200,
      'ben': 1250,
    };
    final members = [
      for (var i = 0; i < 6; i++)
        MemberView(
          memberId: stacks.keys.elementAt(i),
          displayName: const ['Priya', 'Sam', 'Jo', 'Mia', 'Ana', 'Ben'][i],
          seatNumber: i + 1,
          stack: Int64(stacks.values.elementAt(i)),
          ready: true,
        ),
    ];
    var state = SwitchTableState(
      game: _holdEm,
      members: members,
      seatCount: 6,
      stacks: stacks,
      // The Hold'em run so far.
      liveScores: const {'priya': 2, 'jo': 1},
      history: const SwitchRunHistory(),
    );

    SwitchTableState switchTo(wire.Game target) {
      return applySwitch(
        state,
        target,
        actorMemberId: leader,
        leaderMemberId: leader,
        betweenHands: true,
      );
    }

    void checkStacks(String leg) {
      expect(state.stacks, stacks, reason: 'stacks after $leg');
      expect(identical(state.stacks, stacks), isTrue, reason: leg);
    }

    // Hold'em → Hearts: the prefill takes seats 1–4 from the button,
    // Ana and Ben go to the rail.
    final preview = buildSwitchPreview(
      members: state.members,
      currentSeatCount: state.seatCount,
      buttonSeatNumber: state.buttonSeatNumber,
      target: _hearts,
    );
    final seatedReadiness = preview.playing.map((member) => member.ready);
    expect(seatedReadiness, [true, true, true, true]);
    expect(preview.rail.map((member) => member.ready), [true, true]);

    state = switchTo(_hearts);
    expect(state.game, _hearts);
    expect(state.seatCount, 4);
    expect(_seatedIds(state), ['priya', 'sam', 'jo', 'mia']);
    expect(_railIds(state), ['ana', 'ben']);
    expect(state.members.map((member) => member.ready), everyElement(isFalse));
    expect(state.history.scoresFor(_holdEm), {'priya': 2, 'jo': 1});
    expect(state.liveScores.values.every((score) => score == 0), isTrue);
    checkStacks('Hold’em → Hearts');

    // The Hearts run plays out, then Hearts → Big Two: same four play,
    // the rail is unchanged, the Hearts run is kept.
    state = state.copyWith(liveScores: const {'sam': 3, 'mia': 1});
    state = switchTo(_bigTwo);
    expect(state.game, _bigTwo);
    expect(state.seatCount, 4);
    expect(_seatedIds(state), ['priya', 'sam', 'jo', 'mia']);
    expect(_railIds(state), ['ana', 'ben']);
    expect(state.history.scoresFor(_hearts), {'sam': 3, 'mia': 1});
    expect(state.history.scoresFor(_holdEm), {'priya': 2, 'jo': 1});
    expect(state.liveScores.values.every((score) => score == 0), isTrue);
    checkStacks('Hearts → Big Two');

    // Big Two → Euchre: same four play, the Big Two run is kept.
    state = state.copyWith(liveScores: const {'jo': 2, 'priya': 1});
    state = switchTo(_euchre);
    expect(state.game, _euchre);
    expect(state.seatCount, 4);
    expect(_seatedIds(state), ['priya', 'sam', 'jo', 'mia']);
    expect(_railIds(state), ['ana', 'ben']);
    expect(state.history.scoresFor(_bigTwo), {'jo': 2, 'priya': 1});
    expect(state.history.scoresFor(_hearts), {'sam': 3, 'mia': 1});
    expect(state.liveScores.values.every((score) => score == 0), isTrue);
    checkStacks('Big Two → Euchre');

    // Euchre → Hold'em: the four keep their seats in order, seats 5–6
    // stay open for the rail to fill, and the first Hold'em run's scores
    // are still there across the poker gap.
    state = state.copyWith(liveScores: const {'mia': 2, 'sam': 2});
    state = switchTo(_holdEm);
    expect(state.game, _holdEm);
    expect(state.seatCount, 6);
    expect(_seatedIds(state), ['priya', 'sam', 'jo', 'mia']);
    expect(state.seats[4], isNull);
    expect(state.seats[5], isNull);
    expect(_railIds(state), ['ana', 'ben']);
    expect(state.history.scoresFor(_euchre), {'mia': 2, 'sam': 2});
    expect(state.history.scoresFor(_bigTwo), {'jo': 2, 'priya': 1});
    expect(state.history.scoresFor(_hearts), {'sam': 3, 'mia': 1});
    expect(state.history.scoresFor(_holdEm), {
      'priya': 2,
      'jo': 1,
    }, reason: 'the first Hold’em run survives the poker gap');
    expect(state.liveScores.values.every((score) => score == 0), isTrue);
    checkStacks('Euchre → Hold’em');
  });
}
