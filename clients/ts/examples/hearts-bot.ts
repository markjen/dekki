// Starter example: create a Hearts table and play with a trivial bot (#96).
//
// Run against the in-process server (the interop CI job does exactly this):
//
//   DEKKI_AUTH_MODE=test cargo run --locked -p dekki-service --features test-principal
//   npm --prefix clients/ts run example:hearts
//
// The example uses only the public API: CreateSession, GetRuleCatalog,
// ApplyCommand (select game, start hand) and ReadEvents polling, with the
// trivial bot from src/hearts-bot.ts.
//
// One step is blocked on the server today, and the example asserts the
// blocker instead of pretending it works:
// - joining with a second player answers `unimplemented` until invites land
//   (#60).
// Playing a card is live since the #73 game-flow slice landed, but no cards
// are dealt yet: a hand needs two seated members and the second member
// cannot join until #60, so the hand start is refused and the play below is
// rejected with `invalid_argument` (no hand, so no hand_id). When the hand
// view deals cards, the bot submits its own pick; until then it demonstrates
// the call shape with the canonical opening lead (2 of clubs), which the
// server refuses before validating the play.

import assert from 'node:assert/strict';
import { create } from '@bufbuild/protobuf';
import { HeartsCommandSchema } from '../src/gen/dekki/card/v1/hearts_pb';
import { TurnCommandSchema } from '../src/gen/dekki/card/v1/commands_pb';
import {
  DekkiClient,
  DekkiError,
  Rank,
  Suit,
  card,
  chooseHeartsCard,
  formatCard,
  heartsRules,
} from '../src/index';

const url = process.env.DEKKI_URL ?? 'http://127.0.0.1:8080';
const alice = new DekkiClient(url, { token: process.env.DEKKI_TOKEN ?? 'test:alice' });
const bob = new DekkiClient(url, { token: process.env.DEKKI_BOB_TOKEN ?? 'test:bob' });

function expectUnimplemented(error: unknown, blocker: string): asserts error is DekkiError {
  assert.ok(error instanceof DekkiError, `expected a DekkiError, got ${String(error)}`);
  assert.equal(error.httpStatus, 501);
  assert.equal(error.code, 'unimplemented');
  assert.ok(error.message.includes(blocker), `expected ${blocker} in ${error.message}`);
  assert.equal(error.errorInfo?.domain, 'dekki.card.v1');
}

function expectInvalidArgument(error: unknown, message: string): asserts error is DekkiError {
  assert.ok(error instanceof DekkiError, `expected a DekkiError, got ${String(error)}`);
  assert.equal(error.httpStatus, 400);
  assert.equal(error.code, 'invalid_argument');
  assert.ok(error.message.includes(message), `expected ${message} in ${error.message}`);
  assert.equal(error.errorInfo?.domain, 'dekki.card.v1');
}

const catalog = await alice.getRuleCatalog();
assert.ok(catalog.options.length > 0, 'catalog is empty');
console.log(`Catalog: ${catalog.options.length} game option(s).`);

const created = await alice.createSession({
  title: 'Starter Hearts',
  displayName: 'Alice',
});
const session = created.session;
assert.ok(session, 'CreateSession returned no session');
const sessionId = session.sessionId;
assert.notEqual(sessionId, '');
console.log(`Created session ${sessionId}.`);
console.log(
  created.joinCode === ''
    ? 'Join code is empty: invites land with #60.'
    : `Join code: ${created.joinCode}`,
);

const selected = await alice.selectGame(sessionId, heartsRules(), {
  expectedStateVersion: session.stateVersion,
  authorityEpoch: session.authorityEpoch,
});
assert.ok(selected.committedStateVersion > session.stateVersion);
console.log(`Selected Hearts (rules v1, target 100) at state ${selected.committedStateVersion}.`);

