import assert from 'node:assert/strict';
import { getEventListeners } from 'node:events';
import { createServer } from 'node:http';
import type { AddressInfo } from 'node:net';
import test from 'node:test';
import { setImmediate, setTimeout } from 'node:timers/promises';

import { create, fromBinary, toBinary } from '@bufbuild/protobuf';
import { DekkiClient, DekkiError } from '../src/client';
import {
  AdjustKind,
  ApplyCommandRequestSchema as EntryApplyCommandRequestSchema,
  ChipEntryKind,
  HandOutcome,
  Phase,
  Rank,
  ReportReason,
  Suit,
  SetReadySchema as EntrySetReadySchema,
  TurnCommandSchema as EntryTurnCommandSchema,
  type ApplyCommandRequest,
  type ErrorInfo,
  type SetReady,
  type TurnCommand,
} from '../src/index';
import {
  ApplyCommandRequestSchema,
  ApplyCommandResponseSchema,
  SetReadySchema,
  TurnCommandSchema,
} from '../src/gen/dekki/card/v1/commands_pb';
import { ErrorInfoSchema } from '../src/gen/dekki/card/v1/common_pb';
import {
  GetHandRequestSchema,
  GetHandResponseSchema,
  ListChipEntriesRequestSchema,
  ListChipEntriesResponseSchema,
  ListHandsRequestSchema,
  ListHandsResponseSchema,
  ListMySessionsRequestSchema,
  ListMySessionsResponseSchema,
  ReadEventsResponseSchema,
} from '../src/gen/dekki/card/v1/history_pb';
import {
  BlockMemberRequestSchema,
  BlockMemberResponseSchema,
  ReportNameRequestSchema,
  ReportNameResponseSchema,
  UnblockMemberRequestSchema,
  UnblockMemberResponseSchema,
} from '../src/gen/dekki/card/v1/table_pb';

test('a malformed Connect detail does not discard valid ErrorInfo entries', async () => {
  const before = create(ErrorInfoSchema, {
    domain: 'dekki.card.v1',
    metadata: { method: 'GetSession' },
  });
  const after = create(ErrorInfoSchema, {
    domain: 'dekki.card.v1',
    metadata: { current_version: '11' },
  });
  const type = 'dekki.card.v1.ErrorInfo';
  const encode = (detail: typeof before) =>
    Buffer.from(toBinary(ErrorInfoSchema, detail)).toString('base64').replace(/=+$/, '');
  const client = new DekkiClient('http://localhost', {
    fetch: async () => Response.json({
      code: 'failed_precondition',
      message: 'The session changed.',
      details: [
        { type, value: encode(before) },
        { type, value: 'not base64!' },
        { type, value: 'A' }, // One base64 character cannot encode a byte.
        { type, value: 'CA' }, // The protobuf field tag has no value.
        { type, value: encode(after) },
      ],
    }, { status: 412 }),
  });

  await assert.rejects(client.getSession('table'), (error: unknown) => {
    assert.ok(error instanceof DekkiError);
    assert.equal(error.httpStatus, 412);
    assert.equal(error.code, 'failed_precondition');
    assert.equal(error.message, 'The session changed.');
    assert.deepEqual(error.details, [before, after]);
    assert.deepEqual(error.errorInfo, before);
    return true;
  });
});

class PagedClient extends DekkiClient {
  override async readEvents(_sessionId: string, { afterCursor = 0n } = {}) {
    const events = [21n, 22n, 23n]
      .filter((cursor) => cursor > afterCursor)
      .map((cursor) => ({ cursor }));
    return create(ReadEventsResponseSchema, { events, nextCursor: 23n });
  }
}

test('pollEvents resumes with the next undelivered event after stopping mid-page', async () => {
  const client = new PagedClient('http://localhost');
  const seen: bigint[] = [];
  const stoppedAt = await client.pollEvents('session', {
    afterCursor: 20n,
    onEvent: (event) => {
      seen.push(event.cursor);
      return false;
    },
  });
  assert.equal(stoppedAt, 21n);

  const finishedAt = await client.pollEvents('session', {
    afterCursor: stoppedAt,
    onEvent: (event) => {
      seen.push(event.cursor);
      return event.cursor < 23n;
    },
  });
  assert.deepEqual(seen, [21n, 22n, 23n]);
  assert.equal(finishedAt, 23n);
});

class EmptyPollClient extends DekkiClient {
  reads = 0;

  override async readEvents() {
    this.reads += 1;
    if (this.reads <= 4) {
      return create(ReadEventsResponseSchema, {});
    }
    return create(ReadEventsResponseSchema, {
      events: [{ cursor: 1n }],
      nextCursor: 1n,
    });
  }
}

test('pollEvents removes listeners after elapsed delays and callback stop', async () => {
  const client = new EmptyPollClient('http://localhost');
  const { signal } = new AbortController();
  const cursor = await client.pollEvents('session', {
    signal,
    intervalMs: 0,
    onEvent: () => false,
  });
  assert.equal(client.reads, 5);
  assert.equal(cursor, 1n);
  assert.equal(getEventListeners(signal, 'abort').length, 0);
});

test('pollEvents wakes and removes its listener when aborted during a delay', { timeout: 1000 }, async () => {
  const client = new EmptyPollClient('http://localhost');
  const controller = new AbortController();
  const polling = client.pollEvents('session', {
    signal: controller.signal,
    intervalMs: 2000,
    onEvent: () => assert.fail('Unexpected event'),
  });
  await setImmediate();
  assert.equal(getEventListeners(controller.signal, 'abort').length, 1);
  controller.abort();

  assert.equal(await polling, 0n);
  assert.equal(client.reads, 1);
  assert.equal(getEventListeners(controller.signal, 'abort').length, 0);
});

