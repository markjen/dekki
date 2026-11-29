---------------------------- MODULE HoldemBetting ----------------------------
\* Bounded No-Limit Texas Hold'em betting model for one hand with 2–3 seats
\* and tiny stacks. Covers:
\*   - blinds (including heads-up blind order and short-stack blind all-ins),
\*   - clockwise action order per street and street close,
\*   - WagerTo as cumulative commitment on the current street,
\*   - minimum opening bet and minimum full raise (last full raise size),
\*   - short all-in raises that do not reopen action for players who already acted,
\*   - check, call (including all-in call for less), and fold,
\*   - all-in runout through remaining streets to showdown,
\*   - uncalled-excess return to its owner at street close,
\*   - fold wins.
\*
\* Settlement (main/side pots, ties, odd chips) is covered by HoldemPots and
\* SettlementIntegration; this model hands them the final contributions.
EXTENDS Integers, FiniteSets, Sequences, TLC

LC == INSTANCE LedgerCore

CONSTANTS
  SeatCounts,             \* e.g. {2, 3}
  SmallBlind,             \* e.g. 1
  BigBlind,               \* e.g. 2
  StackChoices,           \* e.g. {1, 3, 5}
  AllowShortAllInReopen,  \* FALSE in built design; TRUE in alternative
  ReturnUncalledExcess    \* TRUE in built design; FALSE in alternative

VARIABLES
  nSeats,                 \* 2 (heads-up) or 3
  stage,                  \* "preflop" | "flop" | "turn" | "river" | "done"
  outcome,                \* "active" | "fold_win" | "showdown"
  stack,                  \* [1..nSeats -> Nat]
  inPot,                  \* [1..nSeats -> Nat] (hand escrow)
  contribution,           \* [1..nSeats -> Nat] (cumulative hand contribution)
  issued,                 \* Nat (initial sum of stacks, conserved throughout)
  streetBet,              \* [1..nSeats -> Nat] (cumulative commitment on street)
  folded,                 \* SUBSET (1..nSeats)
  currentBet,             \* Nat (highest streetBet on current street)
  lastFullBet,            \* Nat (streetBet level of last full bet/raise)
  lastFullRaise,          \* Nat (size of last full bet/raise; >= BigBlind)
  acted,                  \* SUBSET (1..nSeats): acted since last reopen
  lockedAfterAct,         \* ghost: acted since last genuine full raise
  turn,                   \* 0 (street closing/done) or seat in 1..nSeats
  lastActedInTurn,        \* ghost: TRUE iff last player action was by turn
  lastClosedValid,        \* ghost: TRUE iff last street close was valid
  sawShortAllIn,          \* coverage ghost: short all-in occurred
  sawAllInRunout,         \* coverage ghost: all-in runout occurred
  sawUncalledReturn,      \* coverage ghost: uncalled excess returned
  sawFoldWin              \* coverage ghost: hand ended by fold

Vars == <<nSeats, stage, outcome, stack, inPot, contribution, issued,
          streetBet, folded, currentBet, lastFullBet, lastFullRaise,
          acted, lockedAfterAct, turn, lastActedInTurn, lastClosedValid,
          sawShortAllIn, sawAllInRunout, sawUncalledReturn, sawFoldWin>>

Streets == {"preflop", "flop", "turn", "river"}
ActiveSeats == 1..nSeats
Button == 1

NextStreet(s) ==
  CASE s = "preflop" -> "flop"
    [] s = "flop"    -> "turn"
    [] s = "turn"    -> "river"
    [] s = "river"   -> "done"

NextCW(p, n) == (p % n) + 1
DistFrom(start, p, n) == (p - start + n) % n

FirstCW(start, eligible, n) ==
  CHOOSE p \in eligible :
    \A q \in eligible : DistFrom(start, p, n) <= DistFrom(start, q, n)

Min(a, b) == IF a <= b THEN a ELSE b

MaxOf(S, f) ==
  CHOOSE m \in {f[p] : p \in S} : \A p \in S : f[p] <= m

Contenders(f) == ActiveSeats \ f
CanAct(f, st) == {p \in Contenders(f) : st[p] > 0}

\* Seats that still need to act on the current street.
\* If at most one contender has chips behind, only a player who still owes
\* chips to match currentBet needs to act; otherwise every contender with
\* chips who has not yet acted since the last reopen or owes chips must act.
NeedsAction(f, st, sb, cur, act) ==
  LET active == CanAct(f, st)
  IN IF Cardinality(active) <= 1
     THEN {p \in active : sb[p] < cur}
     ELSE {p \in active : p \notin act \/ sb[p] < cur}

