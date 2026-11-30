----------------------------- MODULE TableSwitch -----------------------------
\* Switching games on one table: seat selection for a 4-seat game and
\* stack preservation.
\*
\* One table plays Hold'em with a larger seat map, then switches to a
\* 4-seat game (Hearts here; Big Two and Euchre take the same four
\* seats), then may switch back. The leader confirms the switch from a
\* preview pre-filled with seats 1-4 in clockwise order from the button;
\* everyone else goes to the rail. The switch happens only between
\* hands, publishes the new game run to everyone, clears readiness
\* (the run's scores restart at zero), and preserves table stacks so
\* poker resumes with them. Each game's own score history is kept: the
\* outgoing run's scores are saved under its game and are untouched
\* when switching back to it.
\*
\* Leadership and presence churn belong to TableSeating and
\* TableLifecycle; this model fixes the leader as the owner and all
\* members connected, and checks the switch itself. Drafts record the
\* table version they were built from, and a commit re-checks the
\* version as well as the leader, phase and seat fit (CheckAtCommit =
\* TRUE, CheckVersion = TRUE). A concurrent start or switch bumps the
\* version, so the second command's draft is stale and its commit is
\* refused. spec/alternatives/TableSwitchNoVersion.cfg drops the
\* version check and breaks StaleDraftNeverApplies.
\*
\* Seats are 1..5: the model abstracts a larger Hold'em table as five
\* seats and the 4-seat game as four. The production counts are six,
\* nine or ten for Hold'em and exactly four for Hearts, Big Two and
\* Euchre; the model checks the reseat shape (larger -> four, four ->
\* larger), not the production counts.
\* `scores` is the current run's total (hands settled); `history[g]`
\* is the last run of `g`'s total. Per-seat scoring is GameFlow's
\* job; the switch model checks only that the run total is saved
\* under its game and a new run starts at zero.
EXTENDS Integers, FiniteSets, TLC

CONSTANTS Players, Owner, CheckAtCommit, CheckVersion, MaxOps, None, Empty, System

VARIABLES seat, phase, game, button, stacks, scores, history, pending, actor, version
Vars == <<seat, phase, game, button, stacks, scores, history, pending, actor, version>>

Games == {"holdem", "hearts"}
Seats == 1..5
GameSeats == [holdem |-> 5, hearts |-> 4]
Requests == [kind : {"start"}] \cup [kind : {"switch"}, game : Games]
PendingVal == [req : Requests, version : 0..MaxOps]

Seated == {seat[i] : i \in Seats} \ {Empty}
SeatedSeats == {i \in Seats : seat[i] # Empty}
Rail == Players \ Seated
OpenSeats == {i \in Seats : i <= GameSeats[game] /\ seat[i] = Empty}
Waiting == OpenSeats # {} /\ Rail # {}
SeatOf(p) == CHOOSE i \in Seats : seat[i] = p

\* Clockwise distance from seat `from` to seat `to`, wrapping 5 -> 1.
ClockDist(from, to) == (to - from + 5) % 5

\* Clockwise distance from the button to `p`'s seat; off-table is far.
Dist(p) == IF p \in Seated THEN ClockDist(button, SeatOf(p)) ELSE 99

\* Zero-based clockwise rank of `p` among the seated, from the button.
\* Distances are distinct (seats are distinct), so ranks are too.
Rank(p) == Cardinality({q \in Seated : Dist(q) < Dist(p)})

\* The switch preview, pre-filled: the seated members in clockwise
\* order from the button, renumbered from seat 1. For a 4-seat game the
\* first four play and the rest go to the rail; for Hold'em every
\* seated member keeps playing.
NewSeatMap(target) ==
  LET k == IF target = "hearts" THEN 4 ELSE Cardinality(Seated)
      ordered == [i \in 1..k |-> CHOOSE p \in Seated : Rank(p) = i - 1]
  IN [i \in Seats |-> IF i <= k THEN ordered[i] ELSE Empty]

\* The next occupied seat strictly clockwise from `b` (the dealer
\* rotation); seat 1 when nobody is seated.
NextButton ==
  IF Seated = {} THEN 1
  ELSE CHOOSE i \in SeatedSeats :
         \A j \in SeatedSeats :
           (IF i = button THEN 5 ELSE ClockDist(button, i)) <=
           (IF j = button THEN 5 ELSE ClockDist(button, j))

\* The button after a seat map `smap` replaces the current one: it
\* stays when its seat is still occupied, else moves to the next
\* occupied seat clockwise; it stays put when nobody is seated.
RepairedButton(smap, b) ==
  IF smap[b] # Empty \/ {smap[i] : i \in Seats} \ {Empty} = {} THEN b
  ELSE CHOOSE i \in {j \in Seats : smap[j] # Empty} :
         \A j \in {k \in Seats : smap[k] # Empty} :
           ClockDist(b, i) <= ClockDist(b, j)

Init ==
  /\ \E x, y, z \in Players \ {Owner} :
       /\ x # y /\ y # z /\ x # z
       /\ seat = [i \in Seats |-> CASE i = 1 -> Owner
                                   [] i = 2 -> x
                                   [] i = 3 -> y
                                   [] i = 4 -> z
                                   [] OTHER -> Empty]
  /\ phase = "idle"
  /\ game = "holdem"
  /\ button = 1
  /\ stacks = [p \in Players |-> 1]
  \* Stacks start at one: every assignment is still reachable, one
  \* AdjustChips flip at a time, so the switch still has to preserve
  \* arbitrary stacks. A nondeterministic init would multiply the
  \* state space by 32 without adding coverage.
  /\ scores = 0
  /\ history = [g \in Games |-> 0]
  /\ pending = [p \in Players |-> None]
  /\ actor = System
  /\ version = 0

\* A switch to a 4-seat game needs four seated members to fill it; a
\* switch to Hold'em keeps whoever is seated.
Fits(target) ==
  IF target = "hearts" THEN Cardinality(Seated) >= 4 ELSE TRUE

Valid(p, r) ==
  /\ p = Owner /\ phase = "idle"
  /\ IF r.kind = "start"
       THEN Cardinality(Seated) >= 2 /\ ~Waiting
       ELSE r.game # game /\ Fits(r.game)

Apply(r) ==
  IF r.kind = "start"
    THEN /\ phase' = "playing"
         /\ UNCHANGED <<seat, game, button, stacks, scores, history>>
    ELSE /\ game' = r.game
         /\ seat' = NewSeatMap(r.game)
         /\ history' = [history EXCEPT ![game] = scores]
         /\ scores' = 0
         /\ button' = 1
         /\ UNCHANGED <<phase, stacks>>

\* The leader drafts a host command from its current view, recording
\* the version it was built from.
Draft(p, r) ==
  /\ p = Owner /\ phase = "idle" /\ pending[p] = None /\ Valid(p, r)
  /\ pending' = [pending EXCEPT ![p] = [req |-> r, version |-> version]]
  /\ actor' = System
  /\ UNCHANGED <<seat, phase, game, button, stacks, scores, history, version>>

\* One transaction: re-check the version, leader, phase and seat fit
\* and apply, or refuse. A refused draft changes nothing but clears.
Commit(p) ==
  /\ pending[p] # None
  /\ LET r == pending[p].req IN
       IF (~CheckVersion \/ pending[p].version = version)
          /\ (~CheckAtCommit \/ Valid(p, r))
          /\ version < MaxOps
         THEN Apply(r) /\ version' = version + 1 /\ actor' = p
         ELSE UNCHANGED <<seat, phase, game, button, stacks, scores, history, version>>
              /\ actor' = System
  /\ pending' = [pending EXCEPT ![p] = None]

\* Between hands the table seats a rail member in an open seat; the
\* button follows the next occupied seat clockwise when its seat was
\* empty (after everyone stood up, the first fill re-seats the button).
FillFromRail ==
  /\ phase = "idle" /\ version < MaxOps
  /\ \E i \in OpenSeats, r \in Rail :
       LET next == [seat EXCEPT ![i] = r] IN
         /\ seat' = next
         /\ button' = RepairedButton(next, button)
  /\ version' = version + 1
  /\ actor' = System
  /\ UNCHANGED <<phase, game, stacks, scores, history, pending>>

\* A seated member stands up to the rail between hands; the button
\* follows the next occupied seat clockwise when its seat empties.
Stand(p) ==
  /\ phase = "idle" /\ p \in Seated /\ version < MaxOps
  /\ LET next == [seat EXCEPT ![SeatOf(p)] = Empty] IN
       /\ seat' = next
       /\ button' = RepairedButton(next, button)
  /\ version' = version + 1
  /\ actor' = p
  /\ UNCHANGED <<phase, game, stacks, scores, history, pending>>

\* Settle the hand: credit the run a point, return to the lobby, and
\* rotate the button one seat clockwise.
SettleHand ==
  /\ phase = "playing" /\ version < MaxOps
  /\ scores' = scores + 1
  /\ phase' = "idle"
  /\ button' = NextButton
  /\ version' = version + 1
  /\ actor' = System
  /\ UNCHANGED <<seat, game, stacks, history, pending>>

\* The leader adjusts one member's stack between hands (the chip
\* action that makes stack preservation by the switch meaningful).
AdjustChips(m) ==
  /\ phase = "idle" /\ version < MaxOps
  /\ stacks' = [stacks EXCEPT ![m] = 1 - stacks[m]]
  /\ version' = version + 1
  /\ actor' = System
  /\ UNCHANGED <<seat, phase, game, button, scores, history, pending>>

Next ==
  \/ \E p \in Players : Stand(p) \/ Commit(p)
  \/ \E p \in Players, r \in Requests : Draft(p, r)
  \/ FillFromRail
  \/ SettleHand
  \/ \E m \in Players : AdjustChips(m)

Spec == Init /\ [][Next]_Vars

TypeOK ==
  /\ seat \in [Seats -> Players \cup {Empty}]
  /\ phase \in {"idle", "playing"}
  /\ game \in Games
  /\ button \in Seats
  /\ stacks \in [Players -> 0..1]
  /\ scores \in 0..MaxOps
  /\ history \in [Games -> 0..MaxOps]
  /\ pending \in [Players -> PendingVal \cup {None}]
  /\ actor \in Players \cup {System}
  /\ version \in 0..MaxOps

\* Nobody holds two seats.
OneSeatEach == \A i, j \in Seats : i # j /\ seat[i] # Empty => seat[i] # seat[j]

\* The button is a seated member's seat whenever anyone is seated.
ButtonSeated == Seated = {} \/ seat[button] # Empty

\* Seats fit the current game: nothing sits above its seat count, and
\* a 4-seat game never seats more than four.
SeatsFitGame ==
  /\ \A i \in Seats : i > GameSeats[game] => seat[i] = Empty
  /\ game = "hearts" => Cardinality(Seated) <= 4

\* A game change only starts between hands.
SwitchBetweenHands == [][game' # game => phase = "idle"]_Vars

\* A game change never touches the stacks.
StacksPreservedBySwitch == [][game' # game => stacks' = stacks]_Vars

\* A game change saves the outgoing run's scores under its game and
\* leaves the game switched to with its history intact; the new run
\* starts at zero.
HistoryKeptOnSwitch ==
  [][game' # game =>
       /\ history'[game'] = history[game']
       /\ history'[game] = scores
       /\ scores' = 0]_Vars

\* A draft built from a stale version never changes the game or the
\* phase: the concurrent start or switch that bumped the version has
\* already decided the table, and the stale commit is refused.
StaleDraftNeverApplies ==
  [][\A p \in Players :
       pending[p] # None /\ pending[p].version # version =>
         game' = game /\ phase' = phase]_Vars

\* Only the leader changes the game.
OnlyLeaderSwitches == [][game' # game => actor' = Owner]_Vars

\* Coverage probes: check these with a temporary config; each is
\* expected to be violated: the table can switch to Hearts, and a
\* stale draft can be pending. Both are witnessed by the
\* TableSwitchNoVersion trace: state 3 has a stale draft pending, and
\* state 4 switches to Hearts.
ProbeSwitch == <>(game = "hearts")
ProbeStaleDraft == <>\E p \in Players : pending[p] # None /\ pending[p].version # version
=============================================================================
