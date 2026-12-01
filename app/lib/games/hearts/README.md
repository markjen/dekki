Hearts game table UI and pass/trick interactions (owned by #89).

- `hearts_table_adapter.dart` — the `GameTableAdapter` over the table
  framework (#80). It reads the game state from the `HeartsView` the
  owner supplies through `viewOf` (the service projection that delivers
  a live view alongside the session lands with the game-flow slice,
  #73) and submits `HeartsCommand`s through `TableCommandSync`.
- `hearts_view_model.dart` — pure derivations over a `HeartsView`
  (seat order, pass targets, trick attribution and winner, legality
  and the module's explanations, cards left, target score), mirroring
  `crates/games/hearts/src/rules.rs` and `docs/rules/hearts.md`.

The mockup screens (`docs/ui-design.md`, Hearts) map to the adapter as:

- Pass cards: the pass direction and target seat ("Pass 3 cards to
  Priya (on your left)"), the 13-card fan with drag-to-select (the
  shared fan, `DekkiHandFan`), and Pass enabled at exactly three
  cards. The action label counts the selection ("Pass 3 cards (2/3)")
  until three are picked. A hold hand shows the hold note and offers
  no pass action; a seat that already passed sees no pass action.
- Your play — can't play that: playable cards get a dashed outline and
  unplayable cards are dimmed and struck through; tapping an
  unplayable card (or activating it from the keyboard) shows the
  module's reason in a snackbar ("Can't play K♥: Must follow ♣") from
  the view's per-card legality. The centre names the led suit and
  leader, the trick winner, and whether you must follow suit.
- Trick — felt: the trick on the felt attributed to seats, the winner
  called out, hearts-broken in the title, and your played card named.
- Score: the hand result with per-seat hand and cumulative totals,
  the moon callout, the lowest-score-wins target line, and the match
  winner screen when the match is over, with Ready.

Player details show score, points taken this hand, cards left, and the
card played to the current trick.

Tapping an unplayable card needs a hook the table framework did not
have, so this PR adds one, all additive and opt-in (no behaviour
change when unused):

- `DekkiHandFan.onUnplayableTap`: when set, unplayable cards explain
  themselves on tap / keyboard activation, playable cards get the
  dashed outline, and unplayable cards are struck through as well as
  dimmed. The legality visuals render only while some card is
  unplayable, so a pass (every card playable) keeps today's rendering.
- `TablePrivateHand.onUnplayableTap` and `TableScreen.onUnplayableCardTap`
  thread it through. The owner wires the adapter's `explainIllegalCard`
  there when mounting the Hearts table. The hold-to-peek stacked hand
  also forwards the tap, but it still renders unplayable cards
  plainly (no dim/strike there — a pre-existing #80 rendering gap);
  the fan is the path the mockups describe.

The same follow-up covers the score screen's Ready button:
`TableScreen` gates every action on
`activeHand.actingMemberId == viewerMemberId`, so with the hand over
the Ready action renders disabled and the `SetReady` submit cannot
fire. The adapter returns the action without an active hand; the
framework needs a path for session-level actions between hands before
the submit can be tested end to end.
