----------------------------- MODULE CardTable -----------------------------
EXTENDS Integers, Sequences, FiniteSets, TLC

CONSTANTS Players, Owner, Cards, MaxChips, MaxOps, MaxHands, MaxInvite
VARIABLES s, log, online

Games == {"holdem", "hearts", "big2", "euchre"}
Modes == {"cloud", "local"}
Phases == {"idle", "playing", "archived"}
Burn == "burn"
Board == "board"
Public == "public"
Secret == "secret"
Stock == "stock"
NoGame == "none"
Decks == {d \in [1..Cardinality(Cards) -> Cards] :
             {d[i] : i \in DOMAIN d} = Cards}
Zones == Players \cup {Burn, Board, Public, Stock}
Chips == 0..MaxChips
Zero == [p \in Players |-> 0]
EmptyZones == [c \in Cards |-> Stock]
Vars == <<s, log, online>>

RECURSIVE Sum(_)
Sum(xs) == IF Len(xs) = 0 THEN 0 ELSE Head(xs) + Sum(Tail(xs))
PlayerOrder == CHOOSE ps \in [1..Cardinality(Players) -> Players] :
                       {ps[i] : i \in DOMAIN ps} = Players
Total(f) == Sum([i \in DOMAIN PlayerOrder |-> f[PlayerOrder[i]]])

