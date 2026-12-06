------------------------------- MODULE BigTwo -------------------------------
\* Bounded Big Two model: one 4-seat hand with a reduced 13-card deal
\* (5 + 5 + 2 + 1) that exercises singles, pairs, straights and flushes
\* in play. Fixed examples also check triples and all five-card categories
\* and their precedence. The hand explores opening-card enforcement, pass lockout, lead reset
\* (including when the last player to play goes out), and full finishing
\* order.
\*
\* Pinned ruleset: docs/rules/big-two.md
\*   - Rank order: 1..13 representing 3, 4, 5, 6, 7, 8, 9, 10, J, Q, K, A, 2.
\*   - Suit order: 1..4 representing D (diamonds), C (clubs), H (hearts), S (spades).
\*   - Five-card precedence: straight < flush < full house < four-of-a-kind+1 < straight flush.
\*   - Straights: 3-4-5-6-7 through 10-J-Q-K-A only (rank 2 cannot appear).
\*   - Pass lockout: passing locks a seat out until the lead resets.
\*   - Lead reset: occurs immediately when all other active seats have passed;
\*     the last player to play leads (or next active seat clockwise if they went out).
\*   - Opening lead: Hand 1 requires 3D; later hands let the previous winner lead
\*     with any legal combination (ThreeDiamondsOpens = FALSE), or the leader may
\*     switch the table to require 3D on every hand (ThreeDiamondsOpens = TRUE).
\*   - End of hand: play out to full finishing order (StopOnFirstOut = FALSE,
\*     official default), or stop when the first player goes out and rank the
\*     other three by cards left (StopOnFirstOut = TRUE).
EXTENDS Integers, FiniteSets, Sequences, TLC

CONSTANTS
  EnforceOpeningCard,
  EnforceSameCountAndBeat,
  EnforcePassLockout,
  ThreeDiamondsOpens,
  StopOnFirstOut

Seats == 1..4
Ranks == 1..13
Suits == 1..4

\* Card constructor: rank 1..13 (3..2), suit 1..4 (D, C, H, S)
Card(r, s) == [rank |-> r, suit |-> s]
OpeningCard == Card(1, 1) \* 3 of diamonds

