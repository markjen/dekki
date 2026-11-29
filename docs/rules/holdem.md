# Texas Hold’em ruleset (`holdem` v1)

This document pins the MVP ruleset for No-Limit Texas Hold’em in Dekki. Betting-round state transitions are formally modeled in [HoldemBetting.tla](../../spec/HoldemBetting.tla); pot decomposition, eligibility, and odd-chip settlement are modeled in [HoldemPots.tla](../../spec/HoldemPots.tla) and [SettlementIntegration.tla](../../spec/SettlementIntegration.tla).

> **Owner decisions proposed for confirmation**:
> 1. **Blind structure**: Fixed blinds (`small_blind`, `big_blind`) configured by the host per game run, with no automatic blind escalation in MVP (`small_blind > 0`, `big_blind >= small_blind`, typically `big_blind = 2 * small_blind`; host may adjust between runs).
> 2. **Dead-button rule**: Standard **dead-button** rule (big blind always advances strictly one occupied seat clockwise each hand; the small blind and button follow behind it, leaving a dead button or dead small blind when seats bust or leave).

## 1. Table, deck, and stacks

- **Deck**: Standard 52-card deck, shuffled per hand with an unbiased Fisher–Yates shuffle (see [architecture](../architecture.md#commands-synchronization-and-audit)).
- **Players**: 2 to 10 seated players (table seat count is 6, 9, or 10 as configured by the host; a hand requires at least 2 seated players with positive stacks `stack > 0`).
- **Chips**: Integer play chips (`uint64`) scoped to the table. Checked integer arithmetic prevents negative stacks and overflow. Committed chips move from a player's stack into hand escrow (`inPot` / `contribution`).
- **No antes or straddles**: MVP Hold’em uses blinds only. Antes and live straddles are not supported in `holdem` v1.

## 2. Blinds, button, and seat movement

### 2.1 Blind structure (proposed default)

- The host sets fixed `small_blind` and `big_blind` in `HoldEmRules` ([card_table.proto](../../api/dekki/card/v1/card_table.proto)) when starting a game run.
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

### 2.3 Button movement, busts, joins, and the dead-button rule (proposed default)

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

- `WagerTo` (`wager_to` in `TurnCommand`) **always** specifies the player's **cumulative chip commitment on the current street** (including any blind posted preflop), never an incremental delta.
- The server computes and returns the exact legal actions (`Check`, `CallOption`, `WagerOption`, `AllInOption`, `Fold`) in `HandView.legal_actions`.

### 4.1 Legal actions on a player's turn

Let `currentBet` be the highest `streetBet` on the current street, `lastFullBet` be the `streetBet` level of the last full bet or raise (`currentBet` after blinds preflop; `0` at the start of postflop streets), and `lastFullRaise` be the size of the last full bet or raise (initialized to `big_blind` at the start of every street).

- **Check**: Legal iff `streetBet[p] == currentBet`.
- **Call**: Legal iff `streetBet[p] < currentBet`. Pays `min(stack[p], currentBet - streetBet[p])`. If `stack[p] <= currentBet - streetBet[p]`, the player is all-in.
- **Fold**: Legal iff `streetBet[p] < currentBet`. The player forfeits eligibility for all pots; their already-committed chips remain in the pot.
- **Bet / Raise (`WagerTo(target)`)**: Legal iff:
  1. `p` has **not** already acted since the start of the street or since the last full raise (posting a blind does not count as voluntarily acting, so the big blind retains its preflop option);
  2. At least one other non-folded contender still has chips (`stack > 0`);
  3. `currentBet < target <= streetBet[p] + stack[p]`; and
  4. Either `target >= currentBet + lastFullRaise` (**full bet/raise**), or `target == streetBet[p] + stack[p]` (**short all-in raise**).

### 4.2 Minimum raise and short all-in reopening

- **Minimum opening bet (postflop)**: `big_blind` (or all-in if `stack < big_blind`).
- **Minimum full raise**: `currentBet + lastFullRaise`. When a player makes a full bet or raise (`target - lastFullBet >= lastFullRaise`), `lastFullRaise` updates to `target - lastFullBet`, `lastFullBet` updates to `target`, and action **reopens** for all other active players.
- **Short all-in raise**: If a player goes all-in for `target > currentBet` with `target - lastFullBet < lastFullRaise`:
  - `currentBet` increases to `target`;
  - `lastFullRaise` and `lastFullBet` do **not** change;
  - Players who have **not** yet acted on this street may still fold, call `target`, or raise to at least `target + lastFullRaise` (or all-in);
  - Players who have **already acted** on this street do **not** have raising reopened — they may only **call** `target` or **fold**.
  - If two or more consecutive short all-in raises cumulatively increase the bet by at least `lastFullRaise` above `lastFullBet`, that cumulative increase constitutes a full raise and reopens action.

### 4.3 Street close and uncalled-excess return

- A betting street closes when either:
  - Only 1 non-folded contender remains (**fold win**), or
  - Every non-folded contender with `stack > 0` has matched `currentBet` and (when 2+ contenders have chips) has voluntarily acted since the last full raise.
- **Uncalled excess**: At street close, if a single seat has a strictly higher `streetBet` than every other seat (e.g., an uncalled bet/raise after all opponents fold, or an over-bet against a shorter all-in call or short blind), the excess above the second-highest `streetBet` is returned immediately from hand escrow back to that seat's stack before advancing the street or settling the hand.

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

Each action in [HoldemBetting.tla](../../spec/HoldemBetting.tla) maps to a single atomic transaction (or reducer step inside the table's single-writer transaction):

| Model action | Command / Engine step | Atomic boundary and precondition |
| --- | --- | --- |
| `Init` | `StartHand` (`holdem`) | Single transaction pins seats, button, and stacks; posts SB/BB (clamped to stack for short all-ins); moves blinds to escrow; sets `currentBet`, `lastFullRaise = big_blind`, and first preflop actor (or triggers street close if all-in). |
| `Check(p)` | `ApplyCommand(TurnCommand::check)` | Single transaction verifies `p == turn`, `streetBet[p] == currentBet`, marks `p` acted, and advances `turn` (or closes street). |
| `Call(p)` | `ApplyCommand(TurnCommand::call)` | Single transaction verifies `p == turn`, `streetBet[p] < currentBet`, moves `min(stack[p], currentBet - streetBet[p])` to escrow, marks `p` acted, and advances `turn`. |
| `Fold(p)` | `ApplyCommand(TurnCommand::fold)` | Single transaction verifies `p == turn`, `streetBet[p] < currentBet`, adds `p` to `folded`, and advances `turn` (or closes street on fold win). |
| `WagerTo(p, target)` | `ApplyCommand(TurnCommand::wager_to)` | Single transaction verifies `p == turn`, `p \notin acted`, another contender has chips, `target` is legal (`>= currentBet + lastFullRaise` or all-in), moves `target - streetBet[p]` to escrow, updates `currentBet`, and reopens action iff `target - lastFullBet >= lastFullRaise`. |
| `CloseStreet` | Engine street-close / runout transition | Executed atomically at the end of the closing command transaction: returns any uncalled excess to its owner, then ends the hand (`fold_win` or `showdown`) or deals the next street (running out remaining streets when `<= 1` contender has chips). |
