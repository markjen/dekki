# Dekki public API

The Dekki API is one protobuf service — `dekki.card.v1.CardTableService` —
served over HTTPS as Connect unary calls, with the same request and response
messages carried in a versioned envelope on local (Nearby) transports. One
service covers cloud and local play: a table is created, joined, played and
read back through the same RPCs, and the same cursor, receipt and error
semantics hold on every transport.

The schema lives in [`api/dekki/card/v1/`](../../api/dekki/card/v1/) and
[`api/dekki/nearby/v1/`](../../api/dekki/nearby/v1/). Every RPC, message,
field, enum and enum value carries a doc comment in the proto, except in
the four files temporarily exempt from the comment rules (`table.proto`,
`history.proto`, `account.proto`, `big_two.proto` — 248 findings remain;
see [compatibility](compatibility.md)). `buf lint` enforces the comment
rules for the rest.

> **Status: pre-release.** There is no public API release tag yet, and no
> production endpoint is published. The cloud service is deployed to staging
> as part of the private alpha; the sandbox endpoint is planned, not live
> (see [sandbox](sandbox.md)). Until the first public tag, breaking schema
> changes are allowed only when documented with a `proto-break` note in the
> PR body. Start against a local server (below) or the TypeScript / Dart
> starter clients.

## Contents

