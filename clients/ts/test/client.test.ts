import assert from 'node:assert/strict';
import { getEventListeners } from 'node:events';
import { createServer } from 'node:http';
import type { AddressInfo } from 'node:net';
import test from 'node:test';
import { setImmediate, setTimeout } from 'node:timers/promises';

import { create, toBinary } from '@bufbuild/protobuf';
import { DekkiClient, DekkiError } from '../src/client';
import { ErrorInfoSchema } from '../src/gen/dekki/card/v1/common_pb';
import { ReadEventsResponseSchema } from '../src/gen/dekki/card/v1/history_pb';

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
