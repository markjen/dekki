// Unit tests for the anonymous sign-in request shape (#191).
//
// These run against a local stub of the Identity Toolkit endpoint — they
// verify the request the suite sends (path, key query, returnSecureToken)
// and the token extraction, not a real Identity Platform project.
import assert from 'node:assert/strict';
import { createServer, type IncomingMessage, type ServerResponse } from 'node:http';
import test from 'node:test';
import { signInAnonymous, testPrincipalToken } from '../src/auth';

function stubIdentityToolkit(): Promise<{
  url: string;
  requests: { path: string; body: unknown }[];
  close: () => Promise<void>;
}> {
  const requests: { path: string; body: unknown }[] = [];
  const server = createServer((req: IncomingMessage, res: ServerResponse) => {
    let raw = '';
    req.on('data', (chunk) => {
      raw += chunk;
    });
    req.on('end', () => {
      requests.push({ path: req.url ?? '', body: raw === '' ? null : JSON.parse(raw) });
      res.writeHead(200, { 'Content-Type': 'application/json' });
      res.end(JSON.stringify({ idToken: 'stub-id-token', localId: 'stub-user-1' }));
    });
  });
  return new Promise((resolve) => {
    server.listen(0, '127.0.0.1', () => {
      const address = server.address();
      if (typeof address !== 'object' || address === null) {
        throw new Error('stub server did not bind');
      }
      resolve({
        url: `http://127.0.0.1:${address.port}`,
        requests,
        close: () =>
          new Promise<void>((done) => {
            server.close(() => done());
          }),
      });
    });
  });
}

test('anonymous sign-in posts returnSecureToken with the API key', async () => {
  const stub = await stubIdentityToolkit();
  try {
    const principal = await signInAnonymous('test-api-key', stub.url);
    assert.equal(principal.token, 'stub-id-token');
    assert.equal(principal.subject, 'stub-user-1');
    assert.equal(stub.requests.length, 1);
    assert.equal(
      stub.requests[0]?.path,
      '/v1/accounts:signUp?key=test-api-key',
    );
    assert.deepEqual(stub.requests[0]?.body, { returnSecureToken: true });
  } finally {
    await stub.close();
  }
});

test('anonymous sign-in surfaces the Identity Toolkit error', async () => {
  const server = createServer((_req: IncomingMessage, res: ServerResponse) => {
    res.writeHead(400, { 'Content-Type': 'application/json' });
    res.end(JSON.stringify({ error: { message: 'API key not valid' } }));
  });
  await new Promise<void>((resolve) => {
    server.listen(0, '127.0.0.1', () => resolve());
  });
  try {
    const address = server.address();
    assert.ok(typeof address === 'object' && address !== null);
    await assert.rejects(
      signInAnonymous('bad-key', `http://127.0.0.1:${address.port}`),
      /API key not valid/,
    );
  } finally {
    await new Promise<void>((done) => {
      server.close(() => done());
    });
  }
});

test('test-principal tokens use the e2e subject prefix', () => {
  const owner = testPrincipalToken('run1', 'owner');
  const joiner = testPrincipalToken('run1', 'joiner');
  assert.equal(owner.token, 'test:e2e-run1-owner');
  assert.equal(joiner.token, 'test:e2e-run1-joiner');
  assert.notEqual(owner.token, joiner.token);
});
