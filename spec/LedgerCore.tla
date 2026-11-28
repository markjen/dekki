----------------------------- MODULE LedgerCore -----------------------------
(*
  Shared pure ledger operators for the chip ledger and its integration
  models. ChipLedger and SettlementIntegration both call these, so the
  conservation predicate and the settle guard cannot drift apart: a
  regression in either module's copy is impossible because there is no
  copy. This module has no state, no constants, and no .cfg — it is
  checked only through the models that INSTANCE it.
 *)
EXTENDS Integers, Sequences, FiniteSets, TLC

RECURSIVE Sum(_)
Sum(xs) == IF Len(xs) = 0 THEN 0 ELSE Head(xs) + Sum(Tail(xs))

\* Total of a per-player function, summed over a fixed seat set. The
\* order is arbitrary but fixed; addition commutes, so the total does
\* not depend on which order CHOOSE picks.
Total(seats, f) ==
  LET order == CHOOSE o \in [1..Cardinality(seats) -> seats] :
                 {o[i] : i \in DOMAIN o} = seats
  IN Sum([i \in DOMAIN order |-> f[order[i]]])

\* Conservation: chips in stacks plus chips in pots equal chips issued.
Conserved(seats, stack, inPot, issued) ==
  Total(seats, stack) + Total(seats, inPot) = issued

\* Settle guard: the awards pay out exactly the chips in the pot.
SettleGuard(seats, awards, inPot) ==
  Total(seats, awards) = Total(seats, inPot)
=============================================================================