test('pollEvents stops at the event that aborts its page', { timeout: 1000 }, async () => {
  const client = new PagedClient('http://localhost');
  const controller = new AbortController();
  const delivered: bigint[] = [];
  const cursor = await client.pollEvents('session', {
    afterCursor: 20n,
    signal: controller.signal,
    intervalMs: 2000,
    onEvent: (event) => {
      delivered.push(event.cursor);
      controller.abort();
    },
  });
  assert.deepEqual(delivered, [21n]);
  assert.equal(cursor, 21n);
  assert.equal(getEventListeners(controller.signal, 'abort').length, 0);
});

test('pollEvents discards a page that resolves after cancellation', async () => {
  const client = new PagedClient('http://localhost');
  const controller = new AbortController();
  const polling = client.pollEvents('session', {
    afterCursor: 20n,
    signal: controller.signal,
    onEvent: () => assert.fail('An event was delivered after cancellation'),
  });
  controller.abort();
  assert.equal(await polling, 20n);
});

test('pollEvents cancels an in-flight read on abort and keeps the last cursor', { timeout: 1000 }, async () => {
  const controller = new AbortController();
  let reads = 0;
  let readSignal: AbortSignal | undefined;
  let resolveSecondReadStarted: () => void = () => {};
  const secondReadStarted = new Promise<void>((resolve) => {
    resolveSecondReadStarted = resolve;
  });
  const client = new DekkiClient('http://localhost', {
    fetch: async (_url, init) => {
      reads += 1;
      if (reads === 1) {
        return new Response(
          Buffer.from(
            toBinary(
              ReadEventsResponseSchema,
              create(ReadEventsResponseSchema, {
                events: [{ cursor: 5n }],
                nextCursor: 5n,
              }),
            ),
          ),
          { status: 200 },
        );
      }
      readSignal = init?.signal ?? undefined;
      resolveSecondReadStarted();
      return new Promise<never>((_resolve, reject) => {
        init?.signal?.addEventListener(
          'abort',
          () => reject(new DOMException('The operation was aborted', 'AbortError')),
          { once: true },
        );
      });
    },
  });
  const delivered: bigint[] = [];
  const polling = client.pollEvents('session', {
    signal: controller.signal,
    intervalMs: 0,
    onEvent: (event) => {
      delivered.push(event.cursor);
    },
  });
  await secondReadStarted;
  controller.abort();

  assert.equal(await polling, 5n);
  assert.deepEqual(delivered, [5n]);
  assert.equal(reads, 2);
  assert.equal(readSignal, controller.signal);
  assert.equal(getEventListeners(controller.signal, 'abort').length, 0);
});

test('pollEvents still rejects ordinary request failures', async () => {
  const client = new DekkiClient('http://localhost', {
    fetch: async () => {
      throw new Error('connection reset');
    },
  });
  await assert.rejects(
    client.pollEvents('session', {
      onEvent: () => assert.fail('Unexpected event'),
    }),
    /connection reset/,
  );
});

function readEventsBody(events: { cursor: bigint }[], nextCursor: bigint): Buffer {
  return Buffer.from(
    toBinary(
      ReadEventsResponseSchema,
      create(ReadEventsResponseSchema, { events, nextCursor }),
    ),
  );
}

test('pollEvents resolves with the last cursor when abort carries a custom reason', { timeout: 5000 }, async () => {
  const controller = new AbortController();
  let reads = 0;
  let resolveSecondReadStarted: () => void = () => {};
  const secondReadStarted = new Promise<void>((resolve) => {
    resolveSecondReadStarted = resolve;
  });
  const server = createServer((_req, res) => {
    reads += 1;
    if (reads === 1) {
      res.writeHead(200, { 'Content-Type': 'application/proto' });
      res.end(readEventsBody([{ cursor: 7n }], 7n));
      return;
    }
    // The second read hangs until the client aborts it.
    resolveSecondReadStarted();
  });
  await new Promise<void>((resolve) => server.listen(0, '127.0.0.1', resolve));
  const { port } = server.address() as AddressInfo;
  try {
    const client = new DekkiClient(`http://127.0.0.1:${port}`);
    const delivered: bigint[] = [];
    const polling = client.pollEvents('session', {
      signal: controller.signal,
      intervalMs: 0,
      onEvent: (event) => {
        delivered.push(event.cursor);
      },
    });
    await secondReadStarted;
    controller.abort(new Error('navigation away'));
    assert.equal(await polling, 7n);
    assert.deepEqual(delivered, [7n]);
    assert.equal(reads, 2);
  } finally {
    server.closeAllConnections();
    await new Promise<void>((resolve) => server.close(() => resolve()));
  }
});

test('pollEvents resolves with the last cursor when abort lands during error-body decoding', { timeout: 5000 }, async () => {
  const controller = new AbortController();
  let reads = 0;
  let resolveErrorHeadersFlushed: () => void = () => {};
  const errorHeadersFlushed = new Promise<void>((resolve) => {
    resolveErrorHeadersFlushed = resolve;
  });
  const server = createServer((_req, res) => {
    reads += 1;
    if (reads === 1) {
      res.writeHead(200, { 'Content-Type': 'application/proto' });
      res.end(readEventsBody([{ cursor: 7n }], 7n));
      return;
    }
    // Flush 503 headers, then leave the JSON error body pending.
    res.writeHead(503, { 'Content-Type': 'application/json' });
    res.flushHeaders();
    resolveErrorHeadersFlushed();
  });
  await new Promise<void>((resolve) => server.listen(0, '127.0.0.1', resolve));
  const { port } = server.address() as AddressInfo;
  try {
    const client = new DekkiClient(`http://127.0.0.1:${port}`);
    const delivered: bigint[] = [];
    const polling = client.pollEvents('session', {
      signal: controller.signal,
      intervalMs: 0,
      onEvent: (event) => {
        delivered.push(event.cursor);
      },
    });
    await errorHeadersFlushed;
    // Let the client receive the headers and start reading the body.
    await setTimeout(10);
    controller.abort();
    assert.equal(await polling, 7n);
    assert.deepEqual(delivered, [7n]);
    assert.equal(reads, 2);
  } finally {
    server.closeAllConnections();
    await new Promise<void>((resolve) => server.close(() => resolve()));
  }
});

