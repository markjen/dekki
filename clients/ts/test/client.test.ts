import assert from 'node:assert/strict';
import test from 'node:test';

import { create } from '@bufbuild/protobuf';
import { DekkiClient } from '../src/client';
import { ReadEventsResponseSchema } from '../src/gen/dekki/card/v1/history_pb';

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
