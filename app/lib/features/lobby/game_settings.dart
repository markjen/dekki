/// Per-game settings for Choose game in the lobby
/// (`docs/user-flows.md`, "Lobby, game selection and switching").
///
/// Each choice builds the [GameRules] the `select_game` command carries.
/// All four modules pin rules version `"1"`. The settings show the values
/// the existing APIs carry; nothing here invents a decided value:
///
/// * Hold'em seats (6/9/10) travel on the wire in `HoldEmRules.max_seats`
///   (#568): the sheet's choice is sent with `select_game`, the service
///   builds a seat map of exactly that size, and re-selecting prefills
///   the choice from the current rules (0/omitted means the 10-seat
///   default).
/// * Hold'em blinds have no decided structure (owner decision #161):
///   the sheet edits the small/big blind numbers from the current rules
///   (placeholder 10/20 when none are set) instead of offering the
///   mockup's 5/10, 10/20, 25/50 presets as decided values.
/// * The starting stack edits the table default (`set_default_stack`,
///   #63) as well as the rules' `starting_stack`; the run layer passes
///   real per-seat stacks when it deals (#64).
/// * Hearts target 0 means the engine default of 100; Euchre target 0
///   means the proto default of 10. Euchre's `stick_the_dealer` is the
///   official default (true, confirmed Dec 6, 2026, #42) and
///   `allow_defend_alone` defaults to false (official rules); both are
///   carried through Choose game so re-selecting keeps a leader's flip.
library;

import 'package:fixnum/fixnum.dart';

import '../../api/gen/dekki/card/v1/big_two.pb.dart';
import '../../api/gen/dekki/card/v1/common.pb.dart' as wire;
import '../../api/gen/dekki/card/v1/euchre.pb.dart';
import '../../api/gen/dekki/card/v1/hearts.pb.dart';
import '../../api/gen/dekki/card/v1/holdem.pb.dart';
import '../../api/gen/dekki/card/v1/table.pb.dart';

/// The rules version every game module pins today.
const String lobbyRulesVersion = '1';

/// Placeholder blinds shown when no Hold'em rules are set yet. Not a
/// decided blind structure — see #161.
const int placeholderSmallBlind = 10;
const int placeholderBigBlind = 20;

/// Placeholder starting stack shown when neither the rules nor the table
/// default carries one. Not a decided default — the mockup's value.
const int placeholderStartingStack = 1000;

/// Engine default Hearts target score (`DEFAULT_TARGET_SCORE`).
const int defaultHeartsTarget = 100;

/// Proto default Euchre target score.
const int defaultEuchreTarget = 10;

/// The games Choose game offers, in mockup order.
enum LobbyGame {
  texasHoldEm,
  hearts,
  bigTwo,
  euchre;

  wire.Game get protoGame => switch (this) {
    LobbyGame.texasHoldEm => wire.Game.GAME_TEXAS_HOLD_EM,
    LobbyGame.hearts => wire.Game.GAME_HEARTS,
    LobbyGame.bigTwo => wire.Game.GAME_BIG_TWO,
    LobbyGame.euchre => wire.Game.GAME_EUCHRE,
  };

  String get label => switch (this) {
    LobbyGame.texasHoldEm => 'Hold’em',
    LobbyGame.hearts => 'Hearts',
    LobbyGame.bigTwo => 'Big Two',
    LobbyGame.euchre => 'Euchre',
  };

  /// Seating and scoring requirements, shown under the game name.
  String get requirement => switch (this) {
    LobbyGame.texasHoldEm => '6, 9 or 10 seats · blinds and starting stack',
    LobbyGame.hearts => '4 seats · match to a target score',
    LobbyGame.bigTwo => '4 seats · pinned variant',
    LobbyGame.euchre => '4 seats · opposing teams · target score',
  };

  static LobbyGame? fromProto(wire.Game game) => switch (game) {
    wire.Game.GAME_TEXAS_HOLD_EM => LobbyGame.texasHoldEm,
    wire.Game.GAME_HEARTS => LobbyGame.hearts,
    wire.Game.GAME_BIG_TWO => LobbyGame.bigTwo,
    wire.Game.GAME_EUCHRE => LobbyGame.euchre,
    _ => null,
  };
}

/// One game's settings as the Choose game sheet edits them.
class LobbyGameSettings {
  const LobbyGameSettings.holdEm({
    required this.seats,
    required this.smallBlind,
    required this.bigBlind,
    required this.startingStack,
  }) : game = LobbyGame.texasHoldEm,
       targetScore = 0,
       stickTheDealer = false,
       allowDefendAlone = false,
       threeDiamondsEveryHand = false,
       stopOnFirstOut = false;

  const LobbyGameSettings.hearts({required this.targetScore})
    : game = LobbyGame.hearts,
      seats = 4,
      smallBlind = 0,
      bigBlind = 0,
      startingStack = 0,
      stickTheDealer = false,
      allowDefendAlone = false,
      threeDiamondsEveryHand = false,
      stopOnFirstOut = false;

  const LobbyGameSettings.bigTwo({
    this.threeDiamondsEveryHand = false,
    this.stopOnFirstOut = false,
  }) : game = LobbyGame.bigTwo,
       seats = 4,
       smallBlind = 0,
       bigBlind = 0,
       startingStack = 0,
       targetScore = 0,
       stickTheDealer = false,
       allowDefendAlone = false;

  const LobbyGameSettings.euchre({
    required this.targetScore,
    this.stickTheDealer = true,
    this.allowDefendAlone = false,
  }) : game = LobbyGame.euchre,
       seats = 4,
       smallBlind = 0,
       bigBlind = 0,
       startingStack = 0,
       threeDiamondsEveryHand = false,
       stopOnFirstOut = false;

  final LobbyGame game;

