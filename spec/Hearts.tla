------------------------------- MODULE Hearts -------------------------------
\* Bounded Hearts model: one hand with a fixed 12-card deal (3 cards
\* per seat), a pass in a chosen direction, three tricks, and scoring.
\* The pass moves one card per player (a bounded abstraction of the
\* real three-card pass); the direction still cycles left, right,
\* across, hold. Covers pass rotation, follow-suit legality, hearts-breaking and the
\* first-trick restriction, trick winners, point accumulation
\* (hearts 1 each, queen of spades 13), and shooting the moon.
\*
\* Pinned variant: 2 of clubs (C1) leads the first trick; no point card
\* may be played on the first trick unless the player holds only point
\* cards; hearts may not be led until broken unless the leader holds
\* only hearts; shooting the moon (all 16 points) scores -16 for the
\* shooter and 0 for everyone else. A multi-hand match to a target
\* score is out of scope for this model.
EXTENDS Integers, FiniteSets, Sequences, TLC

Suits == {"H", "S", "C", "D"}
Cards == [suit : Suits, rank : 1..3]
Deck == {c \in Cards : TRUE}
Seats == 1..4
C1 == [suit |-> "C", rank |-> 1]
S3 == [suit |-> "S", rank |-> 3]
IsPoint(c) == c.suit = "H" \/ c = S3
PointCards == {c \in Deck : IsPoint(c)}

\* Fixed deal: every card appears exactly once. The deal is chosen so
\* shooting the moon is reachable (across pass: P3 passes H3 to P1,
\* P1 leads hearts and takes the queen of spades when P2 sheds it),
\* which the CoverNeverMoon probe checks.
Deal == [p \in Seats |->
  CASE p = 1 -> {C1, [suit |-> "H", rank |-> 1], [suit |-> "H", rank |-> 2]}
    [] p = 2 -> {S3, [suit |-> "C", rank |-> 2], [suit |-> "D", rank |-> 1]}
    [] p = 3 -> {[suit |-> "H", rank |-> 3], [suit |-> "S", rank |-> 1],
                 [suit |-> "D", rank |-> 2]}
    [] p = 4 -> {[suit |-> "S", rank |-> 2], [suit |-> "C", rank |-> 3],
                 [suit |-> "D", rank |-> 3]}]

VARIABLES hands, trick, trickNum, leader, turn, taken, broken, phase,
          direction, scores, lastTrick, lastWinner
Vars == <<hands, trick, trickNum, leader, turn, taken, broken, phase,
          direction, scores, lastTrick, lastWinner>>

RECURSIVE Sum(_)
Sum(xs) == IF Len(xs) = 0 THEN 0 ELSE Head(xs) + Sum(Tail(xs))
Total(f) == Sum([i \in Seats |-> f[i]])
NextSeat(p) == (p % 4) + 1

Init ==
  /\ direction \in {"left", "right", "across", "hold"}
  /\ hands = Deal
  /\ trick = <<>> /\ trickNum = 1
  /\ leader = 1 /\ turn = 1
  /\ taken = [p \in Seats |-> {}]
  /\ broken = FALSE /\ phase = "pass"
  /\ scores = [p \in Seats |-> 0]
  /\ lastTrick = <<>> /\ lastWinner = 0

\* Sentinel for "passes nothing" (used only in the hold direction). It is
\* a record, not a string, because TLC cannot compare a card record with
\* a non-record for equality.
NoPass == [suit |-> "X", rank |-> 0]

PassTo(q) ==
  CASE direction = "left" -> (q % 4) + 1
    [] direction = "right" -> ((q + 2) % 4) + 1
    [] direction = "across" -> ((q + 1) % 4) + 1
    [] direction = "hold" -> q

