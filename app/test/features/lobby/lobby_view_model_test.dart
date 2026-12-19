import 'package:dekki/api/gen/dekki/card/v1/big_two.pb.dart';
import 'package:dekki/api/gen/dekki/card/v1/common.pb.dart' as wire;
import 'package:dekki/api/gen/dekki/card/v1/euchre.pb.dart';
import 'package:dekki/api/gen/dekki/card/v1/hearts.pb.dart';
import 'package:dekki/api/gen/dekki/card/v1/holdem.pb.dart';
import 'package:dekki/api/gen/dekki/card/v1/table.pb.dart';
import 'package:dekki/core/models/playing_card.dart';
import 'package:dekki/features/lobby/lobby_view_model.dart';
import 'package:fixnum/fixnum.dart';
import 'package:flutter_test/flutter_test.dart';

void main() {
  group('seat counts and formatting', () {
    test('seatCountForGame follows the server maximums', () {
      expect(seatCountForGame(wire.Game.GAME_TEXAS_HOLD_EM), 10);
      expect(
        seatCountForGame(
          wire.Game.GAME_TEXAS_HOLD_EM,
          rules: _holdEmRules(maxSeats: 6),
        ),
        6,
      );
      expect(
        seatCountForGame(
          wire.Game.GAME_TEXAS_HOLD_EM,
          rules: _holdEmRules(maxSeats: 9),
        ),
        9,
      );
      expect(
        seatCountForGame(
          wire.Game.GAME_TEXAS_HOLD_EM,
          rules: _holdEmRules(maxSeats: 10),
        ),
        10,
      );
      expect(
        seatCountForGame(wire.Game.GAME_TEXAS_HOLD_EM, rules: _holdEmRules()),
        10,
      );
      expect(
        seatCountForGame(
          wire.Game.GAME_TEXAS_HOLD_EM,
          rules: _holdEmRules(maxSeats: 7),
        ),
        10,
      );
      expect(seatCountForGame(wire.Game.GAME_HEARTS), 4);
      expect(seatCountForGame(wire.Game.GAME_BIG_TWO), 4);
      expect(seatCountForGame(wire.Game.GAME_EUCHRE), 4);
      expect(seatCountForGame(wire.Game.GAME_UNSPECIFIED), 0);
    });

    test(
      'LobbyViewModel.fromSession uses Hold’em max_seats for 6-seat tables',
      () {
        final model = LobbyViewModel.fromSession(
          _session(
            viewerId: 'priya',
            rules: _holdEmRules(maxSeats: 6),
            members: _holdEmTable(),
          ),
        );
        expect(model.seatCount, 6);
        expect(model.seats, hasLength(6));
        expect(model.openSeats, [3, 4, 5, 6]);
      },
    );

    test('gameNeedsFullTable is true only for the four-seat games', () {
      expect(gameNeedsFullTable(wire.Game.GAME_TEXAS_HOLD_EM), isFalse);
      expect(gameNeedsFullTable(wire.Game.GAME_HEARTS), isTrue);
      expect(gameNeedsFullTable(wire.Game.GAME_BIG_TWO), isTrue);
      expect(gameNeedsFullTable(wire.Game.GAME_EUCHRE), isTrue);
    });

    test('formatChips groups thousands', () {
      expect(formatChips(0), '0');
      expect(formatChips(950), '950');
      expect(formatChips(1150), '1,150');
      expect(formatChips(1000000), '1,000,000');
    });
  });

  group('leader derivation', () {
    test('the projected leader leads', () {
      final model = LobbyViewModel.fromSession(_session(viewerId: 'priya'));
      expect(model.leaderMemberId, 'priya');
      expect(model.viewerIsOwner, isTrue);
      expect(model.viewerIsLeader, isTrue);
      expect(model.leaderName, 'Priya');
      expect(model.startsText, 'You start the next hand');
      expect(model.roleFor(_member('priya', 'Priya', 1)), 'Owner and leader');
    });

    test('a projected acting leader is marked, the owner is not', () {
      final model = LobbyViewModel.fromSession(
        _session(viewerId: 'sam', leaderId: 'sam'),
      );
      expect(model.leaderMemberId, 'sam');
      expect(model.viewerIsOwner, isFalse);
      expect(model.viewerIsLeader, isTrue);
      expect(model.leaderName, 'Sam');
      expect(model.roleFor(_member('priya', 'Priya', 1)), 'Owner');
      expect(model.roleFor(_member('sam', 'Sam', 2)), 'Acting leader');
      expect(model.roleFor(_member('jo', 'Jo', 3)), 'Member');
    });

    test('an absent leader is never approximated as the owner', () {
      final model = LobbyViewModel.fromSession(
        _session(viewerId: 'priya', leaderId: null),
      );
      expect(model.leaderMemberId, '');
      expect(model.leaderMember, isNull);
      expect(model.viewerIsOwner, isTrue);
      expect(model.viewerIsLeader, isFalse);
      expect(model.roleFor(_member('priya', 'Priya', 1)), 'Owner');
      expect(model.seats.where((seat) => seat.isLeader), isEmpty);
    });

    test('an explicit override wins over the projection', () {
      final model = LobbyViewModel.fromSession(
        _session(viewerId: 'sam'),
        leaderMemberId: 'sam',
      );
      expect(model.leaderMemberId, 'sam');
      expect(model.viewerIsLeader, isTrue);
    });

    test('a non-leader sees who starts', () {
      final model = LobbyViewModel.fromSession(_session(viewerId: 'jo'));
      expect(model.viewerIsLeader, isFalse);
      expect(model.startsText, 'Priya starts the next hand');
    });

    test('an unknown leader id has no name', () {
      final model = LobbyViewModel.fromSession(
        _session(viewerId: 'jo', leaderId: 'ghost'),
      );
      expect(model.leaderName, 'The leader');
      expect(model.startsText, 'The leader starts the next hand');
    });
  });

  group('seats, rail and share invite', () {
    test('seats split from the rail in seat order', () {
      final model = LobbyViewModel.fromSession(
        _session(
          viewerId: 'priya',
          members: _heartsTable(rail: ['ana']),
        ),
      );
      expect(model.seatCount, 4);
      expect(model.seatedCount, 4);
      expect(model.seats.map((seat) => seat.seatNumber), [1, 2, 3, 4]);
      expect(model.openSeats, isEmpty);
      expect(model.rail.map((member) => member.memberId), ['ana']);
      expect(model.seatsFilled, isTrue);
      expect(model.shareInviteVisible, isFalse);
      expect(model.readyCount, 3);
    });

    test('share invite stays visible until seats fill', () {
      final model = LobbyViewModel.fromSession(
        _session(viewerId: 'priya', members: _heartsTable(seated: 2)),
      );
      expect(model.seatedCount, 2);
      expect(model.openSeats, [3, 4]);
      expect(model.seatsFilled, isFalse);
      expect(model.shareInviteVisible, isTrue);
    });

    test('computer seats are marked, seated, and not open (#1563)', () {
      // One human plus three computer players fills a Hearts table:
      // the computer seats hold no member, so without
      // SessionView.computerSeats they would read as open seats and
      // the start gate would never enable for a solo human.
      final session = _session(
        viewerId: 'priya',
        members: _heartsTable(seated: 1),
      )..computerSeats.addAll([2, 3, 4]);
      final model = LobbyViewModel.fromSession(session);
      expect(model.seats.map((seat) => seat.isComputer), [
        false,
        true,
        true,
        true,
      ]);
      expect(model.seats.map((seat) => seat.isOpen), [
        false,
        false,
        false,
        false,
      ]);
      expect(model.openSeats, isEmpty);
      expect(model.seatedCount, 4);
      expect(model.seatsFilled, isTrue);
      expect(model.shareInviteVisible, isFalse);
      expect(model.startGate.enabled, isTrue);
    });

    test('a member wins over a stale computer-seat entry (#1563)', () {
      final session = _session(
        viewerId: 'priya',
        members: _heartsTable(seated: 2),
      )..computerSeats.addAll([2, 3, 9]);
      final model = LobbyViewModel.fromSession(session);
      expect(model.seats[1].member?.memberId, 'sam');
      expect(model.seats[1].isComputer, isFalse);
      expect(model.seats[2].isComputer, isTrue);
      expect(model.openSeats, [4]);
      expect(model.seatedCount, 3);
    });

    test('the viewer on the rail has no seat', () {
      final model = LobbyViewModel.fromSession(
        _session(
          viewerId: 'ana',
          members: _heartsTable(rail: ['ana']),
        ),
      );
      expect(model.viewerIsOnRail, isTrue);
      expect(model.viewerIsSeated, isFalse);
      expect(model.viewerSeatNumber, isNull);
    });

    test('members with out-of-range seats fall to the rail', () {
      final model = LobbyViewModel.fromSession(
        _session(
          viewerId: 'priya',
          members: [_member('priya', 'Priya', 1), _member('sam', 'Sam', 9)],
          rules: _heartsRules(),
        ),
      );
      expect(model.seatedCount, 1);
      expect(model.rail.map((member) => member.memberId), ['sam']);
    });
  });

  group('start gate', () {
    test('no game selected disables start', () {
      final model = LobbyViewModel.fromSession(
        _session(viewerId: 'priya', rules: GameRules()),
      );
      expect(model.hasGame, isFalse);
      expect(model.gameLabelText, 'No game selected');
      expect(model.settingsSummary, isNull);
      expect(model.startGate.enabled, isFalse);
      expect(model.startGate.reason, 'Choose a game first');
    });

    test('fewer than two seated disables start', () {
      final model = LobbyViewModel.fromSession(
        _session(viewerId: 'priya', members: _heartsTable(seated: 1)),
      );
      expect(model.startGate.enabled, isFalse);
      expect(model.startGate.reason, 'Need at least two seated players');
    });

    test('Euchre with a waiting rail member is filling seats', () {
      final model = LobbyViewModel.fromSession(
        _session(
          viewerId: 'priya',
          members: _euchreTable(seated: 3, rail: ['ana']),
          rules: _euchreRules(),
        ),
      );
      expect(model.startGate.enabled, isFalse);
      expect(model.startGate.reason, 'Filling seats');
    });

    test('Euchre short with nobody waiting names the requirement', () {
      final model = LobbyViewModel.fromSession(
        _session(
          viewerId: 'priya',
          members: _euchreTable(seated: 3),
          rules: _euchreRules(),
        ),
      );
      expect(model.startGate.enabled, isFalse);
      expect(model.startGate.reason, 'Euchre needs four seated players');
    });

    test('Euchre full enables start', () {
      final model = LobbyViewModel.fromSession(
        _session(
          viewerId: 'priya',
          members: _euchreTable(),
          rules: _euchreRules(),
        ),
      );
      expect(model.startGate.enabled, isTrue);
      expect(model.startGate.reason, isNull);
    });

    test('Hold’em plays short-handed once nobody waits', () {
      final model = LobbyViewModel.fromSession(
        _session(
          viewerId: 'priya',
          members: _holdEmTable(),
          rules: _holdEmRules(),
        ),
      );
      expect(model.startGate.enabled, isTrue);
    });

    test('Hold’em with a waiting rail member is filling seats', () {
      final model = LobbyViewModel.fromSession(
        _session(
          viewerId: 'priya',
          members: _holdEmTable(rail: ['ana']),
          rules: _holdEmRules(),
        ),
      );
      expect(model.startGate.enabled, isFalse);
      expect(model.startGate.reason, 'Filling seats');
    });
  });

  group('presence from MemberView.away', () {
    test('role and meta lines mark Away, never Connected', () {
      final model = LobbyViewModel.fromSession(
        _session(
          viewerId: 'sam',
          leaderId: 'sam',
          members: [
            _member('priya', 'Priya', 1, away: true),
            _member('sam', 'Sam', 2, ready: true),
            _member('jo', 'Jo', 3, away: true),
            _member('ana', 'Ana', null, away: true),
            _member('kim', 'Kim', null),
          ],
        ),
      );
      expect(
        model.roleFor(_member('priya', 'Priya', 1, away: true)),
        'Owner · Away',
      );
      expect(model.roleFor(_member('sam', 'Sam', 2)), 'Acting leader');
      expect(
        model.roleFor(_member('jo', 'Jo', 3, away: true)),
        'Member · Away',
      );
      expect(
        model.metaLabelFor(
          _member('priya', 'Priya', 1, away: true),
          seatNumber: 1,
        ),
        'Owner · Away · seat 1',
      );
      expect(
        model.metaLabelFor(
          _member('sam', 'Sam', 2, ready: true),
          seatNumber: 2,
        ),
        'Acting leader · seat 2 · Ready',
      );
      expect(
        model.metaLabelFor(
          _member('ana', 'Ana', null, away: true),
          seatNumber: null,
        ),
        'On the rail · Away',
      );
      expect(
        model.metaLabelFor(_member('kim', 'Kim', null), seatNumber: null),
        'On the rail',
      );
      expect(model.awayCount, 3);
      expect(model.waitingRailCount, 1);
      expect(model.awayRailCount, 1);
      expect(model.leaderIsAway, isFalse);
    });

    test('an away owner-leader reads as away, not about to start', () {
      final model = LobbyViewModel.fromSession(
        _session(
          viewerId: 'sam',
          members: [
            _member('priya', 'Priya', 1, away: true),
            _member('sam', 'Sam', 2),
            _member('jo', 'Jo', 3),
            _member('mia', 'Mia', 4),
          ],
        ),
      );
      expect(model.leaderIsAway, isTrue);
      expect(model.startsText, 'Priya is away');
      expect(
        model.roleFor(_member('priya', 'Priya', 1, away: true)),
        'Owner and leader · Away',
      );
    });

    test('no projected leader waits instead of naming the owner', () {
      final model = LobbyViewModel.fromSession(
        _session(viewerId: 'sam', leaderId: null),
      );
      expect(model.startsText, 'Waiting for a leader');
    });

    test('Hold’em with only an away rail member can start', () {
      final model = LobbyViewModel.fromSession(
        _session(
          viewerId: 'priya',
          members: [
            _member('priya', 'Priya', 1),
            _member('sam', 'Sam', 2),
            _member('ana', 'Ana', null, away: true),
          ],
          rules: _holdEmRules(),
        ),
      );
      // The server seating check follows Away (#87): an away rail
      // member does not hold the start.
      expect(model.startGate.enabled, isTrue);
      expect(model.awayRailCount, 1);
    });

    test('Euchre short with an away rail member needs four seated', () {
      final model = LobbyViewModel.fromSession(
        _session(
          viewerId: 'priya',
          members: [
            _member('priya', 'Priya', 1),
            _member('sam', 'Sam', 2),
            _member('jo', 'Jo', 3),
            _member('ana', 'Ana', null, away: true),
          ],
          rules: _euchreRules(),
        ),
      );
      expect(model.startGate.enabled, isFalse);
      expect(model.startGate.reason, 'Euchre needs four seated players');
    });

    test('mixed waiting and away rail members are both named', () {
      final model = LobbyViewModel.fromSession(
        _session(
          viewerId: 'priya',
          members: [
            _member('priya', 'Priya', 1),
            _member('sam', 'Sam', 2),
            _member('kim', 'Kim', null),
            _member('ana', 'Ana', null, away: true),
          ],
          rules: _holdEmRules(),
        ),
      );
      expect(model.startGate.reason, 'Filling seats');
      expect(model.startGate.help, contains('Kim is waiting on the rail'));
      expect(model.startGate.help, contains('Ana is away on the rail'));
      expect(model.startGate.help, contains('do not hold the start'));
    });

    test('an away seated member does not block a full table', () {
      final model = LobbyViewModel.fromSession(
        _session(
          viewerId: 'priya',
          members: [
            _member('priya', 'Priya', 1),
            _member('sam', 'Sam', 2, away: true),
            _member('jo', 'Jo', 3),
            _member('mia', 'Mia', 4),
          ],
          rules: _euchreRules(),
        ),
      );
      expect(model.startGate.enabled, isTrue);
    });

    test('an away rail member does not block a full table', () {
      final model = LobbyViewModel.fromSession(
        _session(
          viewerId: 'priya',
          members: [
            _member('priya', 'Priya', 1),
            _member('sam', 'Sam', 2),
            _member('jo', 'Jo', 3),
            _member('mia', 'Mia', 4),
            _member('ana', 'Ana', null, away: true),
          ],
          rules: _euchreRules(),
        ),
      );
      expect(model.seatsFilled, isTrue);
      expect(model.startGate.enabled, isTrue);
    });
  });

  group('game labels and settings summaries', () {
    test('Hold’em shows blinds and starting stack', () {
      final model = LobbyViewModel.fromSession(
        _session(
          viewerId: 'priya',
          members: _holdEmTable(),
          rules: _holdEmRules(),
        ),
      );
      expect(model.gameLabelText, 'Hold’em · 10 seats');
      expect(model.settingsSummary, 'Blinds 10/20 · start 1,000');
    });

    test('Hearts falls back to the engine target of 100', () {
      final model = LobbyViewModel.fromSession(
        _session(viewerId: 'priya', members: _heartsTable()),
      );
      expect(model.settingsSummary, 'Target 100 points');
      final withTarget = LobbyViewModel.fromSession(
        _session(
          viewerId: 'priya',
          members: _heartsTable(),
          rules: _heartsRules(target: 50),
        ),
      );
      expect(withTarget.settingsSummary, 'Target 50 points');
    });

    test('Euchre falls back to the proto target of 10', () {
      final model = LobbyViewModel.fromSession(
        _session(
          viewerId: 'priya',
          members: _euchreTable(),
          rules: _euchreRules(),
        ),
      );
      expect(
        model.settingsSummary,
        'Target 10 points · teams 1 & 3 vs 2 & 4 · stick the dealer',
      );
    });

    test('Euchre summary names the redeal variant when flipped', () {
      final model = LobbyViewModel.fromSession(
        _session(
          viewerId: 'priya',
          members: _euchreTable(),
          rules: _euchreRules(stickTheDealer: false),
        ),
      );
      expect(
        model.settingsSummary,
        'Target 10 points · teams 1 & 3 vs 2 & 4 · '
        'redeal if everyone passes',
      );
    });

    test('Euchre config defaults to stick-the-dealer without settings', () {
      // No euchre sub-message at all: the official default (#42) applies.
      final model = LobbyViewModel.fromSession(
        _session(
          viewerId: 'priya',
          members: _euchreTable(),
          rules: GameRules(game: wire.Game.GAME_EUCHRE, rulesVersion: '1'),
        ),
      );
      expect(model.isEuchre, isTrue);
      expect(model.euchreStickTheDealer, isTrue);
      expect(model.euchreAllowDefendAlone, isFalse);
    });

    test('Euchre config reads a leader’s redeal flip', () {
      final model = LobbyViewModel.fromSession(
        _session(
          viewerId: 'priya',
          members: _euchreTable(),
          rules: _euchreRules(stickTheDealer: false),
        ),
      );
      expect(model.euchreStickTheDealer, isFalse);
      expect(model.euchreAllowDefendAlone, isFalse);
    });

    test('Big Two defaults to official rules in summary and getters', () {
      final model = LobbyViewModel.fromSession(
        _session(
          viewerId: 'priya',
          members: _heartsTable(),
          rules: GameRules(game: wire.Game.GAME_BIG_TWO, rulesVersion: '1'),
        ),
      );
      expect(model.isBigTwo, isTrue);
      expect(model.bigTwoThreeDiamondsEveryHand, isFalse);
      expect(model.bigTwoStopOnFirstOut, isFalse);
      expect(model.gameLabelText, 'Big Two · 4 seats');
      expect(
        model.settingsSummary,
        '4 seats · winner leads next hand · full finish',
      );
    });

    test('Big Two summary and getters reflect leader flips', () {
      final model = LobbyViewModel.fromSession(
        _session(
          viewerId: 'priya',
          members: _heartsTable(),
          rules: GameRules(
            game: wire.Game.GAME_BIG_TWO,
            rulesVersion: '1',
            bigTwo: BigTwoRules(
              threeDiamondsEveryHand: true,
              stopOnFirstOut: true,
            ),
          ),
        ),
      );
      expect(model.bigTwoThreeDiamondsEveryHand, isTrue);
      expect(model.bigTwoStopOnFirstOut, isTrue);
      expect(
        model.settingsSummary,
        '4 seats · 3♦ opens every hand · stop on first out',
      );
    });

    test('turnTimerSeconds is null by default and reflects wire setting', () {
      final off = LobbyViewModel.fromSession(_session(viewerId: 'priya'));
      expect(off.turnTimerSeconds, isNull);

      final on = LobbyViewModel.fromSession(
        _session(viewerId: 'priya')..turnTimerSeconds = 60,
      );
      expect(on.turnTimerSeconds, 60);
    });
  });

  group('LobbyRailHand.fromSession', () {
    test('returns null when no hand is active', () {
      final session = _session(viewerId: 'priya');
      expect(LobbyRailHand.fromSession(session), isNull);
    });

    test('maps board, summed pots and acting member, never own_cards', () {
      final session =
          _session(
              viewerId: 'devon',
              members: _holdEmTable(rail: ['devon']),
              rules: _holdEmRules(maxSeats: 6),
              phase: wire.Phase.PHASE_PLAYING,
            )
            ..activeHand = HandView(
              handId: 'h-1',
              stage: 'flop',
              actingMemberId: 'sam',
              ownCards: [
                wire.Card(rank: wire.Rank.RANK_TWO, suit: wire.Suit.SUIT_CLUBS),
              ],
              board: [
                wire.Card(
                  rank: wire.Rank.RANK_ACE,
                  suit: wire.Suit.SUIT_SPADES,
                ),
                wire.Card(
                  rank: wire.Rank.RANK_KING,
                  suit: wire.Suit.SUIT_HEARTS,
                ),
                wire.Card(
                  rank: wire.Rank.RANK_UNSPECIFIED,
                  suit: wire.Suit.SUIT_DIAMONDS,
                ),
              ],
              pots: [
                Pot(amount: Int64(150)),
                Pot(amount: Int64(75)),
              ],
            );

      final railHand = LobbyRailHand.fromSession(session)!;
      expect(railHand.board, const [
        PlayingCard(CardRank.ace, CardSuit.spades),
        PlayingCard(CardRank.king, CardSuit.hearts),
      ]);
      expect(railHand.pot, 225);
      expect(railHand.actingMemberId, 'sam');
      expect(railHand.handSizes, isEmpty);
    });

    test('maps current_play cards in play order and absent acting member', () {
      final session =
          _session(
              viewerId: 'devon',
              members: _heartsTable(rail: ['devon']),
              phase: wire.Phase.PHASE_PLAYING,
            )
            ..activeHand = HandView(
              handId: 'h-2',
              stage: 'playing',
              currentPlay: [
                wire.PlayedCards(
                  memberId: 'priya',
                  cards: [
                    wire.Card(
                      rank: wire.Rank.RANK_TWO,
                      suit: wire.Suit.SUIT_CLUBS,
                    ),
                  ],
                ),
                wire.PlayedCards(
                  memberId: 'sam',
                  cards: [
                    wire.Card(
                      rank: wire.Rank.RANK_QUEEN,
                      suit: wire.Suit.SUIT_SPADES,
                    ),
                  ],
                ),
              ],
            );

      final railHand = LobbyRailHand.fromSession(session)!;
      expect(railHand.board, const [
        PlayingCard(CardRank.two, CardSuit.clubs),
        PlayingCard(CardRank.queen, CardSuit.spades),
      ]);
      expect(railHand.pot, 0);
      expect(railHand.actingMemberId, '');
    });
  });
}

