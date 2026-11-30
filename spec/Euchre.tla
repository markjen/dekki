------------------------------- MODULE Euchre -------------------------------
\* Bounded Euchre model: one hand with a reduced 16-card deck (ranks
\* 9, 10, J, A in every suit), three cards per seat, an upcard and a
\* three-card kitty; two trump rounds, dealer pick-up and discard,
\* going alone, three tricks, and team scoring.
\*
\* Pinned variant (#42; the two owner decisions are constants/flags):
\* fixed opposite teams (seats 1,3 vs 2,4); dealer 4; bidding starts
\* left of the dealer; round 1 orders up the upcard's suit or passes;
\* round 2 names another suit or passes. STICK=TRUE (the built design,
\* provisional pending Mark's #42 decision) forces the dealer to name
\* trump when round 2 passes out, so no hand is thrown in; STICK=FALSE
\* throws the hand in instead (spec/alternatives/EuchreRedeal.cfg).
\* The right bower is the jack of trump, the left bower the jack of the
\* same-colour suit, and the left bower follows trump. Only the maker
\* may go alone (defending alone is not allowed, the #42 default); the
\* partner then sits out. Scoring over three tricks: makers take all
\* three: 2, or 4 alone; makers take two: 1; makers take one or none
\* (euchred): defenders 2.
EXTENDS Integers, FiniteSets, Sequences, TLC

Suits == {"H", "S", "C", "D"}
Ranks == {9, 10, 11, 14}
Cards == [suit : Suits, rank : Ranks]
Deck == {c \in Cards : TRUE}
Seats == 1..4
Teams == {1, 2}
Dealer == 4
NoCard == [suit |-> "X", rank |-> 0]

\* Fixed deal: every card appears exactly once. Bowers are spread so
\* the left-bower and trick-winner lines are reachable in either red
\* trump suit, and the right bower of clubs sits in the kitty.
Deal == [p \in Seats |->
  CASE p = 1 -> {[suit |-> "H", rank |-> 11], [suit |-> "D", rank |-> 14],
                 [suit |-> "S", rank |-> 9]}
    [] p = 2 -> {[suit |-> "D", rank |-> 11], [suit |-> "S", rank |-> 14],
                 [suit |-> "H", rank |-> 10]}
    [] p = 3 -> {[suit |-> "H", rank |-> 14], [suit |-> "D", rank |-> 9],
                 [suit |-> "S", rank |-> 10]}
    [] p = 4 -> {[suit |-> "S", rank |-> 11], [suit |-> "C", rank |-> 14],
                 [suit |-> "D", rank |-> 10]}]
Upcard == [suit |-> "C", rank |-> 10]
Kitty == {[suit |-> "C", rank |-> 11], [suit |-> "H", rank |-> 9],
          [suit |-> "C", rank |-> 9]}

CONSTANT STICK

VARIABLES hands, kitty, upcard, trump, maker, alone, pickedUp, phase,
          turn, passes, forced, trick, trickNum, leader, taken, discard,
          won, scores, lastTrick, lastWinner
Vars == <<hands, kitty, upcard, trump, maker, alone, pickedUp, phase,
          turn, passes, forced, trick, trickNum, leader, taken, discard,
          won, scores, lastTrick, lastWinner>>

Team(p) == IF p % 2 = 1 THEN 1 ELSE 2
Partner(p) == IF p <= 2 THEN p + 2 ELSE p - 2
NextSeat(p) == (p % 4) + 1
SameColor(s) ==
  CASE s = "H" -> "D" [] s = "D" -> "H"
    [] s = "S" -> "C" [] s = "C" -> "S"
IsRight(c) == trump # "none" /\ c.suit = trump /\ c.rank = 11
IsLeft(c) == trump # "none" /\ c.suit = SameColor(trump) /\ c.rank = 11
EffSuit(c) == IF IsRight(c) \/ IsLeft(c) THEN trump ELSE c.suit
TrickSize == IF alone = 0 THEN 4 ELSE 3
\* Next turn, skipping the sitting-out partner when a maker is alone.
NextTurn(p) ==
  IF alone # 0 /\ NextSeat(p) = Partner(alone)
  THEN NextSeat(NextSeat(p))
  ELSE NextSeat(p)
\* First lead of the hand: left of the dealer, unless that seat is the
\* sitting-out partner, in which case the next playing seat leads.
FirstLeader(a) ==
  IF a # 0 /\ Partner(a) = NextSeat(Dealer)
  THEN NextSeat(NextSeat(Dealer))
  ELSE NextSeat(Dealer)

\* Strength within a trick: trump outranks the led suit, and the bowers
\* outrank every other trump card. Off-suit, non-trump cards cannot win.
Strength(c, led) ==
  IF EffSuit(c) = trump
  THEN CASE IsRight(c) -> 8 [] IsLeft(c) -> 7
         [] c.rank = 14 -> 6 [] c.rank = 10 -> 5 [] c.rank = 9 -> 4
         [] OTHER -> 0
  ELSE IF EffSuit(c) = led
       THEN CASE c.rank = 14 -> 3 [] c.rank = 11 -> 2
              [] c.rank = 10 -> 1 [] c.rank = 9 -> 0
              [] OTHER -> 0
       ELSE -1

MakerTricksOf(w) == IF maker \in Seats THEN w[Team(maker)] ELSE 0

ComputeScores(w) ==
  LET pts == CASE MakerTricksOf(w) = 3 -> IF alone # 0 THEN 4 ELSE 2
               [] MakerTricksOf(w) = 2 -> 1
               [] OTHER -> 0
  IN [t \in Teams |->
        IF t = Team(maker) THEN pts
        ELSE (IF MakerTricksOf(w) <= 1 THEN 2 ELSE 0)]

Init ==
  /\ hands = Deal
  /\ kitty = Kitty
  /\ upcard = Upcard
  /\ trump = "none" /\ maker = 0 /\ alone = 0 /\ pickedUp = FALSE
  /\ phase = "bid1"
  /\ turn = 1 /\ passes = 0 /\ forced = FALSE
  /\ trick = <<>> /\ trickNum = 1 /\ leader = 1
  /\ taken = [p \in Seats |-> {}]
  /\ discard = {}
  /\ won = [t \in Teams |-> 0]
  /\ scores = [t \in Teams |-> 0]
  /\ lastTrick = <<>> /\ lastWinner = 0

\* Round 1: the player to the dealer's left may order up the upcard's
\* suit as trump; the dealer then picks it up and discards.
OrderUp ==
  /\ phase = "bid1"
  /\ trump' = upcard.suit
  /\ maker' = turn
  /\ pickedUp' = TRUE
  /\ phase' = "discard"
  /\ turn' = Dealer
  /\ passes' = 0
  /\ UNCHANGED <<hands, kitty, upcard, alone, forced, trick, trickNum,
                 leader, taken, discard, scores, lastTrick, lastWinner, won>>

Pass1 ==
  /\ phase = "bid1"
  /\ IF passes + 1 = 4
     THEN /\ phase' = "bid2" /\ turn' = 1 /\ passes' = 0
     ELSE /\ phase' = "bid1" /\ turn' = NextSeat(turn)
              /\ passes' = passes + 1
  /\ UNCHANGED <<hands, kitty, upcard, trump, maker, alone, pickedUp,
                 forced, trick, trickNum, leader, taken, discard,
                 scores, lastTrick, lastWinner, won>>

\* Round 2: name any suit except the upcard's suit. When the round
\* passes out, stick-the-dealer forces the dealer to name trump;
\* without it the hand is thrown in.
NameTrump ==
  /\ phase = "bid2"
  /\ \E s \in Suits \ {upcard.suit} :
       /\ trump' = s
       /\ maker' = turn
       /\ phase' = "alone"
       /\ turn' = turn
       /\ passes' = 0
       /\ UNCHANGED <<hands, kitty, upcard, alone, pickedUp, forced,
                      trick, trickNum, leader, taken, discard, scores,
                      lastTrick, lastWinner, won>>

Pass2 ==
  /\ phase = "bid2"
  /\ ~forced
  /\ IF passes + 1 = 4
     THEN IF STICK
          THEN /\ phase' = "bid2" /\ turn' = Dealer /\ passes' = 0
                   /\ forced' = TRUE
          ELSE /\ phase' = "thrown" /\ turn' = turn /\ passes' = 0
                   /\ forced' = forced
     ELSE /\ phase' = "bid2" /\ turn' = NextSeat(turn)
              /\ passes' = passes + 1 /\ forced' = forced
  /\ UNCHANGED <<hands, kitty, upcard, trump, maker, alone, pickedUp,
                 trick, trickNum, leader, taken, discard, scores,
                 lastTrick, lastWinner, won>>

\* The dealer picks up the upcard and discards one card from the six
\* in hand (discarding the upcard itself is allowed: it is the same
\* card coming back).
Discard ==
  /\ phase = "discard"
  /\ turn = Dealer
  /\ \E c \in hands[Dealer] \cup {upcard} :
       /\ hands' = [hands EXCEPT ![Dealer] =
                      (hands[Dealer] \cup {upcard}) \ {c}]
       /\ upcard' = NoCard
       /\ discard' = {c}
       /\ phase' = "alone"
       /\ turn' = maker
       /\ UNCHANGED <<kitty, trump, maker, alone, pickedUp, passes,
                      forced, trick, trickNum, leader, taken, scores,
                      lastTrick, lastWinner, won>>

\* The maker alone decides whether to play alone; the partner sits out.
GoAlone ==
  /\ phase = "alone"
  /\ turn = maker
  /\ alone' = maker
  /\ phase' = "play"
  /\ leader' = FirstLeader(maker)
  /\ turn' = FirstLeader(maker)
  /\ UNCHANGED <<hands, kitty, upcard, trump, maker, pickedUp, passes,
                 forced, trick, trickNum, taken, discard,
                 scores, lastTrick, lastWinner, won>>

PlayWithPartner ==
  /\ phase = "alone"
  /\ turn = maker
  /\ alone' = 0
  /\ phase' = "play"
  /\ turn' = leader
  /\ UNCHANGED <<hands, kitty, upcard, trump, maker, pickedUp, passes,
                 forced, trick, trickNum, leader, taken, discard,
                 scores, lastTrick, lastWinner, won>>

Legal(p, c) ==
  LET led == IF trick = <<>> THEN "none" ELSE EffSuit(Head(trick).card)
      hasLed == trick # <<>> /\
                  \E d \in hands[p] : EffSuit(d) = led
  IN trick = <<>> \/ ~hasLed \/ EffSuit(c) = led

Play ==
  /\ phase = "play"
  /\ \E p \in Seats : \E c \in hands[p] :
       /\ turn = p /\ Legal(p, c)
       /\ LET record == [player |-> p, card |-> c,
                         hadLedSuit |-> trick # <<>> /\
                           \E d \in hands[p] :
                             EffSuit(d) = EffSuit(Head(trick).card)]
              newTrick == Append(trick, record)
              led == EffSuit(Head(newTrick).card)
              winnerEntry == CHOOSE i \in DOMAIN newTrick :
                               \A j \in DOMAIN newTrick :
                                 Strength(newTrick[i].card, led) >=
                                 Strength(newTrick[j].card, led)
              winner == newTrick[winnerEntry].player
          IN /\ hands' = [hands EXCEPT ![p] = @ \ {c}]
             /\ IF Len(newTrick) = TrickSize
                THEN /\ taken' = [taken EXCEPT
                        ![winner] = @ \cup {newTrick[i].card :
                                             i \in DOMAIN newTrick}]
                     /\ won' = [won EXCEPT
                                  ![Team(winner)] = @ + 1]
                     /\ lastTrick' = newTrick /\ lastWinner' = winner
                     /\ trick' = <<>>
                     /\ IF trickNum = 3
                        THEN /\ phase' = "done"
                             /\ scores' = ComputeScores(
                                    [won EXCEPT
                                       ![Team(winner)] = @ + 1])
                             /\ trickNum' = trickNum
                             /\ leader' = winner /\ turn' = winner
                        ELSE /\ phase' = "play"
                             /\ trickNum' = trickNum + 1
                             /\ leader' = winner /\ turn' = winner
                             /\ scores' = scores
                ELSE /\ taken' = taken
                     /\ won' = won
                     /\ lastTrick' = lastTrick
                     /\ lastWinner' = lastWinner
                     /\ trick' = newTrick
                     /\ trickNum' = trickNum
                     /\ leader' = leader /\ turn' = NextTurn(p)
                     /\ phase' = "play" /\ scores' = scores
             /\ UNCHANGED <<kitty, upcard, trump, maker, alone,
                            pickedUp, passes, forced, discard>>