Init ==
  /\ s \in {[mode |-> mode, members |-> {Owner}, accounts |-> {},
              invite |-> 1, game |-> NoGame, phase |-> "idle",
              hand |-> 0, deck |-> <<>>, drawn |-> 0, zones |-> EmptyZones,
              issued |-> 0, stack |-> Zero, inPot |-> Zero, receipts |-> Zero]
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

Join(p, code) ==
  /\ online /\ s.phase # "archived" /\ p \notin s.members
  /\ code = s.invite
  /\ Commit([s EXCEPT !.members = @ \cup {p}], Event("join", p, 0, code))

Link(p) ==
  /\ online /\ p \in s.members \ s.accounts
  /\ Commit([s EXCEPT !.accounts = @ \cup {p}], Event("link", p, 0, 0))

Rotate(p) ==
  /\ online /\ p = Owner /\ s.phase # "archived" /\ s.invite < MaxInvite
  /\ Commit([s EXCEPT !.invite = @ + 1], Event("rotate", p, 0, s.invite + 1))

SetArchived(p, value) ==
  /\ online /\ p = Owner
  /\ s.phase = IF value THEN "idle" ELSE "archived"
  /\ Commit([s EXCEPT !.phase = IF value THEN "archived" ELSE "idle"],
            Event("archive", p, 0, value))

SelectGame(p, g) ==
  /\ online /\ p = Owner /\ s.phase = "idle" /\ g # s.game
  /\ Commit([s EXCEPT !.game = g], Event("select", p, 0, g))

Adjust(p, target, delta) ==
  /\ online /\ p = Owner /\ s.phase = "idle" /\ target \in s.members
  /\ s.stack[target] + delta \in Chips /\ s.issued + delta \in Chips
  /\ Commit([s EXCEPT !.stack[target] = @ + delta, !.issued = @ + delta],
            Event("adjust", p, 0, [member |-> target, amount |-> delta]))

Start(p, deck) ==
  /\ online /\ p = Owner /\ s.phase = "idle" /\ s.game \in Games
  /\ Cardinality(s.members) >= 2 /\ s.hand < MaxHands
  /\ Commit([s EXCEPT !.phase = "playing", !.hand = @ + 1, !.deck = deck,
                      !.drawn = 0, !.zones = EmptyZones, !.receipts = Zero],
            Event("shuffle", p, s.hand + 1, [game |-> s.game, order |-> deck]))

Draw(zone) ==
  /\ online /\ s.phase = "playing" /\ s.drawn < Len(s.deck)
  /\ zone \in s.members \cup {Burn, Board}
  /\ LET card == s.deck[s.drawn + 1] IN
       Commit([s EXCEPT !.drawn = @ + 1, !.zones[card] = zone],
              Event("draw", Owner, s.hand, [card |-> card, zone |-> zone]))

Play(p, c) ==
  /\ online /\ s.phase = "playing" /\ s.zones[c] = p
  /\ Commit([s EXCEPT !.zones[c] = Public], Event("play", p, s.hand, c))

Bet(p, amount, expected) ==
  /\ online /\ s.game = "holdem" /\ s.phase = "playing"
  /\ p \in s.members /\ amount <= s.stack[p]
  \* One symbolic wager request per player per hand. A retry retains
  \* its original receipt and cannot update balances or append events.
  /\ s.receipts[p] = 0 /\ expected = Len(log)
  /\ Commit([s EXCEPT !.stack[p] = @ - amount, !.inPot[p] = @ + amount,
                      !.receipts[p] = Len(log) + 1],
            Event("bet", p, s.hand, amount))

Retry(p) ==
  /\ online /\ s.receipts[p] > 0
  /\ UNCHANGED Vars

Settle(awards) ==
  /\ online /\ s.phase = "playing" /\ Total(awards) = Total(s.inPot)
  /\ \A p \in Players \ s.members : awards[p] = 0
  /\ Commit([s EXCEPT !.phase = "idle", !.inPot = Zero,
                      !.stack = [p \in Players |-> s.stack[p] + awards[p]]],
            Event("settle", Owner, s.hand, awards))

HostAvailability ==
  /\ s.mode = "local"
  /\ online' = ~online
  /\ UNCHANGED <<s, log>>

Next ==
  \/ \E p \in Players, c \in 1..MaxInvite : Join(p, c)
  \/ \E p \in Players : Link(p) \/ Rotate(p) \/ Retry(p) \/
                         SetArchived(p, TRUE) \/ SetArchived(p, FALSE)
  \/ \E p \in Players, g \in Games : SelectGame(p, g)
  \/ \E p, target \in Players, delta \in (-MaxChips)..MaxChips \ {0} :
       Adjust(p, target, delta)
  \/ \E p \in Players, d \in Decks : Start(p, d)
  \/ \E zone \in Zones : Draw(zone)
  \/ \E p \in Players, c \in Cards : Play(p, c)
  \/ \E p \in Players, a \in 1..MaxChips, rev \in 0..MaxOps : Bet(p, a, rev)
  \/ \E awards \in [Players -> Chips] : Settle(awards)
  \/ HostAvailability

Spec == Init /\ [][Next]_Vars

TypeOK ==
  /\ s.mode \in Modes /\ s.game \in Games \cup {NoGame}
  /\ Owner \in s.members /\ s.members \subseteq Players
  /\ s.accounts \subseteq s.members /\ s.invite \in 1..MaxInvite
  /\ s.phase \in Phases /\ s.hand \in 0..MaxHands
  /\ s.deck \in Decks \cup {<<>>} /\ s.drawn \in 0..Len(s.deck)
  /\ s.zones \in [Cards -> Zones]
  /\ s.stack \in [Players -> Chips] /\ s.inPot \in [Players -> Chips]
  /\ s.issued \in Chips /\ s.receipts \in [Players -> 0..Len(log)]
  /\ online \in BOOLEAN /\ Len(log) \in 0..MaxOps

ChipConservation ==
  /\ Total(s.stack) + Total(s.inPot) = s.issued
  /\ s.phase # "playing" => Total(s.inPot) = 0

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

ReceiptCorrect ==
  \A p \in Players : s.receipts[p] # 0 =>
    LET entry == log[s.receipts[p]]
    IN /\ entry.kind = "bet" /\ entry.who = p /\ entry.hand = s.hand
       /\ Cardinality({i \in DOMAIN log :
              log[i].kind = "bet" /\ log[i].who = p /\ log[i].hand = s.hand}) = 1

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
