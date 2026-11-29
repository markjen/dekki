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
  lastFullRaise,          \* Nat (size of last full bet/raise; >= BigBlind)
  lastActedBet,           \* [1..nSeats -> Int]: streetBet when p last acted, or -1
  trueLastActedBet,       \* ghost: genuine lastActedBet (never reset on short all-in)
  streetHadShortAllIn,    \* coverage ghost: short all-in occurred on current street
  turn,                   \* 0 (street closing/done) or seat in 1..nSeats
  lastClosedValid,        \* ghost: TRUE iff last street close was valid
  sawShortAllIn,          \* coverage ghost: short all-in occurred
  sawRaiseAfterShortAllIn,\* coverage ghost: full raise after short all-in on same street
  sawAllInRunout,         \* coverage ghost: all-in runout occurred
  sawUncalledReturn,      \* coverage ghost: uncalled excess returned
  sawFoldWin              \* coverage ghost: hand ended by fold

Vars == <<nSeats, stage, outcome, stack, inPot, contribution, issued,
          streetBet, folded, currentBet, lastFullRaise, lastActedBet,
          trueLastActedBet, streetHadShortAllIn, turn, lastClosedValid,
          sawShortAllIn, sawRaiseAfterShortAllIn, sawAllInRunout,
          sawUncalledReturn, sawFoldWin>>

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

\* Standard TDA per-player reopening: a player may bet or raise if they have not
\* voluntarily acted yet on this street, or if currentBet has increased by at
\* least lastFullRaise since they last acted.
MayRaise(p, lab, cur, lfr) ==
  lab[p] = -1 \/ (cur - lab[p]) >= lfr

\* Seats that still need to act on the current street.
\* If at most one contender has chips behind, only a player who still owes
\* chips to match currentBet needs to act; otherwise every contender with
\* chips who has not yet acted on this street or owes chips must act.
NeedsAction(f, st, sb, cur, lab) ==
  LET active == CanAct(f, st)
  IN IF Cardinality(active) <= 1
     THEN {p \in active : sb[p] < cur}
     ELSE {p \in active : lab[p] = -1 \/ sb[p] < cur}

StreetReadyToClose(f, st, sb, cur, lab) ==
  \/ Cardinality(Contenders(f)) <= 1
  \/ NeedsAction(f, st, sb, cur, lab) = {}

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
           initLab == [p \in 1..nSeats |-> -1]
           need == NeedsAction({}, st, sb, cur, initLab)
       IN /\ stage = "preflop"
          /\ outcome = "active"
          /\ stack = st
          /\ inPot = sb
          /\ contribution = sb
          /\ issued = LC!Total(1..nSeats, initStack)
          /\ streetBet = sb
          /\ folded = {}
          /\ currentBet = cur
          /\ lastFullRaise = BigBlind
          /\ lastActedBet = initLab
          /\ trueLastActedBet = initLab
          /\ streetHadShortAllIn = FALSE
          /\ turn = IF need = {} THEN 0
                    ELSE FirstCW(PreflopFirstStart(nSeats), need, nSeats)
          /\ lastClosedValid = TRUE
          /\ sawShortAllIn = FALSE
          /\ sawRaiseAfterShortAllIn = FALSE
          /\ sawAllInRunout = FALSE
          /\ sawUncalledReturn = FALSE
          /\ sawFoldWin = FALSE

NextTurnAfter(p, f, st, sb, cur, lab) ==
  IF StreetReadyToClose(f, st, sb, cur, lab)
  THEN 0
  ELSE FirstCW(NextCW(p, nSeats), NeedsAction(f, st, sb, cur, lab), nSeats)

Check(p) ==
  /\ stage \in Streets
  /\ ~StreetReadyToClose(folded, stack, streetBet, currentBet, lastActedBet)
  /\ p = turn
  /\ streetBet[p] = currentBet
  /\ LET newLab == [lastActedBet EXCEPT ![p] = streetBet[p]]
         newTrueLab == [trueLastActedBet EXCEPT ![p] = streetBet[p]]
     IN /\ lastActedBet' = newLab
        /\ trueLastActedBet' = newTrueLab
        /\ turn' = NextTurnAfter(p, folded, stack, streetBet, currentBet, newLab)
        /\ UNCHANGED <<nSeats, stage, outcome, stack, inPot, contribution,
                       issued, streetBet, folded, currentBet, lastFullRaise,
                       streetHadShortAllIn, lastClosedValid, sawShortAllIn,
                       sawRaiseAfterShortAllIn, sawAllInRunout,
                       sawUncalledReturn, sawFoldWin>>