StreetReadyToClose(f, st, sb, cur, act) ==
  \/ Cardinality(Contenders(f)) <= 1
  \/ NeedsAction(f, st, sb, cur, act) = {}

\* Compute any uncalled excess on the current street (or total contributions).
UncalledInfo(S, amounts) ==
  LET top == MaxOf(S, amounts)
      topSeats == {p \in S : amounts[p] = top}
  IN IF Cardinality(topSeats) = 1 /\ top > 0
     THEN LET owner == CHOOSE p \in topSeats : TRUE
              others == S \ {owner}
              second == MaxOf(others, amounts)
          IN [hasExcess |-> TRUE, owner |-> owner, excess |-> top - second]
     ELSE [hasExcess |-> FALSE, owner |-> 0, excess |-> 0]

\* Heads-up (n = 2): Button (1) posts SB, Seat 2 posts BB, Button acts first preflop.
\* 3+ seats (n = 3): Seat 2 posts SB, Seat 3 posts BB, Seat 1 (UTG) acts first preflop.
SBSeat(n) == IF n = 2 THEN Button ELSE NextCW(Button, n)
BBSeat(n) == NextCW(SBSeat(n), n)
PreflopFirstStart(n) == IF n = 2 THEN Button ELSE NextCW(BBSeat(n), n)
PostflopFirstStart(n) == NextCW(Button, n)

Init ==
  /\ nSeats \in SeatCounts
  /\ \E initStack \in [1..nSeats -> StackChoices] :
       LET sbS == SBSeat(nSeats)
           bbS == BBSeat(nSeats)
           sbAmt == Min(initStack[sbS], SmallBlind)
           bbAmt == Min(initStack[bbS], BigBlind)
           sb == [p \in 1..nSeats |->
                    IF p = sbS THEN sbAmt
                    ELSE IF p = bbS THEN bbAmt
                    ELSE 0]
           st == [p \in 1..nSeats |-> initStack[p] - sb[p]]
           cur == MaxOf(1..nSeats, sb)
           need == NeedsAction({}, st, sb, cur, {})
       IN /\ stage = "preflop"
          /\ outcome = "active"
          /\ stack = st
          /\ inPot = sb
          /\ contribution = sb
          /\ issued = LC!Total(1..nSeats, initStack)
          /\ streetBet = sb
          /\ folded = {}
          /\ currentBet = cur
          /\ lastFullBet = cur
          /\ lastFullRaise = BigBlind
          /\ acted = {}
          /\ lockedAfterAct = {}
          /\ turn = IF need = {} THEN 0
                    ELSE FirstCW(PreflopFirstStart(nSeats), need, nSeats)
          /\ lastActedInTurn = TRUE
          /\ lastClosedValid = TRUE
          /\ sawShortAllIn = FALSE
          /\ sawAllInRunout = FALSE
          /\ sawUncalledReturn = FALSE
          /\ sawFoldWin = FALSE

NextTurnAfter(p, f, st, sb, cur, act) ==
  IF StreetReadyToClose(f, st, sb, cur, act)
  THEN 0
  ELSE FirstCW(NextCW(p, nSeats), NeedsAction(f, st, sb, cur, act), nSeats)

Check(p) ==
  /\ stage \in Streets
  /\ ~StreetReadyToClose(folded, stack, streetBet, currentBet, acted)
  /\ p = turn
  /\ streetBet[p] = currentBet
  /\ LET newAct == acted \cup {p}
     IN /\ acted' = newAct
        /\ lockedAfterAct' = lockedAfterAct \cup {p}
        /\ turn' = NextTurnAfter(p, folded, stack, streetBet, currentBet, newAct)
        /\ lastActedInTurn' = (p = turn)
        /\ UNCHANGED <<nSeats, stage, outcome, stack, inPot, contribution,
                       issued, streetBet, folded, currentBet, lastFullBet,
                       lastFullRaise, lastClosedValid, sawShortAllIn,
                       sawAllInRunout, sawUncalledReturn, sawFoldWin>>

Call(p) ==
  /\ stage \in Streets
  /\ ~StreetReadyToClose(folded, stack, streetBet, currentBet, acted)
  /\ p = turn
  /\ streetBet[p] < currentBet
  /\ LET owed == currentBet - streetBet[p]
         paid == Min(stack[p], owed)
         newSt == [stack EXCEPT ![p] = @ - paid]
         newSb == [streetBet EXCEPT ![p] = @ + paid]
         newAct == acted \cup {p}
     IN /\ stack' = newSt
        /\ inPot' = [inPot EXCEPT ![p] = @ + paid]
        /\ contribution' = [contribution EXCEPT ![p] = @ + paid]
        /\ streetBet' = newSb
        /\ acted' = newAct
        /\ lockedAfterAct' = lockedAfterAct \cup {p}
        /\ turn' = NextTurnAfter(p, folded, newSt, newSb, currentBet, newAct)
        /\ lastActedInTurn' = (p = turn)
        /\ UNCHANGED <<nSeats, stage, outcome, issued, folded, currentBet,
                       lastFullBet, lastFullRaise, lastClosedValid,
                       sawShortAllIn, sawAllInRunout, sawUncalledReturn,
                       sawFoldWin>>