Next == OrderUp \/ Pass1 \/ NameTrump \/ Pass2 \/ Discard \/
        GoAlone \/ PlayWithPartner \/ Play
Spec == Init /\ [][Next]_Vars /\ WF_Vars(Next)

TypeOK ==
  /\ hands \in [Seats -> SUBSET Deck]
  /\ kitty \in SUBSET Deck
  /\ upcard \in Deck \cup {NoCard}
  /\ trump \in Suits \cup {"none"}
  /\ maker \in 0..4 /\ alone \in 0..4
  /\ pickedUp \in BOOLEAN
  /\ phase \in {"bid1", "bid2", "discard", "alone", "play", "done",
                "thrown"}
  /\ turn \in Seats /\ passes \in 0..4 /\ forced \in BOOLEAN
  /\ \A i \in DOMAIN trick :
       /\ trick[i].player \in Seats /\ trick[i].card \in Deck
       /\ trick[i].hadLedSuit \in BOOLEAN
  /\ trickNum \in 1..3 /\ leader \in Seats
  /\ taken \in [Seats -> SUBSET Deck]
  /\ discard \in SUBSET Deck
  /\ won \in [Teams -> 0..3]
  /\ scores \in [Teams -> Int]
  /\ lastWinner \in 0..4

CardCount(c) ==
  Cardinality({p \in Seats : c \in hands[p]}) +
  (IF c \in kitty THEN 1 ELSE 0) +
  (IF upcard = c THEN 1 ELSE 0) +
  (IF \E i \in DOMAIN trick : trick[i].card = c THEN 1 ELSE 0) +
  Cardinality({p \in Seats : c \in taken[p]}) +
  (IF c \in discard THEN 1 ELSE 0)