- [Quick start](#quick-start) — create a table and read it back.
- [Authentication](authentication.md) — Identity Platform tokens, guest
  tokens, local-host credentials, and the third-party onboarding path.
- [HTTP mapping](http-mapping.md) — Connect unary over HTTPS, binary and
  ProtoJSON (int64 as strings), CORS, limits, health probes.
- [Errors](errors.md) — Connect codes, HTTP statuses, and the structured
  `ErrorInfo` detail.
- [Idempotency and retries](idempotency-and-retries.md) — request IDs,
  receipt retention (24 hours), and the retry rules.
- [Cursors and snapshots](cursors-and-snapshots.md) — `ReadEvents`,
  pagination, cursor reset, and polling.
- [Permissions](permissions.md) — owner, acting leader, member, rail and
  retired member.
- [Invites](invites.md) — join codes, invite errors, and rate limits.
- [Game rules](rules.md) — per-version rules for Hold'em, Hearts, Big Two
  and Euchre.
- [Compatibility and changelog](compatibility.md) — the compatibility
  policy, the buf lint comment rules, and what changed.
- [Sandbox](sandbox.md) — sandbox usage and limits (planned).
- [Reference](reference.md) — every RPC and message, with its proto file.

## Quick start

Run the server locally with the test verifier (never in production — it
accepts any well-formed test token):

```sh
cargo build --locked -p dekki-service --features test-principal
DEKKI_AUTH_MODE=test DEKKI_INTEROP_ADDR=127.0.0.1:8080 target/debug/dekki-server
# listening on 127.0.0.1:8080
```

The server answers the rule catalog without any authentication, so it is
the first call to try. (The `Authorization` header below is accepted but
not required for this RPC.) The catalog is currently a fixed interop
fixture (one Hold'em entry, `rules_version` `interop-v1`); the production
catalog is empty until the game modules land — see [rules](rules.md).

```sh
curl -s -X POST http://127.0.0.1:8080/dekki.card.v1.CardTableService/GetRuleCatalog \
  -H 'Content-Type: application/json' \
  -H 'Connect-Protocol-Version: 1' \
  -H 'Authorization: Bearer test:alice' \
  --data '{}'
```

```json
{"options": [{"defaults": {"game": "GAME_TEXAS_HOLD_EM", "rulesVersion": "interop-v1", "holdEm": {"smallBlind": "1", "bigBlind": "2", "startingStack": "100"}}, "minPlayers": 2, "maxPlayers": 10, "usesBetting": true}]}
```

Note the 64-bit chip values — `"smallBlind": "1"` — encoded as JSON
strings. That is ProtoJSON; see [HTTP mapping](http-mapping.md).

Create a table as its owner, then read it back:

```sh
curl -s -X POST http://127.0.0.1:8080/dekki.card.v1.CardTableService/CreateSession \
  -H 'Content-Type: application/json' \
  -H 'Connect-Protocol-Version: 1' \
  -H 'Authorization: Bearer test:alice' \
  --data '{"requestId": "123e4567-e89b-12d3-a456-426614174000", "title": "Friday Hearts", "displayName": "Alice"}'
```

```json
{"session": {"sessionId": "…", "title": "Friday Hearts", "authority": "AUTHORITY_CLOUD", "phase": "PHASE_BETWEEN_HANDS", "ownerMemberId": "…", "viewerMemberId": "…", "members": [{"memberId": "…", "displayName": "Alice"}], "joinCode": "…"}}
```

ProtoJSON omits fields at their default value, so `stateVersion`,
`eventCursor` and `authorityEpoch` (all `0`), the member's `stack`
(`0`) and `ready` (`false`) and `defaultStack` (`0`) are absent here;
they appear once non-default. The `joinCode` is present: the creator
is the owner, so the response carries the minted code.

Set `session_id` to the returned `sessionId`, then fetch the table again
with the same bearer token. A non-owner's view omits the `joinCode`.

```sh
curl -s -X POST http://127.0.0.1:8080/dekki.card.v1.CardTableService/GetSession \
  -H 'Content-Type: application/json' \
  -H 'Connect-Protocol-Version: 1' \
  -H 'Authorization: Bearer test:alice' \
  --data "{\"sessionId\":\"$session_id\"}"
```

The same flow in the TypeScript starter client
([`clients/ts/src/client.ts`](../../clients/ts/src/client.ts)):

```ts
import { DekkiClient } from './client';

const dekki = new DekkiClient('http://127.0.0.1:8080', { token: 'test:alice' });
const { session } = await dekki.createSession({ title: 'Friday Hearts', displayName: 'Alice' });
const view = await dekki.getSession(session.sessionId);
```

The Dart starter client ([`clients/dart/lib/src/client.dart`](../../clients/dart/lib/src/client.dart))
offers the same calls. Both clients keep a request ID per mutation for
safe retries, poll `ReadEvents` by cursor, and decode the server's
`ErrorInfo` detail instead of surfacing a bare HTTP status.

The `dekki` command-line test client (`crates/cli`) is a stub for now: it
only exposes its crate name. Use the starter clients above, or raw
`curl` as shown here, until it lands.

## How the examples in these docs were verified

Every endpoint, field name and behaviour in these docs was read from the
proto files under `api/` and the service code in `crates/service`,
`crates/auth`, `crates/table` and `crates/invite` — nothing was invented.
The runnable examples were checked against a real server:

- The `GetRuleCatalog` binary and ProtoJSON calls, the malformed-JSON
  `invalid_argument` error envelope, and the CORS preflight behaviour are
  exercised by the checked-in interop test
  [`clients/ts/src/interop.ts`](../../clients/ts/src/interop.ts), run in CI
  by [`.github/workflows/interop.yml`](../../.github/workflows/interop.yml)
  against `dekki-server` with `DEKKI_AUTH_MODE=test`.
- The Connect interoperability workflow also runs the three curl commands
  above directly from this page with
  [`scripts/check-api-quickstart.py`](../../scripts/check-api-quickstart.py).
  It checks the catalog and verifies that the owner can read back the
  table created by the example.
- The TypeScript client snippets are quoted from
  [`clients/ts/src/client.ts`](../../clients/ts/src/client.ts)
  (`createSession`, `getSession`, `selectGame`, `startHand`, `readEvents`,
  `pollEvents`), whose behaviour is covered by `npm --prefix clients/ts test`
  in the interop workflow.

Things the docs describe as not yet available — the empty production catalog,
the sandbox — are
stated as such because the code says so, not because they were assumed.

## Publication

These docs are published on the info site under `/developers`. The site
wiring belongs to another worker (issue #62); the docs themselves live
here, under `docs/api/`.