Fold(p) ==
  /\ stage \in Streets
  /\ ~StreetReadyToClose(folded, stack, streetBet, currentBet, acted)
  /\ p = turn
  /\ streetBet[p] < currentBet
  /\ LET newFolded == folded \cup {p}
         newAct == acted \cup {p}
     IN /\ folded' = newFolded
        /\ acted' = newAct
        /\ lockedAfterAct' = lockedAfterAct \cup {p}
        /\ turn' = NextTurnAfter(p, newFolded, stack, streetBet, currentBet, newAct)
        /\ lastActedInTurn' = (p = turn)
        /\ UNCHANGED <<nSeats, stage, outcome, stack, inPot, contribution,
                       issued, streetBet, currentBet, lastFullBet,
                       lastFullRaise, lastClosedValid, sawShortAllIn,
                       sawAllInRunout, sawUncalledReturn, sawFoldWin>>

\* WagerTo(p, target): cumulative commitment on the current street.
\* Legal when p has not acted since the last reopen, at least one other
\* contender still has chips, target > currentBet, and either target meets
\* the minimum full bet/raise (currentBet + lastFullRaise) or puts p all-in.
WagerTo(p, target) ==
  /\ stage \in Streets
  /\ ~StreetReadyToClose(folded, stack, streetBet, currentBet, acted)
  /\ p = turn
  /\ p \notin acted
  /\ \E q \in CanAct(folded, stack) : q # p
  /\ LET maxTarget == streetBet[p] + stack[p]
         minFullTarget == currentBet + lastFullRaise
         isAllIn == target = maxTarget
         isFull == (target - lastFullBet) >= lastFullRaise
     IN /\ target > currentBet
        /\ target <= maxTarget
        /\ (target >= minFullTarget \/ isAllIn)
        /\ LET delta == target - streetBet[p]
               newSt == [stack EXCEPT ![p] = @ - delta]
               newSb == [streetBet EXCEPT ![p] = target]
               newAct == IF isFull \/ AllowShortAllInReopen
                         THEN {p}
                         ELSE acted \cup {p}
               newLocked == IF isFull THEN {p} ELSE lockedAfterAct \cup {p}
               newFullRaise == IF isFull THEN target - lastFullBet ELSE lastFullRaise
               newFullBet == IF isFull THEN target ELSE lastFullBet
           IN /\ stack' = newSt
              /\ inPot' = [inPot EXCEPT ![p] = @ + delta]
              /\ contribution' = [contribution EXCEPT ![p] = @ + delta]
              /\ streetBet' = newSb
              /\ currentBet' = target
              /\ lastFullBet' = newFullBet
              /\ lastFullRaise' = newFullRaise
              /\ acted' = newAct
              /\ lockedAfterAct' = newLocked
              /\ turn' = NextTurnAfter(p, folded, newSt, newSb, target, newAct)
              /\ lastActedInTurn' = (p = turn)
              /\ sawShortAllIn' = (sawShortAllIn \/ (~isFull /\ isAllIn))
              /\ UNCHANGED <<nSeats, stage, outcome, issued, folded,
                             lastClosedValid, sawAllInRunout,
                             sawUncalledReturn, sawFoldWin>>

