import assert from 'node:assert/strict';
import test from 'node:test';
import { fetchForRevision } from '../src/revision';

test('fails the gate when a later rollout changes the serving revision', async () => {
  let revision = 'staging-00001-first';
  const fetchImpl: typeof fetch = async () => new Response('ok', {
    headers: { 'x-dekki-revision': revision },
  });
  const checkedFetch = fetchForRevision(revision, fetchImpl);

  assert.equal(await (await checkedFetch('https://staging.example')).text(), 'ok');
  revision = 'staging-00002-next';
  await assert.rejects(checkedFetch('https://staging.example'), /received staging-00002-next/);
});

test('requires the revision header only when a revision is configured', async () => {
  const fetchImpl: typeof fetch = async () => new Response('ok');
  const checkedFetch = fetchForRevision('staging-00001-first', fetchImpl);
  await assert.rejects(checkedFetch('https://staging.example'), /no revision header/);
  assert.equal(fetchForRevision(undefined, fetchImpl), fetchImpl);
});
