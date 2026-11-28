------------------------------ MODULE GameFlow ------------------------------
EXTENDS Integers, FiniteSets

CONSTANT Tricks
VARIABLES game, stage, turn, remaining, trump, lone

Games == {"holdem", "hearts", "big2", "euchre"}
Seats == 1..4
Street == {"preflop", "flop", "turn", "river"}
TrickStages == {"tricks", "combination"}
BidStages == {"orderUp", "nameTrump"}
Vars == <<game, stage, turn, remaining, trump, lone>>

First(g) ==
  CASE g = "holdem" -> "preflop"
    [] g = "hearts" -> "passCards"
    [] g = "big2" -> "combination"
    [] g = "euchre" -> "orderUp"

Init ==
  /\ game \in Games
  /\ stage = First(game)
  /\ turn = 1
  /\ remaining = Tricks
  /\ trump = FALSE /\ lone = FALSE

SetPhase(next) ==
  /\ stage' = next /\ turn' = 1
  /\ UNCHANGED <<game, remaining, trump, lone>>

NextSeat ==
  /\ turn < 4 /\ turn' = turn + 1
  /\ UNCHANGED <<game, stage, remaining, trump, lone>>

Holdem ==
  /\ stage \in Street
  /\ NextSeat \/
     /\ turn = 4
     /\ SetPhase(CASE stage = "preflop" -> "flop"
                   [] stage = "flop" -> "turn"
                   [] stage = "turn" -> "river"
                   [] stage = "river" -> "done")

HeartsPass ==
  /\ stage = "passCards"
  /\ NextSeat \/ (turn = 4 /\ SetPhase("tricks"))

EuchreBid ==
  /\ stage \in BidStages
  /\ \/ /\ stage = "orderUp"
        /\ NextSeat \/ (turn = 4 /\ SetPhase("nameTrump"))
     \/ /\ stage = "nameTrump" /\ NextSeat
     \/ \E alone \in BOOLEAN :
          /\ stage' = IF stage = "orderUp" THEN "discard" ELSE "tricks"
          /\ trump' = TRUE /\ lone' = alone /\ turn' = 1
          /\ UNCHANGED <<game, remaining>>

CompleteTrick ==
  /\ stage \in TrickStages
  /\ LET participants == IF lone THEN 3 ELSE 4 IN
       \/ /\ turn < participants /\ NextSeat
       \/ /\ turn = participants
          /\ remaining > 0 /\ remaining' = remaining - 1
          /\ stage' = IF remaining = 1 THEN "done" ELSE stage
          /\ turn' = 1
          /\ UNCHANGED <<game, trump, lone>>

Next ==
  \/ Holdem
  \/ HeartsPass
  \/ EuchreBid
  \/ stage = "discard" /\ SetPhase("tricks")
  \/ CompleteTrick

Spec == Init /\ [][Next]_Vars /\ WF_Vars(Next)

ControlTypes ==
  /\ turn \in Seats /\ remaining \in 0..Tricks
  /\ CASE game = "holdem" -> stage \in Street \cup {"done"}
       [] game = "hearts" -> stage \in {"passCards", "tricks", "done"}
       [] game = "big2" -> stage \in {"combination", "done"}
       [] game = "euchre" -> stage \in BidStages \cup {"discard", "tricks", "done"}

TrumpBeforeTricks ==
  /\ (game = "euchre" /\ stage \in {"discard", "tricks", "done"}) => trump
  /\ lone => (game = "euchre" /\ trump /\ (stage = "tricks" => turn <= 3))

Finishes == <>(stage = "done")
=============================================================================