test('pollEvents resolves with the last cursor when the signal times out mid-read', { timeout: 5000 }, async () => {
  let reads = 0;
  const server = createServer((_req, res) => {
    reads += 1;
    if (reads === 1) {
      res.writeHead(200, { 'Content-Type': 'application/proto' });
      res.end(readEventsBody([{ cursor: 7n }], 7n));
      return;
    }
    // The second read hangs; AbortSignal.timeout fires while it is in flight.
  });
  await new Promise<void>((resolve) => server.listen(0, '127.0.0.1', resolve));
  const { port } = server.address() as AddressInfo;
  try {
    const client = new DekkiClient(`http://127.0.0.1:${port}`);
    const delivered: bigint[] = [];
    const cursor = await client.pollEvents('session', {
      signal: AbortSignal.timeout(100),
      intervalMs: 0,
      onEvent: (event) => {
        delivered.push(event.cursor);
      },
    });
    assert.equal(cursor, 7n);
    assert.deepEqual(delivered, [7n]);
    assert.equal(reads, 2);
  } finally {
    server.closeAllConnections();
    await new Promise<void>((resolve) => server.close(() => resolve()));
  }
});

test('setReady, setSeat, act, endHand, leaveSession, rotateInvite, archive, restore, resetChips, moveDeal, setDefaultStack, removeMember, adjustStack and bulkAdjustStack send the same commands as the Dart client helpers', async () => {
  type SentRequest = ReturnType<typeof fromBinary<typeof ApplyCommandRequestSchema>>;
  const sent: { url: string; request: SentRequest }[] = [];
  const client = new DekkiClient('http://localhost', {
    token: 'test:alice',
    fetch: async (url, init) => {
      sent.push({
        url: String(url),
        request: fromBinary(
          ApplyCommandRequestSchema,
          new Uint8Array(init?.body as Uint8Array),
        ),
      });
      const body = toBinary(
        ApplyCommandResponseSchema,
        create(ApplyCommandResponseSchema, {}),
      );
      return new Response(Buffer.from(body), { status: 200 });
    },
  });

  await client.setReady('table', true, {
    requestId: 'ready-request',
    expectedStateVersion: 6n,
    authorityEpoch: 3n,
  });
  await client.setReady('table', false);
  await client.setSeat('table', 'member-2', 2, {
    requestId: 'seat-request',
    expectedStateVersion: 7n,
    authorityEpoch: 3n,
  });
  await client.setSeat('table', 'member-2');
  await client.act(
    'table',
    {
      handId: 'hand-1',
      action: {
        case: 'hearts',
        value: {
          action: {
            case: 'playCard',
            value: { rank: Rank.TWO, suit: Suit.CLUBS },
          },
        },
      },
    },
    {
      requestId: 'act-request',
      expectedStateVersion: 8n,
      authorityEpoch: 3n,
      expectedTurnToken: 5n,
    },
  );
  await client.act('table', {
    handId: 'hand-1',
    action: {
      case: 'hearts',
      value: {
        action: {
          case: 'playCard',
          value: { rank: Rank.THREE, suit: Suit.CLUBS },
        },
      },
    },
  });
  await client.endHand('table', { requestId: 'settle-request', expectedStateVersion: 9n });
  await client.leaveSession('table', {
    requestId: 'leave-request',
    expectedStateVersion: 10n,
    authorityEpoch: 3n,
  });
  await client.leaveSession('table');
  await client.rotateInvite('table', {
    requestId: 'rotate-request',
    expectedStateVersion: 11n,
    authorityEpoch: 3n,
  });
  await client.rotateInvite('table');
  await client.archive('table', {
    requestId: 'archive-request',
    expectedStateVersion: 12n,
    authorityEpoch: 3n,
  });
  await client.archive('table');
  await client.restore('table', {
    requestId: 'restore-request',
    expectedStateVersion: 12n,
    authorityEpoch: 3n,
  });
  await client.restore('table');
  await client.resetChips('table', {
    requestId: 'reset-chips-request',
    expectedStateVersion: 12n,
    authorityEpoch: 3n,
  });
  await client.resetChips('table');
  await client.moveDeal('table', 3, {
    requestId: 'move-deal-request',
    expectedStateVersion: 13n,
    authorityEpoch: 3n,
  });
  await client.moveDeal('table', 1);
  await client.setDefaultStack('table', 1000n, {
    requestId: 'set-default-stack-request',
    expectedStateVersion: 14n,
    authorityEpoch: 3n,
  });
  await client.setDefaultStack('table', 500n);
  await client.removeMember('table', 'member-3', {
    requestId: 'remove-member-request',
    expectedStateVersion: 15n,
    authorityEpoch: 3n,
  });
  await client.removeMember('table', 'member-4');
  await client.adjustStack(
    'table',
    'member-5',
    250n,
    'rebuy',
    AdjustKind.GRANT,
    {
      requestId: 'adjust-stack-request',
      expectedStateVersion: 16n,
      authorityEpoch: 3n,
    },
  );
  await client.adjustStack(
    'table',
    'member-6',
    -100n,
    'correction',
    AdjustKind.CORRECTION,
  );
  await client.bulkAdjustStack(
    'table',
    [
      {
        memberId: 'member-5',
        delta: 250n,
        reason: 'rebuy',
        kind: AdjustKind.GRANT,
      },
      {
        memberId: 'member-6',
        delta: -50n,
        reason: 'rake fix',
        kind: AdjustKind.REMOVAL,
      },
    ],
    {
      requestId: 'bulk-adjust-stack-request',
      expectedStateVersion: 17n,
      authorityEpoch: 3n,
    },
  );
  await client.bulkAdjustStack('table', [
    {
      memberId: 'member-7',
      delta: 100n,
      reason: 'correction',
      kind: AdjustKind.CORRECTION,
    },
  ]);

  assert.equal(sent.length, 27);
  for (const { url } of sent) {
    assert.equal(url, 'http://localhost/dekki.card.v1.CardTableService/ApplyCommand');
  }
  const [
    readied,
    unreadied,
    seated,
    railed,
    acted,
    ordinary,
    settled,
    left,
    leftDefault,
    rotated,
    rotatedDefault,
    archived,
    archivedDefault,
    restored,
    restoredDefault,
    reset,
    resetDefault,
    moved,
    movedDefault,
    defaulted,
    defaultedDefault,
    removed,
    removedDefault,
    adjusted,
    adjustedDefault,
    bulkAdjusted,
    bulkAdjustedDefault,
  ] = sent.map(({ request }) => request);
  assert.ok(
    readied &&
      unreadied &&
      seated &&
      railed &&
      acted &&
      ordinary &&
      settled &&
      left &&
      leftDefault &&
      rotated &&
      rotatedDefault &&
      archived &&
      archivedDefault &&
      restored &&
      restoredDefault &&
      reset &&
      resetDefault &&
      moved &&
      movedDefault &&
      defaulted &&
      defaultedDefault &&
      removed &&
      removedDefault &&
      adjusted &&
      adjustedDefault &&
      bulkAdjusted &&
      bulkAdjustedDefault,
  );
  assert.equal(readied.sessionId, 'table');
  assert.equal(readied.requestId, 'ready-request');
  assert.equal(readied.expectedStateVersion, 6n);
  assert.equal(readied.authorityEpoch, 3n);
  assert.equal(readied.command.case, 'setReady');
  if (readied.command.case === 'setReady') {
    assert.equal(readied.command.value.ready, true);
  }
  // Clearing readiness sends ready=false (not an omitted command),
  // with a generated request ID.
  assert.equal(unreadied.command.case, 'setReady');
  if (unreadied.command.case === 'setReady') {
    assert.equal(unreadied.command.value.ready, false);
  }
  assert.notEqual(unreadied.requestId, '');
  assert.equal(seated.sessionId, 'table');
  assert.equal(seated.requestId, 'seat-request');
  assert.equal(seated.expectedStateVersion, 7n);
  assert.equal(seated.authorityEpoch, 3n);
  assert.equal(seated.command.case, 'setSeat');
  if (seated.command.case === 'setSeat') {
    assert.equal(seated.command.value.memberId, 'member-2');
    assert.equal(seated.command.value.seatNumber, 2);
  }
  // Omitting the seat number moves the member back to the rail, and an
  // omitted request ID is generated rather than sent empty.
  assert.equal(railed.command.case, 'setSeat');
  if (railed.command.case === 'setSeat') {
    assert.equal(railed.command.value.memberId, 'member-2');
    assert.equal(railed.command.value.seatNumber, undefined);
  }
  assert.notEqual(railed.requestId, '');
  assert.equal(railed.expectedStateVersion, 0n);
  assert.equal(railed.authorityEpoch, 0n);
  // A turn action carries its hand and per-game slot; the turn token is
  // passed through for a timeout action and defaults to 0 (no check) for
  // ordinary play, with a generated request ID.
  assert.equal(acted.sessionId, 'table');
  assert.equal(acted.requestId, 'act-request');
  assert.equal(acted.expectedStateVersion, 8n);
  assert.equal(acted.authorityEpoch, 3n);
  assert.equal(acted.expectedTurnToken, 5n);
  assert.equal(acted.command.case, 'act');
  if (acted.command.case === 'act') {
    assert.equal(acted.command.value.handId, 'hand-1');
    assert.equal(acted.command.value.action.case, 'hearts');
    if (acted.command.value.action.case === 'hearts') {
      const hearts = acted.command.value.action.value.action;
      assert.equal(hearts.case, 'playCard');
      if (hearts.case === 'playCard') {
        assert.equal(hearts.value.rank, Rank.TWO);
        assert.equal(hearts.value.suit, Suit.CLUBS);
      }
    }
  }
  assert.equal(ordinary.command.case, 'act');
  assert.notEqual(ordinary.requestId, '');
  assert.equal(ordinary.expectedTurnToken, 0n);
  if (ordinary.command.case === 'act') {
    assert.equal(ordinary.command.value.action.case, 'hearts');
    if (ordinary.command.value.action.case === 'hearts') {
      const hearts = ordinary.command.value.action.value.action;
      assert.equal(hearts.case, 'playCard');
      if (hearts.case === 'playCard') {
        assert.equal(hearts.value.rank, Rank.THREE);
      }
    }
  }
  assert.equal(settled.requestId, 'settle-request');
  assert.equal(settled.expectedStateVersion, 9n);
  assert.equal(settled.command.case, 'endHand');
  assert.equal(left.sessionId, 'table');
  assert.equal(left.requestId, 'leave-request');
  assert.equal(left.expectedStateVersion, 10n);
  assert.equal(left.authorityEpoch, 3n);
  assert.equal(left.command.case, 'leaveSession');
  // Default options still send the leave command, with a generated
  // request ID rather than an empty one.
  assert.equal(leftDefault.command.case, 'leaveSession');
  assert.notEqual(leftDefault.requestId, '');
  assert.equal(leftDefault.expectedStateVersion, 0n);
  assert.equal(rotated.sessionId, 'table');
  assert.equal(rotated.requestId, 'rotate-request');
  assert.equal(rotated.expectedStateVersion, 11n);
  assert.equal(rotated.authorityEpoch, 3n);
  assert.equal(rotated.command.case, 'rotateInvite');
  // Default options still send the rotate command, with a generated
  // request ID rather than an empty one.
  assert.equal(rotatedDefault.command.case, 'rotateInvite');
  assert.notEqual(rotatedDefault.requestId, '');
  assert.equal(rotatedDefault.expectedStateVersion, 0n);
  assert.equal(archived.sessionId, 'table');
  assert.equal(archived.requestId, 'archive-request');
  assert.equal(archived.expectedStateVersion, 12n);
  assert.equal(archived.authorityEpoch, 3n);
  assert.equal(archived.command.case, 'archive');
  // Default options still send the archive command, with a generated
  // request ID rather than an empty one.
  assert.equal(archivedDefault.command.case, 'archive');
  assert.notEqual(archivedDefault.requestId, '');
  assert.equal(archivedDefault.expectedStateVersion, 0n);
  assert.equal(restored.sessionId, 'table');
  assert.equal(restored.requestId, 'restore-request');
  assert.equal(restored.expectedStateVersion, 12n);
  assert.equal(restored.authorityEpoch, 3n);
  assert.equal(restored.command.case, 'restore');
  // Default options still send the restore command, with a generated
  // request ID rather than an empty one.
  assert.equal(restoredDefault.command.case, 'restore');
  assert.notEqual(restoredDefault.requestId, '');
  assert.equal(restoredDefault.expectedStateVersion, 0n);
  assert.equal(reset.sessionId, 'table');
  assert.equal(reset.requestId, 'reset-chips-request');
  assert.equal(reset.expectedStateVersion, 12n);
  assert.equal(reset.authorityEpoch, 3n);
  assert.equal(reset.command.case, 'resetChips');
  // Default options still send the resetChips command, with a generated
  // request ID rather than an empty one.
  assert.equal(resetDefault.command.case, 'resetChips');
  assert.notEqual(resetDefault.requestId, '');
  assert.equal(resetDefault.expectedStateVersion, 0n);
  assert.equal(moved.sessionId, 'table');
  assert.equal(moved.requestId, 'move-deal-request');
  assert.equal(moved.expectedStateVersion, 13n);
  assert.equal(moved.authorityEpoch, 3n);
  assert.equal(moved.command.case, 'moveDeal');
  if (moved.command.case === 'moveDeal') {
    assert.equal(moved.command.value.seatNumber, 3);
  }
  // Default options still send the moveDeal command, with a generated
  // request ID rather than an empty one.
  assert.equal(movedDefault.command.case, 'moveDeal');
  if (movedDefault.command.case === 'moveDeal') {
    assert.equal(movedDefault.command.value.seatNumber, 1);
  }
  assert.notEqual(movedDefault.requestId, '');
  assert.equal(movedDefault.expectedStateVersion, 0n);
  assert.equal(defaulted.sessionId, 'table');
  assert.equal(defaulted.requestId, 'set-default-stack-request');
  assert.equal(defaulted.expectedStateVersion, 14n);
  assert.equal(defaulted.authorityEpoch, 3n);
  assert.equal(defaulted.command.case, 'setDefaultStack');
  if (defaulted.command.case === 'setDefaultStack') {
    assert.equal(defaulted.command.value, 1000n);
  }
  // Default options still send the setDefaultStack command, with a
  // generated request ID rather than an empty one.
  assert.equal(defaultedDefault.command.case, 'setDefaultStack');
  if (defaultedDefault.command.case === 'setDefaultStack') {
    assert.equal(defaultedDefault.command.value, 500n);
  }
  assert.notEqual(defaultedDefault.requestId, '');
  assert.equal(defaultedDefault.expectedStateVersion, 0n);
  assert.equal(removed.sessionId, 'table');
  assert.equal(removed.requestId, 'remove-member-request');
  assert.equal(removed.expectedStateVersion, 15n);
  assert.equal(removed.authorityEpoch, 3n);
  assert.equal(removed.command.case, 'removeMember');
  if (removed.command.case === 'removeMember') {
    assert.equal(removed.command.value.memberId, 'member-3');
  }
  // Default options still send the removeMember command, with a generated
  // request ID rather than an empty one.
  assert.equal(removedDefault.command.case, 'removeMember');
  if (removedDefault.command.case === 'removeMember') {
    assert.equal(removedDefault.command.value.memberId, 'member-4');
  }
  assert.notEqual(removedDefault.requestId, '');
  assert.equal(removedDefault.expectedStateVersion, 0n);
  assert.equal(adjusted.sessionId, 'table');
  assert.equal(adjusted.requestId, 'adjust-stack-request');
  assert.equal(adjusted.expectedStateVersion, 16n);
  assert.equal(adjusted.authorityEpoch, 3n);
  assert.equal(adjusted.command.case, 'adjustStack');
  if (adjusted.command.case === 'adjustStack') {
    assert.equal(adjusted.command.value.memberId, 'member-5');
    assert.equal(adjusted.command.value.delta, 250n);
    assert.equal(adjusted.command.value.reason, 'rebuy');
    assert.equal(adjusted.command.value.kind, AdjustKind.GRANT);
  }
  // Default options still send the adjustStack command, with a generated
  // request ID rather than an empty one.
  assert.equal(adjustedDefault.command.case, 'adjustStack');
  if (adjustedDefault.command.case === 'adjustStack') {
    assert.equal(adjustedDefault.command.value.memberId, 'member-6');
    assert.equal(adjustedDefault.command.value.delta, -100n);
    assert.equal(adjustedDefault.command.value.reason, 'correction');
    assert.equal(adjustedDefault.command.value.kind, AdjustKind.CORRECTION);
  }
  assert.notEqual(adjustedDefault.requestId, '');
  assert.equal(adjustedDefault.expectedStateVersion, 0n);
  assert.equal(bulkAdjusted.sessionId, 'table');
  assert.equal(bulkAdjusted.requestId, 'bulk-adjust-stack-request');
  assert.equal(bulkAdjusted.expectedStateVersion, 17n);
  assert.equal(bulkAdjusted.authorityEpoch, 3n);
  assert.equal(bulkAdjusted.command.case, 'bulkAdjustStack');
  if (bulkAdjusted.command.case === 'bulkAdjustStack') {
    assert.equal(bulkAdjusted.command.value.adjustments.length, 2);
    const [grant, removal] = bulkAdjusted.command.value.adjustments;
    assert.equal(grant?.memberId, 'member-5');
    assert.equal(grant?.delta, 250n);
    assert.equal(grant?.reason, 'rebuy');
    assert.equal(grant?.kind, AdjustKind.GRANT);
    assert.equal(removal?.memberId, 'member-6');
    assert.equal(removal?.delta, -50n);
    assert.equal(removal?.reason, 'rake fix');
    assert.equal(removal?.kind, AdjustKind.REMOVAL);
  }
  // Default options still send the bulkAdjustStack command, with a
  // generated request ID rather than an empty one.
  assert.equal(bulkAdjustedDefault.command.case, 'bulkAdjustStack');
  if (bulkAdjustedDefault.command.case === 'bulkAdjustStack') {
    assert.equal(bulkAdjustedDefault.command.value.adjustments.length, 1);
    const [only] = bulkAdjustedDefault.command.value.adjustments;
    assert.equal(only?.memberId, 'member-7');
    assert.equal(only?.delta, 100n);
    assert.equal(only?.reason, 'correction');
    assert.equal(only?.kind, AdjustKind.CORRECTION);
  }
  assert.notEqual(bulkAdjustedDefault.requestId, '');
  assert.equal(bulkAdjustedDefault.expectedStateVersion, 0n);
});

