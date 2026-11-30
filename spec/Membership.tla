---------------------------- MODULE Membership ----------------------------
EXTENDS Integers, FiniteSets

CONSTANTS Ids, Principals, OwnerId, OwnerPrincipal, None, MaxEpoch
VARIABLE s

Known == {m \in Ids : s.principal[m] # None}
Active == Known \ s.retired
Owner == OwnerId
Total == Cardinality({m \in Ids : s.stack[m] = 1})
Kinds == {"act", "view"}

Init ==
  s = [principal |-> [m \in Ids |-> IF m = Owner THEN OwnerPrincipal ELSE None],
       retired |-> {}, present |-> {Owner}, seats |-> {Owner}, leaving |-> {},
       playing |-> FALSE, invite |-> 1, retiredAt |-> [p \in Principals |-> 0],
       stack |-> [m \in Ids |-> IF m = Owner THEN 1 ELSE 0],
       activity |-> [m \in Ids |-> [k \in Kinds |-> FALSE]]]

Join(p, m, code) ==
  /\ m \notin Known
  /\ \A old \in Active : s.principal[old] # p
  /\ code = s.invite /\ code > s.retiredAt[p]
  /\ s' = [s EXCEPT !.principal[m] = p, !.present = @ \cup {m}]

Rotate ==
  /\ s.invite < MaxEpoch
  /\ s' = [s EXCEPT !.invite = @ + 1]

Retire(ids, inPlay) ==
  [s EXCEPT !.retired = @ \cup ids,
            !.present = @ \ ids,
            !.seats = @ \ ids,
            !.leaving = @ \ ids,
            !.playing = inPlay,
            !.retiredAt = [p \in Principals |->
                IF \E m \in ids : s.principal[m] = p THEN s.invite ELSE s.retiredAt[p]]]

Leave(m) ==
  /\ m \in Active \ (s.leaving \cup {Owner})
  /\ IF s.playing
       THEN s' = [s EXCEPT !.leaving = @ \cup {m}, !.present = @ \ {m}]
       ELSE s' = Retire({m}, FALSE)

Remove(actor, m) ==
  /\ actor = Owner /\ ~s.playing /\ m \in Active \ {Owner}
  /\ s' = Retire({m}, FALSE)

Seat(m) ==
  /\ ~s.playing /\ m \in Active \ s.leaving /\ m \notin s.seats
  /\ s' = [s EXCEPT !.seats = @ \cup {m}]

Start ==
  /\ ~s.playing /\ Cardinality(s.seats) >= 2
  /\ s' = [s EXCEPT !.playing = TRUE]

End ==
  /\ s.playing
  /\ s' = Retire(s.leaving, FALSE)

\* One conserved chip witnesses that retirement freezes a nonempty stack.
Transfer(from, to) ==
  /\ ~s.playing /\ from \in Active /\ to \in Active
  /\ s.stack[from] = 1 /\ s.stack[to] = 0
  /\ s' = [s EXCEPT !.stack[from] = 0, !.stack[to] = 1]

Activity(m, kind) ==
  /\ m \in Active \ s.leaving
  /\ s' = [s EXCEPT !.activity[m][kind] = ~@]

Next ==
  \/ \E p \in Principals, m \in Ids, code \in 1..MaxEpoch : Join(p, m, code)
  \/ \E m \in Ids : Leave(m) \/ Seat(m)
  \/ \E a, m \in Ids : Remove(a, m) \/ Transfer(a, m)
  \/ \E m \in Ids, k \in Kinds : Activity(m, k)
  \/ Rotate \/ Start \/ End

Spec == Init /\ [][Next]_s

TypeOK ==
  /\ s.principal \in [Ids -> Principals \cup {None}]
  /\ s.retired \subseteq Known \ {Owner}
  /\ s.present \subseteq Active \ s.leaving
  /\ s.seats \subseteq Active
  /\ s.leaving \subseteq Active
  /\ s.playing \in BOOLEAN /\ (~s.playing => s.leaving = {})
  /\ s.invite \in 1..MaxEpoch
  /\ s.retiredAt \in [Principals -> 0..MaxEpoch]
  /\ s.stack \in [Ids -> 0..1]
  /\ s.activity \in [Ids -> [Kinds -> BOOLEAN]]

SingleActiveMembership ==
  \A p \in Principals : Cardinality({m \in Active : s.principal[m] = p}) <= 1

Conserved == Total = 1

\* IDs and balances outlive retirement. Retired members cannot perform any
\* later live activity, regain seats or spend the stack frozen at retirement.
RetirementStable ==
  [][/\ s.retired \subseteq s'.retired
     /\ \A m \in Known : s'.principal[m] = s.principal[m]
     /\ \A m \in s.retired :
          /\ s'.activity[m] = s.activity[m]
          /\ s'.stack[m] = s.stack[m]
          /\ m \notin s'.seats]_s

RejoinUsesFreshInvite ==
  [][\A m \in Ids \ Known : s'.principal[m] # None =>
      s.invite > s.retiredAt[s'.principal[m]]]_s

SeatsPinned == [][s.playing /\ s'.playing => s'.seats = s.seats]_s

\* Expected to fail in a coverage run once a funded member retires.
NoFundedRetirement == \A m \in s.retired : s.stack[m] = 0
=============================================================================
