# UI design: Material 3 mockups for the full game flow

Status: proposal (see issue #16). The mockups are the design; this document
records the decisions behind them and the rationale, so implementation can
follow them without re-deciding the look and flow per screen.

Open the [interactive mockups](ui-mockups/index.html) in a browser from a
checkout. The deck is 21 phone screens covering the full flow of all four
games, in Material 3 with a Light / Dark / Auto appearance switch.

## Screen inventory

| Flow | Screens |
| --- | --- |
| Entry | Home, Join with code, Lobby & game picker, Table size — up to 10 |
| Hold'em | Your hand, Table — felt, Full table — 10 seats, Betting, Showdown & result |
| Hearts | Pass cards, Trick — felt, Score |
| Big Two | Your 13, Group by pattern, Play — felt, Finish |
| Euchre | Call trump, Trick — felt, Score |
| Shared | History & chips, Switch game |

A four-tables-at-a-glance strip jumps into each game's flow.

## Decisions

### Theme: Material 3, Light / Dark / Auto

The deck uses Google Material 3 (Roboto, tonal surfaces, pill buttons,
segmented controls, bottom sheets). The user picks Light, Dark, or Auto in
the top bar; Auto follows the system setting, and the mock phone follows
the page. An earlier five-way comparison (Material 3, Material 3 Expressive
Dark, Apple HIG, Felt premium, Minimal) was reviewed and Material 3 was
chosen; the comparison was removed when the deck was rebuilt mocks-only.
The mockup loads Roboto from Google Fonts; offline it falls back to system
fonts. The shipped app should bundle the font instead of depending on the
CDN.

### Table: borderless green felt, tap a player for details

The table view is a full-bleed green felt area with no border, outline, or
circle/oval table. Text is minimized. Each seat shows only an avatar, a
card-back count, and a bet chip when the player has bet; folded seats dim.
You stay pinned below the felt with your own cards face-up. Tapping any
player opens a Material 3 bottom sheet with their stack, status, and
details. Earlier versions drew a circle table and crowded the felt with
labels; both were removed after review.

### Your hand vs other players' cards

Your dealt cards arrive as backs and flip face-up only on your device, shown
in your hand at the bottom of the screen. Other players are always shown as
card backs with a count — never their faces. At showdown, other players'
cards reveal in the same table view, at their seat.

### Hand: always one row, always sorted

The hand always fits in one row and stays sorted, with no unsorted state.
The canonical order is suits ♣ ♦ ♥ ♠, rank high to low within suit; Hearts
and Euchre use it. Big Two sorts by rank instead (3s low, 2 high). In
Euchre the left bower stays in its printed-suit position in the fan, and the
trick display calls out that it counts as trump. Hands re-sort automatically
after the deal, the pass, and every play. The manual By rank / By suit
toggle was removed — the hand keeps itself sorted.

For big hands (Hearts and Big Two start with 13 cards), the cards stack as
an overlapping fan: each card covers the last so only a narrow strip shows,
with the rank over the suit in the corner of that strip and nothing drawn on
the covered part. Selected cards lift with a gold outline.

### Buttons and help text

Button labels are short so they never crowd or clip (e.g. "Play 2s" at mini
width, "Play pair of 2s" at full width). Help text is small (0.64rem) and
sits beside its button in the same row, not as a paragraph stacked above it.

### Big Two: group by rank pattern, not by legal play

The hand screen calculates the rank-pattern groups in the 13 cards and
offers them as groupings. For the depicted hand the groups are: pair of 3s,
pair of 8s, straights 8–Q, 9–K, 10–A, plus singles (no flush, triple, or
full house exists in that hand). The 8–Q pattern has two card combinations
(8♥ or 8♠). These are patterns, not legal plays: the opener must include
3♦, and any reply must beat the current play. A card sits in one group at a
time — grouping a play that shares cards pulls those cards out of the
earlier group. Picking a grouping re-sorts the fan around the picked
groups — grouped cards lift with a gold outline, the rest stay sorted
behind. A "Group by pattern · 5 groups" entry leads to the grouping screen.

### Betting: a compact sheet over the visible table

Picking a bet amount does not take the whole screen. It is a compact panel
at the bottom with the felt still visible above it: every seat, their bet
chips, the pot, and the board, plus your own two cards in the panel. The
slider, quick amounts, legal range, and Raise button live in the panel. Slider, quick amounts, and the Raise button all read one wager value, and the panel previews your stack after the raise. All-in asks twice — tap All-in, then confirm.

### Table size: Hold'em seats 6 / 9 / 10

The host creates a Hold'em table at 6-max, 9 (WSOP), or 10 (card room)
seats, with a rail/waitlist for overflow — rail members are shuffled in as seats open, and the owner can move players between seats. The practical max is 10: card
rooms seat 9–10 per Hold'em table and the WSOP plays 9-handed (combining to
a 10-player final table); 6-max is the short-handed format. The deck is not
the limit — 10 players use only 28 of 52 cards (10×2 hole cards + 5 board +
3 burns) — space and pace are. Eleven fits by card count but rooms avoid
it because the game slows to a crawl, so tournaments split into a second
table instead. Hearts, Big Two, and Euchre stay at their natural 4 seats.

### Sessions and ownership

One owner per session: the original creator. If the creator isn't there, a
random member is picked as leader; when the creator shows up again they
resume being leader. The owner seats players — rail members are shuffled in
as seats open — and can move players between seats. Only the owner confirms
a game switch; members see a read-only preview naming which seats carry
over to a 4-seat game. The player-details sheet moves focus to Close, makes
the phone content behind it inert, supports Escape, and returns focus to the
opening seat. Each game preview is one accessible button with an inert
visual preview.

## What this is not

- No game-rule change and no shared- or durable-state change, so no TLA+
  model change is needed. This issue is presentation only.
- No API change. The mockups show the client flows in
  [user flows](user-flows.md); they do not change the v1 RPCs.
- The mockups are a proposal, not a component library. Implementation may
  adapt spacing and tokens to the Flutter theme, but should keep the
  decisions above: felt without a border, one sorted row, grouped Big Two
  plays, betting over the visible table, and the 6 / 9 / 10 table sizes.

## Open questions

- None recorded. If review surfaces one, add it here with the decision.