test('listMySessions pages the caller sessions like the Dart helper', async () => {
  type SentRequest = ReturnType<typeof fromBinary<typeof ListMySessionsRequestSchema>>;
  const sent: { url: string; request: SentRequest }[] = [];
  const client = new DekkiClient('http://localhost', {
    fetch: async (url, init) => {
      sent.push({
        url: String(url),
        request: fromBinary(
          ListMySessionsRequestSchema,
          new Uint8Array(init?.body as Uint8Array),
        ),
      });
      const body = toBinary(
        ListMySessionsResponseSchema,
        create(ListMySessionsResponseSchema, {
          sessions: [
            {
              sessionId: 'table-1',
              title: 'Friday Hearts',
              phase: Phase.BETWEEN_HANDS,
              updatedAtUnixMs: 1234n,
            },
          ],
          nextPageToken: 'next-page',
        }),
      );
      return new Response(Buffer.from(body), { status: 200 });
    },
  });

  const page = await client.listMySessions({ pageToken: 'page-2', pageSize: 2 });
  assert.equal(page.sessions.length, 1);
  const [summary] = page.sessions;
  assert.equal(summary?.sessionId, 'table-1');
  assert.equal(summary?.title, 'Friday Hearts');
  assert.equal(summary?.phase, Phase.BETWEEN_HANDS);
  assert.equal(summary?.updatedAtUnixMs, 1234n);
  assert.equal(page.nextPageToken, 'next-page');

  // Default options read the first page at the default size.
  await client.listMySessions();

  assert.equal(sent.length, 2);
  for (const entry of sent) {
    assert.equal(
      entry.url,
      'http://localhost/dekki.card.v1.CardTableService/ListMySessions',
    );
  }
  assert.equal(sent[0]?.request.pageToken, 'page-2');
  assert.equal(sent[0]?.request.pageSize, 2);
  assert.equal(sent[1]?.request.pageToken, '');
  assert.equal(sent[1]?.request.pageSize, 50);
});

