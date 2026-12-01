# UI design: Material 3 mockups for the full game flow

Status: proposal (issues #16 and #18). The mockups are the design; this
document records the decisions behind them and the rationale, so
implementation can follow them without re-deciding the look and flow per
screen. The player-facing flows are in [user flows](user-flows.md).

Open the [interactive mockups](ui-mockups/index.html) in a browser from a
checkout. The deck is 37 phone screens covering the full flow of all four
games, in Material 3 with a Light / Dark / Auto appearance switch. Each
screen names whose phone it shows, including Rowan as a player, Priya as
the table owner, and Sam as acting leader while Priya is away.

## Screen inventory

| Flow | Screens |
| --- | --- |
| Start | Home, Create table, Share invite, Join with code, Code not active, Sign in & account match, Lobby, Acting leader & seating, Hold'em settings, On the rail |
| Hold'em | Table — felt, Full table — 10 seats, Your turn & hold to peek, Betting, Sending & reconnect, The table changed, All-in & side pots, Showdown & result |
| Hearts | Pass cards, Your play — can't play that, Trick — felt, Score |
| Big Two | Your 13, Group by pattern, Play — felt, All passed — your lead, Finish |
| Euchre | Call trump, Going alone — confirm, Dealer discard, Trick — felt, Score |
| Table & chips | History & chips, Host: adjust chips, Out of chips, Switch game, Settings |

A four-tables-at-a-glance strip jumps into each game's flow.

## Decisions

### Theme: Material 3, Light / Dark / Auto

The deck uses Google Material 3 (Roboto, tonal surfaces, pill buttons,
segmented controls, bottom sheets). The user picks Light, Dark, or Auto in
Settings; Auto follows the system setting. An earlier five-way comparison
(Material 3, Material 3 Expressive Dark, Apple HIG, Felt premium, Minimal)
was reviewed and Material 3 was chosen. The mockup loads Roboto from Google
Fonts; the shipped app should bundle the font.

### Navigation

The bottom bar is Home · Table · History. Settings and account are the ⚙ in
the Home header. Screens during a hand are full screen with no bottom bar; a
back arrow leaves the table view. Lobby, score and history screens between
hands show the bar.

### Table: borderless green felt, tap a player for details

The table view is a full-bleed green felt area with no border, outline, or
circle/oval table. Each seat shows an avatar, one row of tags (card-back
count or a state tag), and a bet chip when the player has bet. You stay
pinned below the felt with your own cards. Tapping a player opens a bottom
sheet whose rows depend on the game: stack and bet this street in Hold'em,
score and cards left in Hearts, cards left and last play in Big Two, team
and cards left in Euchre, and the revealed cards at showdown. Every seat is
a 48dp tap target even when the avatar shrinks at 9–10 seats.

### Seat state is text and shape, not colour

Each state has a text tag and a distinct ring, with colour only as a third
cue. Seat accessibility labels carry the same state.

| State | Tag | Avatar ring |
| --- | --- | --- |
| To act | ▶ To act | solid gold ring |
| Folded | ✕ Folded (replaces the card count) | dashed border, dimmed |
| All-in | All-in | double ring |
| Away | Away | dotted border, dimmed |
| Dealer | — | white D disc on the avatar |

Unplayable cards in your hand are dimmed and struck through; the playable
card gets a dashed outline. Selected cards lift, get a gold outline and a ✓.

### Your hand vs other players' cards

Your dealt cards are sent only to your device. Other players are always
shown as card backs with a count, never their faces. At showdown, other
players' cards reveal at their seat; folded hands stay hidden.

**Hold to peek.** With the setting on, your cards stay face down until you
press and hold them. It defaults on for Nearby tables, where others can see
your screen, and can be set to Always or Never.

### Hand: always one row, always sorted

The hand always fits in one row and stays sorted, with no unsorted state.
The canonical order is suits ♣ ♦ ♥ ♠, rank high to low within suit; Hearts
and Euchre use it. Big Two sorts by rank (3 low, 2 high; ♦ ♣ ♥ ♠ within a
rank). In Euchre the left bower stays in its printed-suit position in the
fan, and the trick display calls out that it counts as trump. Hands re-sort
after the deal, the pass, and every play.

For big hands (Hearts and Big Two start with 13 cards), the cards stack as
an overlapping fan with rank over suit in the corner of each exposed strip.

### Fan selection: drag to select when strips are too thin

A fan card is a checkbox: tap toggles it. When the exposed strip on a real
phone would be under 48dp, the fan also switches to drag-to-select. With a
328dp fan and 56dp cards the strip is `(328 − 56) / (n − 1)`, so 7 or more
cards (Hearts, Big Two) use drag and Euchre's 5–6 do not. Press a card and
slide across the fan: every card you cross takes the new state of the
first card (select or deselect), up to the play's limit (3 for a Hearts
pass). A loupe above the finger shows the card under it. Keyboard users
toggle each card as a checkbox.

### Buttons and help text

Button labels are short so they never crowd or clip. Help text stays small
(0.64rem) and sits beside its button in the same row, because it is a
button: tapping it, or its ⓘ, opens a sheet with the full explanation. The
tap target is the full height of the button row. Screen readers read the
short text and the sheet title.

### Turns and host actions

