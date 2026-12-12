------------------------------ MODULE GameFlow ------------------------------
EXTENDS Integers, FiniteSets

CONSTANT Tricks, MaxHands, CheckPin, MaxAborts, CheckTimerPin, RecordHistory
VARIABLES game, stage, turn, remaining, trump, lone,
          phase, dealer, hand, scores, pinned, seats, aborts, base,
          timer, pinnedTimer, recordedPlayed, recordedVoid

Games == {"holdem", "hearts", "big2", "euchre"}
\* `Seats` is the capacity: the most seats a hand can hold. `seats` is
\* the seat count this run plays with, fixed at `Init` (2..4 in the
\* checked configurations). The engine allows a hand to start with a
\* different seat count than the previous hand and wraps the dealer into
\* the new hand's seats at `StartHand`; the model checks the
\* fixed-seat-count case, and the engine's wrap is unit-tested.
Seats == 1..4
Street == {"preflop", "flop", "turn", "river"}
TrickStages == {"tricks", "combination"}
BidStages == {"orderUp", "nameTrump"}
Phases == {"lobby", "dealing", "playing", "settled"}
Vars == <<game, stage, turn, remaining, trump, lone,
          phase, dealer, hand, scores, pinned, seats, aborts, base,
          timer, pinnedTimer, recordedPlayed, recordedVoid>>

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
  /\ seats \in 2..4
  /\ aborts = 0
  /\ base = 1
  /\ timer = FALSE
  /\ pinnedTimer = FALSE
  /\ recordedPlayed = 0
  /\ recordedVoid = 0

SetPhase(next) ==
  /\ stage' = next /\ turn' = 1
  /\ UNCHANGED <<game, remaining, trump, lone,
                 phase, dealer, hand, scores, pinned, seats, aborts, base,
                 timer, pinnedTimer, recordedPlayed, recordedVoid>>

NextSeat ==
  /\ turn < 4 /\ turn' = turn + 1
  /\ UNCHANGED <<game, stage, remaining, trump, lone,
                 phase, dealer, hand, scores, pinned, seats, aborts, base,
                 timer, pinnedTimer, recordedPlayed, recordedVoid>>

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
                         phase, dealer, hand, scores, pinned, seats, aborts, base,
                         timer, pinnedTimer, recordedPlayed, recordedVoid>>

CompleteTrick ==
  /\ stage \in TrickStages
  /\ LET participants == IF lone THEN 3 ELSE 4 IN
       \/ /\ turn < participants /\ NextSeat
       \/ /\ turn = participants
          /\ remaining > 0 /\ remaining' = remaining - 1
          /\ stage' = IF remaining = 1 THEN "done" ELSE stage
          /\ turn' = 1
          /\ UNCHANGED <<game, trump, lone,
                         phase, dealer, hand, scores, pinned, seats, aborts, base,
                         timer, pinnedTimer, recordedPlayed, recordedVoid>>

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
  /\ UNCHANGED <<phase, dealer, hand, scores, pinned, seats, aborts, base,
                 timer, pinnedTimer, recordedPlayed, recordedVoid>>

\* `StartHand`: pin the run's game and the turn-timer setting, and move
\* lobby -> dealing. The hand keeps the timer it was dealt under
\* (`pinnedTimer`) until it settles or aborts.
StartHand ==
  /\ phase = "lobby"
  /\ phase' = "dealing"
  /\ pinned' = game
  /\ pinnedTimer' = timer
  /\ UNCHANGED <<game, stage, turn, remaining, trump, lone,
                 dealer, hand, scores, seats, aborts, base, timer, recordedPlayed, recordedVoid>>

\* `Deal`: the hand's cards are out; dealing -> playing.
Deal ==
  /\ phase = "dealing"
  /\ phase' = "playing"
  /\ UNCHANGED <<game, stage, turn, remaining, trump, lone,
                 dealer, hand, scores, pinned, seats, aborts, base,
                 timer, pinnedTimer, recordedPlayed, recordedVoid>>