MemberView _member(
  String id,
  String name,
  int? seat, {
  int stack = 1000,
  bool ready = false,
  bool away = false,
}) {
  return MemberView(
    memberId: id,
    displayName: name,
    seatNumber: seat,
    stack: Int64(stack),
    ready: ready,
    away: away,
  );
}

GameRules _heartsRules({int target = 0}) {
  return GameRules(
    game: wire.Game.GAME_HEARTS,
    rulesVersion: '1',
    hearts: HeartsRules(targetScore: target),
  );
}

GameRules _holdEmRules({int maxSeats = 0}) {
  return GameRules(
    game: wire.Game.GAME_TEXAS_HOLD_EM,
    rulesVersion: '1',
    holdEm: HoldEmRules(
      smallBlind: Int64(10),
      bigBlind: Int64(20),
      startingStack: Int64(1000),
      maxSeats: maxSeats,
    ),
  );
}

GameRules _euchreRules({bool stickTheDealer = true}) {
  return GameRules(
    game: wire.Game.GAME_EUCHRE,
    rulesVersion: '1',
    euchre: EuchreRules(targetScore: 10, stickTheDealer: stickTheDealer),
  );
}

List<MemberView> _heartsTable({int seated = 4, List<String> rail = const []}) {
  const names = ['Priya', 'Sam', 'Jo', 'Mia'];
  const ids = ['priya', 'sam', 'jo', 'mia'];
  final members = <MemberView>[
    for (var i = 0; i < seated; i++)
      _member(ids[i], names[i], i + 1, stack: 1000 + i * 50, ready: i != 2),
    for (final id in rail)
      _member(id, id[0].toUpperCase() + id.substring(1), null),
  ];
  return members;
}

List<MemberView> _euchreTable({int seated = 4, List<String> rail = const []}) {
  return _heartsTable(seated: seated, rail: rail);
}

List<MemberView> _holdEmTable({int seated = 2, List<String> rail = const []}) {
  return _heartsTable(seated: seated, rail: rail);
}

SessionView _session({
  required String viewerId,
  List<MemberView>? members,
  GameRules? rules,
  wire.Phase phase = wire.Phase.PHASE_BETWEEN_HANDS,

  /// Projected leader (#570); the owner leads by default, as the
  /// server projects while the owner is connected. Null omits the
  /// field, as when nobody is connected.
  String? leaderId = 'priya',
}) {
  return SessionView(
    sessionId: 'table',
    title: 'Friday cards',
    phase: phase,
    ownerMemberId: 'priya',
    viewerMemberId: viewerId,
    members: members ?? _heartsTable(),
    selectedRules: rules ?? _heartsRules(),
    defaultStack: Int64(1000),
    leaderMemberId: leaderId,
  );
}