Action buttons are disabled when it is not your turn, and the help text
names who you are waiting for. Host-only actions (start a hand, deal the
next hand, switch games, adjust chips) are never shown to players as live
buttons: players see **Ready** and a note naming who deals.

### Big Two: group by rank pattern, not by legal play

The hand screen calculates the rank-pattern groups in the 13 cards and
offers them as groupings. For the depicted hand the groups are: pair of 3s,
pair of 8s, straights 8–Q, 9–K, 10–A. The 8–Q pattern has two card
combinations (8♥ or 8♠). These are patterns, not legal plays. A card sits in
one group at a time: grouping a play that shares cards drops the earlier
group. Grouping is only a view; nothing is played until you tap Play.

### Betting: a compact panel over the visible table

Picking a bet amount is a compact panel at the bottom with the felt still
visible above it. The panel has a number field, a slider and quick amounts
(Min, Pot, All-in), all editing one value; only legal amounts can submit.
**Raise to** is the street total (`WagerTo`); the panel shows what it adds
and your stack after. All-in always takes two taps on the main button
("All-in 760", then "Confirm all-in 760"); picking All-in from the quick
amounts only sets the amount. A wager in flight shows **Sending…** with
buttons disabled. A wager refused because the table changed shows **The
table changed**, refreshes the legal range, keeps the draft if still legal,
and needs a fresh tap.

### Table size is a Hold'em setting: 6 / 9 / 10 seats

The host picks 6, 9 or 10 seats when choosing Hold'em, not at table
creation, because the table outlives the game. 10 is the card-room maximum;
the deck is not the limit (10 players use 28 of 52 cards), space and pace
are. Hearts, Big Two and Euchre stay at their natural 4 seats.

### Sessions, leadership and seating

Modelled in [TableSeating](../spec/TableSeating.tla).

- One owner per table: the creator. While the owner is connected, the owner
  leads. While the owner is away, a connected member chosen at random leads;
  if that leader drops, another is chosen; when the owner reconnects, the
  owner leads again at once. The lobby marks the leader with ★.
- Between hands, the leader can move any member to an open seat. A seated
  player can stand up to the rail. The table fills open seats by drawing
  from connected rail members, with no queue position or tap-to-claim.
  A hand cannot start while an open seat and a connected rail member remain.
- Seats are pinned while a hand is in play.
- The current leader starts hands, selects or switches games, and grants or
  adjusts chips between hands, as modelled in
  [TableLifecycle](../spec/TableLifecycle.tla) and
  [ChipLedger](../spec/ChipLedger.tla). Invite rotation and archiving stay
  with the owner.
- Seat moves, game changes, chip adjustments, and hand starts are checked
  against the current leader, phase, and domain preconditions in the same
  transaction that applies them. If the owner takes over before an acting
  leader's command commits, the command is refused while the owner leads.

The current leader confirms a game switch. Members see a read-only preview naming
who would play a 4-seat game. The rule for choosing those seats is decided
([#84](https://github.com/markjen/dekki/issues/84), modelled in
[TableSwitch](../spec/TableSwitch.tla)): the preview is pre-filled with seats
1–4 in clockwise order from the button, and everyone else goes to the rail.
Switching to Hold'em keeps every seated member, in the same clockwise order,
and leaves the rest of the larger seat map open for the rail to fill. Stacks
are untouched by the switch, so poker resumes with them; each game's own
score history is kept, and the new run starts at zero.

### Accessibility in the mockup

The details and help sheets move focus to Close, make the phone content
behind them inert, close on Escape, and return focus to the opener. Cards
have names ("Ace of clubs, playable"). Each game preview is one accessible
button with an inert visual preview.

## What this is not

- No game-rule change.
- The seating and leadership rules are shared, durable state, so they are
  modelled first in [TableSeating](../spec/TableSeating.tla) and checked with
  TLC. Code follows that model.
- No API change yet. The mockups show the client flows in
  [user flows](user-flows.md); the RPCs for seating and leadership come with
  the engine work.
- The mockups are a proposal, not a component library. Implementation may
  adapt spacing and tokens to the Flutter theme, but should keep the
  decisions above.

## Open questions

- **Big Two opening card after hand 1.** The mockup has 3♦ open hand 1 only;
  [Big Two ruleset](rules/big-two.md) proposes the previous hand's 1st-place
  winner leading later hands with any legal combination (alternative: 3♦ opens
  every hand), pending owner confirmation
  ([#41](https://github.com/markjen/dekki/issues/41)).
- **Big Two end of hand.** The mockup plays out to a full finishing order;
  [Big Two ruleset](rules/big-two.md) proposes keeping the full finishing order
  as the default (alternative: stop when the first player goes out and rank the
  rest by cards left), pending owner confirmation
  ([#41](https://github.com/markjen/dekki/issues/41)).
- **Which seats play a 4-seat game** after switching from a larger Hold'em
  table. Decided ([#84](https://github.com/markjen/dekki/issues/84)): the
  switch preview is pre-filled with seats 1–4 in clockwise order from the
  button, and everyone else goes to the rail.
- **Leadership on a Nearby table.** The leader role is separate from the
  device that holds authority; moving authority between devices is out of
  scope until it is modelled. The local authority model
  ([#43](https://github.com/markjen/dekki/issues/43)) keeps one writer for
  the table's lifetime, and migration stays outside the MVP.
