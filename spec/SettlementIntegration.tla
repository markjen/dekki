--------------------- MODULE SettlementIntegration ---------------------
\* Integration check between the pot and ledger models, extended to the
\* service path (#288): a hand starts (BeginHand opens the ledger hand
\* and pins the starting stacks), bets escrow chips one step at a time
\* (Bet moves stack to inPot, as the service commits each blind, call
\* and wager), EndHand posts the awards (Settle pays the pot credits with
\* the odd-chip rule; SettleFoldWin pays winner-takes-all when a single
\* contender is left), and an aborted or voided hand refunds (Abort
\* returns every escrowed chip to its stack). A mid-hand chip reset would
\* rewrite the stacks under a hand whose starting stacks are already
\* pinned, so the built design refuses it while a hand is in play
\* (AllowMidHandReset = FALSE); the alternative
\* spec/alternatives/SettlementIntegrationMidHandReset.cfg allows it
\* mid-hand and breaks SettledStacksReflectAwards (and
\* AbortedHandsRefund). The conservation predicate is the same LedgerCore
\* operator ChipLedger itself checks, so a regression in either module
\* cannot leave this integration check green.
\*
\* The hand variables never change here except through Bet: the model
\* enumerates hands the same way HoldemPots does (folded, rank and
\* button are pinned at Init) and builds the contributions up from zero
\* with Bet steps. A bet may only build a contribution vector the pot
\* model can pay (Payable): every chip-height layer with more than one
\* contributor keeps a contender. The real game guarantees this by
\* ending the hand with a fold win as soon as one contender is left, so
\* a layer can never be left with only folded contributors while the
\* hand is still in play; the fold-win case itself settles through
\* SettleFoldWin, not through the pot credits. One hand per model run:
\* after it settles or aborts, only Done stutters.
EXTENDS Integers, FiniteSets, Sequences

\* Shared pure ledger operators (conservation predicate, settle guard).
LC == INSTANCE LedgerCore

CONSTANTS Seats, MaxContribution, Ranks, DefaultStack, AllowMidHandReset

VARIABLES contribution, folded, rank, button, stack, inPot, issued, settled,
  phase, hand, starting, paid, settledHow, aborted
Vars == <<contribution, folded, rank, button, stack, inPot, issued, settled,
  phase, hand, starting, paid, settledHow, aborted>>

\* The instance's variables are bound to the locals declared above, so
\* the substitution names must follow the declaration.
Pots == INSTANCE HoldemPots WITH Seats <- Seats,
  MaxContribution <- MaxContribution, Ranks <- Ranks,
  contribution <- contribution, folded <- folded, rank <- rank,
  button <- button

Zero == [i \in Seats |-> 0]

\* A contribution vector the pot model can pay: every chip-height layer
\* with more than one contributor keeps a contender (a seat that put
\* chips in and has not folded). Checked on the contribution vector a
\* bet would build, so no reachable state leaves a pot with nobody to
\* pay it to.
Payable(c) ==
  \A l \in 1..MaxContribution :
    Cardinality({i \in Seats : c[i] >= l}) > 1 =>
      \E i \in Seats : c[i] >= l /\ i \notin folded

Init ==
  /\ Pots!Init
  /\ contribution = Zero
  /\ stack \in [Seats -> 0..MaxContribution]
  /\ inPot = Zero
  /\ issued = LC!Total(Seats, stack)
  /\ settled = FALSE
  /\ phase = "idle"
  /\ hand = 0
  /\ starting = Zero
  /\ paid = Zero
  /\ settledHow = "none"
  /\ aborted = FALSE

\* Open the hand: pin the starting stacks the settle is measured
\* against, and clear the per-hand receipts (abstracted away here).
BeginHand ==
  /\ phase = "idle" /\ hand = 0
  /\ phase' = "playing"
  /\ hand' = 1
  /\ starting' = stack
  /\ UNCHANGED <<contribution, folded, rank, button, stack, inPot,
      issued, settled, paid, settledHow, aborted>>

\* One commitment: move chips from the seat's stack into the pot. The
\* seat must hold them, the pot level stays within the model bound, and
\* the built pot stays payable.
Bet ==
  /\ phase = "playing"
  /\ \E seat \in Seats, amount \in 1..MaxContribution :
      /\ amount <= stack[seat]
      /\ contribution[seat] + amount <= MaxContribution
      /\ Payable([contribution EXCEPT ![seat] = @ + amount])
      /\ stack' = [stack EXCEPT ![seat] = @ - amount]
      /\ inPot' = [inPot EXCEPT ![seat] = @ + amount]
      /\ contribution' = [contribution EXCEPT ![seat] = @ + amount]
      /\ UNCHANGED <<folded, rank, button, issued, settled, phase,
          hand, starting, paid, settledHow, aborted>>

\* Settle a showdown: pay the pot credits, with the odd-chip rule, and
\* close the hand. The guard is the shared settle guard, checked first
\* as the ledger does.
Settle ==
  /\ phase = "playing"
  /\ LC!SettleGuard(Seats, [i \in Seats |-> Pots!Credit(i)], inPot)
  /\ stack' = [i \in Seats |-> stack[i] + Pots!Credit(i)]
  /\ inPot' = Zero
  /\ settled' = TRUE
  /\ settledHow' = "showdown"
  /\ paid' = [i \in Seats |-> Pots!Credit(i)]
  /\ phase' = "idle"
  /\ UNCHANGED <<contribution, folded, rank, button, issued, hand,
      starting, aborted>>

