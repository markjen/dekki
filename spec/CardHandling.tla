----------------------------- MODULE CardHandling -----------------------------
EXTENDS Integers, Sequences, FiniteSets, TLC

CONSTANTS Players, Owner, Cards, MaxOps, MaxHands
VARIABLES s, log, online

Games == {"holdem", "hearts", "big2", "euchre"}
Modes == {"cloud", "local"}
Phases == {"idle", "playing"}
Burn == "burn"
Board == "board"
Public == "public"
Secret == "secret"
Stock == "stock"
NoGame == "none"
Decks == {d \in [1..Cardinality(Cards) -> Cards] :
             {d[i] : i \in DOMAIN d} = Cards}
Zones == Players \cup {Burn, Board, Public, Stock}
EmptyZones == [c \in Cards |-> Stock]
Vars == <<s, log, online>>

\* Members are fixed: joining and linking are checked in TableLifecycle.
\* Chips are fixed at zero: the ledger is checked in ChipLedger.
Init ==
  /\ s \in {[mode |-> mode, game |-> NoGame, phase |-> "idle",
              hand |-> 0, deck |-> <<>>, drawn |-> 0, zones |-> EmptyZones]
             : mode \in Modes}
  /\ log = <<>>
  /\ online = TRUE

Event(kind, who, hand, payload) ==
  [kind |-> kind, who |-> who, hand |-> hand, data |-> payload]

Commit(next, event) ==
  /\ Len(log) < MaxOps
  /\ s' = next
  /\ log' = Append(log, event)
  /\ UNCHANGED online

SelectGame(p, g) ==
  /\ online /\ p = Owner /\ s.phase = "idle" /\ g # s.game
  /\ Commit([s EXCEPT !.game = g], Event("select", p, 0, g))

Start(p, deck) ==
  /\ online /\ p = Owner /\ s.phase = "idle" /\ s.game \in Games
  /\ s.hand < MaxHands
  /\ Commit([s EXCEPT !.phase = "playing", !.hand = @ + 1, !.deck = deck,
                      !.drawn = 0, !.zones = EmptyZones],
            Event("shuffle", p, s.hand + 1, [game |-> s.game, order |-> deck]))

Draw(zone) ==
  /\ online /\ s.phase = "playing" /\ s.drawn < Len(s.deck)
  /\ zone \in Players \cup {Burn, Board}
  /\ LET card == s.deck[s.drawn + 1] IN
       Commit([s EXCEPT !.drawn = @ + 1, !.zones[card] = zone],
              Event("draw", Owner, s.hand, [card |-> card, zone |-> zone]))

Play(p, c) ==
  /\ online /\ s.phase = "playing" /\ s.zones[c] = p
  /\ Commit([s EXCEPT !.zones[c] = Public], Event("play", p, s.hand, c))

\* Abstract hand end: settlement arithmetic lives in ChipLedger and
\* HoldemPots. Ending a hand releases the game pin for the next hand.
EndHand(p) ==
  /\ online /\ p = Owner /\ s.phase = "playing"
  /\ Commit([s EXCEPT !.phase = "idle"], Event("end", p, s.hand, 0))

HostAvailability ==
  /\ s.mode = "local"
  /\ online' = ~online
  /\ UNCHANGED <<s, log>>

Next ==
  \/ \E p \in Players, g \in Games : SelectGame(p, g)
  \/ \E p \in Players, d \in Decks : Start(p, d)
  \/ \E zone \in Zones : Draw(zone)
  \/ \E p \in Players, c \in Cards : Play(p, c)
  \/ \E p \in Players : EndHand(p)
  \/ HostAvailability

Spec == Init /\ [][Next]_Vars

TypeOK ==
  /\ s.mode \in Modes /\ s.game \in Games \cup {NoGame}
  /\ s.phase \in Phases /\ s.hand \in 0..MaxHands
  /\ s.deck \in Decks \cup {<<>>} /\ s.drawn \in 0..Len(s.deck)
  /\ s.zones \in [Cards -> Zones]
  /\ online \in BOOLEAN /\ Len(log) \in 0..MaxOps

CardConservation ==
  {c \in Cards : s.zones[c] # Stock} = {s.deck[i] : i \in 1..s.drawn}

DrawOrder ==
  LET draws == SelectSeq(log, LAMBDA e : e.hand = s.hand /\ e.kind = "draw")
  IN /\ Len(draws) = s.drawn
     /\ \A i \in DOMAIN draws : draws[i].data.card = s.deck[i]

HandPinsGame ==
  LET shuffles == SelectSeq(log, LAMBDA e : e.kind = "shuffle")
  IN /\ Len(shuffles) = s.hand
     /\ \A i \in DOMAIN shuffles : shuffles[i].hand = i
     /\ s.phase = "playing" =>
          /\ shuffles[s.hand].data.game = s.game
          /\ shuffles[s.hand].data.order = s.deck

\* Projection copied from CardTable: the link/join/rotate kinds do not
\* occur in this model, and a select event's game name stays visible.
Project(event, viewer) ==
  CASE event.kind = "shuffle" -> [game |-> event.data.game]
    [] event.kind = "draw" ->
         IF event.data.zone \in {viewer, Board} THEN event.data.card ELSE Secret
    [] event.kind \in {"link", "join", "rotate"} -> Secret
    [] OTHER -> event.data

PrivateCards ==
  \A p \in Players, i \in DOMAIN log :
    LET e == log[i] IN
      /\ (e.kind = "draw" /\ e.data.zone \notin {p, Board}) => Project(e, p) = Secret
      /\ e.kind = "shuffle" => Project(e, p) = [game |-> e.data.game]

LifecycleStep ==
  /\ s'.mode = s.mode
  /\ SubSeq(log', 1, Len(log)) = log
  /\ Len(log') <= Len(log) + 1
  /\ (~online => UNCHANGED <<s, log>>)
  /\ (s.phase = "playing" => s'.game = s.game)

Lifecycle == [][LifecycleStep]_Vars
=============================================================================