test('listHands pages a session hands like the Dart helper', async () => {
  type SentRequest = ReturnType<typeof fromBinary<typeof ListHandsRequestSchema>>;
  const sent: { url: string; request: SentRequest }[] = [];
  const client = new DekkiClient('http://localhost', {
    fetch: async (url, init) => {
      sent.push({
        url: String(url),
        request: fromBinary(
          ListHandsRequestSchema,
          new Uint8Array(init?.body as Uint8Array),
        ),
      });
      const body = toBinary(
        ListHandsResponseSchema,
        create(ListHandsResponseSchema, {
          hands: [
            {
              handId: 'hand-9',
              handNumber: 9n,
              outcome: HandOutcome.PLAYED,
              gameRunId: 'run-1',
              completedAtUnixMs: 5678n,
            },
          ],
          nextPageToken: 'next-page',
        }),
      );
      return new Response(Buffer.from(body), { status: 200 });
    },
  });

  const page = await client.listHands('table-1', { pageToken: 'page-2', pageSize: 2 });
  assert.equal(page.hands.length, 1);
  const [summary] = page.hands;
  assert.equal(summary?.handId, 'hand-9');
  assert.equal(summary?.handNumber, 9n);
  assert.equal(summary?.outcome, HandOutcome.PLAYED);
  assert.equal(summary?.gameRunId, 'run-1');
  assert.equal(summary?.completedAtUnixMs, 5678n);
  assert.equal(page.nextPageToken, 'next-page');

  // Default options read the first page at the default size.
  await client.listHands('table-1');

  assert.equal(sent.length, 2);
  for (const entry of sent) {
    assert.equal(
      entry.url,
      'http://localhost/dekki.card.v1.CardTableService/ListHands',
    );
    assert.equal(entry.request.sessionId, 'table-1');
  }
  assert.equal(sent[0]?.request.pageToken, 'page-2');
  assert.equal(sent[0]?.request.pageSize, 2);
  assert.equal(sent[1]?.request.pageToken, '');
  assert.equal(sent[1]?.request.pageSize, 50);
});

