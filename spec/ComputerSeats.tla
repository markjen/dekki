--------------------------- MODULE ComputerSeats ---------------------------
\* Computer seats (#1564; the Hearts sibling is #1563). The host fills
\* an empty seat with a computer player, or empties it again, only
\* between hands, so a hand never gains or loses a computer seat. The
\* service drives a computer seat's turn as the table's single writer:
\* no member's client applies it. The move goes through the same
\* `expected_turn_token` path as a human move, so a retried or
\* duplicated delivery applies at most once. A computer move waits out
\* a pacing delay (`paced`) so the humans can follow each play. It does
\* not wait for any human to be connected, so a hand with only computer
\* seats left to act keeps moving while every human is away.
\*
\* Time is abstracted to one flag per turn: `paced` is FALSE when a turn
\* starts and `PaceElapsed` sets it. Strategy is out of scope: a computer
\* move is any legal move. The game module chooses it with
\* `dekki_game_bigtwo::choose_action` from that seat's view alone.
\*
\* With ServiceDrives = FALSE (the ComputerSeatsClientDriven
\* alternative) a connected human's client must deliver the computer
\* move: ComputerMoveNeverBlocked fails, and ComputerTurnsProgress with
\* it, once every human disconnects.
EXTENDS Integers, FiniteSets

CONSTANTS Seats, MovesPerHand, MaxHands, ServiceDrives

VARIABLES phase, kind, connected, turn, token, paced, moves, hands,
          seeded, lastMove

Vars == <<phase, kind, connected, turn, token, paced, moves, hands,
          seeded, lastMove>>

Kinds == {"empty", "human", "computer"}
Actors == {"none", "member", "service"}
Occupied == {s \in Seats : kind[s] # "empty"}
Humans == {s \in Seats : kind[s] = "human"}
MaxToken == MaxHands * (MovesPerHand + 1)

\* The next occupied seat after s, in seat order, wrapping around.
NextSeat(s) ==
  LET later == {t \in Occupied : t > s} IN
  IF later # {} THEN CHOOSE t \in later : \A u \in later : t <= u
  ELSE CHOOSE t \in Occupied : \A u \in Occupied : t <= u

Init ==
  /\ phase = "lobby"
  /\ kind = [s \in Seats |-> "empty"]
  /\ connected = {}
  /\ turn = CHOOSE s \in Seats : \A t \in Seats : s <= t
  /\ token = 0
  /\ paced = FALSE
  /\ moves = 0
  /\ hands = 0
  /\ seeded = 0
  /\ lastMove = [seat |-> turn, actor |-> "none"]

\* Lobby seating. A human takes an empty seat and is connected.
Sit(s) ==
  /\ phase = "lobby" /\ kind[s] = "empty"
  /\ kind' = [kind EXCEPT ![s] = "human"]
  /\ connected' = connected \cup {s}
  /\ UNCHANGED <<phase, turn, token, paced, moves, hands, seeded, lastMove>>

Stand(s) ==
  /\ phase = "lobby" /\ kind[s] = "human"
  /\ kind' = [kind EXCEPT ![s] = "empty"]
  /\ connected' = connected \ {s}
  /\ UNCHANGED <<phase, turn, token, paced, moves, hands, seeded, lastMove>>

\* The host adds or removes a computer player, between hands only.
AddComputer(s) ==
  /\ phase = "lobby" /\ kind[s] = "empty"
  /\ kind' = [kind EXCEPT ![s] = "computer"]
  /\ UNCHANGED <<phase, connected, turn, token, paced, moves, hands,
                 seeded, lastMove>>

RemoveComputer(s) ==
  /\ phase = "lobby" /\ kind[s] = "computer"
  /\ kind' = [kind EXCEPT ![s] = "empty"]
  /\ UNCHANGED <<phase, connected, turn, token, paced, moves, hands,
                 seeded, lastMove>>

\* A human's connection comes and goes in any phase. Leaving the table
\* mid-hand is the membership model's concern; here the seat stays.
Disconnect(s) ==
  /\ s \in connected
  /\ connected' = connected \ {s}
  /\ UNCHANGED <<phase, kind, turn, token, paced, moves, hands, seeded,
                 lastMove>>

Reconnect(s) ==
  /\ kind[s] = "human" /\ s \notin connected
  /\ connected' = connected \cup {s}
  /\ UNCHANGED <<phase, kind, turn, token, paced, moves, hands, seeded,
                 lastMove>>

\* A hand needs two occupied seats and at least one human: a table of
\* computers alone never starts. The hand's seed is recorded with it, so
\* every computer choice in the hand replays identically.
Start(first) ==
  /\ phase = "lobby" /\ hands < MaxHands
  /\ Cardinality(Occupied) >= 2 /\ Humans # {}
  /\ first \in Occupied
  /\ phase' = "playing"
  /\ turn' = first
  /\ token' = token + 1
  /\ paced' = FALSE
  /\ moves' = 0
  /\ hands' = hands + 1
  /\ seeded' = hands + 1
  /\ lastMove' = [seat |-> first, actor |-> "none"]
  /\ UNCHANGED <<kind, connected>>

Advance(actor) ==
  /\ turn' = NextSeat(turn)
  /\ token' = token + 1
  /\ paced' = FALSE
  /\ moves' = moves + 1
  /\ lastMove' = [seat |-> turn, actor |-> actor]

\* A connected human moves on their own turn, against the current token.
HumanMove(s, t) ==
  /\ phase = "playing" /\ moves < MovesPerHand
  /\ turn = s /\ kind[s] = "human" /\ s \in connected
  /\ t = token
  /\ Advance("member")
  /\ UNCHANGED <<phase, kind, connected, hands, seeded>>

PaceElapsed ==
  /\ phase = "playing" /\ moves < MovesPerHand
  /\ kind[turn] = "computer" /\ ~paced
  /\ paced' = TRUE
  /\ UNCHANGED <<phase, kind, connected, turn, token, moves, hands,
                 seeded, lastMove>>

\* The service applies the computer seat's move once its pace has
\* elapsed. In the client-driven alternative it also needs a connected
\* human client to deliver it.
ComputerMove(t) ==
  /\ phase = "playing" /\ moves < MovesPerHand
  /\ kind[turn] = "computer" /\ paced
  /\ t = token
  /\ ServiceDrives \/ connected # {}
  /\ Advance("service")
  /\ UNCHANGED <<phase, kind, connected, hands, seeded>>

\* A delivery carrying an older token is refused and changes nothing.
\* It is listed so the refusal is a reachable step, not an assumption.
StaleDelivery(t) ==
  /\ phase = "playing" /\ t < token
  /\ UNCHANGED Vars

EndHand ==
  /\ phase = "playing" /\ moves = MovesPerHand
  /\ phase' = "lobby"
  /\ UNCHANGED <<kind, connected, turn, token, paced, moves, hands,
                 seeded, lastMove>>

Next ==
  \/ \E s \in Seats : Sit(s) \/ Stand(s) \/ AddComputer(s)
                      \/ RemoveComputer(s) \/ Disconnect(s)
                      \/ Reconnect(s) \/ Start(s)
  \/ \E s \in Seats, t \in 0..MaxToken : HumanMove(s, t)
  \/ PaceElapsed
  \/ \E t \in 0..MaxToken : ComputerMove(t) \/ StaleDelivery(t)
  \/ EndHand

\* Fairness covers only the steps the service owns: the pacing delay
\* ends, the computer move applies, and a finished hand settles. Humans
\* are never forced to act or to stay connected.
Fairness ==
  /\ WF_Vars(PaceElapsed)
  /\ WF_Vars(\E t \in 0..MaxToken : ComputerMove(t))
  /\ WF_Vars(EndHand)

Spec == Init /\ [][Next]_Vars /\ Fairness

TypeOK ==
  /\ phase \in {"lobby", "playing"}
  /\ kind \in [Seats -> Kinds]
  /\ connected \subseteq Humans
  /\ turn \in Seats
  /\ token \in 0..MaxToken
  /\ paced \in BOOLEAN
  /\ moves \in 0..MovesPerHand
  /\ hands \in 0..MaxHands
  /\ seeded \in 0..MaxHands
  /\ lastMove \in [seat : Seats, actor : Actors]

\* Every hand in play has a human seat and a recorded seed, and its turn
\* is on an occupied seat.
HandHasHuman == phase = "playing" => Humans # {}
HandSeeded == phase = "playing" => seeded = hands
TurnOnOccupiedSeat == phase = "playing" => kind[turn] # "empty"

\* The service, and only the service, applies a computer seat's moves
\* in a hand; no member's client ever moves for a computer seat.
ComputerMovesByService ==
  phase = "playing" /\ lastMove.actor # "none" =>
    (lastMove.actor = "service" <=> kind[lastMove.seat] = "computer")

\* Computer seats are pinned while a hand is in play.
SeatsPinned ==
  [][phase = "playing" /\ phase' = "playing" => kind' = kind]_Vars

\* A computer move happens only after its pacing delay.
ComputerMovesPaced ==
  [][\A t \in 0..MaxToken : ComputerMove(t) => paced]_Vars

\* Each turn token admits at most one applied move: every applied move
\* advances the token by exactly one.
OneMovePerToken ==
  [][moves' = moves + 1 => token' = token + 1]_Vars

\* Once its pace has elapsed, a computer seat's move can always apply,
\* whoever is connected. This is the safety half of
\* ComputerTurnsProgress, and the one the client-driven alternative
\* breaks in a reachable state where every human has disconnected.
ComputerMoveNeverBlocked ==
  (phase = "playing" /\ kind[turn] = "computer" /\ paced
     /\ moves < MovesPerHand)
    => ENABLED (\E t \in 0..MaxToken : ComputerMove(t))

\* A computer seat's turn always ends, even with every human away.
ComputerTurnsProgress ==
  \A n \in 1..MaxToken :
    (phase = "playing" /\ kind[turn] = "computer" /\ token = n
       /\ moves < MovesPerHand)
      ~> token # n
=============================================================================
