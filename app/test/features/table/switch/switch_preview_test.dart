/// Unit tests for the switch preview model, mirroring the #84 engine
/// tests (`crates/table/tests/switch.rs`) at the presentation layer:
/// the prefill rule, both switch directions, score-history saving, the
/// refusals, stack preservation, and the read-only mid-hand preview.
library;

import 'package:dekki/api/gen/dekki/card/v1/common.pb.dart' as wire;
import 'package:dekki/api/gen/dekki/card/v1/holdem.pb.dart';
import 'package:dekki/api/gen/dekki/card/v1/table.pb.dart';
import 'package:dekki/features/table/switch/switch_preview.dart';
import 'package:fixnum/fixnum.dart';
import 'package:flutter_test/flutter_test.dart';

const _holdEm = wire.Game.GAME_TEXAS_HOLD_EM;
const _hearts = wire.Game.GAME_HEARTS;
const _bigTwo = wire.Game.GAME_BIG_TWO;
const _euchre = wire.Game.GAME_EUCHRE;

List<MemberView> _members({int seated = 6, List<String> rail = const []}) {
  const names = ['Priya', 'Sam', 'Jo', 'Mia', 'Ana', 'Ben'];
  const ids = ['priya', 'sam', 'jo', 'mia', 'ana', 'ben'];
  return [
    for (var i = 0; i < seated; i++)
      MemberView(
        memberId: ids[i],
        displayName: names[i],
        seatNumber: i + 1,
        stack: Int64(1000 + i * 50),
      ),
    for (final id in rail)
      MemberView(
        memberId: id,
        displayName: id[0].toUpperCase() + id.substring(1),
        stack: Int64(760),
      ),
  ];
}

List<String> _ids(List<MemberView?> members) => [
  for (final member in members)
    if (member != null) member.memberId,
];

SwitchTableState _holdEmState({
  Map<String, int> liveScores = const {},
  int buttonSeatNumber = 1,
}) {
  return SwitchTableState(
    game: _holdEm,
    members: _members(),
    seatCount: 6,
    stacks: {
      for (final member in _members()) member.memberId: member.stack.toInt(),
    },
    liveScores: liveScores,
    history: const SwitchRunHistory(),
    buttonSeatNumber: buttonSeatNumber,
  );
}