test('getHand fetches a hand summary and event page like the Dart helper', async () => {
  type SentRequest = ReturnType<typeof fromBinary<typeof GetHandRequestSchema>>;
  const sent: { url: string; request: SentRequest }[] = [];
  const client = new DekkiClient('http://localhost', {
    fetch: async (url, init) => {
      sent.push({
        url: String(url),
        request: fromBinary(
          GetHandRequestSchema,
          new Uint8Array(init?.body as Uint8Array),
        ),
      });
      const body = toBinary(
        GetHandResponseSchema,
        create(GetHandResponseSchema, {
          hand: {
            handId: 'hand-9',
            handNumber: 9n,
            outcome: HandOutcome.PLAYED,
            gameRunId: 'run-1',
            completedAtUnixMs: 5678n,
          },
          events: [{ cursor: 41n }],
          nextPageToken: 'next-page',
        }),
      );
      return new Response(Buffer.from(body), { status: 200 });
    },
  });

  const page = await client.getHand('table-1', 'hand-9', {
    pageToken: 'page-2',
    pageSize: 2,
  });
  assert.equal(page.hand?.handId, 'hand-9');
  assert.equal(page.hand?.handNumber, 9n);
  assert.equal(page.hand?.outcome, HandOutcome.PLAYED);
  assert.equal(page.events.length, 1);
  assert.equal(page.events[0]?.cursor, 41n);
  assert.equal(page.nextPageToken, 'next-page');

  // Default options read the first page at the default size.
  await client.getHand('table-1', 'hand-9');

  assert.equal(sent.length, 2);
  for (const entry of sent) {
    assert.equal(
      entry.url,
      'http://localhost/dekki.card.v1.CardTableService/GetHand',
    );
    assert.equal(entry.request.sessionId, 'table-1');
    assert.equal(entry.request.handId, 'hand-9');
  }
  assert.equal(sent[0]?.request.pageToken, 'page-2');
  assert.equal(sent[0]?.request.pageSize, 2);
  assert.equal(sent[1]?.request.pageToken, '');
  assert.equal(sent[1]?.request.pageSize, 50);
});

