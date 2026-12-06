# Euchre ruleset (`euchre` v1)

This document pins the MVP ruleset for Euchre in Dekki. One hand with
a reduced deck is formally modeled in
[Euchre.tla](../../spec/Euchre.tla); the module is
`crates/games/euchre`, and the wire messages are
[euchre.proto](../../api/dekki/card/v1/euchre.proto).

> **Owner decisions confirmed** (#42, Dec 6, 2026 — Mark: "Use official
> rules as default. Allow session owner or leader to flip configuration
> in the admin ui."):
> 1. **Stick-the-dealer vs. redeal**: this ruleset defaults to
>    **stick-the-dealer** — when the second trump round passes out, the
>    dealer must name trump, so no hand is thrown in. The redeal
>    behaviour (throw the hand in and redeal) is implemented behind the
>    same `stick_the_dealer` flag and modeled in
>    [EuchreRedeal.cfg](../../spec/alternatives/EuchreRedeal.cfg), so
>    flipping the decision is a one-line config change. The
>    session owner or leader can flip it in the admin UI (see §10);
>    the flip applies to the next hand, never to the hand in progress.
> 2. **Defending alone**: **not allowed** — only the
>    maker may go alone. The v1 module refuses runs that set
>    `allow_defend_alone`: no defend-alone flow is pinned yet, so the
>    admin UI shows that option as unavailable until a flow is pinned
>    (#42 follow-up).

## 1. Table, deck, and teams

- **Deck**: 24 cards — 9 through ace in every suit — shuffled per hand
  with an unbiased Fisher–Yates shuffle (see
  [architecture](../architecture.md#commands-synchronization-and-audit)).
- **Players**: exactly 4 seats, in fixed opposite teams: seats 1 and 3
  play together against seats 2 and 4.
- **Deal**: five cards to each seat, starting left of the dealer; the
  next card is turned face up (the **upcard**); the remaining three
  cards are the **kitty**, face down and never touched during the hand.
- **Match**: teams accumulate points over hands to the **target score**
  (default 10). The dealer rotates one seat clockwise each hand; the
  run layer (`dekki-table`) owns the rotation and the match scores.

## 2. Trump rounds

Bidding starts left of the dealer and goes clockwise; each seat acts
once per round.

### 2.1 Round 1: order up

- On your turn you may **order up**: the upcard's suit becomes trump
  and you are the **maker**. Or you may **pass**.
- When trump is ordered up, the dealer picks up the upcard and
  **discards** one card face down (any of the six in hand, including
  the upcard itself), back to five cards.
- If all four pass, bidding moves to round 2.

### 2.2 Round 2: name trump

- On your turn you may **name trump**: any suit **except** the
  upcard's suit. Or you may **pass**. The upcard stays on the table
  and the kitty stays face down.
- If all four pass:
  - **Stick-the-dealer** (default): the dealer **must** name trump —
    any suit except the upcard's suit. No hand is thrown in.
  - **Redeal**: the hand is thrown in with no score, and the next
    hand is dealt by the next dealer.

## 3. Bowers

- The **right bower** is the jack of the trump suit: the highest trump
  card.
- The **left bower** is the jack of the suit of the same colour as
  trump (clubs/spades are one colour, diamonds/hearts the other): the
  second-highest trump card, and it **counts as trump** for every
  purpose — it follows a trump lead, and it does not follow its
  printed suit.
- Trump ranking, high to low: right bower, left bower, A, K, Q, 10, 9.
  A plain suit ranks A, K, Q, J, 10, 9.
- The UI shows a **"left bower counts as trump"** flag on the jack of
  the same-colour suit while trump is set (`EuchreHandCard` in
  [euchre.proto](../../api/dekki/card/v1/euchre.proto)).

## 4. Going alone

- After trump is made (and after the dealer's discard, if any), the
  maker may **go alone**: the maker's partner sits out and plays no
  card all hand.
- Only the maker may go alone. Defenders may not.
- The first lead is left of the dealer — unless that seat is the
  sitting-out partner, in which case the next playing seat leads.

## 5. Trick play

- Five tricks. The leader of the first trick is left of the dealer
  (skipping the sitting-out partner, §4); the winner of each trick
  leads the next.
- You must **follow suit** if you can: play a card of the led suit's
  effective suit (the left bower counts as trump, §3). If you hold no
  card of the led suit, you may play anything.
- The trick winner is the highest trump played, or else the highest
  card of the led suit. A trick has four plays, or three when a maker
  plays alone.

## 6. Scoring

Points go to teams, per hand:

| Makers' tricks | Points |
| --- | --- |
| 5 (march) | 2 to the makers |
| 5, maker alone | 4 to the makers |
| 3 or 4 | 1 to the makers |
| 0, 1, or 2 (euchred) | 2 to the defenders |

- A maker playing alone who takes three or four tricks scores 1, like
  any other make; only a five-trick march alone scores 4.
- The first team to reach the target score wins the match.

## 7. Visibility

- The upcard is face up on the table: every seat and the rail see it
  until the dealer picks it up.
- The kitty stays hidden for the whole hand, including after it ends.
  (Revealing it at showdown is future work, #55.)
- Played cards are public while the trick is in play; won tricks are
  set aside face down.

## 8. Timeouts

Pinned fallbacks when a seat's turn timer expires (#75):

- **Bidding**: pass (or decline to go alone).
- **Dealer forced to name trump**: name the suit of the dealer's
  highest card (ties go to the earliest suit in clubs, diamonds,
  hearts, spades order).
- **Dealer discard**: discard the lowest card — plain low cards first,
  trump kept, bowers kept most.
- **Trick play**: play the lowest legal card by the same order.

## 9. Model and code map

| Model (`spec/Euchre.tla`) | Rust (`crates/games/euchre`) |
| --- | --- |
| `bid1`, `bid2`, `discard`, `alone`, `play`, `done`, `thrown` | `Phase::{BidRound1, BidRound2, DealerDiscard, DeclareAlone, Play, Complete}` (+ `thrown_in`) |
| `OrderUp`, `Pass1`, `NameTrump`, `Pass2`, `Discard`, `GoAlone`, `PlayWithPartner`, `Play` | `Action::{OrderUp, Pass, NameTrump, Discard, GoAlone, Play}` |
| `EffSuit`, `Strength` | `rules::{effective_suit, trick_strength}` |
| `ComputeScores` | `rules::score_hand` |
| `FirstLeader` | `State::first_leader` |
| `STICK` | `Config::stick_the_dealer` |
| `NoThrownIn`, `Finishes` | `random_walk` tests; `thrown_in` on `State` |

The model plays one hand with a reduced 16-card deck (ranks 9, 10, J,
A; three cards per seat, three tricks) and a fixed deal, so TLC
checks it exhaustively (14,003 states). The reduced deck still covers
every scoring vector: makers take three (march), two (make), or one or
none (euchred), with and without going alone.

## 10. Changing the configuration (admin UI)

The session owner or acting leader can flip the variant options for
the next hand, from the lobby's Table menu → **Euchre settings**
(`ApplyCommand` → `set_euchre_config`, `SetEuchreConfig`):

- **Stick the dealer** (on by default): when the second trump round
  passes out, the dealer must name trump. Off, the hand is redealt
  instead. The flip selects which pre-modeled config the next hand
  deals under (`Euchre.tla` with `STICK = TRUE`, or
  `EuchreRedeal.cfg` with `STICK = FALSE`); it changes no flow
  variable, so there is no new model action for it (see the
  `SetEuchreConfig` note in `spec/GameFlow.tla`).
- **Defend alone**: shown disabled. Defending alone is not allowed and
  no defend-alone flow is pinned yet, so the server refuses any
  request that sets it; flipping it is a #42 follow-up.

The flip is between hands only: the hand in progress keeps the config
it was dealt under, and the server refuses the command mid-hand, on an
archived table, and on a table whose selected game is not Euchre.
Choosing Euchre again in Choose game keeps the current flip — it
prefills from the table's rules instead of resetting to the default.
