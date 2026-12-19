----------------------------- MODULE TableLifecycle -----------------------------
\* Table lifecycle and host authority.
\*
\* The table has one owner, its creator. While the owner is connected, the
\* owner leads. While the owner is away, a connected member leads instead;
\* when the owner reconnects, the owner leads again at once (matching
\* TableSeating).
\*
\* Invite rotation and archiving stay owner-only. Game selection and hand
\* start/end belong to the current leader and are drafted from the leader's
\* view and re-checked in the commit transaction (CheckAtCommit = TRUE).
\* spec/alternatives/TableLifecycleNoRecheck.cfg skips the commit-time
\* re-check and breaks OnlyLeaderHostActions.
\*
\* Computer seats (#1582, #1564; spec/ComputerSeats.tla): a hand start
\* names how many computer seats the hand deals to. Seats live in the
\* seating model, so here the count is abstract, read from the seat map
\* at commit. A hand needs two occupants, members or computers, so one
\* member with computer seats can play. The owner is always a member,
\* so a hand always has a member. With no computer seats this is the
\* old two-member rule.
EXTENDS Integers, FiniteSets, TLC

CONSTANTS Players, Owner, MaxOps, MaxHands, MaxInvite, CheckAtCommit, None, System,
          MaxComputers
VARIABLES s, ops, online, present, leader, pending, actor

Games == {"holdem", "hearts", "big2", "euchre"}
Modes == {"cloud", "local"}
Phases == {"idle", "playing", "archived"}
NoGame == "none"
HostRequests ==
  [kind : {"select"}, game : Games]
    \cup [kind : {"begin"}, computers : 0..MaxComputers]
    \cup [kind : {"end"}]
Vars == <<s, ops, online, present, leader, pending, actor>>

NextLeaders(ps) ==
  IF Owner \in ps THEN {Owner}
  ELSE IF leader \in ps THEN {leader}
  ELSE IF ps = {} THEN {None}
  ELSE ps

Init ==
  /\ s \in {[mode |-> mode, members |-> {Owner}, accounts |-> {},
              invite |-> 1, game |-> NoGame, phase |-> "idle", hand |-> 0,
              occupied |-> 0]
             : mode \in Modes}
  /\ ops = 0
  /\ online = TRUE
  /\ present = {Owner}
  /\ leader = Owner
  /\ pending = [p \in Players |-> None]
  /\ actor = System

\* The event log is abstracted to its length: lifecycle checks only need
\* that committed operations append and never rewrite history. The
\* per-event payloads are checked in ChipLedger and CardHandling.
Commit(next, who) ==
  /\ ops < MaxOps
  /\ s' = next
  /\ ops' = ops + 1
  /\ actor' = who
  /\ UNCHANGED online

Join(p, code) ==
  /\ online /\ s.phase # "archived" /\ p \notin s.members
  /\ code = s.invite
  /\ Commit([s EXCEPT !.members = @ \cup {p}], p)
  /\ present' = present \cup {p}
  /\ leader' \in NextLeaders(present')
  /\ UNCHANGED pending

Connect(p) ==
  /\ p \in s.members \ present
  /\ present' = present \cup {p}
  /\ leader' \in NextLeaders(present')
  /\ actor' = System
  /\ UNCHANGED <<s, ops, online, pending>>

Disconnect(p) ==
  /\ p \in present
  /\ present' = present \ {p}
  /\ leader' \in NextLeaders(present')
  /\ actor' = System
  /\ UNCHANGED <<s, ops, online, pending>>

Link(p) ==
  /\ online /\ p \in s.members \ s.accounts
  /\ Commit([s EXCEPT !.accounts = @ \cup {p}], p)
  /\ UNCHANGED <<present, leader, pending>>

\* Owner-only table controls: invite rotation and archiving.
Rotate(p) ==
  /\ online /\ p = Owner /\ s.phase # "archived" /\ s.invite < MaxInvite
  /\ Commit([s EXCEPT !.invite = @ + 1], p)
  /\ UNCHANGED <<present, leader, pending>>

SetArchived(p, value) ==
  /\ online /\ p = Owner
  /\ s.phase = IF value THEN "idle" ELSE "archived"
  /\ value \/ s.invite < MaxInvite
  /\ Commit([s EXCEPT !.phase = IF value THEN "archived" ELSE "idle",
                      !.invite = IF value THEN @ ELSE @ + 1], p)
  /\ UNCHANGED <<present, leader, pending>>

