// Unit tests for the step ledger (#191, #463).
//
// The #463 case: an exception between steps — after the last step
// finished, or before the first started — must still produce a failed
// report carrying the original message, not a second throw from the
// ledger masking it.
import assert from 'node:assert/strict';
import { mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import test from 'node:test';
import { isRetryable, ProbeHttpError, retryTransient, StepLedger, withOneRetry } from '../src/report';

function ledger(): StepLedger {
  return new StepLedger('run-463', 'http://127.0.0.1:8080', undefined);
}

test('HTTP probes classify only transient gateway responses as retryable', () => {
  for (const status of [502, 503, 504]) {
    assert.equal(isRetryable(new ProbeHttpError('GET /health', status)), true);
  }
  for (const status of [401, 404, 429, 500]) {
    assert.equal(isRetryable(new ProbeHttpError('GET /health', status)), false);
  }
});

test('a transient HTTP probe failure can pass on the allowed retry', async () => {
  let attempts = 0;
  const result = await withOneRetry(async () => {
    attempts++;
    if (attempts === 1) {
      throw new ProbeHttpError('ProtoJSON catalog call', 503);
    }
    return 'ok';
  }, true);
  assert.equal(attempts, 2);
  assert.deepEqual(result, { value: 'ok', retried: true });
});

test('a call retries transient failures and passes (#745)', async () => {
  let attempts = 0;
  let retries = 0;
  const value = await retryTransient(
    async () => {
      attempts++;
      if (attempts < 3) throw new ProbeHttpError('ApplyCommand', 503);
      return 'committed';
    },
    { delayMs: 1, onRetry: () => retries++ },
  );
  assert.equal(value, 'committed');
  assert.equal(attempts, 3);
  assert.equal(retries, 2);
});

test('a call gives up after its attempts and never retries a refusal (#745)', async () => {
  let attempts = 0;
  await assert.rejects(
    retryTransient(
      async () => {
        attempts++;
        throw new ProbeHttpError('ApplyCommand', 503);
      },
      { attempts: 2, delayMs: 1 },
    ),
  );
  assert.equal(attempts, 2);

  attempts = 0;
  await assert.rejects(
    retryTransient(
      async () => {
        attempts++;
        throw new ProbeHttpError('ApplyCommand', 400);
      },
      { delayMs: 1 },
    ),
  );
  assert.equal(attempts, 1);
});

test('in-step failure records the failed step and fails the run', () => {
  const l = ledger();
  l.start('health');
  l.fail('health check failed: GET /health answered HTTP 500');
  const report = l.report();
  assert.equal(report.verdict, 'fail');
  assert.equal(report.steps.length, 1);
  assert.equal(report.steps[0]?.name, 'health');
  assert.equal(report.steps[0]?.status, 'fail');
  assert.equal(
    report.steps[0]?.detail,
    'health check failed: GET /health answered HTTP 500',
  );
});

test('fail with no step started still throws (in-step use only)', () => {
  const l = ledger();
  assert.throws(
    () => l.fail('suite error: boom'),
    /StepLedger\.finish called with no step started/,
  );
});

test('suite failure after a passing step keeps the pass and fails the run (#463)', () => {
  const l = ledger();
  l.start('health');
  l.pass('GET /health and /readyz both answer {"status":"ok"}');
  // Repro from #463: a step finished, then a suite-level error arrives.
  // The old `fail` call threw here, masking the original error.
  assert.doesNotThrow(() =>
    l.failSuite('suite error: Error: connection reset between steps'),
  );
  const report = l.report();
  assert.equal(report.verdict, 'fail');
  assert.equal(report.steps.length, 2);
  assert.equal(report.steps[0]?.status, 'pass');
  assert.equal(report.steps[1]?.name, 'suite');
  assert.equal(report.steps[1]?.status, 'fail');
  assert.equal(
    report.steps[1]?.detail,
    'suite error: Error: connection reset between steps',
  );
});

test('suite failure with no steps at all still writes a failed report (#463)', () => {
  const l = ledger();
  l.failSuite('suite error: Error: crashed before the first step');
  const dir = mkdtempSync(join(tmpdir(), 'dekki-e2e-report-'));
  try {
    const path = join(dir, 'e2e-report.json');
    const report = l.writeReport(path);
    assert.equal(report.verdict, 'fail');
    const written = JSON.parse(readFileSync(path, 'utf8')) as ReturnType<
      StepLedger['report']
    >;
    assert.equal(written.verdict, 'fail');
    assert.equal(written.steps.length, 1);
    assert.equal(written.steps[0]?.name, 'suite');
    assert.equal(written.steps[0]?.status, 'fail');
    assert.equal(
      written.steps[0]?.detail,
      'suite error: Error: crashed before the first step',
    );
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});