\* Settle a fold win: the sole remaining contender takes the whole pot.
\* The awards total exactly the pot by construction, so the shared
\* settle guard holds.
SettleFoldWin ==
  /\ phase = "playing"
  /\ Cardinality(Seats \ folded) = 1
  /\ LET winner == CHOOSE w \in Seats : w \notin folded
         awards == [i \in Seats |-> IF i = winner
                                     THEN LC!Total(Seats, contribution)
                                     ELSE 0]
     IN /\ stack' = [i \in Seats |-> stack[i] + awards[i]]
        /\ paid' = awards
        /\ settled' = TRUE
        /\ settledHow' = "foldwin"
        /\ phase' = "idle"
        /\ inPot' = Zero
        /\ UNCHANGED <<contribution, folded, rank, button, issued,
            hand, starting, aborted>>

\* Void the hand: return every escrowed chip to its stack and close the
\* hand with no winner and no awards. The pot record is cleared with
\* it: the credits it would pay are stale once the chips are refunded,
\* and the settle guard must not be tripped by a hand that can no
\* longer settle.
Abort ==
  /\ phase = "playing"
  /\ stack' = [i \in Seats |-> stack[i] + inPot[i]]
  /\ inPot' = Zero
  /\ contribution' = Zero
  /\ phase' = "idle"
  /\ aborted' = TRUE
  /\ UNCHANGED <<folded, rank, button, issued, settled,
      hand, starting, paid, settledHow>>

\* Restore every funded member to the default stack: a member with no
\* chips stays at zero (never funded), the rest move to DefaultStack,
\* and the total issued moves with the stacks so the ledger stays
\* conserved. Between hands in the built design; the alternative allows
\* it mid-hand, which rewrites the stacks under the pinned starting
\* stacks and breaks the settled-stack invariants below. After the hand
\* ends only Done runs, so a reset can never rewrite a settled hand.
Reset ==
  /\ ~settled /\ ~aborted
  /\ phase = "idle" \/ (AllowMidHandReset /\ phase = "playing")
  /\ LET reset == [i \in Seats |-> IF stack[i] = 0 THEN 0 ELSE DefaultStack]
     IN /\ issued' = issued + LC!Total(Seats, reset) - LC!Total(Seats, stack)
        /\ stack' = reset
        /\ UNCHANGED <<contribution, folded, rank, button, inPot,
            settled, phase, hand, starting, paid, settledHow, aborted>>

\* After settling or aborting there is nothing left to do; stutter so
\* the terminal state is not reported as a deadlock.
Done == (settled \/ aborted) /\ UNCHANGED Vars

Next == BeginHand \/ Bet \/ Settle \/ SettleFoldWin \/ Abort \/ Reset \/ Done
Spec == Init /\ [][Next]_Vars

TypeOK ==
  /\ stack \in [Seats -> Nat] /\ inPot \in [Seats -> Nat]
  /\ issued \in Nat /\ settled \in BOOLEAN
  /\ contribution \in [Seats -> 0..MaxContribution]
  /\ folded \in SUBSET Seats /\ rank \in [Seats -> Ranks]
  /\ button \in Seats
  /\ phase \in {"idle", "playing"} /\ hand \in 0..1
  /\ starting \in [Seats -> Nat] /\ paid \in [Seats -> Nat]
  /\ settledHow \in {"none", "showdown", "foldwin"}
  /\ aborted \in BOOLEAN

ChipConservation == LC!Conserved(Seats, stack, inPot, issued)

\* The settled stacks are the starting stacks, minus what each seat put
\* in the pot, plus what the settle paid them: the stacks reflect the
\* module's awards.
SettledStacksReflectAwards ==
  settled => stack = [i \in Seats |-> starting[i] - contribution[i] + paid[i]]

\* A showdown settle pays exactly the pot credits.
ShowdownPaysPotCredits ==
  settledHow = "showdown" => paid = [i \in Seats |-> Pots!Credit(i)]

\* A fold-win settle pays the whole pot to the sole remaining contender.
FoldWinPaysWinnerTakesAll ==
  settledHow = "foldwin" =>
    \E w \in Seats :
      /\ w \notin folded
      /\ \A j \in Seats \ {w} : j \in folded
      /\ paid = [i \in Seats |-> IF i = w
                                  THEN LC!Total(Seats, contribution)
                                  ELSE 0]

\* The credit vector satisfies the shared settle guard while the hand
\* is unsettled: total awards equal total chips in the pot.
SettlePrecondition ==
  ~settled => LC!SettleGuard(Seats, [i \in Seats |-> Pots!Credit(i)], inPot)

\* An aborted hand refunds every escrowed chip: the stacks are back to
\* the starting stacks.
AbortedHandsRefund == aborted => stack = starting

\* The pot model's own invariants, re-checked on the same hands.
CreditConservation == Pots!Conservation
LayerConservation == Pots!LayerConservation
Eligibility == Pots!Eligibility
TiedShare == Pots!TiedShare
==============================================================================