\* Acting-leader host actions: game selection and abstract hand boundaries.
\* Deck, cards and chips live in CardHandling and ChipLedger.
ValidHost(p, r) ==
  /\ p = leader
  /\ CASE r.kind = "select" -> s.phase = "idle" /\ r.game # s.game
       [] r.kind = "begin"  -> /\ s.phase = "idle" /\ s.game \in Games
                               /\ Cardinality(s.members) + r.computers >= 2
                               /\ s.hand < MaxHands
       [] r.kind = "end"    -> s.phase = "playing"

HostApplies(r) ==
  CASE r.kind = "select" -> [s EXCEPT !.game = r.game]
    [] r.kind = "begin"  -> [s EXCEPT !.phase = "playing", !.hand = @ + 1,
                                      !.occupied = Cardinality(s.members) + r.computers]
    [] r.kind = "end"    -> [s EXCEPT !.phase = "idle", !.occupied = 0]

HostWithinBounds(r) ==
  r.kind = "begin" => s.hand < MaxHands

DraftHost(p, r) ==
  /\ online /\ ValidHost(p, r) /\ pending[p] = None
  /\ pending' = [pending EXCEPT ![p] = r]
  /\ actor' = System
  /\ UNCHANGED <<s, ops, online, present, leader>>

CommitHost(p) ==
  /\ online /\ pending[p] # None
  /\ LET r == pending[p] IN
       IF (~CheckAtCommit \/ ValidHost(p, r)) /\ HostWithinBounds(r)
         THEN Commit(HostApplies(r), p)
         ELSE /\ UNCHANGED <<s, ops, online>>
              /\ actor' = System
  /\ pending' = [pending EXCEPT ![p] = None]
  /\ UNCHANGED <<present, leader>>

HostAvailability ==
  /\ s.mode = "local"
  /\ online' = ~online
  /\ actor' = System
  /\ UNCHANGED <<s, ops, present, leader, pending>>

Next ==
  \/ \E p \in Players, c \in 1..MaxInvite : Join(p, c)
  \/ \E p \in Players : Connect(p) \/ Disconnect(p) \/ Link(p) \/
                         Rotate(p) \/ SetArchived(p, TRUE) \/ SetArchived(p, FALSE) \/
                         CommitHost(p)
  \/ \E p \in Players, r \in HostRequests : DraftHost(p, r)
  \/ HostAvailability

Spec == Init /\ [][Next]_Vars

TypeOK ==
  /\ s.mode \in Modes /\ s.game \in Games \cup {NoGame}
  /\ Owner \in s.members /\ s.members \subseteq Players
  /\ s.accounts \subseteq s.members /\ s.invite \in 1..MaxInvite
  /\ s.phase \in Phases /\ s.hand \in 0..MaxHands
  /\ s.occupied \in 0..(Cardinality(Players) + MaxComputers)
  /\ ops \in 0..MaxOps /\ online \in BOOLEAN
  /\ present \subseteq s.members /\ leader \in s.members \cup {None}
  /\ pending \in [Players -> HostRequests \cup {None}]
  /\ actor \in Players \cup {System}

OwnerLeadsWhenPresent == Owner \in present => leader = Owner
LeaderIsConnected == leader # None => leader \in present
SomeoneLeads == present # {} => leader # None

\* A hand in play started with two occupants, members or computer
\* seats (#1582). `occupied` is the count recorded at the hand's start,
\* cleared when it ends.
HandStartsWithTwoOccupants == s.phase = "playing" => s.occupied >= 2

LifecycleStep ==
  /\ s'.mode = s.mode
  /\ ops' = ops \/ ops' = ops + 1
  /\ (~online => UNCHANGED <<s, ops>>)
  /\ (s.phase = "playing" => s'.game = s.game)

Lifecycle == [][LifecycleStep]_Vars

\* Membership is never revoked by a lifecycle operation.
MembershipMonotone == [][s.members \subseteq s'.members]_Vars

\* Join accepts only the current epoch. An advancing restore followed by
\* nondecreasing epochs keeps all pre-restore invites invalid.
RestoreInviteFresh ==
  [][/\ s'.invite >= s.invite
     /\ (s.phase = "archived" /\ s'.phase # "archived" => s'.invite = s.invite + 1)]_Vars

\* Only the current leader changes the selected game or starts/ends a hand.
OnlyLeaderHostActions ==
  [][(s'.game # s.game \/
       (s.phase \in {"idle", "playing"} /\ s'.phase \in {"idle", "playing"} /\ s'.phase # s.phase))
     => actor' = leader]_Vars

\* Invite rotation and archive/restore remain strictly owner-only.
OnlyOwnerControlsTable ==
  [][(s'.invite # s.invite \/
       (s'.phase # s.phase /\ (s'.phase = "archived" \/ s.phase = "archived")))
     => actor' = Owner]_Vars
=============================================================================
