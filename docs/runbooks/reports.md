# Name reports runbook

How to work the queue of reported display names and table titles (#71).
Display names and table names are user-generated content, covered by App
Store guideline 1.2 and Play policy; this queue is the MVP's moderation
intake for them.

## Status

- **Filtering is live:** the service validates every display name and
  table title on create (length, Unicode normalization, a confusables
  check, a blocklist). Rejected names return `invalid_argument` with
  `ErrorReason` `INVALID_NAME` and `name_kind` / `name_reason` metadata.
  The same rules run client-side for instant feedback (the create-table
  page validates the title and host name before sending).
- **Reporting is wired, pending the lobby shell (#87):** `ReportName`
  files a report from the player details sheet (a "Report name" entry
  in the table screen) and from the lobby table menu for the table
  title. `ReportNameSubmitter` (see
  `app/lib/features/table/report_name_submitter.dart`) is the handler
  the lobby shell passes to both screens once it hosts them. The report
  dialog collects a reason and optional detail.
- **Removal is live:** the owner can remove a member between hands
  (`RemoveMember`, #58, PR #225). The upheld action for a name report
  is now removal — see [Actions](#actions).
- **Blocking is live:** `BlockMember` / `UnblockMember` record a
  per-account block; see [Blocking](#blocking) below. The player
  details sheet carries the entry (`BlockMemberSubmitter` is the
  handler the lobby shell passes once it hosts the screen, #87).
- **Durable storage is live when configured:** with
  `DEKKI_REPORTS_FIRESTORE_PROJECT` set, the queue is Firestore (see
  [Where reports live](#where-reports-live)). Without it the server
  keeps the in-memory queue and Cloud Logging stays the queue of
  record.

## What a report contains

| Field | Notes |
| --- | --- |
| `report_id` | Deterministic from reporter + request ID; retries share it. |
| `session_id` | The reported table. |
| `reported_member_id` | Empty when the table title was reported. |
| `reported_name` | The name as it read when filed (names can change after). |
| `reason` | `OFFENSIVE_NAME`, `IMPERSONATION`, `SPAM`, `OTHER`. |
| `detail` | Reporter free text, at most 500 characters. |
| `reporter` (log only) | Truncated hash of the reporter's canonical identity (issuer, subject), for correlation. The full issuer and subject stay in the report store (Firestore `name_reports` when configured, else the in-memory queue) for abuse handling. |

A report never contains game state: no cards, hands, stacks, invite
codes or tokens. The reporter's free text is untrusted user content —
it may contain personal information about a third party. Treat it as
confidential, do not paste it into public issues or chats, and do not
act on a claim in `detail` without checking the session.

## Where reports live

### Firestore (configured servers)

With `DEKKI_REPORTS_FIRESTORE_PROJECT` set, reports are durable in the
`(default)` database of that project:

| Collection | Document | Contents |
| --- | --- | --- |
| `name_reports` | `{report_id}` | One report as filed: reporter issuer and subject, session, reported member (absent for a title report), reported name, reason (`REPORT_REASON_*`), detail, `created_ms` (zero-padded, newest first). |
| `name_report_rate_limits` | `{sha256(issuer, subject)}` | The reporter's filing timestamps in the rolling window. |

Triage from the Firestore console: `name_reports`, ordered by
`created_ms` descending (the automatic single-field index covers it;
no composite index is needed). The reporter's full issuer and subject
are stored here, as in the in-memory queue — together they are the
abuse-handling key, and the quota is per canonical `(issuer, subject)`
identity, so two issuers sharing a store never share one quota. These
collections are ops-only: do not paste a reporter's subject or free
text into public issues or chats.

### Cloud Logging (always on)

Each filed report is also written as one structured log line:

```json
{"event": "report_filed", "report_id": "…", "session_id": "…", "table": "…", "reporter": "…", "reported_member_id": "1", "reported_name": "…", "reason": "REPORT_REASON_OFFENSIVE_NAME", "detail": "…"}
```

In Cloud Run, find them in Cloud Logging with
`jsonPayload.event="report_filed"`. That query **is** the ops queue for
the MVP: triage from the log lines, newest first. When Firestore is
configured it is also what makes retries idempotent and enforces the
rate limit; without it the service keeps the reports in an in-memory
queue (`MemoryReportStore`) instead, which is lost on restart. Either
way there is no admin read endpoint yet, so do not treat the queue
itself as the queue of record.

## Abuse controls

- **Idempotency:** retrying with the same reporter and `request_id`
  returns the original `report_id` and stores nothing new.
- **Rate limit:** at most 10 reports per reporter per rolling hour.
  Further reports are refused with `resource_exhausted` until the
  window drains. A burst of rate-limited reports from one reporter hash
  is a signal of report spam, not of many bad names.
- **False reports:** a reporter hash with many upheld-against-them
  (not-upheld) reports is a candidate for follow-up with the reporter.
  There is no reporter ban action in the MVP; record the pattern on the
  issue and escalate to the owner.

### Key versions (v1 → v2)

Report IDs and rate-limit keys are versioned by the domain string
hashed into them, so a key change is visible in the code even though
both versions are 32 hex characters:

- **v1 (before #275):** `report_id` was the first 128 bits of
  SHA-256 over `dekki:report-name:v1`, the reporter's **subject** only,
  and the request ID; idempotency and the hourly quota were keyed by
  subject only.
- **v2 (#275, Dec 2, 2026):** `report_id` hashes the reporter's
  canonical `(issuer, subject)` identity instead
  (`dekki:report-name:v2`); the Firestore rate document ID hashes the
  same pair (`dekki:report-rate:v2`); the in-memory queue keys
  idempotency and quota the same way. Two issuers sharing a store stay
  separate, and a sign-in provider change keeps the same identity
  because the issuer is the Identity Platform project, not the
  provider.

**No durable v1 keys were ever deployed, so no migration is needed.**
Before #275 the only report store was the in-memory queue, which is
lost on restart; the Firestore adapter shipped with v2 keys from its
first version, and `DEKKI_REPORTS_FIRESTORE_PROJECT` is not set in any
deployed environment yet. `ReportDoc.reporter_issuer` still defaults
when absent, so a record written before the issuer was stored would
decode — defensive only, since no such Firestore record exists.

**Retry behavior across the transition:** a retry of a report filed
before the #275 deploy derives a different (v2) `report_id`, so the
store files it as a new report and returns the new ID instead of
replaying the original. If a duplicate pair shows up in triage, dedupe
by reporter identity, session, reported name, and reason. Rate-limit
windows also restart under the new v2 rate documents — a reporter
limited just before the deploy gets a fresh hour; that is one window,
and acceptable.

## Triage

Work newest first. For each report:

1. **Read the reported name.** Does it violate the name rules (blocked
   word, impersonation of `admin` / `dekki` / `support`, a mixed-script
   spoof)? The filter catches most of these at create time, so a
   reported name usually got through because the term is not on the
   blocklist yet, the name changed after creation, or the report is
   about conduct rather than the name itself.
2. **Check the session if you need context.** The `session_id` in the
   log line identifies the table. Do not use a report to go looking at
   a table's hands or cards — the report is about the name only.
3. **Decide:**
   - **Upheld** — the name violates the rules. Record the report ID,
     the name, and the decision in the tracking issue (or the ops log).
     Then take an action from [Actions](#actions).
   - **Not upheld** — the name is fine (a surname containing a blocked
     substring, a non-English name, a joke between friends). Record the
     decision so a repeat report for the same name is quick. If the
     filter blocked an innocent name, add it to `COMPACTED_EXCEPTIONS`
     (see [Blocklist maintenance](#blocklist-maintenance)).
   - **Needs more info** — the report is about conduct, not the name,
     or the detail is unclear. The MVP has no reporter follow-up
     channel; record it and, if it describes conduct, use the support
     email flow in `docs/legal/support.md`.
4. **Close the loop in the log:** the MVP has no per-report status
   field. Keep the decision in the tracking issue keyed by `report_id`.

Target: triage within one business day. A report naming a slur or an
impersonation of staff (`dekki`, `support`, `admin`) goes first.

## Actions

Available now:

- **Owner removes the member** — the upheld action for a name report.
  `RemoveMember` (#58, PR #225) lets the table owner remove a member
  between hands; the removed member retires and needs a fresh invite
  to return. Ask the table owner to remove the member, via the support
  email flow in `docs/legal/support.md`. A rename is the lighter
  alternative when the owner prefers it: the owner asks the member to
  change their name, and the service validates the new name.
- **Escalate to the owner (Mark)** when the name is illegal content,
  targets a real person, or the table owner is unresponsive.
- **Do not** edit the store, revoke an invite, or block a member by
  hand. Hand-editing breaks the invariants the store and the
  membership model rely on; blocking is the player's own
  `BlockMember` action, never an ops lever.

## Blocking

Blocking (#71) is per-account, not per-table, and is live. A player
blocks another member from the player details sheet
(`BlockMember` / `UnblockMember`); the blocked member may already have
left or been removed. A table with a blocked active member is hidden
from the blocker's Recent tables (`ListMySessions`), and neither side
can join a new table where the other is already a member — the join
answers `permission_denied` / `BLOCKED_MEMBER` without revealing the
direction. Blocking does not remove anyone from a table already in
progress, does not hide the blocked member from other players, and is
not visible to the blocked member. The semantics are modeled in
`spec/Membership.tla` (`Block` / `Unblock` / `BlockingRefused`);
account deletion clears the deleted account's own block list. Storage
is one keyed-index entry per (blocker, blocked) pair in the store's
`blocks` index (hashed keys; unblocking tombstones the entry). Ops do
not block or unblock on a player's behalf and do not hand-edit the
index: if a player asks, point them at the sheet entry.

## Blocklist maintenance

The lists live in `crates/service/src/safety/blocklist.rs` (server) and
are mirrored in `app/lib/features/lobby/report_name_validation.dart`
(client). Change both in the same PR, with tests on both sides.

- **Add a term** when a triaged report shows a word the filter missed.
  Add the plain lowercase form; the skeleton folds leetspeak and
  confusables automatically.
- **Add a `COMPACTED_EXCEPTIONS` entry** when the filter blocks an
  innocent word (a surname or place name containing a blocked term).
  Existing entries: `scunthorpe`, `dickens`, `dickinson`, `cockburn`.
- **Do not** add a term on a single unreviewed report. Two upheld
  reports, or one upheld report plus owner agreement, is the bar.
- **Reserved words** (`admin`, `dekki`, `support`, …) change only with
  owner agreement — they decide what counts as impersonation.

## Follow-ups

- Admin read endpoint for the report queue — the Firestore console
  query (or the Cloud Logging query) is the triage surface until one
  exists; neither queue has a read API yet.
- #87 — lobby shell: hosts the table screen (wiring the sheet's
  "Report name" entry to the `ReportName` transport) and adds the
  lobby table-menu entry. (PR #252.)
- Lobby shell (#87) hosting the table screen with the block handler
  wired, as with the report entry above.
