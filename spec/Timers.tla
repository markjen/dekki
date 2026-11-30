------------------------------- MODULE Timers -------------------------------
EXTENDS Naturals, Sequences, FiniteSets

CONSTANT MaxTurns, CheckTurnToken
VARIABLES turn, scheduled, due, actions

Vars == <<turn, scheduled, due, actions>>
Tokens == 1..MaxTurns

Init ==
  /\ turn = 1
  /\ scheduled = {}
  /\ due = {}
  /\ actions = <<>>

Schedule ==
  /\ turn \in Tokens \ scheduled
  /\ scheduled' = scheduled \cup {turn}
  /\ UNCHANGED <<turn, due, actions>>

Expire(token) ==
  /\ token \in scheduled \ due
  /\ due' = due \cup {token}
  /\ UNCHANGED <<turn, scheduled, actions>>

Apply(token, kind) ==
  /\ turn \in Tokens
  /\ turn' = turn + 1
  /\ actions' = Append(actions, [token |-> token, kind |-> kind])
  /\ UNCHANGED <<scheduled, due>>

PlayerMove == Apply(turn, "player")

\* Delivery may repeat or arrive after the player has moved. The token
\* travels with the scheduled deadline and is checked at the commit.
Deliver(token) ==
  /\ token \in due
  /\ IF ~CheckTurnToken \/ token = turn
        THEN Apply(token, "timeout")
        ELSE UNCHANGED Vars

Next ==
  \/ Schedule
  \/ \E token \in Tokens : Expire(token)
  \/ PlayerMove
  \/ \E token \in Tokens : Deliver(token)
  \/ /\ turn = MaxTurns + 1
     /\ UNCHANGED Vars

Spec == Init /\ [][Next]_Vars

AtMostOneActionPerTurn ==
  \A token \in Tokens :
    Cardinality({i \in DOMAIN actions : actions[i].token = token}) <= 1

OnlyExpiredTimersAct ==
  \A i \in DOMAIN actions :
    actions[i].kind = "timeout" => actions[i].token \in due

TypeOK ==
  /\ turn \in 1..(MaxTurns + 1)
  /\ scheduled \subseteq Tokens
  /\ due \subseteq scheduled
  /\ actions \in Seq([token : Tokens, kind : {"player", "timeout"}])
  /\ Len(actions) = turn - 1
=============================================================================
