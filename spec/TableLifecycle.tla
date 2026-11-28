----------------------------- MODULE TableLifecycle -----------------------------
EXTENDS Integers, FiniteSets, TLC

CONSTANTS Players, Owner, MaxOps, MaxHands, MaxInvite
VARIABLES s, ops, online

Games == {"holdem", "hearts", "big2", "euchre"}
Modes == {"cloud", "local"}
Phases == {"idle", "playing", "archived"}
NoGame == "none"
Vars == <<s, ops, online>>

Init ==
  /\ s \in {[mode |-> mode, members |-> {Owner}, accounts |-> {},
              invite |-> 1, game |-> NoGame, phase |-> "idle", hand |-> 0]
             : mode \in Modes}
  /\ ops = 0
  /\ online = TRUE

\* The event log is abstracted to its length: lifecycle checks only need
\* that committed operations append and never rewrite history. The
\* per-event payloads are checked in ChipLedger and CardHandling.
Commit(next) ==
  /\ ops < MaxOps
  /\ s' = next
  /\ ops' = ops + 1
  /\ UNCHANGED online

Join(p, code) ==
  /\ online /\ s.phase # "archived" /\ p \notin s.members
  /\ code = s.invite
  /\ Commit([s EXCEPT !.members = @ \cup {p}])

Link(p) ==
  /\ online /\ p \in s.members \ s.accounts
  /\ Commit([s EXCEPT !.accounts = @ \cup {p}])

Rotate(p) ==
  /\ online /\ p = Owner /\ s.phase # "archived" /\ s.invite < MaxInvite
  /\ Commit([s EXCEPT !.invite = @ + 1])

SetArchived(p, value) ==
  /\ online /\ p = Owner
  /\ s.phase = IF value THEN "idle" ELSE "archived"
  /\ Commit([s EXCEPT !.phase = IF value THEN "archived" ELSE "idle"])

SelectGame(p, g) ==
  /\ online /\ p = Owner /\ s.phase = "idle" /\ g # s.game
  /\ Commit([s EXCEPT !.game = g])

\* Abstract hand boundaries: starting a hand pins the game and ending one
\* releases it. Deck, cards and chips live in CardHandling and ChipLedger.
BeginPlay(p) ==
  /\ online /\ p = Owner /\ s.phase = "idle" /\ s.game \in Games
  /\ Cardinality(s.members) >= 2 /\ s.hand < MaxHands
  /\ Commit([s EXCEPT !.phase = "playing", !.hand = @ + 1])

EndPlay(p) ==
  /\ online /\ p = Owner /\ s.phase = "playing"
  /\ Commit([s EXCEPT !.phase = "idle"])

HostAvailability ==
  /\ s.mode = "local"
  /\ online' = ~online
  /\ UNCHANGED <<s, ops>>

Next ==
  \/ \E p \in Players, c \in 1..MaxInvite : Join(p, c)
  \/ \E p \in Players : Link(p) \/ Rotate(p) \/
                         SetArchived(p, TRUE) \/ SetArchived(p, FALSE)
  \/ \E p \in Players, g \in Games : SelectGame(p, g)
  \/ \E p \in Players : BeginPlay(p) \/ EndPlay(p)
  \/ HostAvailability

Spec == Init /\ [][Next]_Vars

TypeOK ==
  /\ s.mode \in Modes /\ s.game \in Games \cup {NoGame}
  /\ Owner \in s.members /\ s.members \subseteq Players
  /\ s.accounts \subseteq s.members /\ s.invite \in 1..MaxInvite
  /\ s.phase \in Phases /\ s.hand \in 0..MaxHands
  /\ ops \in 0..MaxOps /\ online \in BOOLEAN

LifecycleStep ==
  /\ s'.mode = s.mode
  /\ ops' = ops \/ ops' = ops + 1
  /\ (~online => UNCHANGED <<s, ops>>)
  /\ (s.phase = "playing" => s'.game = s.game)

Lifecycle == [][LifecycleStep]_Vars

\* Membership is never revoked by a lifecycle operation.
MembershipMonotone == [][s.members \subseteq s'.members]_Vars
=============================================================================
