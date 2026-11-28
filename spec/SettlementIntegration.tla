--------------------- MODULE SettlementIntegration ---------------------
\* Integration check between the pot and ledger models: for every
\* enumerated hand, the awards HoldemPots computes satisfy the shared
\* LedgerCore settle guard (total awards equal total chips in the
\* pot), and settling those awards through the ledger conserves chips
\* and pays each seat exactly its pot credit. The conservation
\* predicate is the same LedgerCore operator ChipLedger itself
\* checks, so a regression in either module cannot leave this
\* integration check green. The hand variables never change here; the
\* model enumerates hands the same way HoldemPots does and takes one
\* Settle step per hand.
EXTENDS Integers, FiniteSets, Sequences

\* Shared pure ledger operators (conservation predicate, settle guard).
LC == INSTANCE LedgerCore

CONSTANTS Seats, MaxContribution, Ranks

VARIABLES contribution, folded, rank, button, stack, inPot, issued, settled
Vars == <<contribution, folded, rank, button, stack, inPot, issued, settled>>

\* The instance's variables are bound to the locals declared above, so
\* the substitution names must follow the declaration.
Pots == INSTANCE HoldemPots WITH Seats <- Seats,
  MaxContribution <- MaxContribution, Ranks <- Ranks,
  contribution <- contribution, folded <- folded, rank <- rank,
  button <- button

Zero == [i \in Seats |-> 0]

Init ==
  /\ Pots!Init
  /\ stack = Zero
  /\ inPot = contribution
  /\ issued = LC!Total(Seats, contribution)
  /\ settled = FALSE

Settle ==
  /\ ~settled
  /\ stack' = [i \in Seats |-> stack[i] + Pots!Credit(i)]
  /\ inPot' = Zero
  /\ settled' = TRUE
  /\ UNCHANGED <<contribution, folded, rank, button, issued>>

\* After settling there is nothing left to do; stutter so the terminal
\* state is not reported as a deadlock.
Done == settled /\ UNCHANGED Vars

Next == Settle \/ Done
Spec == Init /\ [][Next]_Vars

TypeOK ==
  /\ stack \in [Seats -> Nat] /\ inPot \in [Seats -> Nat]
  /\ issued \in Nat /\ settled \in BOOLEAN
  /\ contribution \in [Seats -> 0..MaxContribution]
  /\ folded \in SUBSET Seats /\ rank \in [Seats -> Ranks]
  /\ button \in Seats

ChipConservation == LC!Conserved(Seats, stack, inPot, issued)

SettlementMatchesPots == settled => stack = [i \in Seats |-> Pots!Credit(i)]

\* The credit vector satisfies the shared settle guard while the hand
\* is unsettled: total awards equal total chips in the pot.
SettlePrecondition ==
  ~settled => LC!SettleGuard(Seats, [i \in Seats |-> Pots!Credit(i)], inPot)

\* The pot model's own invariants, re-checked on the same hands.
CreditConservation == Pots!Conservation
LayerConservation == Pots!LayerConservation
Eligibility == Pots!Eligibility
TiedShare == Pots!TiedShare
==============================================================================
