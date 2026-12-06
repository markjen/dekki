import 'package:dekki/api/gen/dekki/card/v1/big_two.pb.dart';
import 'package:dekki/api/gen/dekki/card/v1/common.pb.dart' as wire;
import 'package:dekki/api/gen/dekki/card/v1/euchre.pb.dart';
import 'package:dekki/api/gen/dekki/card/v1/hearts.pb.dart';
import 'package:dekki/api/gen/dekki/card/v1/holdem.pb.dart';
import 'package:dekki/api/gen/dekki/card/v1/table.pb.dart';
import 'package:dekki/features/lobby/game_settings.dart';
import 'package:fixnum/fixnum.dart';
import 'package:flutter_test/flutter_test.dart';

void main() {
  group('defaults', () {
    test('Hold’em defaults to 10 seats and placeholder blinds/stack', () {
      final settings = LobbyGameSettings.defaultsFor(
        LobbyGame.texasHoldEm,
        null,
      );
      expect(settings.seats, 10);
      expect(settings.smallBlind, 10);
      expect(settings.bigBlind, 20);
      expect(settings.startingStack, 1000);
      expect(settings.validate(), isNull);
    });

    test('Hold’em prefills the table default stack', () {
      final settings = LobbyGameSettings.defaultsFor(
        LobbyGame.texasHoldEm,
        null,
        currentDefaultStack: 500,
      );
      expect(settings.startingStack, 500);
    });

    test('Hold’em prefills the current rules', () {
      final settings = LobbyGameSettings.defaultsFor(
        LobbyGame.texasHoldEm,
        GameRules(
          game: wire.Game.GAME_TEXAS_HOLD_EM,
          rulesVersion: '1',
          holdEm: HoldEmRules(
            smallBlind: Int64(5),
            bigBlind: Int64(10),
            startingStack: Int64(2000),
          ),
        ),
      );
      expect(settings.smallBlind, 5);
      expect(settings.bigBlind, 10);
      expect(settings.startingStack, 2000);
      // No seat count on the wire means the 10-seat default.
      expect(settings.seats, 10);
    });

    test('Hold’em prefills the seat count from the current rules', () {
      final settings = LobbyGameSettings.defaultsFor(
        LobbyGame.texasHoldEm,
        GameRules(
          game: wire.Game.GAME_TEXAS_HOLD_EM,
          rulesVersion: '1',
          holdEm: HoldEmRules(
            smallBlind: Int64(5),
            bigBlind: Int64(10),
            startingStack: Int64(2000),
            maxSeats: 9,
          ),
        ),
      );
      expect(settings.seats, 9);
      expect(settings.toRules().holdEm.maxSeats, 9);
    });

    test('Hearts defaults to the engine target of 100', () {
      final settings = LobbyGameSettings.defaultsFor(LobbyGame.hearts, null);
      expect(settings.targetScore, 100);
      final current = LobbyGameSettings.defaultsFor(
        LobbyGame.hearts,
        GameRules(
          game: wire.Game.GAME_HEARTS,
          rulesVersion: '1',
          hearts: HeartsRules(targetScore: 50),
        ),
      );
      expect(current.targetScore, 50);
    });

    test('Euchre defaults to the proto target of 10', () {
      final settings = LobbyGameSettings.defaultsFor(LobbyGame.euchre, null);
      expect(settings.targetScore, 10);
    });
  });

  group('validation', () {
    test('Hold’em rejects a big blind at or below the small blind', () {
      const settings = LobbyGameSettings.holdEm(
        seats: 10,
        smallBlind: 20,
        bigBlind: 20,
        startingStack: 1000,
      );
      expect(settings.validate(), contains('big blind'));
    });

    test('Hold’em rejects a zero starting stack', () {
      const settings = LobbyGameSettings.holdEm(
        seats: 10,
        smallBlind: 10,
        bigBlind: 20,
        startingStack: 0,
      );
      expect(settings.validate(), contains('starting stack'));
    });

    test('Hold’em rejects an unsupported seat count', () {
      const settings = LobbyGameSettings.holdEm(
        seats: 8,
        smallBlind: 10,
        bigBlind: 20,
        startingStack: 1000,
      );
      expect(settings.validate(), contains('6, 9 or 10'));
    });

    test('Hearts and Euchre reject a zero target', () {
      const hearts = LobbyGameSettings.hearts(targetScore: 0);
      expect(hearts.validate(), contains('target score'));
      const euchre = LobbyGameSettings.euchre(targetScore: 0);
      expect(euchre.validate(), contains('target score'));
    });

    test('Big Two needs no settings', () {
      const settings = LobbyGameSettings.bigTwo();
      expect(settings.validate(), isNull);
    });
  });

  group('wire payloads', () {
    test('Hold’em rules carry blinds, stack, seats and version 1', () {
      const settings = LobbyGameSettings.holdEm(
        seats: 6,
        smallBlind: 10,
        bigBlind: 20,
        startingStack: 1000,
      );
      final rules = settings.toRules();
      expect(rules.game, wire.Game.GAME_TEXAS_HOLD_EM);
      expect(rules.rulesVersion, '1');
      expect(rules.holdEm.smallBlind, Int64(10));
      expect(rules.holdEm.bigBlind, Int64(20));
      expect(rules.holdEm.startingStack, Int64(1000));
      expect(rules.holdEm.maxSeats, 6);
    });

    test('Hearts rules carry the target', () {
      const settings = LobbyGameSettings.hearts(targetScore: 50);
      final rules = settings.toRules();
      expect(rules.game, wire.Game.GAME_HEARTS);
      expect(rules.rulesVersion, '1');
      expect(rules.hearts.targetScore, 50);
    });

    test('Euchre rules carry the target and the official stick default', () {
      const settings = LobbyGameSettings.euchre(targetScore: 10);
      final rules = settings.toRules();
      expect(rules.game, wire.Game.GAME_EUCHRE);
      expect(rules.euchre.targetScore, 10);
      expect(rules.euchre.stickTheDealer, isTrue);
      expect(rules.euchre.allowDefendAlone, isFalse);
    });

    test('Euchre rules carry a defend-alone flip', () {
      const settings = LobbyGameSettings.euchre(
        targetScore: 10,
        allowDefendAlone: true,
      );
      expect(settings.toRules().euchre.allowDefendAlone, isTrue);
    });

    test('Choose game carries a leader’s redeal flip through', () {
      final current = GameRules(
        game: wire.Game.GAME_EUCHRE,
        rulesVersion: '1',
        euchre: EuchreRules(targetScore: 10, stickTheDealer: false),
      );
      final settings = LobbyGameSettings.defaultsFor(LobbyGame.euchre, current);
      expect(settings.stickTheDealer, isFalse);
      expect(settings.toRules().euchre.stickTheDealer, isFalse);
    });

    test('Big Two rules default to official rules', () {
      const settings = LobbyGameSettings.bigTwo();
      final rules = settings.toRules();
      expect(rules.game, wire.Game.GAME_BIG_TWO);
      expect(rules.hasBigTwo(), isTrue);
      expect(rules.bigTwo.threeDiamondsEveryHand, isFalse);
      expect(rules.bigTwo.stopOnFirstOut, isFalse);
    });

    test('Choose game carries a leader’s Big Two flips through', () {
      final current = GameRules(
        game: wire.Game.GAME_BIG_TWO,
        rulesVersion: '1',
        bigTwo: BigTwoRules(threeDiamondsEveryHand: true, stopOnFirstOut: true),
      );
      final settings = LobbyGameSettings.defaultsFor(LobbyGame.bigTwo, current);
      expect(settings.threeDiamondsEveryHand, isTrue);
      expect(settings.stopOnFirstOut, isTrue);
      expect(settings.toRules().bigTwo.threeDiamondsEveryHand, isTrue);
      expect(settings.toRules().bigTwo.stopOnFirstOut, isTrue);
    });

    test('LobbyGame maps to and from the wire game', () {
      for (final game in LobbyGame.values) {
        expect(LobbyGame.fromProto(game.protoGame), game);
      }
      expect(LobbyGame.fromProto(wire.Game.GAME_UNSPECIFIED), isNull);
    });
  });
}
