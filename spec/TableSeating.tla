------------------------------ MODULE TableSeating ------------------------------
\* Who may act as host, and how members move between seats and the rail.
\*
\* The table has one owner, its creator. While the owner is connected the
\* owner leads. When the owner is away, a connected member chosen at random
\* leads instead; when the leader drops, another connected member is chosen;
\* when the owner reconnects, the owner leads again at once. The leader
\* seats players: it moves a member to an open seat, and the table fills an
\* open seat from the connected rail between hands. The leader can also move
\* a seated member back to the rail, and any seated member can stand up
\* to the rail themselves between hands (Stand; #569 routes a member's
\* own rail move there instead of through the leader-only rail request).
\* Seats are pinned while a hand is in play.
\*
\* A host command is drafted from the leader's view and committed later, so
\* leadership can change in between (the owner reconnects, the leader
\* drops). CheckAtCommit = TRUE is the built design: the single writer
\* re-checks leadership, phase and seat availability in the same
\* transaction that applies the move. spec/alternatives/TableSeatingNoRecheck
\* trusts the draft and breaks OnlyLeaderSeats and SeatsPinnedDuringHand.
EXTENDS Integers, FiniteSets, TLC

CONSTANTS Players, Owner, Seats, CheckAtCommit, None, Empty, System

VARIABLES members, present, leader, seat, phase, pending, actor
Vars == <<members, present, leader, seat, phase, pending, actor>>

Seated == {seat[i] : i \in Seats} \ {Empty}
Rail == members \ Seated
OpenSeats == {i \in Seats : seat[i] = Empty}
SeatOf(p) == CHOOSE i \in Seats : seat[i] = p

\* A rail member is waiting while a seat sits open.
Waiting == OpenSeats # {} /\ (Rail \cap present) # {}

Requests == [kind : {"move"}, who : Players, to : Seats] \cup [kind : {"rail"}, who : Players] \cup [kind : {"start"}]

Init ==
  /\ members = {Owner} /\ present = {Owner} /\ leader = Owner
  /\ seat = [i \in Seats |-> IF i = CHOOSE j \in Seats : TRUE THEN Owner ELSE Empty]
  /\ phase = "idle"
  /\ pending = [p \in Players |-> None]
  /\ actor = System

\* Leadership after the connected set becomes ps.
NextLeaders(ps) ==
  IF Owner \in ps THEN {Owner}
  ELSE IF leader \in ps THEN {leader}
  ELSE IF ps = {} THEN {None}
  ELSE ps                                  \* random pick among connected members

Join(p) ==
  /\ p \notin members
  /\ members' = members \cup {p}
  /\ present' = present \cup {p}
  /\ leader' \in NextLeaders(present')
  /\ actor' = System
  /\ UNCHANGED <<seat, phase, pending>>

Connect(p) ==
  /\ p \in members \ present
  /\ present' = present \cup {p}
  /\ leader' \in NextLeaders(present')
  /\ actor' = System
  /\ UNCHANGED <<members, seat, phase, pending>>

Disconnect(p) ==
  /\ p \in present
  /\ present' = present \ {p}
  /\ leader' \in NextLeaders(present')
  /\ actor' = System
  /\ UNCHANGED <<members, seat, phase, pending>>

\* The leader drafts a host command from its current view.
Draft(p, r) ==
  /\ p = leader /\ phase = "idle" /\ pending[p] = None
  /\ IF r.kind = "move"
       THEN r.who \in members /\ seat[r.to] = Empty
       ELSE IF r.kind = "rail"
         THEN r.who \in members /\ r.who \in Seated
         ELSE Cardinality(Seated) >= 2 /\ ~Waiting
  /\ pending' = [pending EXCEPT ![p] = r]
  /\ actor' = System
  /\ UNCHANGED <<members, present, leader, seat, phase>>

Valid(p, r) ==
  /\ p = leader /\ phase = "idle"
  /\ IF r.kind = "move"
       THEN r.who \in members /\ seat[r.to] = Empty
       ELSE IF r.kind = "rail"
         THEN r.who \in members /\ r.who \in Seated
         ELSE Cardinality(Seated) >= 2 /\ ~Waiting

