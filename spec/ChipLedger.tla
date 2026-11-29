----------------------------- MODULE ChipLedger -----------------------------
\* Append-only chip ledger with acting-leader authority for host adjustments
\* and hand starts.
\*
\* The per-table maximum caps only what a host adjustment may add
\* (#149): a stack may rise above it from winnings, so a legal pot
\* always settles. Settlement is capped only by the ceiling
\* (`MaxChips`), which conservation already enforces: a stack plus its
\* escrow never exceeds the total issued.
\*
\* Host commands (chip adjustments and hand starts) are drafted from the
\* current leader's view and re-checked in the commit transaction
\* (CheckAtCommit = TRUE). spec/alternatives/ChipLedgerNoRecheck.cfg skips the
\* commit-time re-check and breaks OnlyLeaderHostActions.
EXTENDS Integers, Sequences, FiniteSets, TLC

\* Shared pure ledger operators (conservation predicate, settle guard).
\* The local Sum/Total definitions are gone on purpose: the predicates
\* below call LedgerCore so they cannot drift from the ones the
\* integration model checks.
LC == INSTANCE LedgerCore

CONSTANTS Players, Owner, MaxChips, TableMaximum, MaxOps, MaxHands, CheckAtCommit, None, System
VARIABLES s, log, online, present, leader, pending, actor

Modes == {"cloud", "local"}
Phases == {"idle", "playing"}
Chips == 0..MaxChips
Zero == [p \in Players |-> 0]
HostRequests ==
  [kind : {"adjust"}, target : Players, delta : (-MaxChips)..MaxChips \ {0}]
    \cup [kind : {"start"}]
Vars == <<s, log, online, present, leader, pending, actor>>

NextLeaders(ps) ==
  IF Owner \in ps THEN {Owner}
  ELSE IF leader \in ps THEN {leader}
  ELSE IF ps = {} THEN {None}
  ELSE ps

\* Members are fixed: joining and linking are checked in TableLifecycle.
\* The game is fixed to the betting game; phase ordering per game is
\* checked in GameFlow and pot arithmetic in HoldemPots.
Init ==
  /\ s \in {[mode |-> mode, phase |-> "idle", hand |-> 0,
              stack |-> Zero, inPot |-> Zero, issued |-> 0, receipts |-> Zero]
             : mode \in Modes}
  /\ log = <<>>
  /\ online = TRUE
  /\ present = {Owner}
  /\ leader = Owner
  /\ pending = [p \in Players |-> None]
  /\ actor = System

Event(kind, who, hand, payload) ==
  [kind |-> kind, who |-> who, hand |-> hand, data |-> payload]

Commit(next, event, who) ==
  /\ Len(log) < MaxOps
  /\ s' = next
  /\ log' = Append(log, event)
  /\ actor' = who
  /\ UNCHANGED online

Connect(p) ==
  /\ p \in Players \ present
  /\ present' = present \cup {p}
  /\ leader' \in NextLeaders(present')
  /\ actor' = System
  /\ UNCHANGED <<s, log, online, pending>>

Disconnect(p) ==
  /\ p \in present
  /\ present' = present \ {p}
  /\ leader' \in NextLeaders(present')
  /\ actor' = System
  /\ UNCHANGED <<s, log, online, pending>>