Pass ==
  /\ phase = "pass"
  /\ \E picks \in [Seats -> (Deck \cup {NoPass})] :
       /\ direction = "hold" <=> \A p \in Seats : picks[p] = NoPass
       /\ direction # "hold" => \A p \in Seats : picks[p] \in hands[p]
       /\ LET newHands == [p \in Seats |->
              (hands[p] \ {picks[p]}) \cup
              {picks[q] : q \in {r \in Seats : PassTo(r) = p /\ picks[r] # NoPass}}]
          IN /\ hands' = newHands
             /\ leader' = CHOOSE p \in Seats : C1 \in newHands[p]
             /\ turn' = leader'
             /\ trick' = <<>> /\ trickNum' = 1
             /\ taken' = taken /\ broken' = FALSE /\ phase' = "play"
             /\ UNCHANGED <<scores, lastTrick, lastWinner, direction>>

Legal(p, c) ==
  LET led == IF trick = <<>> THEN "none" ELSE Head(trick).card.suit
      hasLed == trick # <<>> /\ \E d \in hands[p] : d.suit = led
      onlyHearts == \A d \in hands[p] : d.suit = "H"
      onlyPoints == \A d \in hands[p] : IsPoint(d)
  IN /\ trick = <<>> =>
       /\ trickNum = 1 => c = C1
       /\ c.suit = "H" => broken \/ onlyHearts
     /\ trick # <<>> =>
       /\ hasLed => c.suit = led
       /\ trickNum = 1 /\ IsPoint(c) => onlyPoints

Points(takenHands) ==
  [p \in Seats |->
     Cardinality({c \in takenHands[p] : c.suit = "H"}) +
     (IF S3 \in takenHands[p] THEN 13 ELSE 0)]

ComputeScores(takenHands) ==
  IF \E s \in Seats : PointCards \subseteq takenHands[s]
  THEN [p \in Seats |->
          IF p = (CHOOSE s \in Seats : PointCards \subseteq takenHands[s])
          THEN -16 ELSE 0]
  ELSE Points(takenHands)

Play ==
  /\ phase = "play"
  /\ \E p \in Seats : \E c \in hands[p] :
       /\ turn = p /\ Legal(p, c)
       /\ LET record == [player |-> p, card |-> c,
                         hadLedSuit |-> trick # <<>> /\
                           \E d \in hands[p] :
                             d.suit = Head(trick).card.suit,
                         onlyHearts |-> \A d \in hands[p] : d.suit = "H",
                         onlyPoints |-> \A d \in hands[p] : IsPoint(d),
                         brokenBefore |-> broken]
              newTrick == Append(trick, record)
              led == Head(newTrick).card.suit
              ledEntries == {i \in DOMAIN newTrick :
                               newTrick[i].card.suit = led}
              winnerEntry == CHOOSE i \in ledEntries :
                               \A j \in ledEntries :
                                 newTrick[i].card.rank >=
                                 newTrick[j].card.rank
              winner == newTrick[winnerEntry].player
          IN /\ hands' = [hands EXCEPT ![p] = @ \ {c}]
             /\ broken' = (broken \/ (c.suit = "H"))
             /\ direction' = direction
             /\ IF Len(newTrick) = 4
                THEN /\ taken' = [taken EXCEPT
                        ![winner] = @ \cup {newTrick[i].card : i \in DOMAIN newTrick}]
                     /\ lastTrick' = newTrick /\ lastWinner' = winner
                     /\ trick' = <<>>
                     /\ IF trickNum = 3
                        THEN /\ phase' = "done"
                             /\ scores' = ComputeScores(taken')
                             /\ trickNum' = trickNum
                             /\ leader' = winner /\ turn' = winner
                        ELSE /\ phase' = "play"
                             /\ trickNum' = trickNum + 1
                             /\ leader' = winner /\ turn' = winner
                             /\ scores' = scores
                ELSE /\ taken' = taken
                     /\ lastTrick' = lastTrick /\ lastWinner' = lastWinner
                     /\ trick' = newTrick
                     /\ trickNum' = trickNum
                     /\ leader' = leader /\ turn' = NextSeat(p)
                     /\ phase' = "play" /\ scores' = scores

Next == Pass \/ Play
Spec == Init /\ [][Next]_Vars /\ WF_Vars(Next)

TypeOK ==
  /\ hands \in [Seats -> SUBSET Deck]
  /\ \A i \in DOMAIN trick :
       /\ trick[i].player \in Seats /\ trick[i].card \in Deck
       /\ trick[i].hadLedSuit \in BOOLEAN
       /\ trick[i].onlyHearts \in BOOLEAN
       /\ trick[i].onlyPoints \in BOOLEAN
       /\ trick[i].brokenBefore \in BOOLEAN
  /\ trickNum \in 1..3 /\ leader \in Seats /\ turn \in Seats
  /\ taken \in [Seats -> SUBSET Deck]
  /\ broken \in BOOLEAN
  /\ phase \in {"pass", "play", "done"}
  /\ direction \in {"left", "right", "across", "hold"}
  /\ scores \in [Seats -> Int]
  /\ lastWinner \in 0..4

CardCount(c) ==
  Cardinality({p \in Seats : c \in hands[p]}) +
  (IF \E i \in DOMAIN trick : trick[i].card = c THEN 1 ELSE 0) +
  Cardinality({p \in Seats : c \in taken[p]})

CardConservation == \A c \in Deck : CardCount(c) = 1

FollowSuit ==
  \A i \in 2..Len(trick) :
    trick[i].hadLedSuit => trick[i].card.suit = Head(trick).card.suit

FirstTrickNoPoints ==
  trickNum = 1 =>
    \A i \in DOMAIN trick :
      IsPoint(trick[i].card) => trick[i].onlyPoints

HeartsBroken ==
  trick # <<>> /\ Head(trick).card.suit = "H" =>
    Head(trick).brokenBefore \/ Head(trick).onlyHearts

TrickWinner ==
  lastWinner # 0 =>
    LET led == Head(lastTrick).card.suit
        winnerEntry == CHOOSE i \in DOMAIN lastTrick :
                         lastTrick[i].player = lastWinner
    IN \A i \in DOMAIN lastTrick :
         lastTrick[i].card.suit = led =>
           lastTrick[i].card.rank <= lastTrick[winnerEntry].card.rank

PointsCorrect == phase = "done" => scores = ComputeScores(taken)

ScoresSum ==
  phase = "done" => Total(scores) = 16 \/ Total(scores) = -16

TurnOrder ==
  phase = "play" =>
    /\ trick = <<>> => turn = leader
    /\ trick # <<>> => turn = NextSeat(trick[Len(trick)].player)

PlayedThisTrick(p) == \E i \in DOMAIN trick : trick[i].player = p

HandSizes ==
  /\ phase = "pass" => \A p \in Seats : Cardinality(hands[p]) = 3
  /\ phase = "play" =>
       \A p \in Seats :
         Cardinality(hands[p]) + (trickNum - 1) +
         (IF PlayedThisTrick(p) THEN 1 ELSE 0) = 3
  /\ phase = "done" => \A p \in Seats : hands[p] = {}

Finishes == <>(phase = "done")

\* Coverage probes: check these with a temporary config; each is
\* expected to FAIL, which proves the case is reachable.
CoverNeverMoon == \A p \in Seats : ~(PointCards \subseteq taken[p])
CoverNeverBroken == ~broken
==============================================================================
