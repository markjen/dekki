# Permissions

Every view and every command is authorized against the caller's
principal. A client can never act as another member: the machine resolves
the actor from the authenticated principal, and only the two variants
that name a *target* member — moving a seat and removing a member —
carry a member ID.

## Roles

| Role | Who | How it is decided |
| --- | --- | --- |
| **Owner** | The member who created the table | Fixed at creation; recorded as `owner_member_id` in the session view. |
| **Acting leader** | The member currently leading the table | The owner whenever connected; otherwise a random connected member. Recomputed on every connect and disconnect, in the same transaction that updates presence. |
| **Member** | Any joined member | Membership is created by joining under an active invite and is tied to the principal. |
| **Rail** | A member with no seat | Seat numbers are mutable; a member on the rail may watch where permitted. |
| **Retired member** | A member removed by the owner, or who left mid-hand | No seat, no live views, stack frozen. A retired member keeps access to the history of tables they belonged to. |

Leadership is not a rank the owner hands out: the owner leads whenever
connected, and a random connected member leads otherwise. Every host
command is re-checked against the current leader when it commits — a
command drafted by a replaced leader, or drafted before a hand started,
has no effect.

## What each role may do

| Action | RPC / command | Who |
| --- | --- | --- |
| Create a table | `CreateSession` | Any authenticated principal (guest or account). The creator becomes owner and sole member. |
| Resolve an invite | `ResolveInvite` | Any authenticated principal. |
| Join a table | `JoinSession` | Any authenticated principal presenting the active invite code. Joining creates membership and never confers host privileges or access to an existing member's seat. |
| Read the catalog | `GetRuleCatalog` | No authentication required; no membership required. |
| Read a session | `GetSession` | Members only. Non-members get `PERMISSION_DENIED`. |
| Read events | `ReadEvents` | Members only, filtered to what the viewer may see. |
| Select a game | `ApplyCommand` → `select_game` | Acting leader, between hands. |
| Move a member / rail | `ApplyCommand` → `set_seat` | Acting leader, except that a seated member may move themselves to the rail (stand up) between hands. Seats are pinned during a hand. |
| Mark ready | `ApplyCommand` → `set_ready` | Any member, for themselves. A lobby signal only; it never gates a hand start. |
| Start a hand | `ApplyCommand` → `start_hand` | Acting leader. A hand never starts while a connected rail member waits for an open seat. |
| End a hand | `ApplyCommand` → `end_hand` | Acting leader. A finished hand settles (its winner is credited one run point); an unfinished hand aborts (void, no winner) and the next hand can start. |
| Adjust a stack | `ApplyCommand` → `adjust_stack` | Acting leader, between hands. |
| Bulk-adjust stacks | `ApplyCommand` → `bulk_adjust_stack` | Acting leader, between hands; atomic or refused as a whole. |
| Set the default stack | `ApplyCommand` → `set_default_stack` | Acting leader, between hands; moves no chips. |
| Reset chips | `ApplyCommand` → `reset_chips` | Acting leader, between hands only since #288 (refused mid-hand: the hand's starting stacks are already pinned). Restores every funded member's stack to the default stack; members with no entries stay at 0. Refused when no default stack is set. |
| Move the deal | `ApplyCommand` → `move_deal` | Acting leader, always available in any phase. Moves the dealer button to the given flow seat. |
| Set Euchre config | `ApplyCommand` → `set_euchre_config` | Session owner or acting leader, between hands only (#42). Sets the Euchre variant options (stick-the-dealer vs. redeal, defending alone) for the next hand; the hand in progress keeps the config it was dealt under. |
| Set Big Two config | `ApplyCommand` → `set_big_two_config` | Session owner or acting leader, between hands only (#550). Sets the Big Two variant options (`three_diamonds_every_hand`, `stop_on_first_out`) for the next hand; the hand in progress keeps the config it was dealt under. |
| Set turn timer | `ApplyCommand` → `set_turn_timer` | Session owner or acting leader, between hands only (#581). Off by default; off, or 15, 30, 60 or 120 seconds per turn. The hand in progress keeps the timer it was dealt under, and a change takes effect at the next deal. |
| Add a computer seat | `ApplyCommand` → `add_computer_seat` | Acting leader, between hands only (#1563, #1564). Fills an empty seat with a computer player; refused for Hold'em and for an occupied or out-of-range seat. |
| Remove a computer seat | `ApplyCommand` → `remove_computer_seat` | Acting leader, between hands only (#1563, #1564). Empties a seat held by a computer player. |
| Play a turn | `ApplyCommand` → `act` | The member whose turn it is, in the active hand. |
| Rotate the invite | `ApplyCommand` → `rotate_invite` | **Owner only.** |
| Archive the table | `ApplyCommand` → `archive` | **Owner only**, between hands. |
| Restore the table | `ApplyCommand` → `restore` | **Owner only.** Reopens with a fresh invite epoch. |
| Remove a member | `ApplyCommand` → `remove_member` | **Owner only**, between hands. The removed member becomes retired; rejoining needs a fresh invite and a new ID. |
| Leave | `ApplyCommand` → `leave_session` | Any member. Leaves now if idle, or retires when the current hand ends. |
| Report a name | `ReportName` | Any member. Reports carry no game state. |
| Block / unblock a member | `BlockMember`, `UnblockMember` | Any active member, targeting a member of the same table (who may already have left or been removed). Per-account; never visible to the blocked member. |
| Read history | `ListHands`, `GetHand`, `ListChipEntries` | Members, including retired members, for tables they belonged to. |

A non-member attempting a member action, or a member attempting a
leader- or owner-only action, gets `PERMISSION_DENIED` /
`NOT_AUTHORIZED`. Host commands from a replaced leader are refused at
commit time, not at draft time.

## What a view reveals

Views are filtered by the viewer's membership and by the game rules:

- The join code is visible only to the owner (members with
  invite-management permission); every other viewer sees it empty.
- A viewer sees their own dealt cards, public plays, the board, and
  rule-authorized showdown cards. Folded cards, burns and undealt order
  stay restricted, including when a hand ends.
- Other seats' hands and the faces of won tricks are never included in a
  Hearts view; hand sizes are counts only, never faces.
- The chip ledger names the acting leader for host adjustments, so the
  history still names the leader after a leadership transfer; system
  settlement awards name no actor.
- Membership alone cannot reveal other private data. The same visibility
  function serves live views and replays.

Deleting an account retires every membership (stacks frozen, so chips
stay conserved), replaces the display name with the fixed `Deleted
player` tombstone, and deletes the account index entry and credentials
only after every table-side retirement has committed (the cross-table
ordering pinned by [PrivacyData](../../spec/PrivacyData.tla), #70).
Deleting a member seated in a hand in progress waits for the hand to
settle, and deleting an owner's account archives their tables until an
ownership-transfer flow exists.
See [`docs/privacy-data.md`](../privacy-data.md).