void main() {
  group('prefillSelection', () {
    test('walks clockwise from the button and wraps', () {
      final seats = _members().map((member) => member as MemberView?).toList();
      expect(_ids(prefillSelection(seats, 4, 4)), [
        'mia',
        'ana',
        'ben',
        'priya',
      ]);
      expect(_ids(prefillSelection(seats, 6, 4)), [
        'ben',
        'priya',
        'sam',
        'jo',
      ]);
      expect(_ids(prefillSelection(seats, 1, 4)), [
        'priya',
        'sam',
        'jo',
        'mia',
      ]);
      expect(_ids(prefillSelection(seats, 5, 2)), ['ana', 'ben']);
      expect(_ids(prefillSelection(seats, 2, 10)), [
        'sam',
        'jo',
        'mia',
        'ana',
        'ben',
        'priya',
      ]);
      expect(prefillSelection(const [], 1, 4), isEmpty);
      expect(prefillSelection(seats, 3, 0), isEmpty);
    });

    test('skips empty seats and an empty button seat', () {
      final seats = <MemberView?>[
        _members().first,
        null,
        _members()[2],
        null,
        _members()[4],
        null,
      ];
      // Button on seat 3 (Jo): Jo, Ana, then wrapping to Priya.
      expect(_ids(prefillSelection(seats, 3, 4)), ['jo', 'ana', 'priya']);
      // Button on empty seat 2: the next occupied seat clockwise is Jo.
      expect(_ids(prefillSelection(seats, 2, 2)), ['jo', 'ana']);
    });
  });

  group('validSwitchSeatCount', () {
    test('agrees with the seat counts each game takes', () {
      expect(validSwitchSeatCount(_holdEm, 6), isTrue);
      expect(validSwitchSeatCount(_holdEm, 9), isTrue);
      expect(validSwitchSeatCount(_holdEm, 10), isTrue);
      expect(validSwitchSeatCount(_holdEm, 4), isFalse);
      for (final game in [_hearts, _bigTwo, _euchre]) {
        expect(validSwitchSeatCount(game, 4), isTrue);
        expect(validSwitchSeatCount(game, 6), isFalse);
      }
      expect(validSwitchSeatCount(wire.Game.GAME_UNSPECIFIED, 4), isFalse);
    });

    test('buildSwitchPreview refuses a count that does not fit', () {
      expect(
        () => buildSwitchPreview(
          members: _members(),
          currentSeatCount: 6,
          buttonSeatNumber: 1,
          target: _hearts,
          targetSeatCount: 6,
        ),
        throwsArgumentError,
      );
    });
  });

  group('buildSwitchPreview', () {
    test('Hold’em to Hearts prefills from the button', () {
      final preview = buildSwitchPreview(
        members: _members(),
        currentSeatCount: 6,
        buttonSeatNumber: 4,
        target: _hearts,
      );
      expect(preview.game, _hearts);
      expect(preview.targetSeatCount, 4);
      expect(_ids(preview.seats), ['mia', 'ana', 'ben', 'priya']);
      expect(_ids(preview.playing), ['mia', 'ana', 'ben', 'priya']);
      expect(_ids(preview.rail), ['sam', 'jo']);
      expect(preview.stacksUnchanged, isTrue);
      expect(preview.isComplete, isTrue);
    });

    test('Hearts to Hold’em keeps everyone seated', () {
      final preview = buildSwitchPreview(
        members: _members(seated: 4),
        currentSeatCount: 4,
        buttonSeatNumber: 3,
        target: _holdEm,
        targetSeatCount: 6,
      );
      // Prefill from seat 3 (Jo): Jo, Mia, Priya, Sam; seats 5–6 open.
      expect(_ids(preview.seats), ['jo', 'mia', 'priya', 'sam']);
      expect(preview.seats, hasLength(6));
      expect(preview.seats[4], isNull);
      expect(preview.seats[5], isNull);
      expect(preview.openSeatNumbers, [5, 6]);
      expect(preview.rail, isEmpty);
      expect(preview.isComplete, isTrue);
    });

    test('a short selection comes back short, for the UI to show', () {
      final preview = buildSwitchPreview(
        members: _members(seated: 3),
        currentSeatCount: 6,
        buttonSeatNumber: 1,
        target: _hearts,
      );
      expect(_ids(preview.playing), ['priya', 'sam', 'jo']);
      expect(preview.openSeatNumbers, [4]);
      expect(preview.shortfall, 1);
      expect(preview.isComplete, isFalse);
    });

    test('is read-only and browsable mid-hand', () {
      final preview = buildSwitchPreview(
        members: _members(),
        currentSeatCount: 6,
        buttonSeatNumber: 4,
        target: _hearts,
      );
      expect(_ids(preview.playing), ['mia', 'ana', 'ben', 'priya']);
      expect(preview.stacksUnchanged, isTrue);
    });
  });

  group('applySwitch', () {
    test('switch back keeps each game’s history', () {
      final holdemScores = {'priya': 2, 'jo': 1};
      final first = applySwitch(
        _holdEmState(liveScores: holdemScores),
        _hearts,
        actorMemberId: 'priya',
        leaderMemberId: 'priya',
        betweenHands: true,
      );
      expect(first.game, _hearts);
      expect(first.history.scoresFor(_holdEm), holdemScores);
      expect(first.history.scoresFor(_hearts), isEmpty);
      expect(_ids(first.seats), ['priya', 'sam', 'jo', 'mia']);
      expect(_ids(first.rail), ['ana', 'ben']);

      final heartsScores = {'sam': 1, 'jo': 1};
      final second = applySwitch(
        first.copyWith(liveScores: heartsScores),
        _holdEm,
        actorMemberId: 'priya',
        leaderMemberId: 'priya',
        betweenHands: true,
      );
      // Switching back to Hold’em leaves both saved runs intact.
      expect(second.history.scoresFor(_holdEm), holdemScores);
      expect(second.history.scoresFor(_hearts), heartsScores);
      // And the new Hold’em run seats the Hearts prefill from seat 1.
      expect(_ids(second.seats), ['priya', 'sam', 'jo', 'mia']);
      expect(second.seats, hasLength(6));
      expect(second.seats[4], isNull);
      expect(second.seats[5], isNull);
      expect(_ids(second.rail), ['ana', 'ben']);
      // The new run starts at zero.
      expect(second.liveScores.values.every((score) => score == 0), isTrue);
      expect(second.liveScores.keys, {'priya', 'sam', 'jo', 'mia'});
    });

    test('a switch resets the button to seat 1', () {
      final first = applySwitch(
        _holdEmState(buttonSeatNumber: 4),
        _hearts,
        actorMemberId: 'priya',
        leaderMemberId: 'priya',
        betweenHands: true,
      );
      expect(first.buttonSeatNumber, 1);
      // The next prefill starts from seat 1, not the old button's seat.
      final second = applySwitch(
        first,
        _holdEm,
        actorMemberId: 'priya',
        leaderMemberId: 'priya',
        betweenHands: true,
      );
      expect(_ids(second.seats), ['mia', 'ana', 'ben', 'priya']);
      expect(second.buttonSeatNumber, 1);
    });

    test('preserves stacks across the switch', () {
      final before = _holdEmState(liveScores: {'priya': 2});
      final after = applySwitch(
        before,
        _hearts,
        actorMemberId: 'priya',
        leaderMemberId: 'priya',
        betweenHands: true,
      );
      expect(after.stacks, before.stacks);
      expect(identical(after.stacks, before.stacks), isTrue);
    });

    test('refuses a non-leader', () {
      expect(
        () => applySwitch(
          _holdEmState(),
          _hearts,
          actorMemberId: 'sam',
          leaderMemberId: 'priya',
          betweenHands: true,
        ),
        throwsA(
          isA<SwitchRefusal>().having(
            (refusal) => refusal.reason,
            'reason',
            SwitchRefusalReason.notLeader,
          ),
        ),
      );
    });

    test('refuses a hand in progress', () {
      expect(
        () => applySwitch(
          _holdEmState(),
          _hearts,
          actorMemberId: 'priya',
          leaderMemberId: 'priya',
          betweenHands: false,
        ),
        throwsA(
          isA<SwitchRefusal>().having(
            (refusal) => refusal.reason,
            'reason',
            SwitchRefusalReason.handInProgress,
          ),
        ),
      );
    });

    test('refuses the current game', () {
      expect(
        () => applySwitch(
          _holdEmState(),
          _holdEm,
          actorMemberId: 'priya',
          leaderMemberId: 'priya',
          betweenHands: true,
        ),
        throwsA(
          isA<SwitchRefusal>().having(
            (refusal) => refusal.reason,
            'reason',
            SwitchRefusalReason.sameGame,
          ),
        ),
      );
    });

    test('refuses a seat count that does not fit the target game', () {
      expect(
        () => applySwitch(
          _holdEmState(),
          _hearts,
          actorMemberId: 'priya',
          leaderMemberId: 'priya',
          betweenHands: true,
          targetSeatCount: 6,
        ),
        throwsA(
          isA<SwitchRefusal>().having(
            (refusal) => refusal.reason,
            'reason',
            SwitchRefusalReason.invalidSeatCount,
          ),
        ),
      );
    });

    test('refuses a four-seat game without four seated members', () {
      final short = SwitchTableState(
        game: _holdEm,
        members: _members(seated: 3),
        seatCount: 6,
        stacks: {
          for (final member in _members(seated: 3))
            member.memberId: member.stack.toInt(),
        },
        liveScores: const {},
        history: const SwitchRunHistory(),
      );
      expect(
        () => applySwitch(
          short,
          _hearts,
          actorMemberId: 'priya',
          leaderMemberId: 'priya',
          betweenHands: true,
        ),
        throwsA(
          isA<SwitchRefusal>().having(
            (refusal) => refusal.reason,
            'reason',
            SwitchRefusalReason.notEnoughSeated,
          ),
        ),
      );
    });
  });

  group('SwitchGameModel', () {
    SessionView session({
      String viewerId = 'priya',
      wire.Phase phase = wire.Phase.PHASE_BETWEEN_HANDS,
      String? leaderMemberId,
      List<SavedRunScore> savedRunScores = const [],
    }) {
      return SessionView(
        sessionId: 'table',
        title: 'Friday cards',
        phase: phase,
        ownerMemberId: 'priya',
        leaderMemberId: leaderMemberId,
        viewerMemberId: viewerId,
        savedRunScores: savedRunScores,
        members: _members(),
        selectedRules: GameRules(
          game: _holdEm,
          rulesVersion: '1',
          holdEm: HoldEmRules(
            smallBlind: Int64(10),
            bigBlind: Int64(20),
            startingStack: Int64(1000),
          ),
        ),
        defaultStack: Int64(1000),
        gameScores: [
          wire.GameScore(memberIds: ['priya'], points: Int64(2)),
          wire.GameScore(memberIds: ['jo'], points: Int64(1)),
        ],
      );
    }

    test('derives the owner, the acting leader and the member', () {
      final owner = SwitchGameModel.fromSession(session(), seatCount: 6);
      expect(owner.viewerRole, SwitchRole.owner);
      expect(owner.viewerIsLeader, isTrue);
      expect(owner.leaderName, 'Priya');

      final acting = SwitchGameModel.fromSession(
        session(viewerId: 'sam'),
        leaderMemberId: 'sam',
        seatCount: 6,
      );
      expect(acting.viewerRole, SwitchRole.actingLeader);
      expect(acting.viewerIsLeader, isTrue);
      expect(acting.leaderName, 'Sam');

      final member = SwitchGameModel.fromSession(
        session(viewerId: 'jo'),
        seatCount: 6,
      );
      expect(member.viewerRole, SwitchRole.member);
      expect(member.viewerIsLeader, isFalse);
      expect(member.leaderName, 'Priya');
    });

    test('targets every game except the one in play', () {
      final model = SwitchGameModel.fromSession(session(), seatCount: 6);
      expect(model.availableTargets, [_hearts, _bigTwo, _euchre]);
      expect(model.currentGameName, 'Hold’em');
      expect(model.isBetweenHands, isTrue);
      expect(model.isPlaying, isFalse);
    });

    test('reads the live run’s scores and the kept runs', () {
      final model = SwitchGameModel.fromSession(
        session(),
        seatCount: 6,
        savedScores: {
          _hearts: {'priya': 3, 'sam': 1},
        },
      );
      expect(model.liveScores, {'priya': 2, 'jo': 1});
      expect(model.keptScores(_hearts), {'priya': 3, 'sam': 1});
      expect(model.keptScores(_bigTwo), isEmpty);
      expect(model.stacks['priya'], 1000);
      expect(model.stacks['ben'], 1250);
    });

    test('reads the leader and kept scores from the projection', () {
      // No caller overrides: the acting leader and the saved runs
      // come from `leaderMemberId` / `savedRunScores` (#116), with a
      // teamed Euchre entry naming both members.
      final model = SwitchGameModel.fromSession(
        session(
          viewerId: 'sam',
          leaderMemberId: 'sam',
          savedRunScores: [
            SavedRunScore(
              game: _hearts,
              scores: [
                wire.GameScore(memberIds: ['priya'], points: Int64(3)),
                wire.GameScore(memberIds: ['sam'], points: Int64(1)),
              ],
            ),
            SavedRunScore(
              game: _euchre,
              scores: [
                wire.GameScore(memberIds: ['priya', 'jo'], points: Int64(5)),
              ],
            ),
          ],
        ),
        seatCount: 6,
      );
      expect(model.viewerRole, SwitchRole.actingLeader);
      expect(model.viewerIsLeader, isTrue);
      expect(model.leaderName, 'Sam');
      expect(model.keptScores(_hearts), {'priya': 3, 'sam': 1});
      expect(model.keptScores(_euchre), {'priya': 5, 'jo': 5});
      expect(model.keptScores(_bigTwo), isEmpty);
    });

    test('gates confirm on leader, phase and a full lineup', () {
      final leader = SwitchGameModel.fromSession(session(), seatCount: 6);
      final full = leader.previewFor(_hearts);
      expect(leader.canConfirm(full), isTrue);

      final member = SwitchGameModel.fromSession(
        session(viewerId: 'jo'),
        seatCount: 6,
      );
      expect(member.canConfirm(member.previewFor(_hearts)), isFalse);

      final midHand = SwitchGameModel.fromSession(
        session(phase: wire.Phase.PHASE_PLAYING),
        seatCount: 6,
      );
      expect(midHand.canConfirm(midHand.previewFor(_hearts)), isFalse);

      final short = SwitchGameModel.fromSession(session(), seatCount: 6);
      // Only three seated: the Hearts preview is short, so no confirm.
      final shortPreview = buildSwitchPreview(
        members: _members(seated: 3),
        currentSeatCount: 6,
        buttonSeatNumber: 1,
        target: _hearts,
      );
      expect(short.canConfirm(shortPreview), isFalse);
    });
  });
}
