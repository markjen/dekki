Euchre table UI (#92): trump calls, going alone, dealer discard, tricks
and team score.

- `euchre_table_adapter.dart` — the `GameTableAdapter` over the table
  framework (#80). It reads the game state from the `EuchreView` the
  owner supplies through `viewOf` (the service projection that delivers
  a live view alongside the session lands with the game-flow slice,
  #73) and submits `EuchreCommand`s through `TableCommandSync`.
- `euchre_view_model.dart` — pure derivations over an `EuchreView`
  (teams, seat order, bowers, trick attribution and winner, passed
  seats, cards left), mirroring `crates/games/euchre/src/rules.rs`.

The mockup screens (`docs/ui-design.md`, Euchre) map to the adapter as:

- Call trump (both rounds): the upcard in the centre with the passed
  players, the go-alone switch, and Pass / Pick it up (round 1) or suit
  chips (round 2). Stick-the-dealer shows no pass.
- Going alone: the switch opens the confirmation sheet naming the
  benched partner and the scoring difference; confirming arms the
  choice, which is submitted at the declare-alone step.
- Dealer discard: the picked-up upcard and the trump cards in hand,
  one tap to select and discard.
- Trick: trump and team trick counts in the centre, the current trick
  attributed to seats with the left bower called out, and the trick
  winner. The left bower stays in its printed-suit position in the fan.
- Score: the hand result, per-team hand points and tricks, match totals
  and the points needed to reach the target, with Ready.

Player details show team, cards left, the dealer, the sitting-out
partner and any left bower played. The dealer disc and per-seat card
counts on the seat itself stay with the table framework: `DekkiSeat`
supports them, but `TableScreen` does not pass them through
`TablePlayerDetails` yet (a #80 follow-up).

The same follow-up covers the score screen's Ready button: `TableScreen`
gates every action on `activeHand.actingMemberId == viewerMemberId`, so
with the hand over the Ready action renders disabled and the `SetReady`
submit cannot fire. The adapter returns the action without an active
hand; the framework needs a path for session-level actions between
hands before the submit can be tested end to end.