CardConservation == \A c \in Deck : CardCount(c) = 1

FollowSuit ==
  \A i \in 2..Len(trick) :
    trick[i].hadLedSuit =>
      EffSuit(trick[i].card) = EffSuit(Head(trick).card)

TrickWinner ==
  lastWinner # 0 =>
    LET led == EffSuit(Head(lastTrick).card)
        winnerEntry == CHOOSE i \in DOMAIN lastTrick :
                         lastTrick[i].player = lastWinner
    IN \A i \in DOMAIN lastTrick :
         Strength(lastTrick[i].card, led) <=
           Strength(lastTrick[winnerEntry].card, led)

\* The sitting-out partner never plays a card and takes no trick.
SittingOut ==
  alone # 0 =>
    /\ \A i \in DOMAIN trick : trick[i].player # Partner(alone)
    /\ taken[Partner(alone)] = {}

PointsCorrect == phase = "done" => scores = ComputeScores(won)

ScoresSum ==
  phase = "done" =>
    scores[1] + scores[2] \in {1, 2, 4}

TurnOrder ==
  phase = "play" =>
    /\ trick = <<>> => turn = leader
    /\ trick # <<>> => turn = NextTurn(trick[Len(trick)].player)

PlayedTricks(p) ==
  IF alone # 0 /\ p = Partner(alone) THEN 0
  ELSE (trickNum - 1) + (IF \E i \in DOMAIN trick :
                            trick[i].player = p
                         THEN 1 ELSE 0)