\* Reduced 13-card deal (every card distinct):
\*   Seat 1 (5 cards): 3D 4C 5H 6S 7D — forms a 5-card straight containing 3D
\*   Seat 2 (5 cards): 4S 5S 7S 8S 9S — forms a 5-card flush (beats Seat 1's straight)
\*   Seat 3 (2 cards): 8H 8C          — forms a pair of 8s (rank 6) or two singles
\*   Seat 4 (1 card):  2S             — highest single in the deck
Deal == [p \in Seats |->
  CASE p = 1 -> {Card(1, 1), Card(2, 2), Card(3, 3), Card(4, 4), Card(5, 1)}
    [] p = 2 -> {Card(2, 4), Card(3, 4), Card(5, 4), Card(6, 4), Card(7, 4)}
    [] p = 3 -> {Card(6, 3), Card(6, 2)}
    [] p = 4 -> {Card(13, 4)}]

Deck == UNION {Deal[p] : p \in Seats}

VARIABLES
  hands,            \* [Seats -> SUBSET Deck]
  played,           \* SUBSET Deck (all cards played so far)
  currentPlay,      \* SUBSET Deck ({} when table is clear / fresh lead)
  currentOwner,     \* 0..4 (0 when table is clear)
  passed,           \* SUBSET Seats (seats locked out in current round)
  turn,             \* Seats (seat to act)
  finishOrder,      \* Seq(Seats) (seats in order they emptied their hands)
  phase,            \* "play" or "done"
  openingDone,      \* BOOLEAN (TRUE after the first play of the hand)
  openingHadCard,   \* BOOLEAN (tracks whether opening play contained OpeningCard)
  allPlaysValid,    \* BOOLEAN (tracks whether every play was legal and beat currentPlay)
  noLockedActed,    \* BOOLEAN (tracks whether any passed seat acted before lead reset)
  sawLeadReset,     \* BOOLEAN (coverage probe witness)
  sawFiveCard       \* BOOLEAN (coverage probe witness)

Vars == <<hands, played, currentPlay, currentOwner, passed, turn, finishOrder,
          phase, openingDone, openingHadCard, allPlaysValid, noLockedActed,
          sawLeadReset, sawFiveCard>>

\* --- Seat helpers ---

NextSeat(p) == (p % 4) + 1

NextClockwise(p, S) ==
  LET p1 == NextSeat(p)
      p2 == NextSeat(p1)
      p3 == NextSeat(p2)
  IN CASE p1 \in S -> p1
       [] p2 \in S -> p2
       [] p3 \in S -> p3
       [] OTHER    -> p

ActiveSeatsOf(h) == {p \in Seats : h[p] # {}}
ActiveSeats == ActiveSeatsOf(hands)

\* --- Card & combination evaluation ---

CardVal(c) == (c.rank - 1) * 4 + c.suit

MaxVal(S) ==
  LET c == CHOOSE x \in S : \A y \in S : CardVal(x) >= CardVal(y)
  IN CardVal(c)

MinRank(S) ==
  LET c == CHOOSE x \in S : \A y \in S : x.rank <= y.rank
  IN c.rank

MaxRank(S) ==
  LET c == CHOOSE x \in S : \A y \in S : x.rank >= y.rank
  IN c.rank

RECURSIVE Pow2(_)
Pow2(n) == IF n <= 0 THEN 1 ELSE 2 * Pow2(n - 1)

RECURSIVE RankBitmask(_)
RankBitmask(R) ==
  IF R = {} THEN 0
  ELSE LET r == CHOOSE x \in R : TRUE
       IN Pow2(r) + RankBitmask(R \ {r})

IsSingle(S) == Cardinality(S) = 1
IsPair(S) == Cardinality(S) = 2 /\ \E r \in Ranks : \A c \in S : c.rank = r
IsTriple(S) == Cardinality(S) = 3 /\ \E r \in Ranks : \A c \in S : c.rank = r

IsFlushRaw(S) == Cardinality(S) = 5 /\ \E s \in Suits : \A c \in S : c.suit = s
IsStraightRaw(S) ==
  /\ Cardinality(S) = 5
  /\ Cardinality({c.rank : c \in S}) = 5
  /\ \A c \in S : c.rank <= 12
  /\ MaxRank(S) - MinRank(S) = 4

IsStraightFlush(S) == IsStraightRaw(S) /\ IsFlushRaw(S)
IsFourKind(S) ==
  Cardinality(S) = 5 /\ \E r \in Ranks : Cardinality({c \in S : c.rank = r}) = 4
IsFullHouse(S) ==
  /\ Cardinality(S) = 5
  /\ \E r1 \in Ranks : Cardinality({c \in S : c.rank = r1}) = 3
  /\ \E r2 \in Ranks : Cardinality({c \in S : c.rank = r2}) = 2
IsFlush(S) == IsFlushRaw(S) /\ ~IsStraightRaw(S)
IsStraight(S) == IsStraightRaw(S) /\ ~IsFlushRaw(S)

IsLegalCombo(S) ==
  IsSingle(S) \/ IsPair(S) \/ IsTriple(S) \/
  IsStraight(S) \/ IsFlush(S) \/ IsFullHouse(S) \/
  IsFourKind(S) \/ IsStraightFlush(S)

FiveCardCategory(S) ==
  CASE IsStraight(S)      -> 1
    [] IsFlush(S)         -> 2
    [] IsFullHouse(S)     -> 3
    [] IsFourKind(S)      -> 4
    [] IsStraightFlush(S) -> 5
    [] OTHER              -> 0

\* Strictly ordered tie-breaker within a 5-card category.
\* For Flush, RankBitmask preserves lexicographical descending rank order
\* because all 5 ranks are distinct; multiplying by 4 + suit breaks ties by suit.
FiveCardKey(S) ==
  CASE IsStraight(S) -> MaxVal(S)
    [] IsFlush(S)    ->
         LET s == (CHOOSE c \in S : TRUE).suit
         IN RankBitmask({c.rank : c \in S}) * 4 + s
    [] IsFullHouse(S) ->
         CHOOSE r \in Ranks : Cardinality({c \in S : c.rank = r}) = 3
    [] IsFourKind(S) ->
         CHOOSE r \in Ranks : Cardinality({c \in S : c.rank = r}) = 4
    [] IsStraightFlush(S) -> MaxVal(S)
    [] OTHER -> 0

\* Exact beating predicate according to the pinned Big Two ruleset.
Beats(newPlay, prevPlay) ==
  /\ IsLegalCombo(newPlay)
  /\ IsLegalCombo(prevPlay)
  /\ Cardinality(newPlay) = Cardinality(prevPlay)
  /\ IF Cardinality(newPlay) = 5
     THEN \/ FiveCardCategory(newPlay) > FiveCardCategory(prevPlay)
          \/ /\ FiveCardCategory(newPlay) = FiveCardCategory(prevPlay)
             /\ FiveCardKey(newPlay) > FiveCardKey(prevPlay)
     ELSE MaxVal(newPlay) > MaxVal(prevPlay)

\* Check combinations outside the reduced deal without growing the state graph.
ASSUME
  LET LowTriple == {Card(1, s) : s \in 1..3}
      HighTriple == {Card(2, s) : s \in 1..3}
      LowHouse == LowTriple \cup {Card(9, s) : s \in 1..2}
      HighHouse == HighTriple \cup {Card(8, s) : s \in 1..2}
      LowFour == {Card(1, s) : s \in Suits} \cup {Card(13, 4)}
      HighFour == {Card(2, s) : s \in Suits} \cup {Card(1, 1)}
      LowStraightFlush == {Card(r, 4) : r \in 1..5}
      HighStraightFlush == {Card(r, 1) : r \in 2..6}
      Categories == <<Deal[1], Deal[2], LowHouse, LowFour, LowStraightFlush>>
  IN /\ IsTriple(LowTriple) /\ IsTriple(HighTriple)
     /\ Beats(HighTriple, LowTriple) /\ ~Beats(LowTriple, HighTriple)
     /\ \A i \in 1..5 : FiveCardCategory(Categories[i]) = i
     /\ \A i, j \in 1..5 : Beats(Categories[i], Categories[j]) = (i > j)
     /\ Beats(HighHouse, LowHouse) /\ ~Beats(LowHouse, HighHouse)
     /\ Beats(HighFour, LowFour) /\ ~Beats(LowFour, HighFour)
     /\ Beats(HighStraightFlush, LowStraightFlush) /\ ~Beats(LowStraightFlush, HighStraightFlush)

RECURSIVE RankByCardsLeft(_, _)
RankByCardsLeft(h, rem) ==
  IF rem = {} THEN <<>>
  ELSE LET best == CHOOSE q \in rem :
                     \A r \in rem :
                       \/ Cardinality(h[q]) < Cardinality(h[r])
                       \/ (Cardinality(h[q]) = Cardinality(h[r]) /\ q <= r)
       IN <<best>> \o RankByCardsLeft(h, rem \ {best})

\* --- Initial state ---

Init ==
  /\ hands = Deal
  /\ played = {}
  /\ currentPlay = {}
  /\ currentOwner = 0
  /\ passed = {}
  /\ turn = IF ThreeDiamondsOpens
            THEN CHOOSE p \in Seats : OpeningCard \in Deal[p]
            ELSE 2
  /\ finishOrder = <<>>
  /\ phase = "play"
  /\ openingDone = FALSE
  /\ openingHadCard = TRUE
  /\ allPlaysValid = TRUE
  /\ noLockedActed = TRUE
  /\ sawLeadReset = FALSE
  /\ sawFiveCard = FALSE

\* --- Actions ---

Play ==
  /\ phase = "play"
  /\ LET p == turn
     IN /\ (EnforcePassLockout => p \notin passed)
        /\ \E cards \in SUBSET hands[p] :
             /\ IsLegalCombo(cards)
             /\ (~openingDone /\ ThreeDiamondsOpens /\ EnforceOpeningCard) => (OpeningCard \in cards)
             /\ (currentPlay # {} /\ EnforceSameCountAndBeat) => Beats(cards, currentPlay)
             /\ LET newHands == [hands EXCEPT ![p] = @ \ cards]
                    newActive == ActiveSeatsOf(newHands)
                    wentOut == newHands[p] = {}
                    orderWithP == IF wentOut THEN Append(finishOrder, p) ELSE finishOrder
                    validPlay == IF currentPlay = {} THEN IsLegalCombo(cards)
                                 ELSE Beats(cards, currentPlay)
                    handEnds == IF StopOnFirstOut THEN wentOut ELSE Cardinality(newActive) <= 1
                IN /\ hands' = newHands
                   /\ played' = played \cup cards
                   /\ openingDone' = TRUE
                   /\ openingHadCard' =
                        IF ~openingDone /\ ThreeDiamondsOpens
                        THEN (OpeningCard \in cards)
                        ELSE openingHadCard
                   /\ allPlaysValid' = (allPlaysValid /\ validPlay)
                   /\ noLockedActed' = (noLockedActed /\ (p \notin passed))
                   /\ sawFiveCard' = (sawFiveCard \/ (Cardinality(cards) = 5))
                   /\ IF handEnds
                      THEN \* Hand ends: rank remaining seats (by cards left if
                           \* StopOnFirstOut, otherwise append the single remaining seat)
                           /\ phase' = "done"
                           /\ finishOrder' =
                                IF StopOnFirstOut
                                THEN orderWithP \o RankByCardsLeft(newHands, newActive)
                                ELSE IF Cardinality(newActive) = 1
                                     THEN Append(orderWithP, CHOOSE q \in newActive : TRUE)
                                     ELSE orderWithP
                           /\ currentPlay' = {}
                           /\ currentOwner' = 0
                           /\ passed' = {}
                           /\ turn' = p
                           /\ sawLeadReset' = sawLeadReset
                      ELSE \* Hand continues
                           LET newPassed == passed \cap newActive
                               eligible == (newActive \ {p}) \ newPassed
                           IN /\ phase' = "play"
                              /\ finishOrder' = orderWithP
                              /\ IF eligible = {}
                                 THEN \* Every other active seat already passed -> lead resets
                                      /\ currentPlay' = {}
                                      /\ currentOwner' = 0
                                      /\ passed' = {}
                                      /\ turn' = IF p \in newActive THEN p
                                                 ELSE NextClockwise(p, newActive)
                                      /\ sawLeadReset' = TRUE
                                 ELSE /\ currentPlay' = cards
                                      /\ currentOwner' = p
                                      /\ passed' = newPassed
                                      /\ turn' = NextClockwise(p, eligible)
                                      /\ sawLeadReset' = sawLeadReset

Pass ==
  /\ phase = "play"
  /\ currentPlay # {}
  /\ LET p == turn
     IN /\ (EnforcePassLockout => p \notin passed)
        /\ LET newPassed == passed \cup {p}
               eligible == (ActiveSeats \ {currentOwner}) \ newPassed
               nextEligible ==
                 IF EnforcePassLockout THEN eligible
                 ELSE ActiveSeats \ {currentOwner}
           IN /\ hands' = hands
              /\ played' = played
              /\ finishOrder' = finishOrder
              /\ phase' = phase
              /\ openingDone' = openingDone
              /\ openingHadCard' = openingHadCard
              /\ allPlaysValid' = allPlaysValid
              /\ noLockedActed' = (noLockedActed /\ (p \notin passed))
              /\ sawFiveCard' = sawFiveCard
              /\ IF eligible = {}
                 THEN \* Everyone else active has passed -> lead resets
                      /\ currentPlay' = {}
                      /\ currentOwner' = 0
                      /\ passed' = {}
                      /\ turn' = IF currentOwner \in ActiveSeats THEN currentOwner
                                 ELSE NextClockwise(currentOwner, ActiveSeats)
                      /\ sawLeadReset' = TRUE
                 ELSE /\ currentPlay' = currentPlay
                      /\ currentOwner' = currentOwner
                      /\ passed' = newPassed
                      /\ turn' = NextClockwise(p, nextEligible)
                      /\ sawLeadReset' = sawLeadReset

Next == Play \/ Pass
Spec == Init /\ [][Next]_Vars /\ WF_Vars(Next)

\* --- Invariants ---

TypeOK ==
  /\ hands \in [Seats -> SUBSET Deck]
  /\ played \in SUBSET Deck
  /\ currentPlay \in SUBSET Deck
  /\ currentOwner \in 0..4
  /\ passed \in SUBSET Seats
  /\ turn \in Seats
  /\ phase \in {"play", "done"}
  /\ openingDone \in BOOLEAN
  /\ openingHadCard \in BOOLEAN
  /\ allPlaysValid \in BOOLEAN
  /\ noLockedActed \in BOOLEAN
  /\ sawLeadReset \in BOOLEAN
  /\ sawFiveCard \in BOOLEAN
  /\ \A i \in DOMAIN finishOrder : finishOrder[i] \in Seats

CardCount(c) ==
  Cardinality({p \in Seats : c \in hands[p]}) +
  (IF c \in played THEN 1 ELSE 0)

CardConservation ==
  /\ \A c \in Deck : CardCount(c) = 1
  /\ currentPlay \subseteq played

OpeningContainsOpeningCard == openingHadCard

PlayBeatsCurrent == allPlaysValid

PassLockoutRespected == noLockedActed

LeadResetExact ==
  /\ (currentPlay = {}) <=> (currentOwner = 0)
  /\ currentPlay = {} => passed = {}
  /\ currentPlay # {} =>
       /\ passed \subseteq (ActiveSeats \ {currentOwner})
       /\ passed # (ActiveSeats \ {currentOwner})
  /\ phase = "play" =>
       /\ turn \in ActiveSeats
       /\ currentPlay # {} => turn # currentOwner

FinishingOrderValid ==
  /\ \A i, j \in DOMAIN finishOrder : i # j => finishOrder[i] # finishOrder[j]
  /\ phase = "play" =>
       /\ {finishOrder[i] : i \in DOMAIN finishOrder} = Seats \ ActiveSeats
       /\ IF StopOnFirstOut
          THEN ActiveSeats = Seats
          ELSE Cardinality(ActiveSeats) >= 2
  /\ phase = "done" =>
       /\ Len(finishOrder) = Cardinality(Seats)
       /\ {finishOrder[i] : i \in DOMAIN finishOrder} = Seats
       /\ StopOnFirstOut =>
            /\ hands[finishOrder[1]] = {}
            /\ \A i \in 2..3 :
                 \/ Cardinality(hands[finishOrder[i]]) < Cardinality(hands[finishOrder[i + 1]])
                 \/ /\ Cardinality(hands[finishOrder[i]]) = Cardinality(hands[finishOrder[i + 1]])
                    /\ finishOrder[i] < finishOrder[i + 1]

\* --- Liveness ---

Finishes == <>(phase = "done")

\* --- Coverage probes ---
\* Check these with a temporary config; each is expected to FAIL, proving
\* the scenario is reachable.
CoverNeverLeadReset == ~sawLeadReset
CoverNeverFiveCard == ~sawFiveCard
==============================================================================
