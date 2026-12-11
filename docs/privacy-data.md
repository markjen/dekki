# Data retention, erasure and account deletion policy

> **Status: Proposed — needs owner confirmation.** The retention periods
> marked **Proposed** below are defaults proposed in
> [#70](https://github.com/markjen/dekki/issues/70); they are not settled
> until the owner confirms them (see
> [Open decisions](#7-open-decisions-and-dependencies)). The 24-hour
> receipt window and the 90-day invite expiry are already pinned in code
> and in [Architecture](architecture.md) and are marked **Settled**. This
> document is the design that [#97](https://github.com/markjen/dekki/issues/97)
> implements against; it is not itself the implementation. The user-facing
> privacy policy in [legal/privacy.md](legal/privacy.md) (#44) defers its
> retention and deletion statements to this policy and stays consistent
> with it: it promises deletion in the app and on the web deletion page,
> with credentials and personal identifiers removed and table integrity
> preserved for other players, which is exactly what §3 pins down.

## 1. What each store area holds

The storage areas are defined in [Architecture](architecture.md); this
table adds what personal data each one holds.

| Store area | Contents | Personal data |
| --- | --- | --- |
| Tables and heads | Table metadata, authorization state, compact in-progress snapshot, state version, event cursor | Display names, seat/rail state, roles (member, acting leader, owner) |
| Per-table events and receipts (hot log) | Ordered bounded event batches, internal audit payloads, deduplication receipts | Member IDs in events; request IDs scoped to the authenticated principal |
| Hand and chip history (hand archive) | Per-hand summaries and events, chip ledger entries keyed by table/member | Member IDs, display names as recorded at the time, chip balances |
| Audit deck and salt | Restricted audit storage: the exact ordered deck (`DeckShuffled`), the per-hand salt, and the salted commitment over canonical deck bytes | None directly; keyed by hand, not by player. Only the commitment may be published |
| Account table index | Per-user membership references, latest activity, recent resumable tables | Account/guest IDs, membership references |
| Invite index | Normalized code HMACs under the invite KMS key; recoverable codes encrypted under a separate KMS key | None; codes are table credentials, excluded from logs and analytics |
| Identity Platform credentials | Account identifiers and provider profile metadata (for example email address or provider subject ID); anonymous guest credentials | Account identifiers and provider metadata |
| Crash logs and redacted operational logs | Redacted logs and crash reports used to keep the service reliable | None by design: private hand cards, invite secrets and raw authentication tokens are redacted before logging |
| Local host device (SQLite) | The local table's durable event log, head, receipts and hand archive, plus the local principal and reconnect credential in secure device storage | The same member and history data as the cloud areas, for that table only |

## 2. Retention per area

"Life of the table" means the table exists, including while archived;
archived tables retain authorized history, and restoring a table
re-enables play with a fresh invite. There is currently no
table-deletion mechanism; if one is added later it must define what
happens to the hand archive and audit records in this document first.

| Store area | Retention | Status |
| --- | --- | --- |
| Deduplication receipts | 24 hours after commit; a receipt older than `RECEIPT_RETENTION_MS` is refused as expired and the client reconciles and submits a new intent with a fresh ID | **Settled** — `crates/table/src/command/mod.rs`, Architecture |
| Hot log (per-table events) | 90 days after the table's last activity, then event pages are archived to Cloud Storage with the hand index kept in Firestore; a cursor older than the hot log gets a fresh authorized snapshot (`Reset`) | **Proposed** |
| Hand archive and chip ledger | Life of the table; no TTL while the table exists | **Proposed** |
| Audit deck and salt | Life of the table, same as the hand archive; restricted to controlled audit access, never published, never included in exports, logs or crash traces | **Proposed** |
| Account table index | Deleted with the account on account deletion. Index entries for guests with no table activity in 12 months are pruned from the index; pruning the index never deletes memberships or history on tables | **Proposed** |
| Invite codes | 90 days after creation unless rotated sooner; rotation invalidates the old code immediately | **Settled** — Architecture |
| Invite KMS keys | Rotate at least annually; during rotation, lookups resolve against both the current and previous key versions until every invite indexed under the previous version has expired or been reindexed | **Settled** — Architecture |
| Identity Platform credentials | Deleted with the account on account deletion (after table-side retirement commits, §3) | **Proposed** |
| Crash logs and redacted operational logs | 30 days | **Proposed**; crash-reporting detail is owned by #101 |

## 3. What account deletion does

Deletion is per account, across every table the account is a member of.
It is a sequence of retirements, one per membership, following the
[#58](https://github.com/markjen/dekki/issues/58) retired-member
mechanics: a retired member has no seat, no further access to live
views, and rejoining requires a fresh invite and creates a new
membership with a new member ID. Deletion adds the erasure steps on top
of retirement:

1. **Retire every membership.** Each membership retires exactly as a
   leave/remove retires it. The stack is frozen, not deleted, so chip
   conservation holds across the deletion: ledger entries still replay
   to the frozen stacks, and other players' chip totals do not move.
2. **Replace the display name with a tombstone.** The member record's
   display name becomes the fixed string `Deleted player` at the moment
   deletion completes for that membership. The tombstone is a fixed
   string, never user-supplied, so it needs no name-safety review (#71).
   Other players' history and replays render the tombstone where the
   name was.
3. **Delete the account index entry and the credentials.** The
   per-user membership references, latest activity and resumable-table
   list are removed from the account table index, the account's own
   block list is cleared (#71; entries naming the deleted account in
   other players' block lists are inert and stay, since a deleted
   account can never join), and the Identity
   Platform user is deleted. The Identity Platform deletion happens
   **after** the table-side retirement commits, in that order, so a
   retry or crash between the two steps can resume from the committed
   retirement instead of leaving tables pointing at a deleted account.
4. **Keep ledger and hand records under an opaque member ID.** Hand
   summaries, hand events and chip ledger entries stay intact, keyed by
   the retired member ID. The member ID is opaque: it no longer resolves
   to a name, an account, or a credential. This is what keeps other
   players' history and chip conservation intact.
5. **No rejoin under the old identity.** A deleted account can never
   regain its memberships. Returning requires a new account (a new
   principal), a fresh invite, and a new member ID; the old member ID
   stays retired forever.

The `DeleteAccount` RPC (#97) is idempotent under retry: it is a
command like any other, so a retry after a lost response replays the
committed receipt under the same request ID instead of retiring twice.
The UI (in-app Settings and the web deletion page) requires an explicit
confirmation before the RPC is sent.

### Owner deletion

An owner cannot delete while owning a non-archived table: [user
flows](user-flows.md) pins that an owner keeps their membership until
an ownership-transfer flow exists. Until that flow exists, deleting an
owner's account **archives each table they own**: play ends, the table
keeps its authorized history, and it cannot be restored without a new
owner. Ownership transfer, when it lands, becomes the preferred path
(transfer first, then delete as a non-owner). The
[Membership](../spec/Membership.tla) model refuses owner deletion
while the owner owns the table; the archive-on-owner-delete step is
outside that model and is covered by the table-archive semantics and
by #97's tests.

## 4. Deletion racing an in-progress hand

Deletion **waits for the hand to settle**. The model extension in
[Membership](../spec/Membership.tla) (`RequestDelete`,
`DeletionDefersWhilePlaying`, checked by TLC) pins this:

- A deletion requested while the member is seated in a hand in
  progress is recorded as pending; the member goes Away (as a
  mid-hand leave does) and cannot act, and deletion completes when the
  hand settles (`End`), in the same step that retires the leaving
  members. The name is tombstoned at completion, not at request time,
  so the in-progress hand still names its participants.
- A member on the rail, or any member between hands, completes
  immediately: there is no seat to disturb and no hand to wait for.
- A player who wants deletion to settle sooner forfeits through the
  game's own fold/timeout path; the model does not add a second
  forfeit action, and per-game forfeit semantics belong to the game
  modules. Once the hand settles for any reason, the pending deletion
  completes.
- The alternative
  [MembershipDeleteMidHand](../spec/alternatives/MembershipDeleteMidHand.cfg)
  retires a seated member the moment deletion is requested. TLC
  rejects it: it breaks `SeatsPinned`, moving a seat during a hand.
  That is why the wait is the built design, not the immediate
  retirement.

Chips are conserved across the race in both cases: retirement freezes
the stack, and settlement of the in-progress hand pays out through
the ledger before the pending deletion completes.

Deletion spans every table the account is a member of, not just one:
the cross-table sequence — retire per table as each hand settles, and
remove the account index entry and credentials only after every
retirement has committed — is pinned by
[PrivacyData](../spec/PrivacyData.tla) (`AccountDeletionOrdered`,
`DeletionDefersWhilePlaying`, checked by TLC). Its alternative
[PrivacyDataEarlyCreds](../spec/alternatives/PrivacyDataEarlyCreds.cfg)
completes after the first table retires; TLC rejects it, which is why
the index and credentials wait for all tables.

## 5. Export and deletion requests

- **Where to request.** A signed-in player requests deletion from
  Settings in the app, or from the data deletion page on the info
  site; the web page authenticates the request by sign-in, as Google
  Play requires. The request flow, confirmation UI and wiring are
  #97's implementation work; this policy fixes what the request must
  do once made.
- **What an export contains.** On request, the player receives their
  account profile, their membership list, the hand history of hands
  they participated in, and their chip ledger entries, as a download.
  Other players' private data is excluded under the same visibility
  rules as live views and replays: folded cards, burns and undealt
  order stay restricted, and audit deck order and salt are never
  exported.
- **Timing.** There is no separate retention window for deletion
  itself: retirement commits as soon as the last in-progress hand
  settles, and the account index entry and credentials are deleted in
  the same request flow, after the retirement commits. A request is
  never left half-done with tables pointing at a deleted account.
- **Guest data on a device.** Guest data can be cleared from
  Settings (#97). Clearing removes the local guest principal and
  reconnect credential and the device's own projections. Tables hosted
  on the device keep their durable log, so other members' history on
  those tables is intact; the clearing guest's own memberships on
  those tables retire as in §3. Clearing guest data is device-local
  and does not reach into other devices' local stores.

## 6. Local-table data on the host device

Local (LAN / Nearby) tables store their state on the host device in
SQLite and do not send hands or metadata to Dekki cloud servers
unless a cloud feature is explicitly used. Retention on the host is
the host's: the durable log, head, receipts and hand archive stay on
the device until the host deletes the table or clears guest data (§5).
A local table has no cloud copy to erase, and account deletion of a
cloud account does not erase a local table hosted on the player's own
device; the player's memberships on that local table retire as in §3
when the host applies the deletion locally. The host's reconnect
credential and local principal live in secure device storage and are
removed when guest data is cleared.

## 7. Open decisions and dependencies

- **Owner confirmation needed — retention periods.** Every period
  marked **Proposed** in §2 (hot log 90 days, hand archive and audit
  records for the life of the table, account-index pruning after 12
  months of guest inactivity, credentials deleted with the account,
  crash logs 30 days) awaits the owner's decision. Until confirmed,
  #70 stays open; this document records the proposals, not settled
  values.
- **Member removal RPC — re-checked against landed PR #225.** PR #225
  merged after this policy was written; the landed mechanics match what
  the policy assumed: removal is owner-only
  (`Capability::RemoveMember`; a non-owner, or the owner removing
  themself, gets `PermissionDenied`), refused during a hand
  (`require_idle`; `FailedPrecondition`), `retire()` touches no ledger
  entry so the stack stays frozen, and `retired_at` records the invite
  epoch so rejoining needs a fresh invite and creates a new member ID
  (the service test rejoins as a new `MemberId`). No policy change was
  needed.
- **Crash-reporting detail is owned by #101.** The 30-day crash-log
  proposal here is a placeholder until #101 pins what crash data is
  collected.
- **Table deletion does not exist yet.** §2 assumes tables live until
  archived; a future table-delete mechanism must define archive and
  audit destruction here before it ships.
- **Live-store scope.** This policy covers the live stores Dekki
  controls. If a backup or point-in-time recovery copy is enabled
  later, its retention must be documented here before it ships; no
  such copy is asserted to exist today.
- **Implementation is #97.** It builds the `DeleteAccount` RPC, the
  Settings UI, and the web deletion page against this policy, the
  [Membership](../spec/Membership.tla) model, and the
  [PrivacyData](../spec/PrivacyData.tla) model for the cross-table
  retirement sequence and the all-tables-committed ordering, including
  the end-to-end staging test: create, play, delete, then other players'
  history still renders with the tombstone name.
