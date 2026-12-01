Big Two table UI (#91): the hand sorted by Big Two order, group by
rank pattern, play or pass, the lead reset and the finishing order.

- `bigtwo_table_adapter.dart` — the `GameTableAdapter` over the table
  framework (#80). It reads the game state from the `BigTwoView` the
  owner supplies through `viewOf` (the service projection that delivers
  a live view alongside the session lands with the game-flow slice,
  #73) and submits `BigTwoCommand`s through `TableCommandSync`.
- `bigtwo_view_model.dart` — pure derivations over a `BigTwoView`
  (combination classifier and comparator, rank-pattern grouping with
  one-card-one-group exclusivity, seat mapping, labels), mirroring
  `crates/games/bigtwo/src/combo.rs`, `grouping.rs` and `order.rs`.

The mockup screens (`docs/ui-design.md`, Big Two) map to the adapter as:

- Your 13: the hand in Big Two order with drag-to-select, the
  "Group by pattern · 5 groups" action, and Play naming the selected
  combination (single, pair, triple or five-card hand).
- Group by pattern: the sheet listing the pattern groups with Group /
  Grouped ✓ chips; grouping a group drops any grouped group sharing a
  card with it. Grouping is only a view — nothing is played until you
  tap Play. The grouped cards are the pending play while the fan
  selection is empty.
- Play — felt: the last combination and its owner in the centre with
  the type to beat, passed seats tagged, and Pass / Play. Play is
  disabled with a reason when the selection is not a combination,
  does not beat the current play, or misses the required opening 3♦.
- All passed — your lead: the lead reset is announced in the centre
  ("All passed on your 2♣ · centre cleared") and Play has no Pass.
- Finish: the finishing order with cards left, and Ready.

No model is needed: this is presentation over the #77 module's view,
and no game rule or shared or durable state changes here.

Known follow-ups (not in this issue's Writes):

- Grouped cards are not lifted in the fan: the fan's selection is
  owned by the table screen, so lifting grouped cards needs a #80
  follow-up for adapter-driven selection.
- The finish screen's Ready button renders disabled until the
  framework has a path for session-level actions between hands (same
  #80 follow-up as the Euchre score screen).
- The mockup's "Run standings after hand 1" line needs run data the
  `BigTwoView` does not carry yet (#73 follow-up).
