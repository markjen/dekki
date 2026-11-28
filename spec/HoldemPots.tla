------------------------------ MODULE HoldemPots -----------------------------
EXTENDS Integers, FiniteSets, Sequences

CONSTANTS Seats, MaxContribution, Ranks
VARIABLES contribution, folded, rank, button
Vars == <<contribution, folded, rank, button>>

RECURSIVE Sum(_)
Sum(xs) == IF Len(xs) = 0 THEN 0 ELSE Head(xs) + Sum(Tail(xs))
Total(f) == Sum([i \in Seats |-> f[i]])

Levels == 1..MaxContribution
Contributors(l) == {i \in Seats : contribution[i] >= l}
Contenders(l) == Contributors(l) \ folded
Units(l) == Cardinality(Contributors(l))

\* Each chip-height slice is a layer. Merge consecutive slices with exactly
\* the same contributors before allocating odd chips to the left of the button.
Ends == {l \in Levels : Units(l) > 0 /\ Contributors(l + 1) # Contributors(l)}
Width(l) == Cardinality({h \in 1..l : Contributors(h) = Contributors(l)})
Pot(l) == Width(l) * Units(l)
Winners(l) == {i \in Contenders(l) : \A j \in Contenders(l) : rank[i] >= rank[j]}
Distance(i) == (i - button - 1) % Cardinality(Seats)
Earlier(i, winners) == Cardinality({j \in winners : Distance(j) < Distance(i)})

Award(l, i) ==
  IF i \in Winners(l)
  THEN Pot(l) \div Cardinality(Winners(l)) +
       (IF Earlier(i, Winners(l)) < Pot(l) % Cardinality(Winners(l)) THEN 1 ELSE 0)
  ELSE 0

Refund(l, i) == IF Units(l) = 1 /\ i \in Contributors(l) THEN Pot(l) ELSE 0

LayerCredit(l, i) ==
  IF l \notin Ends THEN 0
  ELSE IF Units(l) = 1 THEN Refund(l, i) ELSE Award(l, i)

Credit(i) == Sum([l \in Levels |-> LayerCredit(l, i)])

Init ==
  /\ contribution \in [Seats -> 0..MaxContribution]
  /\ folded \in SUBSET Seats
  /\ rank \in [Seats -> Ranks]
  /\ button \in Seats
  /\ \A l \in Ends : Units(l) > 1 => Contenders(l) # {}

Next == UNCHANGED Vars
Spec == Init /\ [][Next]_Vars

Conservation == Total([i \in Seats |-> Credit(i)]) = Total(contribution)

LayerConservation ==
  \A l \in Ends : Total([i \in Seats |-> LayerCredit(l, i)]) = Pot(l)

Eligibility ==
  \A l \in Ends, i \in Seats :
    /\ (Units(l) > 1 /\ LayerCredit(l, i) > 0) => i \in Winners(l)
    /\ (Units(l) = 1 /\ LayerCredit(l, i) > 0) => i \in Contributors(l)

TiedShare ==
  \A l \in {h \in Ends : Units(h) > 1} : \A i, j \in Winners(l) :
    Earlier(i, Winners(l)) <= Earlier(j, Winners(l)) =>
      Award(l, j) <= Award(l, i) /\ Award(l, i) <= Award(l, j) + 1
=============================================================================