test('listChipEntries pages a session ledger like the Dart helper', async () => {
  type SentRequest = ReturnType<
    typeof fromBinary<typeof ListChipEntriesRequestSchema>
  >;
  const sent: { url: string; request: SentRequest }[] = [];
  const client = new DekkiClient('http://localhost', {
    fetch: async (url, init) => {
      sent.push({
        url: String(url),
        request: fromBinary(
          ListChipEntriesRequestSchema,
          new Uint8Array(init?.body as Uint8Array),
        ),
      });
      const body = toBinary(
        ListChipEntriesResponseSchema,
        create(ListChipEntriesResponseSchema, {
          entries: [
            {
              entryId: 'entry-7',
              sessionId: 'table-1',
              handId: 'hand-9',
              memberId: 'member-2',
              delta: -25n,
              balanceAfter: 975n,
              reason: 'settlement',
              kind: ChipEntryKind.AWARD,
              eventCursor: 41n,
            },
          ],
          nextPageToken: 'next-page',
        }),
      );
      return new Response(Buffer.from(body), { status: 200 });
    },
  });

  const page = await client.listChipEntries('table-1', {
    pageToken: 'page-2',
    pageSize: 2,
  });
  assert.equal(page.entries.length, 1);
  const [entry] = page.entries;
  assert.equal(entry?.entryId, 'entry-7');
  assert.equal(entry?.sessionId, 'table-1');
  assert.equal(entry?.handId, 'hand-9');
  assert.equal(entry?.memberId, 'member-2');
  assert.equal(entry?.delta, -25n);
  assert.equal(entry?.balanceAfter, 975n);
  assert.equal(entry?.reason, 'settlement');
  assert.equal(entry?.kind, ChipEntryKind.AWARD);
  assert.equal(entry?.eventCursor, 41n);
  assert.equal(page.nextPageToken, 'next-page');

  // Default options read the first page at the default size.
  await client.listChipEntries('table-1');

  assert.equal(sent.length, 2);
  for (const sentEntry of sent) {
    assert.equal(
      sentEntry.url,
      'http://localhost/dekki.card.v1.CardTableService/ListChipEntries',
    );
    assert.equal(sentEntry.request.sessionId, 'table-1');
  }
  assert.equal(sent[0]?.request.pageToken, 'page-2');
  assert.equal(sent[0]?.request.pageSize, 2);
  assert.equal(sent[1]?.request.pageToken, '');
  assert.equal(sent[1]?.request.pageSize, 50);
});

