# dekki — Dart starter client

A small public client for the Dekki table service. It wraps the generated
protobuf messages (`lib/src/gen`, produced by `buf generate api` from
`api/dekki/card/v1/*.proto`) with auth, request-ID retention, cursor polling
and Connect error decoding. It depends only on the public proto, never on
app internals.

## Install

```yaml
dependencies:
  dekki: ^0.1.0
```

Requires Dart 3.14 or later. The package is not published yet: the `dekki`
name still needs reserving on pub.dev (a human step, #96), and
`pubspec.yaml` keeps `publish_to: none` until then.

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

```dart
import 'package:dekki/dekki.dart';

final dekki = DekkiClient(
  baseUrl: Uri.parse('http://127.0.0.1:8080'),
  token: 'test:alice',
);
final created = await dekki.createSession(
  title: 'Friday Hearts',
  displayName: 'Alice',
);
final session = created.session;
await dekki.selectGame(
  session.sessionId,
  heartsRules(),
  options: ApplyOptions(
    expectedStateVersion: session.stateVersion,
  ),
);
final page = await dekki.readEvents(session.sessionId);
for (final event in page.events) {
  print('${event.cursor} ${event.whichEvent().name}');
}
```

## Examples

`example/hearts_bot.dart` creates a Hearts table, selects Hearts, starts a
hand, polls events and plays with a trivial bot (`lib/src/hearts_bot.dart`):

```sh
dart run example/hearts_bot.dart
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
  and unit-tested (`dart test`); the example submits its pick once the hand
  view deals cards.

## Request IDs and versions

- `createSession`, `joinSession` and the `ApplyCommand` helpers take an
  optional `requestId`. When omitted the client generates a UUID. Reusing
  a request ID with the same command replays the original receipt instead
  of applying the command twice. `newRequestId()` is exported for direct
  `applyCommand` calls.
- Commands carry optimistic concurrency: pass the state version and
  authority epoch from your latest view (`ApplyOptions.expectedStateVersion`,
  `ApplyOptions.authorityEpoch`). The server refuses a stale command with
  `aborted` and names the current version in the `ErrorInfo` detail.
- `pollEvents` resumes from a cursor: keep the returned cursor and pass it
  as `afterCursor` after a restart instead of replaying from zero.

## Errors

Failures throw `DekkiException` with the HTTP status, the Connect `code`
(`invalid_argument`, `unimplemented`, ...) and the decoded `ErrorInfo`
details (`error.errorInfo?.metadata` names the RPC and the blocker).

## Development

```sh
dart pub get
dart analyze --fatal-infos
dart format lib test example
dart test
```

Generated code is never edited by hand: `buf generate api` regenerates
`lib/src/gen`, and CI fails if the committed output is stale.

## License

MIT. See [LICENSE](LICENSE).