\* Close the current street: return any uncalled excess to its owner, then
\* either end by fold win, advance to the next street (running out if <= 1
\* contender still has chips), or end at showdown after the river.
CloseStreet ==
  /\ stage \in Streets
  /\ StreetReadyToClose(folded, stack, streetBet, currentBet, acted)
  /\ LET info == UncalledInfo(ActiveSeats, streetBet)
         doReturn == ReturnUncalledExcess /\ info.hasExcess
         newSt == IF doReturn
                  THEN [stack EXCEPT ![info.owner] = @ + info.excess]
                  ELSE stack
         newPot == IF doReturn
                   THEN [inPot EXCEPT ![info.owner] = @ - info.excess]
                   ELSE inPot
         newContrib == IF doReturn
                       THEN [contribution EXCEPT ![info.owner] = @ - info.excess]
                       ELSE contribution
         zeroSb == [p \in ActiveSeats |-> 0]
         isFoldWin == Cardinality(Contenders(folded)) = 1
         nextStg == IF isFoldWin THEN "done" ELSE NextStreet(stage)
         nextOut == IF isFoldWin THEN "fold_win"
                    ELSE IF nextStg = "done" THEN "showdown"
                    ELSE "active"
         nextNeed == IF nextStg \in Streets
                     THEN NeedsAction(folded, newSt, zeroSb, 0, {})
                     ELSE {}
         isRunout == (~isFoldWin) /\ (nextStg \in Streets) /\ (nextNeed = {})
         validClose ==
           isFoldWin \/
           (\A p \in CanAct(folded, stack) :
              (Cardinality(CanAct(folded, stack)) >= 2 => p \in acted) /\
              streetBet[p] = currentBet)
     IN /\ stack' = newSt
        /\ inPot' = newPot
        /\ contribution' = newContrib
        /\ streetBet' = zeroSb
        /\ currentBet' = 0
        /\ lastFullBet' = 0
        /\ lastFullRaise' = BigBlind
        /\ acted' = {}
        /\ lockedAfterAct' = {}
        /\ stage' = nextStg
        /\ outcome' = nextOut
        /\ turn' = IF nextNeed = {} THEN 0
                   ELSE FirstCW(PostflopFirstStart(nSeats), nextNeed, nSeats)
        /\ lastClosedValid' = (lastClosedValid /\ validClose)
        /\ sawUncalledReturn' = (sawUncalledReturn \/ doReturn)
        /\ sawAllInRunout' = (sawAllInRunout \/ isRunout)
        /\ sawFoldWin' = (sawFoldWin \/ isFoldWin)
        /\ UNCHANGED <<nSeats, issued, folded, lastActedInTurn, sawShortAllIn>>

Next ==
  \/ CloseStreet
  \/ \E p \in ActiveSeats :
       \/ Check(p)
       \/ Call(p)
       \/ Fold(p)
       \/ \E target \in (currentBet + 1)..(streetBet[p] + stack[p]) :
            WagerTo(p, target)

Spec == Init /\ [][Next]_Vars /\ WF_Vars(Next)

\* ---- Invariants (in game terms) ----

TypeOK ==
  /\ nSeats \in SeatCounts
  /\ stage \in Streets \cup {"done"}
  /\ outcome \in {"active", "fold_win", "showdown"}
  /\ stack \in [ActiveSeats -> Int]
  /\ inPot \in [ActiveSeats -> Int]
  /\ contribution \in [ActiveSeats -> Int]
  /\ streetBet \in [ActiveSeats -> Nat]
  /\ issued \in Nat
  /\ folded \subseteq ActiveSeats
  /\ currentBet \in Nat
  /\ lastFullBet \in Nat
  /\ lastFullRaise >= BigBlind
  /\ acted \subseteq ActiveSeats
  /\ lockedAfterAct \subseteq ActiveSeats
  /\ turn \in 0..nSeats
  /\ lastActedInTurn \in BOOLEAN
  /\ lastClosedValid \in BOOLEAN

NoNegativeStacks ==
  \A p \in ActiveSeats : stack[p] >= 0

ChipConservation ==
  LC!Conserved(ActiveSeats, stack, inPot, issued)

ContributionsMatchEscrow ==
  \A p \in ActiveSeats : contribution[p] = inPot[p]

NoOutOfTurnAction ==
  /\ lastActedInTurn
  /\ (stage \in Streets /\ ~StreetReadyToClose(folded, stack, streetBet, currentBet, acted)) =>
       turn \in NeedsAction(folded, stack, streetBet, currentBet, acted)

\* A player who has already acted on the current street cannot have raising
\* reopened unless a genuine full raise has occurred since they acted.
ActionReopensOnlyOnFullRaise ==
  \A p \in ActiveSeats : p \in lockedAfterAct => p \in acted

StreetCloseValid ==
  /\ lastClosedValid
  /\ stage = "done" =>
       \/ (outcome = "fold_win" /\ Cardinality(Contenders(folded)) = 1)
       \/ (outcome = "showdown" /\ Cardinality(Contenders(folded)) >= 2)

\* Once a hand finishes (and after every street close), no single seat holds
\* uncalled excess above every other seat's contribution.
UncalledExcessReturned ==
  stage = "done" => ~UncalledInfo(ActiveSeats, contribution).hasExcess

\* ---- Liveness ----

HandEnds == <>(stage = "done")

\* ---- Coverage probes (each expected to FAIL under a temporary config) ----

CoverNeverShortAllIn == ~sawShortAllIn
CoverNeverAllInRunout == ~sawAllInRunout
CoverNeverUncalledReturn == ~sawUncalledReturn
CoverNeverFoldWin == ~sawFoldWin
==============================================================================