test('reportName reports a member or the title like the Dart helper', async () => {
  type SentRequest = ReturnType<
    typeof fromBinary<typeof ReportNameRequestSchema>
  >;
  const sent: { url: string; request: SentRequest }[] = [];
  const client = new DekkiClient('http://localhost', {
    fetch: async (url, init) => {
      sent.push({
        url: String(url),
        request: fromBinary(
          ReportNameRequestSchema,
          new Uint8Array(init?.body as Uint8Array),
        ),
      });
      const body = toBinary(
        ReportNameResponseSchema,
        create(ReportNameResponseSchema, { reportId: 'report-3' }),
      );
      return new Response(Buffer.from(body), { status: 200 });
    },
  });

  const report = await client.reportName({
    sessionId: 'table-1',
    reportedMemberId: 'member-2',
    reason: ReportReason.OFFENSIVE_NAME,
    detail: 'see chat',
    requestId: 'req-1',
  });
  assert.equal(report.reportId, 'report-3');

  // Omitting the member targets the table title; the request ID and
  // detail default to a generated ID and empty text.
  await client.reportName({
    sessionId: 'table-1',
    reason: ReportReason.SPAM,
  });

  assert.equal(sent.length, 2);
  for (const sentEntry of sent) {
    assert.equal(
      sentEntry.url,
      'http://localhost/dekki.card.v1.CardTableService/ReportName',
    );
    assert.equal(sentEntry.request.sessionId, 'table-1');
  }
  assert.equal(sent[0]?.request.requestId, 'req-1');
  assert.equal(sent[0]?.request.reportedMemberId, 'member-2');
  assert.equal(sent[0]?.request.reason, ReportReason.OFFENSIVE_NAME);
  assert.equal(sent[0]?.request.detail, 'see chat');
  assert.ok(sent[1]?.request.requestId);
  assert.equal(sent[1]?.request.reportedMemberId, '');
  assert.equal(sent[1]?.request.reason, ReportReason.SPAM);
  assert.equal(sent[1]?.request.detail, '');
});

test('blockMember and unblockMember send member IDs like the Dart helpers', async () => {
  type BlockSentRequest = ReturnType<
    typeof fromBinary<typeof BlockMemberRequestSchema>
  >;
  type UnblockSentRequest = ReturnType<
    typeof fromBinary<typeof UnblockMemberRequestSchema>
  >;
  const blockSent: { url: string; request: BlockSentRequest }[] = [];
  const unblockSent: { url: string; request: UnblockSentRequest }[] = [];
  const client = new DekkiClient('http://localhost', {
    fetch: async (url, init) => {
      if (String(url).endsWith('/BlockMember')) {
        blockSent.push({
          url: String(url),
          request: fromBinary(
            BlockMemberRequestSchema,
            new Uint8Array(init?.body as Uint8Array),
          ),
        });
        const body = toBinary(
          BlockMemberResponseSchema,
          create(BlockMemberResponseSchema, { blocked: true }),
        );
        return new Response(Buffer.from(body), { status: 200 });
      }
      unblockSent.push({
        url: String(url),
        request: fromBinary(
          UnblockMemberRequestSchema,
          new Uint8Array(init?.body as Uint8Array),
        ),
      });
      const body = toBinary(
        UnblockMemberResponseSchema,
        create(UnblockMemberResponseSchema, { blocked: false }),
      );
      return new Response(Buffer.from(body), { status: 200 });
    },
  });

  const blocked = await client.blockMember({
    sessionId: 'table-1',
    memberId: 'member-2',
    requestId: 'req-1',
  });
  assert.equal(blocked.blocked, true);

  // The request ID defaults to a generated ID.
  const unblocked = await client.unblockMember({
    sessionId: 'table-1',
    memberId: 'member-2',
  });
  assert.equal(unblocked.blocked, false);

  assert.equal(blockSent.length, 1);
  assert.equal(
    blockSent[0]?.url,
    'http://localhost/dekki.card.v1.CardTableService/BlockMember',
  );
  assert.equal(blockSent[0]?.request.requestId, 'req-1');
  assert.equal(blockSent[0]?.request.sessionId, 'table-1');
  assert.equal(blockSent[0]?.request.memberId, 'member-2');

  assert.equal(unblockSent.length, 1);
  assert.equal(
    unblockSent[0]?.url,
    'http://localhost/dekki.card.v1.CardTableService/UnblockMember',
  );
  assert.ok(unblockSent[0]?.request.requestId);
  assert.equal(unblockSent[0]?.request.sessionId, 'table-1');
  assert.equal(unblockSent[0]?.request.memberId, 'member-2');
});

test('entry point exports the command schema and error detail types', () => {
  // A direct applyCommand caller (like the Hearts example) names these
  // without importing generated paths; DekkiError.details is ErrorInfo[].
  assert.equal(EntryApplyCommandRequestSchema, ApplyCommandRequestSchema);
  assert.equal(EntryTurnCommandSchema, TurnCommandSchema);
  assert.equal(EntrySetReadySchema, SetReadySchema);
  const ready: SetReady = create(EntrySetReadySchema, { ready: true });
  assert.equal(ready.ready, true);
  const turn: TurnCommand = create(EntryTurnCommandSchema, { handId: 'hand-1' });
  assert.equal(turn.handId, 'hand-1');
  const request: ApplyCommandRequest = create(EntryApplyCommandRequestSchema, {
    sessionId: 'table',
  });
  assert.equal(request.sessionId, 'table');
  const detail: ErrorInfo = create(ErrorInfoSchema, { domain: 'dekki.card.v1' });
  assert.equal(detail.domain, 'dekki.card.v1');
});
