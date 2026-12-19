# Dekki user flows and screen design

Players should reach a table from a shared link, understand who acts next, and resume the same session later. Hosts manage invitations, games and stacks from one table screen. Use the same interaction patterns on iOS, Android, desktop and web where each mode is supported.

## Entry and identity

| Entry point | Primary path | Recovery |
| --- | --- | --- |
| Home | **Create table** and **Join table** are the primary actions. On phones, **Join nearby** opens the local-network join: type the host code to find the host, or scan its QR code. Returning players see **Recent tables** with the current game and **Resume**; a table mid-hand shows **Rejoin**. Settings and account access live behind the ⚙ in the Home header. | On an offline device, offer **Nearby table** or resume a table hosted on this device. |
| Shared link or code | Open the table preview, enter a display name if needed, then **Join table**. Signed-out players can continue as guests. The code entry accepts paste, removes separators and normalizes case. Display names are validated when entered (at most 32 characters; no blocked words, no impersonation of staff, no mixed-script spoofs) and the server re-checks them — a rejected name explains why instead of joining. | For an invalid, rotated or archived invite, show **Ask the host for a new link** and keep the code editable. For approval or seat restrictions, explain whether the player can wait or watch. |
| Create table | Enter a name or accept the default. Table titles follow the same validation as display names (at most 64 characters). Choose **Online** or **Nearby**, then **Create table**. Online lands in the lobby with **Share invite**, **Copy code** and a QR code. On a phone, **Nearby** starts this device's host and shows its pairing QR, the host code and the table code; nearby players use **Join nearby**. The game and its settings are chosen in the lobby. | For nearby permission denial, explain what permission is needed and show available fallback entry. For online failure, retain entered values for retry. |
| Sign in | From Home, History, or a quiet prompt after a hand, choose a supported provider. Return to the same screen on completion. A guest's current membership persists when the guest account is upgraded. Linking a credential in place keeps the same user ID, so membership carries over automatically; signing in with a different existing account opens the linking flow instead (#66, #292). | Cancellation returns to the current table. An existing-account collision opens a focused resolution screen with both member names and stack/history impact. Keep the hand and both memberships intact until resolved. |
| Delete account | In Settings, **Delete account** asks for explicit confirmation, then retires the membership on every table: at once on idle tables, at settlement on a table with a hand in progress. The name becomes **Deleted player** in other players' history and the sign-in credentials are deleted after the last table retires. **Clear guest data** removes only the guest data stored on this phone. | A failed request says so and keeps the account. A retry with the same request replays the recorded status instead of deleting twice. The account cannot be restored. |

Online sharing uses the system share sheet with a short message, table name, HTTPS link, and manual code. Nearby sharing defaults to QR and local discovery. A scanned QR carries the host's key, so the receiving device pairs without a further check. A host found by discovery shows its name and the pairing confirmation before joining. If camera access is refused, the receiving device explains it and offers the typed code. If no host showing the typed code is found, the receiving device explains that both devices must be on the same Wi-Fi and that client isolation can keep them apart, and offers scanning the host QR code or trying again. History offers three destinations under the account or table menu. **Tables** lists resumable and archived sessions, **Hands** lists results by game and date, and **Chips** shows a running balance with reason and linked hand when applicable.

## Lobby, game selection and switching

