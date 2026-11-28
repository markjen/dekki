----------------------------- MODULE ChipLedger -----------------------------
EXTENDS Integers, Sequences, FiniteSets, TLC

\* Shared pure ledger operators (conservation predicate, settle guard).
\* The local Sum/Total definitions are gone on purpose: the predicates
\* below call LedgerCore so they cannot drift from the ones the
\* integration model checks.
LC == INSTANCE LedgerCore

CONSTANTS Players, Owner, MaxChips, MaxOps, MaxHands
VARIABLES s, log, online

Modes == {"cloud", "local"}
Phases == {"idle", "playing"}
Chips == 0..MaxChips
Zero == [p \in Players |-> 0]
Vars == <<s, log, online>>

\* Members are fixed: joining and linking are checked in TableLifecycle.
\* The game is fixed to the betting game; phase ordering per game is
\* checked in GameFlow and pot arithmetic in HoldemPots.
Init ==
  /\ s \in {[mode |-> mode, phase |-> "idle", hand |-> 0,
              stack |-> Zero, inPot |-> Zero, issued |-> 0, receipts |-> Zero]
             : mode \in Modes}
  /\ log = <<>>
  /\ online = TRUE

Event(kind, who, hand, payload) ==
  [kind |-> kind, who |-> who, hand |-> hand, data |-> payload]

Commit(next, event) ==
  /\ Len(log) < MaxOps
  /\ s' = next
  /\ log' = Append(log, event)
  /\ UNCHANGED online

Adjust(p, target, delta) ==
  /\ online /\ p = Owner /\ s.phase = "idle" /\ target \in Players
  /\ s.stack[target] + delta \in Chips /\ s.issued + delta \in Chips
  /\ Commit([s EXCEPT !.stack[target] = @ + delta, !.issued = @ + delta],
            Event("adjust", p, 0, [member |-> target, amount |-> delta]))

StartHand(p) ==
  /\ online /\ p = Owner /\ s.phase = "idle" /\ s.hand < MaxHands
  /\ Commit([s EXCEPT !.phase = "playing", !.hand = @ + 1,
                      !.receipts = Zero],
            Event("start", p, s.hand + 1, 0))

Bet(p, amount, expected) ==
  /\ online /\ s.phase = "playing"
  /\ p \in Players /\ amount <= s.stack[p]
  \* One symbolic wager request per player per hand. A retry retains
  \* its original receipt and cannot update balances or append events.
  /\ s.receipts[p] = 0 /\ expected = Len(log)
  /\ Commit([s EXCEPT !.stack[p] = @ - amount, !.inPot[p] = @ + amount,
                      !.receipts[p] = Len(log) + 1],
            Event("bet", p, s.hand, amount))

Retry(p) ==
  /\ online /\ s.receipts[p] > 0
  /\ UNCHANGED Vars

Settle(awards) ==
  /\ online /\ s.phase = "playing" /\ LC!SettleGuard(Players, awards, s.inPot)
  /\ Commit([s EXCEPT !.phase = "idle", !.inPot = Zero,
                      !.stack = [p \in Players |-> s.stack[p] + awards[p]]],
            Event("settle", Owner, s.hand, awards))

HostAvailability ==
  /\ s.mode = "local"
  /\ online' = ~online
  /\ UNCHANGED <<s, log>>

Next ==
  \/ \E p, target \in Players, delta \in (-MaxChips)..MaxChips \ {0} :
       Adjust(p, target, delta)
  \/ \E p \in Players : StartHand(p) \/ Retry(p)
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

ChipConservation ==
  /\ LC!Conserved(Players, s.stack, s.inPot, s.issued)
  /\ s.phase # "playing" => LC!Total(Players, s.inPot) = 0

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
=============================================================================
