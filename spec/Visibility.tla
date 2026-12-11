----------------------------- MODULE Visibility -----------------------------
\* Visibility projections and hidden-card noninterference (#55).
\*
\* Self-composition: two traces of the same hand run in lockstep through
\* the same public actions. The traces start low-equivalent for the
\* viewer -- they agree on every card that will become visible to the
\* viewer through the deal, the board, or a public play -- and may
\* differ only in cards the viewer may not see: the other seat's hole
\* card, the burn, and the undealt stock. Noninterference says the
\* viewer's projection (and the rail's) is identical in both traces at
\* every step, except for the one rule-authorized reveal: the other
\* seat's card at showdown. A fold ending reveals nothing, so folded
\* cards, burns and undealt order stay restricted after the hand ends.
\*
\* Card movement and conservation are CardHandling's; this model fixes
\* the deal positions to isolate the projection function:
\*   deck[1]  viewer's hole card (played face up at step 5)
\*   deck[2]  other seat's hole card (shown only at showdown)
\*   deck[3]  burn card
\*   deck[4]  board card
\*   deck[5]  undealt stock
\* Public plays are synchronized and identical in both traces: a card
\* that becomes public is part of the low observation, so low-equivalent
\* traces agree on it by construction (deck[1] and deck[4] above).
\*
\* LeakBurn is the design-choice constant. The built design
\* (Visibility.cfg) keeps the burn out of every projection. The
\* alternative (alternatives/VisibilityLeakBurn.cfg) puts the burn in
\* the projection and must break Noninterference: the two traces can
\* hold different burns, so their projections diverge.
\*
\* The Rust projection is dekki_rules_core::visibility::project; replay
\* runs the same function over the recorded card movements, so live
\* views and participant replays cannot drift apart.

EXTENDS Integers, Sequences, FiniteSets

CONSTANTS Cards, LeakBurn
VARIABLES deckA, deckB, step, ending

Vars == <<deckA, deckB, step, ending>>
Decks == {d \in [1..5 -> Cards] : {d[i] : i \in 1..5} = Cards}
Endings == {"none", "fold", "showdown"}
None == "none"

Init ==
  /\ deckA \in Decks
  /\ deckB \in Decks
  \* Low equivalence: agree on the cards the viewer will see through
  \* the deal, the board and the public play; the other hole card,
  \* the burn and the undealt card may differ.
  /\ deckA[1] = deckB[1]
  /\ deckA[4] = deckB[4]
  /\ step = 0
  /\ ending = "none"

\* One synchronized public action per step, identical in both traces:
\* deal the viewer, deal the other seat, burn, deal the board, the
\* viewer plays face up, then the hand ends by fold or showdown.
Advance ==
  /\ step < 5
  /\ step' = step + 1
  /\ UNCHANGED <<deckA, deckB, ending>>

EndHand ==
  /\ step = 5
  /\ step' = 6
  /\ ending' \in {"fold", "showdown"}
  /\ UNCHANGED <<deckA, deckB>>

Next ==
  \/ Advance
  \/ EndHand
  \/ /\ step = 6
     /\ UNCHANGED Vars

Spec == Init /\ [][Next]_Vars

\* Cards per zone are public table information (anyone can count the
\* cards in a hand, the burn pile and the stock), so the projection
\* carries the counts and only the faces the viewer may see. Visible
\* faces are reported per zone, never interleaved with hidden cards:
\* a placeholder's position among visible cards would leak how the
\* hidden cards sort against them.
Counts ==
  [ownHand |-> IF step \in 1..4 THEN 1 ELSE 0,
   otherHand |-> IF step >= 2 /\ ending # "fold" THEN 1 ELSE 0,
   burn |-> IF step >= 3 THEN 1 ELSE 0,
   board |-> IF step >= 4 THEN 1 ELSE 0,
   public |-> IF step >= 5 THEN 1 ELSE 0,
   discard |-> IF ending = "fold" THEN 1 ELSE 0,
   stock |-> 5 - (IF step >= 1 THEN 1 ELSE 0)
              - (IF step >= 2 THEN 1 ELSE 0)
              - (IF step >= 3 THEN 1 ELSE 0)
              - (IF step >= 4 THEN 1 ELSE 0)]

\* What the seated viewer sees of one trace. `shown` is the
\* rule-authorized showdown reveal; `burn` is present only in the
\* leaking alternative design.
Project(deck) ==
  [own |-> IF step >= 1 THEN deck[1] ELSE None,
   board |-> IF step >= 4 THEN deck[4] ELSE None,
   shown |-> IF ending = "showdown" THEN deck[2] ELSE None,
   burn |-> IF LeakBurn /\ step >= 3 THEN deck[3] ELSE None,
   counts |-> Counts]

\* What the rail sees: no hole cards of its own.
ProjectRail(deck) ==
  [board |-> IF step >= 4 THEN deck[4] ELSE None,
   shown |-> IF ending = "showdown" THEN deck[2] ELSE None,
   burn |-> IF LeakBurn /\ step >= 3 THEN deck[3] ELSE None,
   counts |-> Counts]

TypeOK ==
  /\ deckA \in Decks
  /\ deckB \in Decks
  /\ step \in 0..6
  /\ ending \in Endings
  /\ (step < 6) = (ending = "none")

\* The low-equivalence assumption itself, checked rather than assumed
\* away: the traces never drift on the viewer's visible cards.
LowEquivalence ==
  /\ deckA[1] = deckB[1]
  /\ deckA[4] = deckB[4]

\* Two runs that differ only in cards a viewer may not see yield
\* identical projections for that viewer. The single authorized
\* exception is the showdown reveal of the other seat's card; every
\* other field -- including the burn -- must match at every step,
\* before and after the hand ends.
Noninterference ==
  /\ Project(deckA).own = Project(deckB).own
  /\ Project(deckA).board = Project(deckB).board
  /\ Project(deckA).burn = Project(deckB).burn
  /\ Project(deckA).counts = Project(deckB).counts
  /\ ProjectRail(deckA).board = ProjectRail(deckB).board
  /\ ProjectRail(deckA).burn = ProjectRail(deckB).burn
  /\ ProjectRail(deckA).counts = ProjectRail(deckB).counts
  /\ ending # "showdown" =>
       Project(deckA).shown = Project(deckB).shown

\* Coverage probes: check these as INVARIANTS with a temporary config;
\* each is expected to FAIL, proving the differing traces and both
\* endings are reachable (so Noninterference is not vacuous).
CoverBurnsDiffer == deckA[3] = deckB[3]
CoverOtherCardsDiffer == deckA[2] = deckB[2]
CoverShowdown == ending # "showdown"
CoverFold == ending # "fold"
=============================================================================