\* A host adjustment may not take a stack above the table maximum, but
\* may reduce a stack that winnings already took above it (#149). The
\* ceiling still bounds the total issued.
AdjustWithinBounds(r) ==
  /\ s.stack[r.target] + r.delta \in Chips
  /\ s.issued + r.delta \in Chips
  /\ r.delta <= 0 \/ s.stack[r.target] + r.delta <= TableMaximum

ValidHost(p, r) ==
  /\ p = leader /\ s.phase = "idle"
  /\ IF r.kind = "adjust"
       THEN /\ r.target \in Players
            /\ AdjustWithinBounds(r)
       ELSE s.hand < MaxHands

HostWithinBounds(r) ==
  IF r.kind = "adjust" THEN AdjustWithinBounds(r) ELSE s.hand < MaxHands

DraftHost(p, r) ==
  /\ online /\ ValidHost(p, r) /\ pending[p] = None
  /\ pending' = [pending EXCEPT ![p] = r]
  /\ actor' = System
  /\ UNCHANGED <<s, log, online, present, leader>>

CommitHost(p) ==
  /\ online /\ pending[p] # None
  /\ LET r == pending[p] IN
       IF (~CheckAtCommit \/ ValidHost(p, r)) /\ HostWithinBounds(r)
         THEN IF r.kind = "adjust"
                THEN Commit([s EXCEPT !.stack[r.target] = @ + r.delta,
                                      !.issued = @ + r.delta],
                            Event("adjust", p, 0, [member |-> r.target, amount |-> r.delta]),
                            p)
                ELSE Commit([s EXCEPT !.phase = "playing", !.hand = @ + 1,
                                      !.receipts = Zero],
                            Event("start", p, s.hand + 1, 0),
                            p)
         ELSE /\ UNCHANGED <<s, log, online>>
              /\ actor' = System
  /\ pending' = [pending EXCEPT ![p] = None]
  /\ UNCHANGED <<present, leader>>

Bet(p, amount, expected) ==
  /\ online /\ s.phase = "playing"
  /\ p \in Players /\ amount <= s.stack[p]
  \* One symbolic wager request per player per hand. A retry retains
  \* its original receipt and cannot update balances or append events.
  /\ s.receipts[p] = 0 /\ expected = Len(log)
  /\ Commit([s EXCEPT !.stack[p] = @ - amount, !.inPot[p] = @ + amount,
                      !.receipts[p] = Len(log) + 1],
            Event("bet", p, s.hand, amount),
            p)
  /\ UNCHANGED <<present, leader, pending>>

Retry(p) ==
  /\ online /\ s.receipts[p] > 0
  /\ UNCHANGED Vars

\* The settle precondition, shared by the `Settle` action and the
\* `SettleAlwaysPossible` invariant: a settle is enabled whenever the
\* table is online and playing and the awards return the whole pot.
\* The table maximum never appears here (#149): it caps only host
\* adjustments, so a cap reappearing in settlement breaks the
\* invariant below. Mutant check: adding
\* `/\ \A q \in Players : s.stack[q] + awards[q] <= TableMaximum`
\* to `SettlePre` makes TLC report `SettleAlwaysPossible` violated in
\* the built config.
SettlePre(awards) ==
  online /\ s.phase = "playing" /\ LC!SettleGuard(Players, awards, s.inPot)

Settle(awards) ==
  /\ SettlePre(awards)
  /\ Commit([s EXCEPT !.phase = "idle", !.inPot = Zero,
                      !.stack = [p \in Players |-> s.stack[p] + awards[p]]],
            Event("settle", System, s.hand, awards),
            System)
  /\ UNCHANGED <<present, leader, pending>>

HostAvailability ==
  /\ s.mode = "local"
  /\ online' = ~online
  /\ actor' = System
  /\ UNCHANGED <<s, log, present, leader, pending>>

Next ==
  \/ \E p \in Players : Connect(p) \/ Disconnect(p) \/ CommitHost(p) \/ Retry(p)
  \/ \E p \in Players, r \in HostRequests : DraftHost(p, r)
  \/ \E p \in Players, a \in 1..MaxChips, rev \in 0..MaxOps : Bet(p, a, rev)
  \/ \E awards \in [Players -> Chips] : Settle(awards)
  \/ HostAvailability

Spec == Init /\ [][Next]_Vars

TypeOK ==
  /\ s.mode \in Modes
  /\ s.phase \in Phases /\ s.hand \in 0..MaxHands
  /\ s.stack \in [Players -> Chips] /\ s.inPot \in [Players -> Chips]
  /\ s.issued \in Chips /\ s.receipts \in [Players -> 0..Len(log)]
  /\ online \in BOOLEAN /\ Len(log) \in 0..MaxOps
  /\ present \subseteq Players /\ leader \in Players \cup {None}
  /\ pending \in [Players -> HostRequests \cup {None}]
  /\ actor \in Players \cup {System}

OwnerLeadsWhenPresent == Owner \in present => leader = Owner
LeaderIsConnected == leader # None => leader \in present
SomeoneLeads == present # {} => leader # None

ChipConservation ==
  /\ LC!Conserved(Players, s.stack, s.inPot, s.issued)
  /\ s.phase # "playing" => LC!Total(Players, s.inPot) = 0

\* A legal hand can always settle (#149): while the table is online
\* and playing, EVERY awards vector that returns the whole pot
\* satisfies the settle precondition itself. The escrow always works,
\* because the guard only requires the awards to return the whole
\* pot, and so does winner-takes-all. The universal form matters: an
\* existential ("some awards vector settles") does NOT catch a
\* table-maximum cap reappearing in settlement, because the cap blocks
\* the very settle that would create an above-maximum stack, so the
\* states where no awards vector works are unreachable under the
\* mutant (verified: mutant run, 2,969,500 states, no error). The
\* universal form pins the settle precondition to exactly the guard:
\* any extra constraint that rules out a guard-satisfying vector --
\* for example the cap forbidding the [2,0] winner-takes-all settle
\* from stacks [0,0] with a 2-chip pot -- breaks it. Mutant check:
\* adding `/\ \A q \in Players : s.stack[q] + awards[q] <=
\* TableMaximum` to `SettlePre` makes TLC report
\* `SettleAlwaysPossible` violated in the built config.
SettleAlwaysPossible ==
  s.phase = "playing" /\ online =>
    \A awards \in [Players -> Chips] :
      LC!SettleGuard(Players, awards, s.inPot) => SettlePre(awards)

ReceiptCorrect ==
  \A p \in Players : s.receipts[p] # 0 =>
    LET entry == log[s.receipts[p]]
    IN /\ entry.kind = "bet" /\ entry.who = p /\ entry.hand = s.hand
       /\ Cardinality({i \in DOMAIN log :
              log[i].kind = "bet" /\ log[i].who = p /\ log[i].hand = s.hand}) = 1

LifecycleStep ==
  /\ s'.mode = s.mode
  /\ SubSeq(log', 1, Len(log)) = log
  /\ Len(log') <= Len(log) + 1
  /\ (~online => UNCHANGED <<s, log>>)

Lifecycle == [][LifecycleStep]_Vars

\* Only the current leader may commit a chip adjustment or start a hand,
\* and only while the table is idle.
OnlyLeaderHostActions ==
  [][Len(log') = Len(log) + 1 /\ log'[Len(log')].kind \in {"adjust", "start"} =>
       /\ s.phase = "idle"
       /\ log'[Len(log')].who = leader
       /\ actor' = leader]_Vars
=============================================================================