  /// Hold'em seat count (6, 9 or 10), sent on the wire as
  /// `HoldEmRules.max_seats` (#568).
  final int seats;

  final int smallBlind;
  final int bigBlind;
  final int startingStack;
  final int targetScore;

  /// Euchre only: whether the dealer must name trump when everyone
  /// passes in the second round (stick-the-dealer, the official default
  /// per #42) instead of redealing. Carried through Choose game so
  /// re-selecting Euchre does not silently reset a leader's flip.
  final bool stickTheDealer;

  /// Euchre only: whether a defender may defend alone against a lone
  /// maker (off, the official default per #42). Carried through Choose
  /// game so re-selecting Euchre does not silently reset a leader's flip.
  final bool allowDefendAlone;

  /// Big Two only: whether 3♦ opens every hand instead of the previous
  /// hand's winner leading hands 2 and later (#550). Carried through
  /// Choose game so re-selecting Big Two preserves a leader's flip.
  final bool threeDiamondsEveryHand;

  /// Big Two only: whether the hand stops when the first player goes out
  /// and ranks the other three by cards left (#550). Carried through
  /// Choose game so re-selecting Big Two preserves a leader's flip.
  final bool stopOnFirstOut;

  /// Defaults for [game], prefilled from the current rules when they are
  /// for the same game, else from the table default stack.
  static LobbyGameSettings defaultsFor(
    LobbyGame game,
    GameRules? currentRules, {
    int currentDefaultStack = 0,
  }) {
    return switch (game) {
      LobbyGame.texasHoldEm => () {
        final current = currentRules?.hasHoldEm() == true
            ? currentRules!.holdEm
            : null;
        final stack = current?.startingStack.toInt() ?? 0;
        final small = current?.smallBlind.toInt() ?? 0;
        final big = current?.bigBlind.toInt() ?? 0;
        final seats = current?.maxSeats ?? 0;
        return LobbyGameSettings.holdEm(
          seats: seats == 6 || seats == 9 || seats == 10 ? seats : 10,
          smallBlind: small > 0 ? small : placeholderSmallBlind,
          bigBlind: big > 0 ? big : placeholderBigBlind,
          startingStack: stack > 0
              ? stack
              : currentDefaultStack > 0
              ? currentDefaultStack
              : placeholderStartingStack,
        );
      }(),
      LobbyGame.hearts => LobbyGameSettings.hearts(
        targetScore:
            currentRules?.hasHearts() == true &&
                currentRules!.hearts.targetScore > 0
            ? currentRules.hearts.targetScore
            : defaultHeartsTarget,
      ),
      LobbyGame.bigTwo => LobbyGameSettings.bigTwo(
        threeDiamondsEveryHand:
            currentRules?.hasBigTwo() == true &&
            currentRules!.bigTwo.threeDiamondsEveryHand,
        stopOnFirstOut:
            currentRules?.hasBigTwo() == true &&
            currentRules!.bigTwo.stopOnFirstOut,
      ),
      LobbyGame.euchre => LobbyGameSettings.euchre(
        targetScore:
            currentRules?.hasEuchre() == true &&
                currentRules!.euchre.targetScore > 0
            ? currentRules.euchre.targetScore
            : defaultEuchreTarget,
        // Carry the current flip through: re-selecting Euchre must not
        // silently reset a leader's stick/redeal choice (#42).
        stickTheDealer:
            currentRules?.hasEuchre() != true ||
            currentRules!.euchre.stickTheDealer,
        allowDefendAlone:
            currentRules?.hasEuchre() == true &&
            currentRules!.euchre.allowDefendAlone,
      ),
    };
  }

  /// UI validation error, or null when the settings can be submitted.
  String? validate() {
    return switch (game) {
      LobbyGame.texasHoldEm => () {
        if (seats != 6 && seats != 9 && seats != 10) {
          return 'Hold’em seats must be 6, 9 or 10.';
        }
        if (smallBlind < 1) return 'Enter a small blind of at least 1.';
        if (bigBlind <= smallBlind) {
          return 'The big blind must be larger than the small blind.';
        }
        if (startingStack < 1) {
          return 'Enter a starting stack of at least 1.';
        }
        return null;
      }(),
      LobbyGame.hearts || LobbyGame.euchre =>
        targetScore < 1 ? 'Enter a target score of at least 1.' : null,
      LobbyGame.bigTwo => null,
    };
  }

  /// The `select_game` payload for these settings.
  GameRules toRules() {
    return switch (game) {
      LobbyGame.texasHoldEm => GameRules(
        game: wire.Game.GAME_TEXAS_HOLD_EM,
        rulesVersion: lobbyRulesVersion,
        holdEm: HoldEmRules(
          smallBlind: Int64(smallBlind),
          bigBlind: Int64(bigBlind),
          startingStack: Int64(startingStack),
          maxSeats: seats,
        ),
      ),
      LobbyGame.hearts => GameRules(
        game: wire.Game.GAME_HEARTS,
        rulesVersion: lobbyRulesVersion,
        hearts: HeartsRules(targetScore: targetScore),
      ),
      LobbyGame.bigTwo => GameRules(
        game: wire.Game.GAME_BIG_TWO,
        rulesVersion: lobbyRulesVersion,
        bigTwo: BigTwoRules(
          threeDiamondsEveryHand: threeDiamondsEveryHand,
          stopOnFirstOut: stopOnFirstOut,
        ),
      ),
      LobbyGame.euchre => GameRules(
        game: wire.Game.GAME_EUCHRE,
        rulesVersion: lobbyRulesVersion,
        euchre: EuchreRules(
          targetScore: targetScore,
          stickTheDealer: stickTheDealer,
          allowDefendAlone: allowDefendAlone,
        ),
      ),
    };
  }
}