Call(p) ==
  /\ stage \in Streets
  /\ ~StreetReadyToClose(folded, stack, streetBet, currentBet, lastActedBet)
  /\ p = turn
  /\ streetBet[p] < currentBet
  /\ LET owed == currentBet - streetBet[p]
         paid == Min(stack[p], owed)
         newSt == [stack EXCEPT ![p] = @ - paid]
         newSb == [streetBet EXCEPT ![p] = @ + paid]
         newLab == [lastActedBet EXCEPT ![p] = newSb[p]]
         newTrueLab == [trueLastActedBet EXCEPT ![p] = newSb[p]]
     IN /\ stack' = newSt
        /\ inPot' = [inPot EXCEPT ![p] = @ + paid]
        /\ contribution' = [contribution EXCEPT ![p] = @ + paid]
        /\ streetBet' = newSb
        /\ lastActedBet' = newLab
        /\ trueLastActedBet' = newTrueLab
        /\ turn' = NextTurnAfter(p, folded, newSt, newSb, currentBet, newLab)
        /\ UNCHANGED <<nSeats, stage, outcome, issued, folded, currentBet,
                       lastFullRaise, streetHadShortAllIn, lastClosedValid,
                       sawShortAllIn, sawRaiseAfterShortAllIn, sawAllInRunout,
                       sawUncalledReturn, sawFoldWin>>

Fold(p) ==
  /\ stage \in Streets
  /\ ~StreetReadyToClose(folded, stack, streetBet, currentBet, lastActedBet)
  /\ p = turn
  /\ streetBet[p] < currentBet
  /\ LET newFolded == folded \cup {p}
         newLab == [lastActedBet EXCEPT ![p] = streetBet[p]]
         newTrueLab == [trueLastActedBet EXCEPT ![p] = streetBet[p]]
     IN /\ folded' = newFolded
        /\ lastActedBet' = newLab
        /\ trueLastActedBet' = newTrueLab
        /\ turn' = NextTurnAfter(p, newFolded, stack, streetBet, currentBet, newLab)
        /\ UNCHANGED <<nSeats, stage, outcome, stack, inPot, contribution,
                       issued, streetBet, currentBet, lastFullRaise,
                       streetHadShortAllIn, lastClosedValid, sawShortAllIn,
                       sawRaiseAfterShortAllIn, sawAllInRunout,
                       sawUncalledReturn, sawFoldWin>>

\* WagerTo(p, target): cumulative commitment on the current street.
\* Legal when MayRaise(p) holds, at least one other contender still has chips,
\* target > currentBet, and either target meets the minimum full bet/raise
\* (currentBet + lastFullRaise) or puts p all-in.
\* Under standard TDA no-limit rules, a full raise size is measured from
\* currentBet (target - currentBet >= lastFullRaise).
WagerTo(p, target) ==
  /\ stage \in Streets
  /\ ~StreetReadyToClose(folded, stack, streetBet, currentBet, lastActedBet)
  /\ p = turn
  /\ MayRaise(p, lastActedBet, currentBet, lastFullRaise)
  /\ \E q \in CanAct(folded, stack) : q # p
  /\ LET maxTarget == streetBet[p] + stack[p]
         minFullTarget == currentBet + lastFullRaise
         isAllIn == target = maxTarget
         isFull == target >= minFullTarget
     IN /\ target > currentBet
        /\ target <= maxTarget
        /\ (isFull \/ isAllIn)
        /\ LET delta == target - streetBet[p]
               newSt == [stack EXCEPT ![p] = @ - delta]
               newSb == [streetBet EXCEPT ![p] = target]
               newLab == IF ~isFull /\ AllowShortAllInReopen
                         THEN [q \in ActiveSeats |-> IF q = p THEN target ELSE -1]
                         ELSE [lastActedBet EXCEPT ![p] = target]
               newTrueLab == [trueLastActedBet EXCEPT ![p] = target]
               newFullRaise == IF isFull THEN target - currentBet ELSE lastFullRaise
               newStreetShort == streetHadShortAllIn \/ (~isFull /\ isAllIn)
           IN /\ stack' = newSt
              /\ inPot' = [inPot EXCEPT ![p] = @ + delta]
              /\ contribution' = [contribution EXCEPT ![p] = @ + delta]
              /\ streetBet' = newSb
              /\ currentBet' = target
              /\ lastFullRaise' = newFullRaise
              /\ lastActedBet' = newLab
              /\ trueLastActedBet' = newTrueLab
              /\ streetHadShortAllIn' = newStreetShort
              /\ turn' = NextTurnAfter(p, folded, newSt, newSb, target, newLab)
              /\ sawShortAllIn' = (sawShortAllIn \/ (~isFull /\ isAllIn))
              /\ sawRaiseAfterShortAllIn' = (sawRaiseAfterShortAllIn \/ (streetHadShortAllIn /\ isFull))
              /\ UNCHANGED <<nSeats, stage, outcome, issued, folded,
                             lastClosedValid, sawAllInRunout,
                             sawUncalledReturn, sawFoldWin>>

