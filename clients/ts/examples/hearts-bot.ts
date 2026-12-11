// Run a four-player Hearts hand through the public Connect API.
// Start the test-principal server as described in the client README, then
// run npm --prefix clients/ts run example:hearts.

import assert from 'node:assert/strict';
import type { MessageInitShape } from '@bufbuild/protobuf';

import type { ApplyCommandRequestSchema } from '../src/gen/dekki/card/v1/commands_pb';
import {
  DekkiClient,
  chooseHeartsCard,
  heartsRules,
  type ApplyCommandResponse,
  type SessionView,
} from '../src/index';

type Command = NonNullable<MessageInitShape<typeof ApplyCommandRequestSchema>['command']>;

const url = process.env.DEKKI_URL ?? 'http://127.0.0.1:8080';
const alice = new DekkiClient(url, { token: process.env.DEKKI_TOKEN ?? 'test:alice' });
const guests = [
  { name: 'Bob', token: process.env.DEKKI_BOB_TOKEN ?? 'test:bob' },
  { name: 'Carol', token: process.env.DEKKI_CAROL_TOKEN ?? 'test:carol' },
  { name: 'Dave', token: process.env.DEKKI_DAVE_TOKEN ?? 'test:dave' },
];

const created = await alice.createSession({ title: 'Starter Hearts', displayName: 'Alice' });
assert.ok(created.session && created.joinCode, 'CreateSession must return a session and join code');
const { sessionId, viewerMemberId } = created.session;
const clients = new Map([[viewerMemberId, alice]]);

async function readSession(client: DekkiClient): Promise<SessionView> {
  const { session } = await client.getSession(sessionId);
  assert.ok(session, 'GetSession must return a session');
  return session;
}

async function sessionOf(response: Promise<ApplyCommandResponse>): Promise<SessionView> {
  const { session } = await response;
  assert.ok(session, 'ApplyCommand must return a session');
  return session;
}

function optionsFor(view: SessionView) {
  return { expectedStateVersion: view.stateVersion, authorityEpoch: view.authorityEpoch };
}

async function apply(client: DekkiClient, view: SessionView, command: Command): Promise<SessionView> {
  const { session } = await client.applyCommand({
    sessionId,
    requestId: globalThis.crypto.randomUUID(),
    expectedStateVersion: view.stateVersion,
    authorityEpoch: view.authorityEpoch,
    command,
  });
  assert.ok(session, 'ApplyCommand must return a session');
  return session;
}

for (const guest of guests) {
  const client = new DekkiClient(url, { token: guest.token });
  const { session } = await client.joinSession({ joinCode: created.joinCode, displayName: guest.name });
  assert.equal(session?.sessionId, sessionId);
  clients.set(session.viewerMemberId, client);
}

const initialView = await readSession(alice);
let ownerView = await sessionOf(
  alice.selectGame(sessionId, heartsRules(), optionsFor(initialView)),
);
for (const [index, memberId] of [...clients.keys()].entries()) {
  const seatNumber = index + 1;
  if (ownerView.members.find((member) => member.memberId === memberId)?.seatNumber !== seatNumber) {
    ownerView = await sessionOf(
      alice.setSeat(sessionId, memberId, seatNumber, optionsFor(ownerView)),
    );
  }
}
const cursorBeforeHand = ownerView.eventCursor;
ownerView = await sessionOf(alice.startHand(sessionId, optionsFor(ownerView)));
assert.ok(ownerView.activeHand, 'StartHand must deal the hand');

const { handId } = ownerView.activeHand;
// Four passes and thirteen tricks of four cards.
for (let turn = 0; turn < 56; turn++) {
  // Fetch the acting member's projection because legal choices are private.
  const actor = ownerView.activeHand?.actingMemberId;
  const client = actor === undefined ? undefined : clients.get(actor);
  assert.ok(client, 'The acting member must be one of the four players');
  const view = client === alice ? ownerView : await readSession(client);
  const legal = view.activeHand?.legalActions[0]?.action;
  assert.ok(legal?.case === 'passCards' || legal?.case === 'playCards', 'Expected a legal Hearts move');
  const { eligibleCards, minCards } = legal.value;
  const action = legal.case === 'passCards'
    ? { case: 'passCards' as const, value: { cards: eligibleCards.slice(0, minCards) } }
    : { case: 'playCard' as const, value: chooseHeartsCard(eligibleCards) };
  const updated = await apply(client, view, {
    case: 'act',
    value: { handId, action: { case: 'hearts', value: { action } } },
  });
  ownerView = client === alice ? updated : await readSession(alice);
}
assert.equal(ownerView.activeHand?.actingMemberId, undefined, 'The hand must finish after 56 moves');

const settled = await sessionOf(alice.endHand(sessionId, optionsFor(ownerView)));
assert.ok(settled.gameScores.some((score) => score.points !== 0n), 'Expected settled Hearts points');

let sawHandStart = false;
let reachedSettlement = false;
const completedCursor = await alice.pollEvents(sessionId, {
  afterCursor: cursorBeforeHand,
  signal: AbortSignal.timeout(5000),
  onEvent: (event) => {
    sawHandStart ||= event.event.case === 'handStarted';
    reachedSettlement = event.cursor === settled.eventCursor;
    return !reachedSettlement;
  },
});
assert.ok(sawHandStart && reachedSettlement, 'Polling must read from the hand start to settlement');
assert.equal(completedCursor, settled.eventCursor);
console.log('Hearts starter example passed: four players joined and settled a full hand.');
