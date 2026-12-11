# Errors

Errors are Connect errors: an HTTP status, a Connect code, a human-readable
message, and a JSON body with the same information plus structured details.
The body is always JSON, even when the request was binary protobuf.

```json
{
  "code": "invalid_argument",
  "message": "invalid JSON request",
  "details": [
    {
      "type": "dekki.card.v1.ErrorInfo",
      "value": "<base64url-no-pad protobuf encoding of ErrorInfo>"
    }
  ]
}
```

`details[].value` is the binary encoding of a
`dekki.card.v1.ErrorInfo`, base64-encoded without padding
(`STANDARD_NO_PAD`). Decode it to get the machine-readable reason — key
on that, not on the message string. The TypeScript starter client does
exactly this in `dekkiErrorFromResponse`
([`clients/ts/src/client.ts`](../../clients/ts/src/client.ts)).

## The `ErrorInfo` detail

```proto
message ErrorInfo {
  ErrorReason reason = 1;
  string domain = 2;              // always "dekki.card.v1"
  map<string, string> metadata = 3;
}
```

`metadata` always contains `method`, the RPC name the failure belongs
to. Other keys depend on the failure:

| Metadata key | Present when | Meaning |
| --- | --- | --- |
| `method` | Always | The RPC name, e.g. `ApplyCommand`. |
| `current_version` | Stale-version refusals | The session's current `state_version`; refetch from here. |
| `name_kind` | Invalid-name refusals | Which name failed: `display_name` or `table_title`. |
| `name_reason` | Invalid-name refusals | Why: e.g. `too_long`, `blocked_word`, `confusable`. |

Request-level failures (bad protocol version, undecodable body,
unsupported media type, unencodable response) carry `reason`
`ERROR_REASON_UNSPECIFIED` with `method` in the metadata — the same shape
as service failures.

## Codes

| Connect code | HTTP | `ErrorReason` | Meaning |
| --- | --- | --- | --- |
| `invalid_argument` | 400 | `UNSPECIFIED` | Malformed request: bad encoding, bad enum value, a required field missing (for example a missing report reason), a name that fails validation (`INVALID_NAME`), or a bulk batch over 100 adjustments. |
| `unauthenticated` | 401 | `NOT_AUTHORIZED` | Missing, expired or unverifiable credential. Also the answer for any auth failure — the service never distinguishes "no credential" from "bad credential". |
| `not_found` | 404 | `UNSPECIFIED` | Unknown session, hand or member. |
| `permission_denied` | 403 | `NOT_AUTHORIZED` | Non-member, or a member attempting a host- or owner-only action. A join refused by a member block (#71) is also `permission_denied`, with reason `BLOCKED_MEMBER`. |
| `failed_precondition` | 400 | `UNSPECIFIED` (or `INVALID_PHASE` / `AUTHORITY_UNAVAILABLE` for domain refusals) | The command processor refused the request; nothing was written. The domain reason says why: not your turn, illegal card, illegal wager, invalid phase, invite inactive, host unavailable. A receipt older than the 24-hour retention window also lands here — reconcile and send a fresh request ID. |
| `aborted` | 409 | `STALE_VERSION` | Version conflict or transaction contention. The client refetches, then either retries the exact request unchanged (same request ID and payload, to recover a lost receipt) or submits a refreshed command under a new request ID. |
| `already_exists` | 409 | `IDEMPOTENCY_CONFLICT` | A request ID reused with a different payload, or a unique secondary-index key already held by another table. |
| `unavailable` | 503 | `AUTHORITY_UNAVAILABLE` | The store is unavailable, contention exhausted the retries, or the authority is unreachable. The outcome is unknown — retry the exact request. |
| `resource_exhausted` | 429 | `RATE_LIMITED` | A rate-limit counter exceeded its window cap (see [invites](invites.md)). |
| `out_of_range` | 400 | `UNSPECIFIED` | A value outside its allowed range. |
| `unimplemented` | 501 | `UNSPECIFIED` | An RPC this slice does not implement yet. |

## `ErrorReason` values

| Reason | Typical code | Meaning |
| --- | --- | --- |
| `UNSPECIFIED` | varies | No specific reason. |
| `STALE_VERSION` | `aborted` | `expected_state_version` is behind the session. `metadata.current_version` names the version to refetch from. |
| `NOT_YOUR_TURN` | `failed_precondition` | The acting member is not the player whose turn it is. |
| `ILLEGAL_CARD` | `failed_precondition` | The card(s) cannot legally be played from this hand. |
| `INVITE_INACTIVE` | `failed_precondition` | The invite code is not the session's active code: expired, rotated, or wrong. A counted failure still presents as this reason — only a lockout presents as `RATE_LIMITED`. |
| `RATE_LIMITED` | `resource_exhausted` | A rate limit was hit. Retry only after the window passes. |
| `INVALID_PHASE` | `failed_precondition` | The action is not legal in the session's current phase (for example a host adjustment during a hand, or archiving mid-hand). |
| `NOT_AUTHORIZED` | `permission_denied` / `unauthenticated` | The caller lacks permission. |
| `IDEMPOTENCY_CONFLICT` | `already_exists` | Request-ID reuse with a different payload. |
| `ILLEGAL_WAGER` | `failed_precondition` | The wager is outside the legal range for the current action. |
| `AUTHORITY_UNAVAILABLE` | `unavailable` | The authority is unreachable; the outcome is unknown. |
| `INVALID_NAME` | `invalid_argument` | A display name or table title failed name validation. The specific failure is in `metadata.name_reason`. |
| `BLOCKED_MEMBER` | `permission_denied` | A join was refused because a block stands between the joiner and a member of the table (#71). The direction is never revealed. |

## How to handle them

- `unauthenticated`: re-authenticate (refresh the ID token) and retry.
  Never log the token.
- `aborted` with `STALE_VERSION`: refetch with `GetSession` or
  `ReadEvents`, revalidate the intent against the fresh state, and either
  retry the exact request unchanged (same request ID and payload) or send
  a refreshed command under a new request ID. Never retry a conflicted
  command under its original request ID with a changed payload.
- `failed_precondition` with `INVALID_PHASE`, `NOT_YOUR_TURN`,
  `ILLEGAL_CARD` or `ILLEGAL_WAGER`: the intent is wrong for the current
  state — show the player why, do not retry.
- `already_exists` with `IDEMPOTENCY_CONFLICT`: the request ID was
  already used for a different intent — generate a fresh ID.
- `unavailable`: the outcome is unknown — retry the exact request
  (same request ID, same payload).
- `resource_exhausted`: back off until the window passes; see
  [invites](invites.md) for the invite limits.
- `unimplemented`: the RPC is not live yet — do not retry on a timer;
  check the [changelog](compatibility.md#changelog).

Domain errors never expose private state: a view for a non-member is
refused outright rather than returning a redacted session, and error
messages never contain cards, codes or credentials.
