# Texas Hold’em ruleset (`holdem` v1)

This document pins the MVP ruleset for No-Limit Texas Hold’em in Dekki. Betting-round state transitions are formally modeled in [HoldemBetting.tla](../../spec/HoldemBetting.tla); pot decomposition, eligibility, and odd-chip settlement are modeled in [HoldemPots.tla](../../spec/HoldemPots.tla) and [SettlementIntegration.tla](../../spec/SettlementIntegration.tla).

Three rules below were proposed defaults in [#40](https://github.com/markjen/dekki/issues/40); the owner confirmed all three in [#161](https://github.com/markjen/dekki/issues/161) (2026-11-29), so the variant is fully pinned:

1. **Blind structure**: fixed blinds (`small_blind`, `big_blind`) set by the host per game run, with no automatic escalation in the MVP (§2.1).
2. **Dead-button rule**: the standard dead-button rule (§2.3).
3. **Raise sizing and reopening**: standard no-limit (TDA) rules (§4.2).

These are the official rules and the defaults. On 2026-12-06 the owner set the policy for every game: official rules by default, and the table owner or leader may change a game's rule configuration in the admin UI. The blinds already work that way, because the host sets them per game run.

## 1. Table, deck, and stacks

- **Deck**: Standard 52-card deck, shuffled per hand with an unbiased Fisher–Yates shuffle (see [architecture](../architecture.md#commands-synchronization-and-audit)).
- **Players**: 2 to 10 seated players (table seat count is 6, 9, or 10 as configured by the host; a hand requires at least 2 seated players with positive stacks `stack > 0`).
- **Chips**: Integer play chips (`uint64`) scoped to the table. Checked integer arithmetic prevents negative stacks and overflow. Committed chips move from a player's stack into hand escrow (`inPot` / `contribution`).
- **No antes or straddles**: MVP Hold’em uses blinds only. Antes and live straddles are not supported in `holdem` v1.

## 2. Blinds, button, and seat movement

### 2.1 Blind structure

- The host sets fixed `small_blind` and `big_blind` in `HoldEmRules` ([holdem.proto](../../api/dekki/card/v1/holdem.proto)) when starting a game run.
- The host also sets the table's seat count in `HoldEmRules.max_seats` (6, 9, or 10; 0/omitted means the 10-seat default, #568). The service builds a seat map of exactly that size at `SelectGame`, so no seat beyond it can be taken.
- Blinds do **not** escalate automatically on a timer or hand count in MVP.
- Required invariant: `0 < small_blind <= big_blind`.
- If a player posting a blind has fewer chips than the blind amount, they post their entire remaining stack and are **all-in**.

### 2.2 Blind order

- **3 or more active seats**:
  - The seat immediately clockwise from the button posts the **small blind (SB)**.
  - The next occupied seat clockwise posts the **big blind (BB)**.
  - Preflop action starts with the first active non-all-in seat clockwise from the BB (under the gun; in 3-handed play this is the button).
- **Heads-up (2 active seats)**:
  - The **button** posts the **small blind (SB)**.
  - The other seat posts the **big blind (BB)**.
  - Preflop action starts with the **button (SB)**.
  - Postflop action starts with the **big blind** (first active non-all-in seat clockwise from the button).

### 2.3 Button movement, busts, joins, and the dead-button rule

Dekki uses the **dead-button** rule (standard TDA / WSOP tournament rule) so every player pays each blind fairly and never skips a big blind:

1. **First hand of a game run**: The button is assigned to the first eligible seat clockwise (or randomly drawn via pre-drawn hand entropy), and SB/BB are posted normally.
2. **Normal advance**: Between hands, the **big blind** always advances strictly one eligible seat clockwise (`stack > 0`). The small blind is placed on the eligible seat immediately counter-clockwise from the new big blind, and the button is placed immediately counter-clockwise from the small blind.
3. **Player busts or stands up**:
   - If the player who was due to post the **small blind** busts or leaves before the next hand, the big blind still advances normally to the next eligible seat clockwise. The small blind position is **dead** (no small blind is posted that hand), and the button remains on the vacated/previous seat (a **dead button**).
   - If the player who was due to post the **big blind** busts or leaves, the big blind advances to the next eligible seat clockwise. The player who posted the big blind on the previous hand posts the small blind, and the button may sit on an empty seat (dead button) until it advances onto an occupied seat on the following hand.
   - If the table transitions from 3+ players down to **2 players (heads-up)** after a bust, the player who was due to post the big blind posts the big blind, and the other player receives the button and posts the small blind.
4. **New player joins or rebuys**:
   - A member joining or sitting down during a hand waits until the hand finishes.
   - Between hands, a newly seated player with `stack > 0` is dealt into the next hand **unless** their seat falls strictly between the button and the big blind (the SB/button gap); in that case they sit out until the button passes their seat, avoiding a free button or displaced blinds. No missed-blind posting penalty is required in MVP play-chip games.

## 3. Streets and dealing

Each hand progresses through up to four betting streets:

1. **Preflop**: Post blinds, deal 2 private hole cards to each active seat (1 at a time clockwise starting left of the button), then run preflop betting.
2. **Flop**: Burn 1 card, deal 3 face-up community cards to the board, then run flop betting.
3. **Turn**: Burn 1 card, deal 1 face-up community card, then run turn betting.
4. **River**: Burn 1 card, deal 1 face-up community card, then run river betting.

- **Postflop action order**: On flop, turn, and river, action starts with the first active (non-folded, `stack > 0`) seat clockwise from the button.
- **All-in runout**: Whenever a street closes with at least 2 non-folded contenders and **at most 1** contender still holding chips (`stack > 0`), no further betting occurs. Remaining burn and community cards are dealt automatically through the river, and the hand proceeds directly to showdown.

## 4. Betting actions and `WagerTo` semantics

- `WagerTo` (`wager_to` in the planned `TurnCommand` proto, #79) **always** specifies the player's **cumulative chip commitment on the current street** (including any blind posted preflop), never an incremental delta.
- The server computes and returns the exact legal actions (`Check`, `CallOption`, `WagerOption`, `AllInOption`, `Fold`) in `HandView.legal_actions` (planned for #79).

### 4.1 Legal actions on a player's turn

Let `currentBet` be the highest `streetBet` on the current street, `lastFullRaise` be the size of the last full bet or raise (initialized to `big_blind` at the start of every street), and `lastActedBet[p]` be the `streetBet` level at which seat `p` last voluntarily acted on the current street (or unset if `p` has not yet acted on this street; posting a blind does not set `lastActedBet[p]`).

- **Check**: Legal iff `streetBet[p] == currentBet`.
- **Call**: Legal iff `streetBet[p] < currentBet`. Pays `min(stack[p], currentBet - streetBet[p])`. If `stack[p] <= currentBet - streetBet[p]`, the player is all-in.
- **Fold**: Legal iff `streetBet[p] < currentBet`. The player forfeits eligibility for all pots; their already-committed chips remain in the pot.
- **Bet / Raise (`WagerTo(target)`)**: Legal iff:
  1. `p` has **not** yet voluntarily acted on the current street (`lastActedBet[p]` unset), **or** `currentBet - lastActedBet[p] >= lastFullRaise` (action has reopened for `p` because `p` is facing at least a full raise since they last acted; posting a blind does not count as voluntarily acting, so the big blind retains its preflop option);
  2. At least one other non-folded contender still has chips (`stack > 0`);
  3. `currentBet < target <= streetBet[p] + stack[p]`; and
  4. Either `target >= currentBet + lastFullRaise` (**full bet/raise**), or `target == streetBet[p] + stack[p]` (**short all-in raise**).

### 4.2 Minimum raise and short all-in reopening (standard TDA no-limit rules)

- **Minimum opening bet (postflop)**: `big_blind` (or all-in if `stack < big_blind`).
- **Minimum full raise**: `currentBet + lastFullRaise`. A wager `target` is a **full bet or raise** iff `target >= currentBet + lastFullRaise` (equivalently `target - currentBet >= lastFullRaise`). Its raise size is measured from `currentBet` (`target - currentBet`), so `lastFullRaise` updates to `target - currentBet` and `currentBet` updates to `target`.
- **Short all-in raise**: If a player goes all-in for `target > currentBet` with `target - currentBet < lastFullRaise`:
  - `currentBet` increases to `target`;
  - `lastFullRaise` does **not** change;
  - Players who have **not** yet voluntarily acted on this street may still fold, call `target`, or make a full raise to at least `target + lastFullRaise` (or go all-in). If they make a full raise to `target' >= target + lastFullRaise`, the new `lastFullRaise` is `target' - target` (measured from `currentBet`, not from any earlier bet). For example, with blinds 1/2: A raises to 6 (full raise of 4), B goes all-in for 8 (short), and C raises to 12; C's raise size is `12 - 8 = 4`, so the next minimum raise is to 16.
  - **Per-player reopening**: A player `p` who has **already acted** on this street has raising reopened **only** if `currentBet - lastActedBet[p] >= lastFullRaise` when action returns to `p` (e.g., after a subsequent full raise, or after consecutive short all-ins that cumulatively reach at least `lastFullRaise` above `lastActedBet[p]`). Otherwise, `p` may only **call** `target` or **fold**.

### 4.3 Street close and uncalled-excess return

- A betting street closes when either:
  - Only 1 non-folded contender remains (**fold win**), or
  - Every non-folded contender with `stack > 0` has matched `currentBet` and (when 2+ contenders have chips) has voluntarily acted on the current street (`lastActedBet[p]` set).
- **Uncalled excess**: At street close, if a single seat has a strictly higher `streetBet` than every other seat (e.g., an uncalled bet/raise after all opponents fold, or an over-bet against a shorter all-in call or short blind), the excess above the second-highest `streetBet` is returned immediately from hand escrow back to that seat's stack before advancing the street or settling the hand.

### 4.4 Turn timer: automatic action

- When a seat's turn timer expires, the table plays **Check** if it is free (`streetBet[p] == currentBet`), else **Fold**. The delivery follows the turn-token rules in `spec/Timers.tla`: a late or repeated delivery has no effect once the seat has acted.

## 5. Fold wins, showdown, mucking, and settlement

- **Fold win**: If all opponents fold, any uncalled excess is returned to the last aggressor/blind, the remaining pot is awarded atomically to the sole remaining contender, and **no hole cards are revealed** (the winner's cards remain hidden in both live views and replays).
- **Hand evaluation**: Best 5-card poker hand formed from the player's 2 hole cards and the 5 community cards (standard Texas Hold’em rankings; suits have no rank).
- **Showdown order**:
  - If there was a bet or raise on the **river**, the last aggressor (the player who made the last bet or raise on the river) shows first, followed clockwise by each remaining contender.
  - If the river was checked through (or the hand reached showdown via an all-in runout with no river betting), the first contender clockwise from the button shows first, followed clockwise by each remaining contender.
- **Mucking**:
  - In an **all-in showdown**, all remaining contenders' hole cards are revealed automatically (no mucking when players are all-in, preventing collusion and chip dumping).
  - In a **non-all-in showdown**, the first player to show reveals their hand. Each subsequent contender clockwise whose hand **beats or ties** the best hand shown so far reveals their hand; a contender whose hand is strictly worse is automatically **mucked** (kept hidden from other players in live views and replays).
- **Side pots and odd chips**:
  - Final contributions (after uncalled-excess return) are decomposed into main and side pots as specified in [HoldemPots.tla](../../spec/HoldemPots.tla). Folded players' chips remain in their pot layers, but folded players are ineligible to win.
  - Each pot is divided evenly among its tied highest-ranking eligible contenders. Any remainder (odd chips) is awarded 1 chip at a time in fixed clockwise order starting from the seat immediately left of the button (including in heads-up, where the big blind is left of the button), matching [architecture.md](../architecture.md#portable-backend).
  - Settlement executes atomically under the shared `LedgerCore` conservation and settle-guard predicates ([SettlementIntegration.tla](../../spec/SettlementIntegration.tla)).

## 6. Model-to-code mapping (`HoldemBetting.tla`)

Each action in [HoldemBetting.tla](../../spec/HoldemBetting.tla) maps to a single atomic transaction (or reducer step inside the table's single-writer transaction). The `TurnCommand` Hold'em command variants below are **planned for #79** (`holdem.proto` and the `holdem` crate):

| Model action | Planned command / Engine step | Atomic boundary and precondition |
| --- | --- | --- |
| `Init` | `StartHand` (`holdem`, planned #79) | Single transaction pins seats, button, and the ledger's stacks — the deal plays the table's real stacks since #288, so the escrow is the members' chips — posts SB/BB (clamped to stack for short all-ins); moves blinds to escrow; sets `currentBet`, `lastFullRaise = big_blind`, unset `lastActedBet`, and first preflop actor (or triggers street close if all-in). |
| `Check(p)` | `ApplyCommand(TurnCommand::check)` *(planned #79)* | Single transaction verifies `p == turn`, `streetBet[p] == currentBet`, records `lastActedBet[p] = streetBet[p]`, and advances `turn` (or closes street). |
| `Call(p)` | `ApplyCommand(TurnCommand::call)` *(planned #79)* | Single transaction verifies `p == turn`, `streetBet[p] < currentBet`, moves `min(stack[p], currentBet - streetBet[p])` to escrow, records `lastActedBet[p] = streetBet'[p]`, and advances `turn`. |
| `Fold(p)` | `ApplyCommand(TurnCommand::fold)` *(planned #79)* | Single transaction verifies `p == turn`, `streetBet[p] < currentBet`, adds `p` to `folded`, records `lastActedBet[p]`, and advances `turn` (or closes street on fold win). |
| `WagerTo(p, target)` | `ApplyCommand(TurnCommand::wager_to)` *(planned #79)* | Single transaction verifies `p == turn`, `MayRaise(p)` (`lastActedBet[p]` unset or `currentBet - lastActedBet[p] >= lastFullRaise`), another contender has chips, and `target` is legal (`>= currentBet + lastFullRaise` or all-in); moves `target - streetBet[p]` to escrow; updates `currentBet = target`, `lastActedBet[p] = target`, and (when `target >= currentBet + lastFullRaise`) `lastFullRaise = target - currentBet`. |
| `CloseStreet` | Engine street-close / runout transition *(planned #79)* | Executed atomically at the end of the closing command transaction: returns any uncalled excess to its owner, then ends the hand (`fold_win` or `showdown`) or deals the next street (running out remaining streets when `<= 1` contender has chips). |