HandSizes ==
  /\ phase \in {"bid1", "bid2", "discard", "alone"} =>
       \A p \in Seats : Cardinality(hands[p]) = 3
  /\ phase = "play" =>
       \A p \in Seats :
         Cardinality(hands[p]) + PlayedTricks(p) = 3
  /\ phase = "done" =>
       \A p \in Seats :
         Cardinality(hands[p]) =
           IF alone # 0 /\ p = Partner(alone) THEN 3 ELSE 0
  /\ phase = "thrown" =>
       \A p \in Seats : Cardinality(hands[p]) = 3

TrumpSet ==
  /\ phase \in {"bid1", "bid2", "thrown"} => trump = "none"
  /\ phase \in {"discard", "alone", "play", "done"} => trump # "none"

MakerSet ==
  /\ phase \in {"bid1", "bid2"} => maker = 0
  /\ phase \in {"alone", "play", "done"} => maker \in Seats

DiscardCount ==
  Cardinality(discard) =
    IF pickedUp /\ phase \in {"alone", "play", "done"} THEN 1 ELSE 0

\* With stick-the-dealer, no hand is thrown in.
NoThrownIn == phase # "thrown"

Finishes == <>(phase = "done")

\* Coverage probes: check these with a temporary config; each is
\* expected to FAIL, which proves the case is reachable.
CoverNeverAlone == alone = 0
CoverNeverMarch == phase = "done" => MakerTricksOf(won) < 3
CoverNeverEuchred == phase = "done" => MakerTricksOf(won) >= 2
==============================================================================
