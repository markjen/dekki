# dekki — TypeScript starter client

A small public client for the Dekki table service. It wraps the generated
protobuf messages (`src/gen`, produced by `buf generate api` from
`api/dekki/card/v1/*.proto`) with auth, request-ID retention, cursor polling
and Connect error decoding. It depends only on the public proto, never on
app internals.

## Install

```sh
npm install dekki
```

Requires Node 22 or later. The package is not published yet: the `dekki`
name still needs reserving on npm (a human step, #96), and `package.json`
stays `"private": true` until then.

## Auth

Every call sends `Authorization: Bearer <token>`. Against the in-process
server, run it with the test verifier (`DEKKI_AUTH_MODE=test`, built with
the `test-principal` cargo feature) and use a test token such as
`test:alice`. Against the sandbox or production, use the Identity Platform
token for the signed-in account.

```sh
DEKKI_AUTH_MODE=test cargo run --locked -p dekki-service --features test-principal
```

## Quick start

```ts
import { DekkiClient, heartsRules } from 'dekki';

const dekki = new DekkiClient('http://127.0.0.1:8080', {
  token: 'test:alice',
});
const created = await dekki.createSession({
  title: 'Friday Hearts',
  displayName: 'Alice',
});
const session = created.session!;
await dekki.selectGame(session.sessionId, heartsRules(), {
  expectedStateVersion: session.stateVersion,
});
const page = await dekki.readEvents(session.sessionId);
for (const event of page.events) {
  console.log(event.cursor, event.event.case);
}
```

## Examples

`examples/hearts-bot.ts` creates a Hearts table, selects Hearts, starts a
hand, polls events and plays with a trivial bot (`src/hearts-bot.ts`):

```sh
npm run example:hearts
```

It runs against the in-process server above (`DEKKI_URL` overrides the
default `http://127.0.0.1:8080`).

## What works today, and what is blocked

Live on `main`: `CreateSession`, `GetSession`, `ApplyCommand` (select game,
start hand, rotate invite, archive, restore, leave), `ReadEvents`,
`GetRuleCatalog`, `ReportName`.

Blocked, and asserted as such by the example:

- Joining with a second player answers `unimplemented` until invites land
  (#60). Starting a hand needs at least two seated members, so it is
  blocked by the same work (seating itself landed with #218, but this
  starter does not seat members yet).
- Playing a card answers `unimplemented` until the #73 game-flow slice
  lands, and no cards are dealt until then. The bot logic is implemented
  and unit-tested (`npm test`); the example submits its pick once the hand
  view deals cards.

## Request IDs and versions

- `createSession`, `joinSession` and the `ApplyCommand` helpers take an
  optional `requestId`. When omitted the client generates a UUID. Reusing
  a request ID with the same command replays the original receipt instead
  of applying the command twice.
- Commands carry optimistic concurrency: pass the state version and
  authority epoch from your latest view (`expectedStateVersion`,
  `authorityEpoch`). The server refuses a stale command with `aborted` and
  names the current version in the `ErrorInfo` detail.
- `pollEvents` resumes from a cursor: keep the returned cursor and pass it
  as `afterCursor` after a restart instead of replaying from zero.
  Supply `onReset(snapshot)` to replace local state if the server has
  trimmed past that cursor. Polling waits for the callback and rejects
  if a reset arrives without it.

## Errors

Failures throw `DekkiError` with the HTTP status, the Connect `code`
(`invalid_argument`, `unimplemented`, ...) and the decoded `ErrorInfo`
details (`error.errorInfo?.metadata` names the RPC and the blocker).

## Development

```sh
npm ci
npm run check   # tsc --noEmit
npm test        # client and bot unit tests
npm run interop # #54 Connect fixture against a running server
```

Generated code is never edited by hand: `buf generate api` regenerates
`src/gen`, and CI fails if the committed output is stale.

## License

MIT. See [LICENSE](LICENSE).