1. The lobby shows table name, connection status, selected game, seat list, and one primary button. **Share invite** remains visible until seats are filled. Invite rotation and archive live in the table menu.
2. The host opens **Choose game** and sees each game's seating and scoring requirements. Show variant settings inline after selection. For Texas Hold’em, show seats (6, 9 or 10), blinds and default stack; seats are a Hold’em setting because the table outlives the game. For Hearts and Euchre, show the score target and, for Euchre, opposing teams. For Big Two, show the pinned variant and four-seat requirement. Between hands, the session owner or acting leader can open **Euchre settings** or **Big Two settings** from the lobby table menu to toggle that game's optional rule variants for the next hand (official rules remain the default). The turn timer is likewise a table setting the owner or acting leader changes between hands from **Turn timer** in the lobby table menu — off by default, or 15, 30, 60 or 120 seconds per turn, taking effect at the next deal (#581).
3. New members join the rail. During a hand they see the public plays and board, with counts for private cards. Between hands, the leader can move any member to an open seat and a seated member can stand up to the rail. The table fills open seats by drawing from connected rail members, with no queue position or tap-to-claim. In a game not played for chips, the leader can also fill an open seat with a computer player (**Add computer** on the seat row) and empty a computer seat (**Remove**); computer seats are marked in the seat list, carry a **Computer** seat chip in game, and count toward a full table (#1563, #1564).
4. Show **Start hand** to the current leader when the hand can legally start. While a connected rail member waits for an open seat, disable Start and explain that the table is filling seats. Also show game requirements, for example **Euchre needs four seated players**. Other players see **Ready** and who starts the next hand.
5. At hand end, show result, highlights and, for the host, **Next hand**. **Change game** opens a preview that shows player count, incompatible seats, new game score tracking and chip behavior. The preview is pre-filled with the players who would play the new game — seats 1–4 in clockwise order from the button for a 4-seat game, everyone else to the rail — and switching to Hold'em keeps every seated member with the rest of the larger seat map open. Stacks are untouched by the switch, each game's own score history is kept, and the new run starts at zero. After confirmation, publish the new game to everyone, clear readiness, and return to the lobby. During a hand, the host may browse games, with a message that selection is available when the hand ends. A concurrent start or switch refreshes the lobby before any second command. An open preview follows the same updates in place (#461): a target that becomes the game in play leaves the choices, and the lineup comes from the new snapshot.

While the owner is away, a connected member chosen at random leads (marked ★ in the lobby). If that leader drops, the table chooses another connected member when one is available. The owner leads again as soon as they reconnect. The current leader moves seats, confirms game changes, adjusts chips, and starts hands; the table rechecks the current leader, phase, and preconditions in the commit transaction. Invite rotation and archiving stay owner-only. See [TableSeating](../spec/TableSeating.tla), [TableLifecycle](../spec/TableLifecycle.tla) and [ChipLedger](../spec/ChipLedger.tla).

```mermaid
flowchart LR
  Share["Share link or QR"] --> Join["Preview and join"]
  Join --> Lobby["Lobby and seating"]
  Create["Create online or nearby table"] --> Lobby
  Lobby --> Setup["Select rules and configure stacks"]
  Setup --> Hand["Play hand"]
  Hand --> Result["Review result"]
  Result --> Hand
  Result --> Switch["Confirm game change"]
  Switch --> Lobby
  Result --> History["Open hand or chip history"]
```

### Leaving or removing a member

Between hands, a player can leave and the owner can remove another member. The seat opens immediately and the retired membership loses access to live views. Its stack is frozen, and previous hand and ledger records stay attached to that membership. During a hand, removal is unavailable. A player who leaves goes Away and retires after settlement. An owner must keep their membership until the table has an ownership-transfer flow.

A former member who returns needs an invite issued after their retirement and receives a new member ID. Any access to prior records follows the table’s history policy.

### Reporting a name

Display names and table titles are user-generated content, so any player can report one that looks abusive. From a seat's player details sheet, or from the table menu for the table title, choose **Report name**, pick a reason (offensive name, impersonation, spam, other) and optionally add a short note. The report goes to an ops queue with the reported name and the reason — never with cards, hands, stacks or invite codes. The reporter gets a plain confirmation and the report cannot be edited afterwards.

Reports are rate-limited (at most 10 per hour per player) and retrying the same report returns the same confirmation. Ops triage the queue under `docs/runbooks/reports.md`. Member removal is live (#58, PR #225), so the upheld action for a name report is removal by the table owner. Blocking a member is per-account, not per-table: blocking someone hides them from your Recent tables and refuses any shared new table in either direction — you cannot join a table where a member you blocked (or who blocked you) is already seated, and they cannot join one where you are seated. Blocking never removes anyone already seated: two co-members may hold a block between them, and it bites only on the next join. The semantics are modeled in `spec/Membership.tla` (`BlockingRefused`) and implemented by the `BlockMember` / `UnblockMember` RPCs: from a seat's player details sheet while a hand runs, or from a member's sheet in the lobby between hands (seated or on the rail), choose **Block player** (or **Unblock player** when already blocked) and confirm. A refused join answers `permission_denied` / `BLOCKED_MEMBER` without revealing which direction the block runs, and a table with a blocked active member leaves the blocker's Recent tables until they unblock. Account deletion clears the deleted account's own block list.

## Stack setup and betting

| Moment | Player interface | Host interface |
| --- | --- | --- |
| Set up poker | See current stack, blinds and starting stack before marking ready. | Use **Chips** to set the default for newly funded players and edit selected members' stacks. Show previous balance, signed change and new balance. Require a reason for manual changes and a review for bulk changes. Reset chips restores every funded member to the default stack. |
| Between hands | See award or refund and tap the balance for ledger rows. A zero stack shows “Ask the host for chips” next to the balance. | Assign chips or apply a correction from the lobby. Disable the action during a hand and show when it becomes available again. Reset chips is refused during a hand: the hand's starting stacks are already pinned, so the host ends the hand first, then resets. |
| Facing a wager | Keep **Fold**, **Call 30** and **Raise** visible when legal. **Call 30** is the additional amount paid. Explain if calling uses the entire stack. Use **Check** when no chips are due. | Receives the same gameplay controls on their turn. Stack management remains unavailable while the hand is active. |
| Entering a bet | **Raise** or **Bet** opens a sheet with a numeric input, permitted min/max, and suggested amounts. Preview **Raise to 120**, **Adds 90**, and **Stack after 620**. Only legal values can submit. Show a deliberate confirmation for an all-in. | Same. |
| Sending and reconnecting | Show **Sending…** while a wager is in flight. Disable duplicate taps and retain the request ID. During reconnect, keep the last committed display, mark it stale, and disable actions. | If the local host is unreachable, keep the table visible with **Waiting for host**. Reconnect resumes the last committed turn. |
| Rejecting a stale wager | Show **The table changed** with refreshed pot, turn and legal actions. Keep the draft amount when still legal and require a fresh deliberate submission. | Same. |
| Settlement | Show each awarded pot, winner, contribution and refund. The result links to the hand and chip history. | Same. |

## Playing a hand

The table shows one primary game area and a stable action area. On a phone, a full-bleed felt holds the seats and the centre, and the player's cards and available actions are pinned below it above the bottom safe area; there is no bottom bar during a hand. On larger screens, use a side panel for seats, standings or recent actions while keeping the board and controls centered.

```text
┌──────────────────────────────────┐
│ ←  Hold’em                   ⋮   │
│    Hand 12 · flop                │
│░░░░░░░░░░░░░ (S) ░░░░░░░░░░░░░░░░│
│░░ (P) ░░░░ ▶ To act ░░░░░░ (J) ░░│
│░░ 🂠2 30 ░░ POT 180 ░░░ ✕ Folded ░│
│░░░░░░░░ 7♣ K♦ 2♠ ░░░░░░░░░░░░░░░░│
│░░░ (M) ░░░░░░░░░░░░░░░░░ (L)D ░░░│
│ You · 760 · bet 0            🂠2  │
│         A♣      A♦               │
│ [Fold] [Call 30]  Waiting for Sam ⓘ│
└──────────────────────────────────┘
```

- **Seats** show an avatar and one row of tags. State is text plus shape, never colour alone: **▶ To act** with a solid ring, **✕ Folded** with a dashed, dimmed avatar, **All-in** with a double ring, **Away** with a dotted ring, and a D disc for the dealer. Seat labels for screen readers carry the same state, count and bet. Tapping a seat opens a game-aware details sheet.
- **Out of turn**, action buttons are disabled and the help text names who is acting.
- **Help text** beside a button stays small, and tapping it opens a sheet with the full explanation.
- **Texas Hold’em** centers the community board and pot. Expand side pots to show amount and eligibility. Show each player's bet on the felt.
- **Hearts** uses a selection fan for the pass and enables **Pass** at exactly three cards. Unplayable cards are dimmed and struck through, the playable ones outlined; tapping an unplayable card explains why. Show cumulative points between hands.
- **Big Two** lets players select a combination, review its type and submit it or pass. Keep the last combination and its owner visible until the lead resets, and announce the reset.
- **Euchre** uses a contextual trump prompt with the upcard, a dealer-discard step, a confirmation for going alone, and calls out the left bower where it is played. When the table allows defending alone and the maker goes alone, each defender in turn sees **Defend alone** or **Play with partner**; anyone sitting out sees why. Show teammate, trick counts and score.
- **13-card hands** stack into a fan. When an exposed strip is under 48dp, the fan uses drag-to-select: press and slide across, every card crossed takes the first card's new state, and a loupe shows the card under the finger. Each card is also a checkbox for keyboard and screen-reader users.
- **Hold to peek** keeps your cards face down until pressed; it defaults on for Nearby tables. With a screen reader on, the cards are announced by name and stay face down on screen.

A member with no authenticated activity for 60 seconds is shown **Away** (dotted ring, "Away" seat tag); any authenticated activity clears Away at once. Away also drives leadership and seating (#87): while the owner is Away a connected member is the acting leader, an Away rail member does not hold a hand start, and the owner retakes the lead the moment they act again. Away still does not retire, unseat or skip the member, and a stale presence sweep never marks a member who has just acted.

Show a compact turn indicator with a player name and optional timer only when the table enforces one. A timeout only acts on the hand and turn it was scheduled for. If someone has already played, a late or repeated delivery has no effect. When a timer does expire, the table plays the game's automatic action for that seat: Hold'em checks if free, else folds; Hearts and Big Two play the lowest legal card when playing, or pass; Euchre passes when bidding (and declines to go or defend alone), or plays the lowest legal card when playing. The Hearts three-card passing-phase fallback and the Euchre dealer discard after an order-up are pinned with their modules (#76, #78). Screen-reader announcements include turn changes and completed actions. Card accessibility names include rank and suit. Keyboard users can select cards, edit amounts and submit from focused controls. Card selection, eligibility, trump, wager errors and connection states need text or symbols alongside color. Respect reduced motion and preserve visible state after rotation or resize.

## Visual direction

Follow [UI design](ui-design.md) and its [mockups](ui-mockups/index.html): Google Material 3 with Light, Dark and Auto appearance, tonal surfaces and a blue primary accent. The table is a full-bleed green felt with no border, rim or table outline, and minimal text on it. Give cards clear ranks and suit symbols and use consistent alignment for chip amounts. Use one sans-serif family with tabular numerals for stacks, bets and scores. Reserve strong emphasis for the current turn and the primary action. Keep animation brief and tied to a move, deal or confirmed settlement. Avoid casino imagery, ornamental frames and celebratory effects that interrupt play.

Build the Flutter shell around **Home**, **Table** and **History**, with Settings from the Home header. Reuse common seat, card, fan, action-sheet and status components. Keep game-specific choices in the table content and keep host configuration in sheets or a desktop side panel. Test the layout with long names, large text, one-handed touch, keyboard navigation and reduced motion.