Apply(r) ==
  IF r.kind = "move"
    THEN /\ seat' = [i \in Seats |->
                       IF i = r.to THEN r.who
                       ELSE IF seat[i] = r.who THEN Empty ELSE seat[i]]
         /\ UNCHANGED phase
    ELSE IF r.kind = "rail"
      \* A stale rail request for someone no longer seated (reachable only
      \* without the commit re-check) leaves the seats alone, so TLC never
      \* evaluates SeatOf over an empty set.
      THEN /\ seat' = IF r.who \in Seated
                         THEN [seat EXCEPT ![SeatOf(r.who)] = Empty]
                         ELSE seat
           /\ UNCHANGED phase
      ELSE /\ phase' = "playing" /\ UNCHANGED seat

\* One transaction: re-check (built design) and apply, or refuse.
Commit(p) ==
  /\ pending[p] # None
  /\ LET r == pending[p] IN
       IF ~CheckAtCommit \/ Valid(p, r)
         THEN Apply(r) /\ actor' = p
         ELSE UNCHANGED <<seat, phase>> /\ actor' = System
  /\ pending' = [pending EXCEPT ![p] = None]
  /\ UNCHANGED <<members, present, leader>>

\* A seated member stands up to the rail between hands.
Stand(p) ==
  /\ phase = "idle" /\ p \in Seated
  /\ seat' = [seat EXCEPT ![SeatOf(p)] = Empty]
  /\ actor' = p
  /\ UNCHANGED <<members, present, leader, phase, pending>>

\* Between hands the table shuffles a connected rail member into an open seat.
FillFromRail ==
  /\ phase = "idle"
  /\ \E i \in OpenSeats, r \in Rail \cap present :
       seat' = [seat EXCEPT ![i] = r]
  /\ actor' = System
  /\ UNCHANGED <<members, present, leader, phase, pending>>

EndHand ==
  /\ phase = "playing"
  /\ phase' = "idle"
  /\ actor' = System
  /\ UNCHANGED <<members, present, leader, seat, pending>>

Next ==
  \/ \E p \in Players : Join(p) \/ Connect(p) \/ Disconnect(p) \/ Commit(p) \/ Stand(p)
  \/ \E p \in Players, r \in Requests : Draft(p, r)
  \/ FillFromRail
  \/ EndHand

Spec == Init /\ [][Next]_Vars

TypeOK ==
  /\ members \subseteq Players /\ Owner \in members
  /\ present \subseteq members
  /\ leader \in members \cup {None}
  /\ seat \in [Seats -> members \cup {Empty}]
  /\ phase \in {"idle", "playing"}
  /\ pending \in [Players -> Requests \cup {None}]
  /\ actor \in Players \cup {System}

\* Nobody holds two seats.
OneSeatEach == \A i, j \in Seats : i # j /\ seat[i] # Empty => seat[i] # seat[j]

\* The owner leads whenever connected; otherwise a connected member leads,
\* and there is a leader whenever anyone is connected.
OwnerLeadsWhenPresent == Owner \in present => leader = Owner
LeaderIsConnected == leader # None => leader \in present
SomeoneLeads == present # {} => leader # None

\* A hand never starts while a connected rail member waits for an open seat.
NoWaitAtStart == [][phase = "idle" /\ phase' = "playing" => ~Waiting]_Vars

\* Seats are pinned while a hand is in play.
SeatsPinnedDuringHand == [][phase = "playing" => seat' = seat]_Vars

\* Only the current leader (or the member standing up, or the table's own
\* rail fill) changes who sits where, and only the current leader starts.
OnlyLeaderSeats ==
  [][(seat' # seat \/ (phase = "idle" /\ phase' = "playing")) =>
       \/ actor' = System
       \/ actor' = leader
       \/ (seat' # seat /\ actor' \in Seated /\ actor' \notin {seat'[i] : i \in Seats})]_Vars

\* Coverage probes: check these with a temporary config; each is expected to
\* be violated: the owner can be away while someone else leads, and a hand
\* can start.
ProbeDelegate == ~(Owner \notin present /\ leader \notin {None, Owner})
ProbeHand == phase = "idle"
=============================================================================
