import assert from 'node:assert/strict';
import test from 'node:test';

import { create } from '@bufbuild/protobuf';
import { DekkiClient } from '../src/client';
import { ReadEventsResponseSchema } from '../src/gen/dekki/card/v1/history_pb';

class ResetClient extends DekkiClient {
  readonly reads: bigint[] = [];

  override async readEvents(_sessionId: string, { afterCursor = 0n } = {}) {
    this.reads.push(afterCursor);
    if (afterCursor === 10n) {
      return create(ReadEventsResponseSchema, {
        nextCursor: 20n,
        resetSnapshot: { eventCursor: 20n },
      });
    }
    assert.equal(afterCursor, 20n);
    return create(ReadEventsResponseSchema, {
      events: [{ cursor: 21n }],
      nextCursor: 21n,
    });
  }
}

test('pollEvents applies the reset snapshot before delivering later events', async () => {
  const client = new ResetClient('http://localhost');
  const delivered: bigint[] = [];
  const lastCursor = await client.pollEvents('session', {
    afterCursor: 10n,
    intervalMs: 0,
    onReset: async (snapshot) => {
      await new Promise<void>((resolve) => setTimeout(resolve, 10));
      delivered.push(snapshot.eventCursor);
    },
    onEvent: (event) => {
      assert.deepEqual(delivered, [20n]);
      delivered.push(event.cursor);
      return false;
    },
  });
  assert.deepEqual(client.reads, [10n, 20n]);
  assert.deepEqual(delivered, [20n, 21n]);
  assert.equal(lastCursor, 21n);
});

test('pollEvents rejects a reset without a reset callback', async () => {
  const client = new ResetClient('http://localhost');
  await assert.rejects(
    client.pollEvents('session', {
      afterCursor: 10n,
      intervalMs: 0,
      onEvent: () => assert.fail('An event was delivered after an unapplied reset'),
    }),
    /without an onReset callback/,
  );
  assert.deepEqual(client.reads, [10n]);
});
