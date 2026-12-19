# Hearts ruleset (`hearts` v1)

This document pins the MVP ruleset for Hearts in Dekki. One hand is
formally modeled in [Hearts.tla](../../spec/Hearts.tla); match play
across hands is modeled in
[HeartsMatch.tla](../../spec/HeartsMatch.tla). The protobuf messages
are in [hearts.proto](../../api/dekki/card/v1/hearts.proto).

## 1. Table, deck, and deal

- **Seats:** 4 players, fixed.
- **Deck:** Standard 52-card deck (no jokers).
- **Deal:** All 52 cards are dealt evenly, 13 cards per player, one
  card at a time clockwise from Seat(1). The shuffle is an unbiased
  Fisher–Yates shuffle with a salted per-hand commitment (see
  [architecture](../architecture.md#commands-synchronization-and-audit)).
- **Chips:** Score-only game; no chips move during a Hearts match.
  Lower scores are better.

## 2. The pass

Before the first trick, each seat passes exactly three cards:

| Hand | Direction |
| --- | --- |
| 1 | Left (to the next seat clockwise) |
| 2 | Right (to the next seat counter-clockwise) |
| 3 | Across (to the opposite seat) |
| 4 | Hold (no pass) |
| 5+ | The rotation repeats: left, right, across, hold, … |

- Passes are submitted in seat order. The cards move only once all
  four seats have passed, so no seat ever sees a half-passed hand (the
  model's atomic `Pass`).
- A pass may contain any three cards from the seat's hand, including
  the 2♣ and point cards.
- On a hold hand there is no passing phase; play starts immediately.

**Turn timer:** When a seat's pass timer expires, the table passes its
**three highest cards** (highest rank, ties broken by highest suit in
canonical order ♣ ♦ ♥ ♠). The delivery follows the turn-token rules in
`spec/Timers.tla`: a late or repeated delivery has no effect once the
seat has acted.

## 3. Playing a trick

- **First trick:** The seat holding the 2♣ leads it. The 2♣ must be
  led — no other card may open the hand.
- **Following suit:** A player must follow the led suit when they hold
  a card of that suit. A player void in the led suit may play any card,
  subject to the first-trick restriction below.
- **Trick winner:** The highest card of the led suit wins the trick
  and leads the next one. There is no trump suit.
- **First-trick restriction:** No point card (a heart, or the queen of
  spades) may be played on the first trick, **unless** the player
  holds only point cards. A player holding only point cards may shed
  one on the first trick.
- **Hearts broken:** A heart may not be led until hearts are broken —
  that is, until a heart has been played on an earlier trick —
  **unless** the leader holds only hearts. A heart played while
  following suit (or shed while void) breaks hearts.

**Turn timer:** When a seat's play timer expires, the table plays its
**lowest legal card** (lowest rank, ties broken by lowest suit in
canonical order). The delivery follows the turn-token rules in
`spec/Timers.tla`.

## 4. Scoring a hand

- Each heart taken is **1 point**. The queen of spades is **13
  points**. All other cards are 0 points.
- A hand holds 26 points in total (13 hearts + the queen of spades),
  so a normal hand's scores sum to 26.
- **Shooting the moon:** A player who takes all 26 points scores
  **−26**, and every other player scores **0** for the hand. The
  hand's scores then sum to −26.

> **Model note:** The bounded model in `spec/Hearts.tla` uses a
> 12-card deck holding 16 points, so it pins the moon at −16. The
> rule is the same — the shooter scores the negative of the hand's
> total points — and the full game totals 26 points, so the moon
> scores −26 here.

## 5. Match play and the end-of-match tie rule

- A match plays hands until, at the end of a hand, some player's
  cumulative score reaches the target score from
  `HeartsRules.target_score` (0 means the default of **100**).
- **Winners (pinned tie rule):** When the match ends, the winners are
  **all players tied for the lowest cumulative score**. A tie for
  lowest is shared, not broken by extra hands.
- The match has no hand cap: it plays until the target is reached. (In
  principle a match could continue indefinitely if the moon is shot
  every hand; the model bounds the match at `MaxHands` hands so TLC
  terminates, and the bound is a modeling device only.)

## 6. Legal-move explanations

The engine reports a machine-readable reason for every illegal card
(`HeartsIllegalReason` in `hearts.proto`), plus a human-readable
explanation:

| Reason | Explanation | When |
| --- | --- | --- |
| `NOT_YOUR_TURN` | "Not your turn" | It is not the seat's turn |
| `NOT_IN_HAND` | "Card is not in your hand" | The card is not held |
| `MUST_FOLLOW_SUIT` | "Must follow ♦" (led suit) | The seat holds the led suit |
| `MUST_LEAD_TWO_OF_CLUBS` | "Must lead 2♣" | Leading the first trick with anything else |
| `HEARTS_NOT_BROKEN` | "Hearts not broken" | Leading a heart before hearts break |
| `NO_POINTS_ON_FIRST_TRICK` | "No points on the first trick" | Playing a point card on trick 1 while holding non-points |
| `WRONG_PHASE` | "Wrong phase for this action" | Passing while playing, or vice versa |
| `ALREADY_PASSED` | "You already passed" | Passing twice |
| `DUPLICATE_PASS_CARD` | "Pass repeats a card" | A pass with a repeated card |

The per-viewer projection (`HeartsView` in `hearts.proto`) carries
these per card in `card_legality`, alongside the viewer's own hand,
the public trick, hand sizes, and points taken per seat. Other seats'
hands and the faces of won tricks are never included. The same rule
applies to the event log: `Passed` and `CardsPassed` events carry the
passed cards for audit, so the projection (#55's `project`) must show
each viewer only the cards they passed or received — never another
seat's pass.

## 7. Model-to-code mapping

Each action in [Hearts.tla](../../spec/Hearts.tla) and
[HeartsMatch.tla](../../spec/HeartsMatch.tla) maps to a single atomic
transaction (or reducer step inside the table's single-writer
transaction):

| Model action | Engine step | Atomic boundary and precondition |
| --- | --- | --- |
| `Pass` | Four sequential `Action::Pass` submissions, then the card movement on the fourth | Each submission is one transaction checking `phase = Passing`, `turn = seat`, and that the three cards are distinct and in hand; the movement runs inside the fourth submission's transaction, so no seat ever sees a half-passed hand. |
| `Play` | One `Action::Play` | One transaction: legality check (`Legal`), card move from hand to trick, trick close and winner, hearts-broken update, and hand scoring on the thirteenth trick. |
| `NextHand` | `HeartsMatch::start_hand` | One transaction deals the next hand with the rotated pass direction (`DirectionFor`) and the folded match scores. |

## 8. Verification

- **Reference model:** `crates/games/hearts/tests/reference.rs` is a
  plain port of the spec, sharing no code with the engine.
- **Transition tests:** each action and refusal in the engine's unit
  tests (`crates/games/hearts/src/`).
- **Concrete rule vectors:**
  `crates/games/hearts/tests/vectors.rs` — the moon (−26), the
  first-trick exception for a hand of only point cards, the
  all-hearts lead before hearts are broken, and the shared match tie.
- **Random walk:** `crates/games/hearts/tests/random_walk.rs` plays
  100 full hands with random deals and 20 three-hand matches, applying
  every action to the engine and the reference model together and
  comparing the stored state and every invariant after each step.
- **TLC:** `scripts/tlc.sh Hearts` (33,077 states, budget 40,000) and
  `scripts/tlc.sh HeartsMatch` (201,676 states, budget 250,000 —
  two-hand matches, Target 16, MaxHands 2). The match coverage probes
  (`CoverNeverMatchDone`, `CoverNeverMultiHand`,
  `CoverNeverTieAtEnd`, `CoverNeverCapEnd` in `HeartsMatch.tla`) each
  fail as invariants under a temporary config, proving match end,
  multi-hand play, a tied ending, and the cap end are all reachable.

## 9. Computer players

Empty seats can be filled with computer players, so one to three
humans can play a full match without waiting for a fourth person. A
solo human can fill the other three seats with computers. Computer
seats are modelled in [ComputerSeats.tla](../../spec/ComputerSeats.tla).

- **Host controls:** Only the acting leader can add a computer player
  to an empty seat or remove one, and only between hands. Adding to an
  occupied seat is refused. Once a hand starts, its seats are pinned:
  a hand never gains or loses a computer seat, so a change made
  between hands applies from the next hand dealt. In the lobby, a
  computer seat is marked **Seat N · Computer** ("Computer player")
  rather than shown as open, and counts toward a full table. During
  a hand, the table's pass, lead, trick, and score lines name a
  computer seat **Seat N · Computer** too, so a computer's moves and
  points are never mistaken for a human's.
- **Starting a hand:** At least one human must be seated — a table of
  computers alone never starts a hand. Computer seats count as
  occupied and are dealt in like any other seat.
- **How a computer plays:** A computer pass or play is a real move
  under exactly the rules above, including the pass rotation, the
  first-trick restriction, and hearts breaking; it is not a
  turn-timer fallback. The strategy chooses only from the seat's
  legal actions and sees only what a human in that seat could see —
  its own hand, the cards already played this hand, the current
  trick, the points each seat has taken, the match scores, and the
  pass direction. It has no access to other players' hands or the
  deck order, and the same view always produces the same choice, so
  a hand replays identically. Computer seats take points, shoot the
  moon, and score exactly like human seats.
- **Pacing:** The service, not any player's client, applies each
  computer move after a pacing delay (currently about 0.9 seconds
  after the computer's turn starts), so humans can follow each pass
  and play. Consecutive computer turns are paced one at a time. A
  late or duplicated delivery has no effect once the seat has acted,
  under the same turn-token rules as a human move.
- **Disconnects:** Computer turns do not wait for any human to be
  connected. If every human disconnects, computer seats keep playing
  their turns; a human seat's own turn still waits for that player
  (subject to the turn timer, if one is set). Disconnecting and
  rejoining does not remove or pause a computer seat.
