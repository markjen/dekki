# Invites

A table is joined by presenting its invite code. The code is an
admission credential: joining creates membership and never confers host
privileges or access to an existing member's seat.

> **Live.** `ResolveInvite` and `JoinSession` are implemented (#73):
> `CreateSession` mints a real code, `ResolveInvite` answers the
> table title for a live code, and `JoinSession` admits a second
> member. This page documents the behaviour the service implements.

## The code

- Random, case-insensitive, eight-character Crockford Base32, formatted
  as `ABCD-EFGH`.
- The eight characters carry 40 bits of entropy, so online guessing is
  the threat model — and the rate limit below is load-bearing.
- Codes expire **90 days** after creation unless rotated sooner.
- Rotation invalidates the old code immediately and starts a fresh code
  and a fresh rate-limit bucket at once.
- Restoring an archived table re-enables play with a fresh invite.
- A share sheet sends an HTTPS link that opens the app or web join
  screen (`/j/ABCD-EFGH` on `play.dekki.games`).

Codes and invite URLs are excluded from logs and analytics. The
recoverable code is encrypted under a dedicated Cloud KMS key with
envelope encryption; lookups use a unique HMAC index per active code,
keyed with a separate Cloud KMS key. Both keys rotate at least annually,
and only the table-service identity may use them.

## Rate limits

Two durable buckets, both rolling windows of failure timestamps plus a
lockout deadline, committed atomically with the session head:

| Bucket | Limit | Lockout |
| --- | --- | --- |
| Per code | At most **10 failed guesses per code per rolling hour** | **1 hour** |
| Per client IP | At most **50 failed guesses per IP per rolling hour** across all codes | **1 hour** |

Exceeding either limit locks the affected code (or IP) for one hour and
raises an alert. The alert is raised only after the lockout write
commits.

The client IP is the last entry of the `X-Forwarded-For` header:
Cloud Run appends the connecting IP to the end of the header, so the
last entry is the IP as seen by Cloud Run. A client can only prepend
entries, never forge or remove the trailing one — taking the first
entry would let an attacker pick a fresh bucket per guess
(security.md F-02). A header-less caller shares the `unknown`
bucket. The IP is never logged; the lockout alert names the bucket
by a truncated hash.

One decision settles each attempt: a lockout is checked before the code;
only the session's current unexpired code admits; a guess against a
rotated or expired code is refused inactive **without charging either
bucket**; every other well-formed guess charges both buckets.

## Invite errors

| Situation | Wire answer |
| --- | --- |
| Wrong, expired or rotated code | `failed_precondition` / `INVITE_INACTIVE` |
| A counted failure (wrong code, buckets not yet exhausted) | `failed_precondition` / `INVITE_INACTIVE` — deliberately the same as a wrong code, so failures do not leak whether the code exists |
| Code or IP locked out | `resource_exhausted` / `RATE_LIMITED` |
| Joining during a hand | Allowed: the joiner observes and may take a seat for the next hand |

A client that hits `RATE_LIMITED` must back off until the lockout
expires — retrying guesses during the lockout only extends the
lockout's usefulness to an attacker and never succeeds. Show the player
a "too many attempts, try again later" message, not a "wrong code"
message: the two cases are deliberately distinguishable on the wire so
honest clients can behave differently.

## Rotation and key rotation

- Rotating the invite starts a fresh code and a fresh bucket at once.
- Rotating the HMAC key starts the code under a fresh bucket while the
  IP bucket survives; lookups resolve against both the current and
  previous key versions until every invite indexed under the previous
  version has expired or been atomically reindexed, and code uniqueness
  is enforced across both versions during the transition.
