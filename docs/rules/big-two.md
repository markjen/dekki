# Big Two ruleset

Status: pinned variant for Dekki ([#41](https://github.com/markjen/dekki/issues/41)). Formalized in [BigTwo.tla](../../spec/BigTwo.tla).

Two rules below were proposed defaults in [#41](https://github.com/markjen/dekki/issues/41); the owner confirmed both in [#158](https://github.com/markjen/dekki/issues/158) (2026-11-29), so the variant is fully pinned.

These are the official rules and the defaults. On 2026-12-06 the owner set the policy for every game: official rules by default, and the table owner or leader may change a game's rule configuration in the admin UI. The admin control for Big Two's alternatives (3♦ opens every hand; the hand stops when the first player goes out) is tracked separately.

## Table and deal

- **Seats:** 4 players, fixed.
- **Deck:** Standard 52-card deck (no jokers).
- **Deal:** All 52 cards are dealt evenly, 13 cards per player.
- **Chips:** Score-only game; no chips move during a Big Two run.

## Card order

- **Rank order (low to high):** `3 < 4 < 5 < 6 < 7 < 8 < 9 < 10 < J < Q < K < A < 2`.
- **Suit order (low to high):** `♦ < ♣ < ♥ < ♠`.
- **Single-card order:** Compare rank first, then suit. `3♦` is the lowest card; `2♠` is the highest card.
- **Hand sorting:** Hands display in one row sorted ascending by rank (`3` low to `2` high), and `♦ ♣ ♥ ♠` within each rank.

## Opening lead

- **Hand 1:** The player holding `3♦` leads the first round, and the opening play must contain `3♦` (as a single, pair, triple, or five-card combination).
- **Hand 2 and later:** The 1st-place winner of the previous hand leads and may open with any legal combination (no `3♦` requirement). Implemented in the run layer (`BigTwoRun` in `crates/games/bigtwo/src/run.rs`), which picks the opening rule per hand.

## Legal combinations

Players may play 1, 2, 3, or 5 cards at a time (4-card plays are illegal).

| Cards | Combination | Definition | Tie-breaker (within same combination) |
| --- | --- | --- | --- |
| 1 | **Single** | Any 1 card | Rank, then suit |
| 2 | **Pair** | 2 cards of equal rank | Rank, then highest suit in the pair |
| 3 | **Triple** | 3 cards of equal rank | Rank, then highest suit in the triple (the model compares the highest card, as for singles and pairs) |
| 5 | **Straight** | 5 consecutive ranks (`3-4-5-6-7` through `10-J-Q-K-A`), not all the same suit | Highest card's rank, then that card's suit |
| 5 | **Flush** | 5 cards of the same suit, not a straight | Ranks compared high-to-low in Big Two order (`2` high, `3` low), then suit |
| 5 | **Full house** | 3 cards of one rank + 2 cards of another rank | Rank of the triple |
| 5 | **Four of a kind + 1** | 4 cards of one rank + any 1 kicker card | Rank of the four-of-a-kind |
| 5 | **Straight flush** | 5 consecutive ranks (`3-4-5-6-7` through `10-J-Q-K-A`) of the same suit | Highest card's rank, then that card's suit |

### Five-card precedence

From lowest to highest:

`Straight < Flush < Full house < Four of a kind + 1 < Straight flush`

Any five-card combination in a higher category beats any five-card combination in a lower category.

### Straight legality

- Legal straights are the 8 consecutive sequences from `3-4-5-6-7` up to `10-J-Q-K-A` (inclusive).
- `A-2-3-4-5`, `2-3-4-5-6`, and wrap-around `2`-high straights (`J-Q-K-A-2`) are **illegal**. The rank `2` cannot appear in any straight or straight flush.

## Playing, beating, passing, and lead reset

1. **Fresh lead:** When the table is clear, the leader must play any legal 1-, 2-, 3-, or 5-card combination (containing `3♦` on the opening play of hand 1). Passing is not allowed on a fresh lead.
2. **Following:** When a combination is on the table, the player whose turn it is must either:
   - Play a legal combination with the **same card count** that **strictly beats** the current combination, or
   - **Pass.**
3. **Pass lockout:** A player who passes is locked out for the rest of the current round and is skipped on subsequent turns until the lead resets, even if another player beats the current combination.
4. **Lead reset:** As soon as every other active (non-finished) player has passed on the current combination, the table clears, all pass lockouts clear, and a fresh lead begins:
   - Normally, the **last player to play** leads the new round.
   - If the last player to play emptied their hand on that play and all remaining active players pass, the fresh lead passes to the **next active player clockwise** from the player who went out.

**Turn timer:** When a seat's turn timer expires, the table plays its **lowest legal card** — the lowest legal combination on a fresh lead, the lowest legal combination that beats the current one when following — or **passes** when no legal play exists. The delivery follows the turn-token rules in `spec/Timers.tla`: a late or repeated delivery has no effect once the seat has acted.

## End of hand and finishing order

- **End of hand:** Play continues until **3 players have emptied their hands**, producing a full finishing order (1st, 2nd, 3rd, and the last remaining player as 4th). This matches the `Finish` screen in [ui-design.md](../ui-design.md).
- The finishing order is always a permutation of the 4 seats.

## Scoring

- **Run score:** each hand's winner (1st place) records one win; run standings count hand wins (the Finish mockup: "Jo 1 win"). No chips move in a score-only run, and no per-card points rule is pinned.

## Model mapping

The bounded TLA+ specification [BigTwo.tla](../../spec/BigTwo.tla) verifies this ruleset (with a reduced deal that keeps the state space tractable while exercising singles, pairs, five-card plays, pass lockouts, lead resets, and full finishing order):

| TLA+ Action | Command / Handler | Atomic boundary |
| --- | --- | --- |
| `Play` | `SubmitPlay(seat, cards)` | Single-writer transaction checking `phase = "play"`, `turn = seat`, `seat \notin passed`, `cards \subseteq hands[seat]`, opening-card rule, and combination legality/beating; removes cards, appends to `finishOrder` if empty, and either finishes the hand, resets the lead if no eligible opponents remain, or advances `turn`. |
| `Pass` | `SubmitPass(seat)` | Single-writer transaction checking `phase = "play"`, `turn = seat`, `currentPlay # {}`, `seat \notin passed`; records `seat` in `passed`, and either resets the lead (clearing `currentPlay`, `currentOwner`, `passed`) when all other active seats have passed, or advances `turn` to the next eligible seat. |
