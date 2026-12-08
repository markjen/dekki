# Game rules

A game run pins one set of rules, and the run plays that version through:
selecting a different game stays between hands, so the flow never changes
game mid-hand. The rules version is part of `GameRules` and part of every
hand's identity, so replays are deterministic.

```proto
message GameRules {
  Game game = 1;
  string rules_version = 2;
  oneof settings {
    HoldEmRules hold_em = 3;
    HeartsRules hearts = 4;
    BigTwoRules big_two = 5;
    EuchreRules euchre = 6;
  }
}
```

`rules_version` is a string on the wire (for example `"1"`); the game
modules pin it as a number internally. A run that names a rules version
the server does not implement is refused — there is no silent fallback
to another version.

## Current versions

| Game | `rules_version` | Rules doc | Notes |
| --- | --- | --- | --- |
| Texas Hold'em | `"1"` | [docs/rules/holdem.md](../rules/holdem.md) | Blinds only; no antes or straddles. `starting_stack` is not yet wired to the module config (#64): the run layer passes real per-seat stacks when it deals. |
| Hearts | `"1"` | [docs/rules/hearts.md](../rules/hearts.md) | Target score 100 by default (`target_score` 0 means 100). |
| Big Two | `"1"` | [docs/rules/big-two.md](../rules/big-two.md) | Official defaults (both false, confirmed #158): the previous hand's 1st-place finisher leads hand 2 and later with any legal combination, and play continues to a full finishing order. The session owner or leader can toggle `three_diamonds_every_hand` (3♦ opens every hand) and `stop_on_first_out` (hand ends on the first player out; others rank by cards left) in the admin UI for the next hand (`set_big_two_config`, between hands only, #550). |
| Euchre | `"1"` | [docs/rules/euchre.md](../rules/euchre.md) | `stick_the_dealer` default is the official default (confirmed Dec 6, 2026, #42); the module implements both behaviours, and the session owner or leader can flip it in the admin UI for the next hand (`set_euchre_config`, between hands only). API clients must send `stick_the_dealer: true` for the official game — a present `EuchreRules` block without the field reads as redeal (proto3 bools default false). `allow_defend_alone` defaults to false (official rules, #42); the session owner or leader can turn it on for the next hand the same way, letting a defender defend alone against a lone maker. |

The rules docs are the authority for each variant; the proto messages
carry only the settings a run needs (`HoldEmRules`, `HeartsRules`,
`BigTwoRules`, `EuchreRules`). Formal models live in
[`spec/`](../../spec/) (for example `spec/Euchre.tla`).

## The rule catalog

`GetRuleCatalog` lists one option per game, with player counts, the
defaults to select, and the pinned rules version:

```proto
message RuleOption {
  GameRules defaults = 1;
  uint32 min_players = 2;
  uint32 max_players = 3;
  bool uses_betting = 4;
}
```

**Today the catalog is a fixed interop fixture, not the production
catalog**: the HTTP route serves one Hold'em entry with
`rules_version` `"interop-v1"`, `small_blind` 1, `big_blind` 2,
`starting_stack` 100, 2–10 players, betting. The interop CI asserts on
that entry, so it stays until the game modules land (#76–#79) and the
catalog switches to the production catalog built from the registered
modules. The production catalog is currently empty — the four real
games register there when their modules land — and it never contains
the scripted test mini-game, which has no proto game.

Clients should treat the catalog as data, not as a constant: fetch it,
offer its options, and send back the `defaults` of the option the host
chose. Do not hard-code `interop-v1`; it is a fixture version that will
disappear.

## Selecting a game

```ts
await dekki.selectGame(session.sessionId, {
  game: Game.GAME_TEXAS_HOLD_EM,
  rulesVersion: '1',
  settings: {
    case: 'holdEm',
    value: { smallBlind: 1n, bigBlind: 2n, startingStack: 100n },
  },
});
```

`select_game` is an `ApplyCommand`, so it follows the command rules:
acting leader only, between hands, idempotent on `request_id`, committed
against `expected_state_version`. Selecting the same version again starts
a new run. A hand in progress pins its game and rules version; a
selection drafted before a hand started has no effect once the hand is
under way.

Switching games keeps seats and stacks (#84, modelled in
[TableSwitch](../../spec/TableSwitch.tla)): the switch preview is
pre-filled with the players who would play the new game — seats 1–4 in
clockwise order from the button for a 4-seat game, everyone else to the
rail — and switching to Hold'em keeps every seated member, with the rest
of the larger seat map open for the rail to fill. Stacks are untouched by
the switch, each game's own score history is kept, and the new run starts
at zero.

## Views and legality

Each game exposes its own view message, filtered to the viewer: the
viewer's own hand, the public state, and the legal actions with their
ranges and explanations.

- **Hold'em** — `HoldEmView`: phase, seats, blinds, board, own hole
  cards, pots, legal actions (`check`, `call`, `wager` with min/max
  street totals, `fold`, `all_in`), street commitments, showdown
  reveals and awards. Burn cards stay hidden; folded and mucked hands
  show only to their owner.
- **Hearts** — `HeartsView`: phase, pass direction, hand and trick
  numbers, match scores, per-card legality with a human-readable
  explanation (`HeartsCardLegality`), hand sizes as counts only. Other
  seats' hands and the faces of won tricks are never included.
- **Big Two** — `BigTwoView`: the current play and its owner, passed
  seats, turn seat, finish order, cards left per seat, rank-pattern
  groups for the viewer's hand, and whether hand 1's opening play must
  still contain the 3 of diamonds.
- **Euchre** — `EuchreView`: phase, trump, upcard, dealer/turn/maker/
  alone seats, the viewer's hand with bower flags (`is_left_bower`,
  `counts_as_trump`), the current trick, team tricks and points, and
  the legal moves with explanations. The kitty stays hidden.

Turn actions go through `TurnCommand`, which carries exactly one
per-game slot (`hearts`, `hold_em`, `big_two`, `euchre`). The retired
generic turn actions (tags 2–11) are reserved and must never be reused
(#168); see [compatibility](compatibility.md#changelog).