\* Close the current street: return any uncalled excess to its owner, then
\* either end by fold win, advance to the next street (running out if <= 1
\* contender still has chips), or end at showdown after the river.
CloseStreet ==
  /\ stage \in Streets
  /\ StreetReadyToClose(folded, stack, streetBet, currentBet, lastActedBet)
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
         resetLab == [p \in ActiveSeats |-> -1]
         isFoldWin == Cardinality(Contenders(folded)) = 1
         nextStg == IF isFoldWin THEN "done" ELSE NextStreet(stage)
         nextOut == IF isFoldWin THEN "fold_win"
                    ELSE IF nextStg = "done" THEN "showdown"
                    ELSE "active"
         nextNeed == IF nextStg \in Streets
                     THEN NeedsAction(folded, newSt, zeroSb, 0, resetLab)
                     ELSE {}
         isRunout == (~isFoldWin) /\ (nextStg \in Streets) /\ (nextNeed = {})
         validClose ==
           isFoldWin \/
           (\A p \in CanAct(folded, stack) :
              (Cardinality(CanAct(folded, stack)) >= 2 => lastActedBet[p] >= 0) /\
              streetBet[p] = currentBet)
     IN /\ stack' = newSt
        /\ inPot' = newPot
        /\ contribution' = newContrib
        /\ streetBet' = zeroSb
        /\ currentBet' = 0
        /\ lastFullRaise' = BigBlind
        /\ lastActedBet' = resetLab
        /\ trueLastActedBet' = resetLab
        /\ streetHadShortAllIn' = FALSE
        /\ stage' = nextStg
        /\ outcome' = nextOut
        /\ turn' = IF nextNeed = {} THEN 0
                   ELSE FirstCW(PostflopFirstStart(nSeats), nextNeed, nSeats)
        /\ lastClosedValid' = (lastClosedValid /\ validClose)
        /\ sawUncalledReturn' = (sawUncalledReturn \/ doReturn)
        /\ sawAllInRunout' = (sawAllInRunout \/ isRunout)
        /\ sawFoldWin' = (sawFoldWin \/ isFoldWin)
        /\ UNCHANGED <<nSeats, issued, folded, sawShortAllIn,
                       sawRaiseAfterShortAllIn>>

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
  /\ lastFullRaise >= BigBlind
  /\ lastActedBet \in [ActiveSeats -> Int]
  /\ trueLastActedBet \in [ActiveSeats -> Int]
  /\ streetHadShortAllIn \in BOOLEAN
  /\ turn \in 0..nSeats
  /\ lastClosedValid \in BOOLEAN

NoNegativeStacks ==
  \A p \in ActiveSeats : stack[p] >= 0

ChipConservation ==
  LC!Conserved(ActiveSeats, stack, inPot, issued)

ContributionsMatchEscrow ==
  \A p \in ActiveSeats : contribution[p] = inPot[p]

NoOutOfTurnAction ==
  IF stage \in Streets /\ ~StreetReadyToClose(folded, stack, streetBet, currentBet, lastActedBet)
  THEN turn \in NeedsAction(folded, stack, streetBet, currentBet, lastActedBet)
  ELSE turn = 0

\* A player who has already acted on the current street cannot have raising
\* reopened unless currentBet has increased by at least lastFullRaise since
\* they last acted (standard TDA per-player reopening).
ActionReopensOnlyOnFullRaise ==
  \A p \in ActiveSeats :
    (trueLastActedBet[p] >= 0 /\ currentBet - trueLastActedBet[p] < lastFullRaise)
      => ~MayRaise(p, lastActedBet, currentBet, lastFullRaise)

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
CoverNeverRaiseAfterShortAllIn == ~sawRaiseAfterShortAllIn
CoverNeverAllInRunout == ~sawAllInRunout
CoverNeverUncalledReturn == ~sawUncalledReturn
CoverNeverFoldWin == ~sawFoldWin
==============================================================================
