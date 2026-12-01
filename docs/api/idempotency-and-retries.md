# Idempotency and retries

Every mutation is idempotent on a request ID, and every mutation commits
atomically against one table revision. The rules below are the whole
retry contract; they hold on cloud and local transports alike.

## Request IDs

- Every mutating RPC takes a `request_id`: `CreateSession`,
  `JoinSession`, `ApplyCommand` and `ReportName`.
- Scope: the ID is scoped to the authenticated principal and the
  operation (or table). Two principals may use the same ID string without
  colliding; one principal reusing an ID for a different intent collides.
- Generate a fresh ID per intent — a UUID is the usual choice. The
  starter clients generate one when the caller does not pass one
  (`newRequestId()` in
  [`clients/ts/src/client.ts`](../../clients/ts/src/client.ts)).
- The ID is bound to a canonical digest of the payload. Reusing an ID
  with a different payload is refused with `already_exists` /
  `IDEMPOTENCY_CONFLICT`.
- `CreateSession` and `JoinSession` have separate principal-scoped
  receipts and unique table/membership constraints, so a retried create
  cannot open a second table and a retried join cannot create a second
  membership.

## Receipts

A committed command writes its receipt in the same transaction as the
head, the events and the deduplication record — all or nothing. The
receipt stores the command digest and every precondition it committed
under (`expected_state_version`, `expected_turn_token`,
`authority_epoch`).

- **Exact retry replays the receipt.** A retry with the same request ID,
  the same payload and the same preconditions returns the original
  response — the same `committed_state_version` and
  `committed_event_cursor` — without committing anything twice. This is
  what a retry after a lost response recovers.
- **Receipt-first check.** The server checks the request ID *before* the
  expected version, so a retry after a lost response recovers the
  committed receipt even though the session has since moved on.
- **Receipts live 24 hours** (`RECEIPT_RETENTION_MS`). A retry after the
  receipt expires is refused with `failed_precondition`: reconcile the
  client's state against the server (refetch the session, replay events
  from the cursor) and submit a new intent with a fresh request ID.
- Transaction retries reuse the pre-generated IDs, time inputs and
  entropy, so a retried transaction cannot mint a second receipt. Never
  send notifications or trigger other side effects inside a retry
  callback.

## Retry rules

| Situation | What to do |
| --- | --- |
| Response lost (timeout, dropped connection) | Retry the **exact** request: same request ID, same payload, including the original `expected_state_version`. The server replays the receipt if the command committed, or commits it if it did not. |
| `aborted` / `STALE_VERSION` | Refetch (`GetSession` / `ReadEvents`). If the original intent still holds, retry the exact request unchanged to recover a possibly lost receipt; otherwise submit a **refreshed command under a new request ID**. |
| `unavailable` | The outcome is unknown. Retry the exact request. |
| Conflicted command (refused for a domain reason) | **Never** retry under the original request ID. Revalidate the intent against fresh state; if the player still wants to act, submit a new command with a new request ID. |
| `already_exists` / `IDEMPOTENCY_CONFLICT` | The ID was used for a different payload. Generate a fresh ID for the new intent. |
| Receipt expired (`failed_precondition`) | Reconcile, then submit a fresh intent with a fresh ID. |

In short: only a retry after a lost response reuses the original request
ID, and it must reuse the original payload unchanged. Everything else
gets a new ID.

## Turn tokens and timeouts

System timeout actions use stable IDs and the `expected_turn_token` in
`ApplyCommandRequest` (`0` means no turn-token check applies). Turn
tokens are per-hand sequence numbers starting at 1, so a real turn token
is never 0. A stale turn token is refused the same way as a stale
version: refetch, then retry exact or resubmit fresh. Late and duplicate
timer deliveries follow the same transaction rules as client commands.

## Polling and backoff

Reads are polls, not retries of mutations, and they follow their own
timing (see [cursors and snapshots](cursors-and-snapshots.md)). The Dart
read client polls every 1 second while waiting for opponents, 2 seconds
during play and 10 seconds in the lobby, and retries a failed read after
2 seconds plus up to 1 second of jitter. All five durations are
configurable on the client. The TypeScript starter client polls
`ReadEvents` every 500 ms by default. Poll only while a table is
visible, and prefer a compact table-head read on an empty poll.
