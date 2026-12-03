# Cursors and snapshots

Sessions are event-sourced. Clients keep a local view by reading the
event log after a cursor, and recover by fetching a snapshot when the
cursor has fallen out of the retained log. Events may be delivered more
than once; clients apply each cursor once.

## Reading events

```
POST /dekki.card.v1.CardTableService/ReadEvents
{"sessionId": "…", "afterCursor": "0", "limit": 100}
```

| Field | Meaning |
| --- | --- |
| `session_id` | The session to read. |
| `after_cursor` | Read events strictly after this cursor. `0` reads from the start. |
| `limit` | Page size. Default 100, maximum 500; larger values are clamped by the server. |

The response:

| Field | Meaning |
| --- | --- |
| `events` | The events in cursor order. Each carries its own `cursor` and the `state_version` it committed at. |
| `next_cursor` | The cursor to pass as `after_cursor` next. |
| `has_more` | Another page follows; keep reading without waiting. |
| `reset_snapshot` | Present when the cursor is older than the retained log: replace local state with this snapshot and resume from its cursor. |
| `head_view` | Present when an advancing page reaches the current head: the authorized view at the head. |

Cursors are monotonic and bounded by committed durable state. Ordered
events may be delivered more than once — apply each cursor once and skip
duplicates. Hidden events project to redacted records or advance the
cursor without a visible payload; never assume a cursor gap is a missing
event.

## Cursor reset

The hot event log is bounded. A cursor older than it gets a fresh
authorized snapshot instead of events: the response carries
`reset_snapshot` (a full `SessionView`) and no events. Replace local
state with the snapshot and resume reading from the snapshot's
`event_cursor`. This is the normal recovery path after a long disconnect
— not an error.

A reconnect fetches a filtered snapshot, then resumes reading after its
cursor. The same rule applies when switching transports (LAN to Nearby):
reconnect with the same table identity, request key and last applied
event cursor.

## Snapshots

`GetSession` returns the authorized view of the session head: state
version, event cursor, authority epoch, members, selected rules and the
active hand, filtered to what the caller may see. It is the snapshot to
use after a reset, after a stale-version refusal, and on first load.
`ApplyCommand` also returns a fresh authorized view with every receipt.

## Pagination

The list RPCs (`ListMySessions`, `ListHands`, `GetHand`,
`ListChipEntries`) page with an opaque `page_token`, not a cursor:

| Field | Meaning |
| --- | --- |
| `page_size` | Default 50, maximum 100; larger values are clamped by the server. |
| `next_page_token` | Empty on the last page; pass it as `page_token` for the next page. |

`ListMySessions` returns the caller's tables in session-ID order.
Its page can be shorter than `page_size` when stale index entries were
skipped; keep paging until `next_page_token` is empty. Hand summaries and chip rows are derived at read time from the
committed per-table event log.

## Polling

There is no streaming endpoint yet — clients poll `ReadEvents`. The
Dart read client defaults to 1 second while waiting for opponents,
2 seconds during play and 10 seconds in the lobby; a failed read retries
after 2 seconds plus up to 1 second of jitter. All five durations are
configurable. The TypeScript starter client polls every 500 ms by
default (`pollEvents` in
[`clients/ts/src/client.ts`](../../clients/ts/src/client.ts)) and
resolves with the last cursor seen, so a caller can resume with
`afterCursor` after a restart instead of replaying from zero. Poll only
while a table is visible, and prefer a compact table-head read on an
empty poll.

```ts
const lastCursor = await dekki.pollEvents(session.sessionId, {
  afterCursor: 0n,
  intervalMs: 500,
  onEvent: (event) => {
    // Apply each event once, in cursor order.
  },
  onReset: (snapshot) => {
    // Replace local state with the snapshot before receiving later events.
  },
});
```