\* `Settle`: the stage machine finished the hand; credit one seat a point
\* and move playing -> settled. The built design (`RecordHistory = TRUE`,
\* #86) records the played hand's completion in the same atomic step:
\* `recordedPlayed` counts the `HandEnded` log events the service
\* appends in the EndHand commit, so history reads the outcome, scores
\* and completion time from the log instead of deriving them from chip
\* rows (a score-only hand settles with no chip rows at all). The
\* `GameFlowNoHistoryRecord` alternative settles without recording.
Settle ==
  /\ phase = "playing"
  /\ stage = "done"
  /\ phase' = "settled"
  /\ \E winner \in 1..seats :
       scores' = [scores EXCEPT ![winner] = scores[winner] + 1]
  /\ recordedPlayed' = recordedPlayed + (IF RecordHistory THEN 1 ELSE 0)
  /\ UNCHANGED <<game, stage, turn, remaining, trump, lone,
                 dealer, hand, pinned, seats, aborts, base, timer, pinnedTimer, recordedVoid>>

\* `NextHand`: settled -> lobby for the next hand; the dealer rotates
\* one seat clockwise within the seats in play.
NextHand ==
  /\ phase = "settled"
  /\ hand < MaxHands
  /\ phase' = "lobby"
  /\ hand' = hand + 1
  /\ dealer' = ((dealer % seats) + 1)
  /\ stage' = First(game)
  /\ turn' = 1
  /\ remaining' = Tricks
  /\ trump' = FALSE /\ lone' = FALSE
  /\ pinnedTimer' = FALSE
  /\ UNCHANGED <<game, scores, pinned, seats, aborts, base, timer, recordedPlayed, recordedVoid>>

\* `Abort`: the leader ends a hand early (EndHand on an unfinished
\* hand). The hand is void: no winner is credited, the scores from
\* completed hands are kept, the hand does not count (`hand` is
\* unchanged), and the dealer stays for the redeal — the owner moves
\* it afterwards with `MoveDeal` if they want another dealer. The
\* run returns to the lobby with the stage machine reset, so the next
\* `StartHand` redeals. The model bounds aborts per run (`aborts` /
\* `MaxAborts`): an owner who aborted forever would prevent the run
\* from finishing, so the liveness properties are proved under finite
\* disruption; the engine imposes no bound.
Abort ==
  /\ phase \in {"dealing", "playing"}
  /\ aborts < MaxAborts
  /\ phase' = "lobby"
  /\ pinned' = "none"
  /\ stage' = First(game)
  /\ turn' = 1
  /\ remaining' = Tricks
  /\ trump' = FALSE /\ lone' = FALSE
  /\ aborts' = aborts + 1
  /\ pinnedTimer' = FALSE
  /\ recordedVoid' = recordedVoid + (IF RecordHistory THEN 1 ELSE 0)
  /\ UNCHANGED <<game, dealer, hand, scores, base, seats, timer, recordedPlayed>>

\* `MoveDeal`: the leader moves the dealer button to any seat in play,
\* in any phase (an admin action, always available). It sets the
\* rotation origin (`base`) so `DealerRotates` still holds: the moved
\* seat is the dealer for the hand that starts next when the table is
\* between hands, and the rotation origin for the next hand otherwise
\* (`NextHand` rotates one seat from the moved button, so the seat
\* after the moved seat deals). It never touches the hand in progress:
\* the current hand's dealer is pinned at `StartHand`.
MoveDeal ==
  /\ \E d \in 1..seats :
       /\ dealer' = d
       /\ base' = ((d - hand) % seats) + 1
  /\ UNCHANGED <<game, stage, turn, remaining, trump, lone,
                 phase, hand, scores, pinned, seats, aborts, timer, pinnedTimer, recordedPlayed, recordedVoid>>

\* `SetTurnTimer` (#581): the owner-or-leader turn-timer table setting.
\* `timer` abstracts the stored setting (off, or one of the fixed
\* durations the service validates); it is off by default (`Init`).
\* The built design (`CheckTimerPin = TRUE`) allows it only in the
\* lobby, so a change takes effect at the next deal and never in the
\* middle of a hand; the `GameFlowTimerMidHand` alternative lets it
\* land mid-hand. Who may issue it (owner or current leader) is the
\* service's `Capability::SetTurnTimer` check, like `MoveDeal`'s
\* leader check above: this model has no actor variables, and
\* authority is modelled in `TableLifecycle.tla`.
SetTurnTimer ==
  /\ \/ phase = "lobby"
     \/ ~CheckTimerPin /\ phase \in {"dealing", "playing", "settled"}
  /\ \E on \in BOOLEAN : timer' = on
  /\ UNCHANGED <<game, stage, turn, remaining, trump, lone,
                 phase, dealer, hand, scores, pinned, seats, aborts, base,
                 pinnedTimer, recordedPlayed, recordedVoid>>

\* `SetEuchreConfig` (#42) and `SetBigTwoConfig` (#550) have no actions
\* here, deliberately: each only selects which pre-modeled game config
\* the next hand deals under (`Euchre.tla` STICK=TRUE/FALSE and the
\* per-hand defendOn flip; `BigTwo.tla`
\* ThreeDiamondsOpens / StopOnFirstOut), between hands, and changes no
\* flow variable — the hand in progress keeps the config it was dealt
\* under, and the invariants above do not mention config. Both commands
\* are refused mid-hand in the service, like the other between-hands
\* host actions.

Next ==
  \/ SelectGame
  \/ StartHand
  \/ Deal
  \/ phase = "playing" /\ PlayStep
  \/ Settle
  \/ NextHand
  \/ Abort
  \/ MoveDeal
  \/ SetTurnTimer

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
  /\ seats \in 2..4
  /\ aborts \in 0..MaxAborts /\ base \in Seats
  /\ \A s \in Seats : scores[s] \in 0..MaxHands
  /\ pinned \in Games \cup {"none"}
  /\ timer \in BOOLEAN /\ pinnedTimer \in BOOLEAN
  /\ recordedPlayed \in 0..MaxHands /\ recordedVoid \in 0..MaxAborts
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

\* A hand pins its turn timer: once a hand starts, the timer it was
\* dealt under is the table setting until the hand settles or aborts,
\* because the setting only changes between hands. In particular a
\* hand dealt with the timer off (`pinnedTimer = FALSE`) never gains
\* a deadline mid-hand, and a hand dealt with it on keeps it.
TimerPinned ==
  phase \in {"dealing", "playing", "settled"} => pinnedTimer = timer

\* Between hands there is no pinned timer: the next `StartHand` pins
\* whatever the setting then is.
NoTimerBetweenHands ==
  phase = "lobby" => ~pinnedTimer

\* The dealer rotates one seat clockwise each hand, starting at seat 1,
\* within the seats in play. `base` is the ghost rotation origin: the
\* dealer of hand 1. `MoveDeal` moves the origin so the invariant still
\* holds after an admin move; `NextHand` rotates from the current dealer
\* with the origin unchanged.
DealerRotates ==
  dealer = (((base - 1 + hand - 1) % seats) + 1)

\* The dealer is always a seat in play: no hand starts with an unseated
\* dealer, however many seats the run plays with.
DealerSeated ==
  dealer \in 1..seats

\* Every settled hand credits exactly one point, so the run's total is the
\* number of hands settled so far.
ScoresConserved ==
  scores[1] + scores[2] + scores[3] + scores[4]
    = (hand - 1) + (IF phase = "settled" THEN 1 ELSE 0)

\* Every ended hand is recorded exactly once, in the step that ends it:
\* one played record per settled hand (the run total, by
\* `ScoresConserved`) and one void record per abort. No other action
\* records, so a repeated EndHand between hands, a selection, or the
\* next hand's start can neither duplicate nor drop a record, and a
\* hand still in play has none.
HistoryRecorded ==
  /\ recordedPlayed = scores[1] + scores[2] + scores[3] + scores[4]
  /\ recordedVoid = aborts

Finishes == <>(stage = "done")

\* Every hand completes: the table settles hands again and again until the
\* run ends in its final settled state, which stutters there.
HandCompletes == []<>(phase = "settled")
=============================================================================
