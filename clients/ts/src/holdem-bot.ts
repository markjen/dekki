// A trivial Texas Hold'em bot for the staging E2E suite (#191).
//
// It plays the obvious move and nothing more: check when checking is
// offered, otherwise call. It never wagers, folds, or goes all-in, so
// with the suite's 1/2 blinds and 100-chip stacks every bot stays in
// and the hand runs through all four streets to a showdown. It exists
// to show the shape of a betting decision over the wire types, not to
// win.
//
// The decision reads only the acting seat's own legal actions from its
// authorized hand view — no hole cards, its own or anyone else's — so
// the hidden-card boundary is respected by construction. Betting
// itself is submitted through ApplyCommand.

import { create } from '@bufbuild/protobuf';
import { Game } from './gen/dekki/card/v1/common_pb';
import { GameRulesSchema, type GameRules } from './gen/dekki/card/v1/table_pb';
import { HoldEmRulesSchema } from './gen/dekki/card/v1/holdem_pb';

export { Game, type GameRules };

/**
 * Hold'em rules for the suite: 1/2 blinds and a 100-chip starting
 * stack (the module defaults), pinned explicitly so the scripted
 * hand's pot arithmetic does not drift if the defaults change.
 */
export function holdemRules(rulesVersion = '1'): GameRules {
  return create(GameRulesSchema, {
    game: Game.TEXAS_HOLD_EM,
    rulesVersion,
    settings: {
      case: 'holdEm',
      value: create(HoldEmRulesSchema, {
        smallBlind: 1n,
        bigBlind: 2n,
        startingStack: 100n,
      }),
    },
  });
}

/** The betting actions the bot can choose between. */
export type HoldemBotAction = 'check' | 'call';

/**
 * Choose the bot's action from the legal-action cases the acting
 * seat's view offers (e.g. `['check', 'wager', 'fold']`): check when
 * offered, else call when offered, else `undefined` — the caller
 * treats that as a served-but-broken view, since a seat that can
 * neither check nor call has no passive move and this bot never
 * wagers or folds.
 */
export function chooseHoldemAction(
  legalActionCases: readonly string[],
): HoldemBotAction | undefined {
  if (legalActionCases.includes('check')) {
    return 'check';
  }
  if (legalActionCases.includes('call')) {
    return 'call';
  }
  return undefined;
}
