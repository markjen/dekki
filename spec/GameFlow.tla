------------------------------ MODULE GameFlow ------------------------------
EXTENDS Integers, FiniteSets

CONSTANT Tricks, MaxHands, CheckPin
VARIABLES game, stage, turn, remaining, trump, lone,
          phase, dealer, hand, scores, pinned

Games == {"holdem", "hearts", "big2", "euchre"}
Seats == 1..4
Street == {"preflop", "flop", "turn", "river"}
TrickStages == {"tricks", "combination"}
BidStages == {"orderUp", "nameTrump"}
Phases == {"lobby", "dealing", "playing", "settled"}
Vars == <<game, stage, turn, remaining, trump, lone,
          phase, dealer, hand, scores, pinned>>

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
  /\ phase = "lobby"
  /\ dealer = 1
  /\ hand = 1
  /\ scores = [s \in Seats |-> 0]
  /\ pinned = "none"

SetPhase(next) ==
  /\ stage' = next /\ turn' = 1
  /\ UNCHANGED <<game, remaining, trump, lone,
                 phase, dealer, hand, scores, pinned>>

NextSeat ==
  /\ turn < 4 /\ turn' = turn + 1
  /\ UNCHANGED <<game, stage, remaining, trump, lone,
                 phase, dealer, hand, scores, pinned>>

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
          /\ UNCHANGED <<game, remaining,
                         phase, dealer, hand, scores, pinned>>

CompleteTrick ==
  /\ stage \in TrickStages
  /\ LET participants == IF lone THEN 3 ELSE 4 IN
       \/ /\ turn < participants /\ NextSeat
       \/ /\ turn = participants
          /\ remaining > 0 /\ remaining' = remaining - 1
          /\ stage' = IF remaining = 1 THEN "done" ELSE stage
          /\ turn' = 1
          /\ UNCHANGED <<game, trump, lone,
                         phase, dealer, hand, scores, pinned>>

\* One within-hand step. Only the playing phase advances the stage machine.
PlayStep ==
  \/ Holdem
  \/ HeartsPass
  \/ EuchreBid
  \/ stage = "discard" /\ SetPhase("tricks")
  \/ CompleteTrick

\* `SelectGame`: choose the run's game between hands. The built design
\* (`CheckPin = TRUE`) allows it only in the lobby, so a hand pins its game;
\* the `GameFlowNoPin` alternative lets a selection land mid-hand.
SelectGame ==
  /\ \/ phase = "lobby"
     \/ ~CheckPin /\ phase \in {"dealing", "playing", "settled"}
  /\ \E g \in Games :
       /\ game' = g
       /\ stage' = First(g)
       /\ turn' = 1
       /\ remaining' = Tricks
       /\ trump' = FALSE /\ lone' = FALSE
  /\ UNCHANGED <<phase, dealer, hand, scores, pinned>>

\* `StartHand`: pin the run's game and move lobby -> dealing.
StartHand ==
  /\ phase = "lobby"
  /\ phase' = "dealing"
  /\ pinned' = game
  /\ UNCHANGED <<game, stage, turn, remaining, trump, lone,
                 dealer, hand, scores>>

\* `Deal`: the hand's cards are out; dealing -> playing.
Deal ==
  /\ phase = "dealing"
  /\ phase' = "playing"
  /\ UNCHANGED <<game, stage, turn, remaining, trump, lone,
                 dealer, hand, scores, pinned>>

\* `Settle`: the stage machine finished the hand; credit one seat a point
\* and move playing -> settled.
Settle ==
  /\ phase = "playing"
  /\ stage = "done"
  /\ phase' = "settled"
  /\ \E winner \in Seats :
       scores' = [scores EXCEPT ![winner] = scores[winner] + 1]
  /\ UNCHANGED <<game, stage, turn, remaining, trump, lone,
                 dealer, hand, pinned>>

\* `NextHand`: settled -> lobby for the next hand; the dealer rotates.
NextHand ==
  /\ phase = "settled"
  /\ hand < MaxHands
  /\ phase' = "lobby"
  /\ hand' = hand + 1
  /\ dealer' = ((dealer % 4) + 1)
  /\ stage' = First(game)
  /\ turn' = 1
  /\ remaining' = Tricks
  /\ trump' = FALSE /\ lone' = FALSE
  /\ UNCHANGED <<game, scores, pinned>>

Next ==
  \/ SelectGame
  \/ StartHand
  \/ Deal
  \/ phase = "playing" /\ PlayStep
  \/ Settle
  \/ NextHand

\* Weak fairness per action: a hand cannot stall in the lobby, mid-deal, or
\* mid-hand while its next step stays enabled. `WF_Vars(Next)` alone does
\* not force progress, because `SelectGame` can fire in the lobby forever.
Fairness ==
  /\ WF_Vars(SelectGame)
  /\ WF_Vars(StartHand)
  /\ WF_Vars(Deal)
  /\ WF_Vars(PlayStep)
  /\ WF_Vars(Settle)
  /\ WF_Vars(NextHand)

Spec == Init /\ [][Next]_Vars /\ Fairness

ControlTypes ==
  /\ turn \in Seats /\ remaining \in 0..Tricks
  /\ phase \in Phases /\ dealer \in Seats /\ hand \in 1..MaxHands
  /\ \A s \in Seats : scores[s] \in 0..MaxHands
  /\ pinned \in Games \cup {"none"}
  /\ CASE game = "holdem" -> stage \in Street \cup {"done"}
       [] game = "hearts" -> stage \in {"passCards", "tricks", "done"}
       [] game = "big2" -> stage \in {"combination", "done"}
       [] game = "euchre" -> stage \in BidStages \cup {"discard", "tricks", "done"}

TrumpBeforeTricks ==
  /\ (game = "euchre" /\ stage \in {"discard", "tricks", "done"}) => trump
  /\ lone => (game = "euchre" /\ trump /\ (stage = "tricks" => turn <= 3))

\* Phases follow lobby -> dealing -> playing -> settled -> lobby, and the
\* stage machine is at rest outside playing: at its first stage between
\* hands, at "done" once settled.
PhaseOrder ==
  /\ (phase = "lobby" \/ phase = "dealing") => stage = First(game) /\ turn = 1
  /\ phase = "settled" => stage = "done"

\* A hand pins its game: once a hand starts, the run's game is the pinned
\* game until the hand settles and the next hand is dealt.
GamePinned ==
  phase \in {"dealing", "playing", "settled"} => game = pinned

\* The dealer rotates one seat clockwise each hand, starting at seat 1.
DealerRotates ==
  dealer = (((hand - 1) % 4) + 1)

\* Every settled hand credits exactly one point, so the run's total is the
\* number of hands settled so far.
ScoresConserved ==
  scores[1] + scores[2] + scores[3] + scores[4]
    = (hand - 1) + (IF phase = "settled" THEN 1 ELSE 0)

Finishes == <>(stage = "done")

\* Every hand completes: the table settles hands again and again until the
\* run ends in its final settled state, which stutters there.
HandCompletes == []<>(phase = "settled")
=============================================================================
