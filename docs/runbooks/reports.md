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
  The same rules run client-side for instant feedback.
- **Reporting is live:** `ReportName` files a report from the player
  details sheet or the lobby table menu (UI wiring lands with the lobby
  shell in #87; until then the RPC is callable and the email fallback in
  `docs/legal/support.md` stays available).
- **Removal is NOT live:** removing a member needs the membership model
  from #58 (still open). Until it lands, there is no in-product
  enforcement action — see [Actions](#actions) for what ops can do
  instead. Do not improvise a removal by editing the store.
- **Blocking is NOT live:** blocking a member (hiding them from Recent
  tables, refusing shared new tables) also depends on #58's membership
  model; its scope is pinned on #71 once #58 lands.
- **Durable storage is NOT live:** the queue is in process memory (see
  [Where reports live](#where-reports-live)). A Firestore-backed
  `ReportStore` is the follow-up, recorded on #71.

## What a report contains

| Field | Notes |
| --- | --- |
| `report_id` | Deterministic from reporter + request ID; retries share it. |
| `session_id` | The reported table. |
| `reported_member_id` | Empty when the table title was reported. |
| `reported_name` | The name as it read when filed (names can change after). |
| `reason` | `OFFENSIVE_NAME`, `IMPERSONATION`, `SPAM`, `OTHER`. |
| `detail` | Reporter free text, at most 500 characters. |
| `reporter` (log only) | Truncated hash of the reporter's subject, for correlation. The full subject stays in the in-memory queue for abuse handling. |

A report never contains game state: no cards, hands, stacks, invite
codes or tokens. The reporter's free text is untrusted user content —
it may contain personal information about a third party. Treat it as
confidential, do not paste it into public issues or chats, and do not
act on a claim in `detail` without checking the session.

## Where reports live

Each filed report is written as one structured log line:

```json
{"event": "report_filed", "report_id": "…", "session_id": "…", "table": "…", "reporter": "…", "reported_member_id": "1", "reported_name": "…", "reason": "REPORT_REASON_OFFENSIVE_NAME", "detail": "…"}
```

In Cloud Run, find them in Cloud Logging with
`jsonPayload.event="report_filed"`. That query **is** the ops queue for
the MVP: triage from the log lines, newest first. The service also
holds the reports in an in-memory queue (`MemoryReportStore`), which is
what makes retries idempotent and enforces the rate limit — but it is
lost on restart and has no admin read endpoint yet, so do not treat it
as the queue of record.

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

Available now (no #58):

- **Ask the table owner** to have the member change their name, via
  the support email flow. The owner can ask any member to rename; the
  service validates the new name.
- **Escalate to the owner (Mark)** when the name is illegal content,
  targets a real person, or the table owner is unresponsive.
- **Do not** edit the store, revoke an invite, or block a member by
  hand. Those paths do not exist yet and hand-editing breaks the
  invariants the store and the membership model rely on.

Once #58 lands (owner can remove a member between hands), the upheld
action becomes: owner removes the member, who retires and needs a fresh
invite to return. Update this section when that lands, including
whether removal or a rename is the default for an upheld name report.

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

- #58 — owner member removal; unblocks enforcement for upheld reports.
- #71 (durable `ReportStore`) — Firestore-backed queue with an admin
  read endpoint, replacing Cloud Logging as the queue of record.
- #87 — player details sheet and lobby table menu entries that call
  `ReportName`.
- Blocking scope — pinned on #71 once #58's membership model lands.