let handStarted = false;
let handStateVersion = selected.committedStateVersion;
let handAuthorityEpoch = selected.session?.authorityEpoch ?? 0n;
try {
  const started = await alice.startHand(sessionId, {
    expectedStateVersion: selected.committedStateVersion,
    authorityEpoch: selected.session?.authorityEpoch ?? 0n,
  });
  handStarted = true;
  handStateVersion = started.committedStateVersion;
  handAuthorityEpoch = started.session?.authorityEpoch ?? 0n;
  console.log(`Started a hand at state ${started.committedStateVersion}.`);
} catch (error) {
  // A hand needs at least two seated members. The creator is not seated
  // yet (seating landed with #218, but this starter does not seat
  // members), and a second member cannot join until invites land (#60):
  // assert that blocker and continue with the steps that do work.
  assert.ok(error instanceof DekkiError, `expected a DekkiError, got ${String(error)}`);
  assert.equal(error.code, 'failed_precondition');
  assert.match(error.message, /not enough seated members/);
  console.log(`Hand start blocked as expected: ${error.message} (join lands with #60).`);
}

const firstPage = await alice.readEvents(sessionId, { afterCursor: 0n });
const kinds = firstPage.events.map((event) => event.event.case);
assert.ok(kinds.includes('gameSelected'), `missing game_selected, saw ${kinds.join(', ')}`);
if (handStarted) {
  assert.ok(kinds.includes('handStarted'), `missing hand_started, saw ${kinds.join(', ')}`);
}
console.log(`Read ${firstPage.events.length} event(s): ${kinds.join(', ')}.`);

// Poll until the abort fires, collecting what the poll delivers.
const seen: string[] = [];
const lastCursor = await alice.pollEvents(sessionId, {
  afterCursor: firstPage.nextCursor,
  intervalMs: 200,
  signal: AbortSignal.timeout(1200),
  onEvent: (event) => {
    seen.push(`${event.cursor}:${event.event.case ?? 'none'}`);
  },
});
console.log(`Polled to cursor ${lastCursor} (${seen.length} new event(s)).`);

// Join is blocked on the server until #60: assert the blocker.
try {
  await bob.joinSession({ joinCode: created.joinCode, displayName: 'Bob' });
  assert.fail('JoinSession unexpectedly succeeded');
} catch (error) {
  expectUnimplemented(error, '#60');
  assert.equal(error.errorInfo?.metadata['method'], 'Unimplemented');
  console.log(`Join blocked as expected: ${error.message}`);
}

// Play a card. With no cards dealt yet the bot demonstrates the call with
// the canonical opening lead; once hands are dealt it plays its own pick.
// No hand is dealt in this run (the hand start needs a second seated
// member, blocked on #60), so the server rejects the play: hand_id is
// required.
const view = await alice.getSession(sessionId);
const ownCards = view.session?.activeHand?.ownCards ?? [];
const handId = view.session?.activeHand?.handId ?? '';
const playCard = ownCards.length > 0 ? chooseHeartsCard(ownCards) : card(Rank.TWO, Suit.CLUBS);
console.log(
  ownCards.length > 0
    ? `Bot holds ${ownCards.map(formatCard).join(' ')} and plays ${formatCard(playCard)}.`
    : 'No cards dealt yet (a second member cannot join until #60); demonstrating the play call with 2♣.',
);
try {
  await alice.applyCommand({
    sessionId,
    requestId: globalThis.crypto.randomUUID(),
    expectedStateVersion: handStateVersion,
    authorityEpoch: handAuthorityEpoch,
    expectedTurnToken: 0n,
    command: {
      case: 'act',
      value: create(TurnCommandSchema, {
        handId,
        action: {
          case: 'hearts',
          value: create(HeartsCommandSchema, {
            action: { case: 'playCard', value: playCard },
          }),
        },
      }),
    },
  });
  assert.fail('playing a card unexpectedly succeeded');
} catch (error) {
  expectInvalidArgument(error, 'hand_id is required');
  assert.equal(error.errorInfo?.metadata['method'], 'ApplyCommand');
  console.log(`Card play rejected as expected: ${error.message}`);
}

console.log('Hearts starter example passed (lifecycle live; join blocked, play rejected without a hand, see above).');
