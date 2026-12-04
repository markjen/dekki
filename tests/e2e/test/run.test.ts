import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import test from 'node:test';
import type { RunReport } from '../src/report';

test('invalid startup configuration writes a failed suite report', () => {
  const dir = mkdtempSync(join(tmpdir(), 'dekki-e2e-config-'));
  try {
    const reportPath = join(dir, 'report.json');
    const result = spawnSync(process.execPath, ['--import', 'tsx', 'src/run.ts'], {
      cwd: new URL('..', import.meta.url),
      env: {
        ...process.env,
        DEKKI_E2E_URL: 'http://127.0.0.1:1',
        DEKKI_E2E_AUTH: 'identity-platform',
        DEKKI_E2E_IDENTITY_API_KEY: '',
        DEKKI_E2E_RUN_ID: 'missing-key',
        DEKKI_E2E_REPORT: reportPath,
        GITHUB_STEP_SUMMARY: '',
      },
      encoding: 'utf8',
      timeout: 10_000,
    });
    assert.ifError(result.error);
    assert.equal(result.status, 1, result.stderr);

    const report = JSON.parse(readFileSync(reportPath, 'utf8')) as RunReport;
    assert.equal(report.runId, 'missing-key');
    assert.equal(report.verdict, 'fail');
    assert.equal(report.steps.length, 1);
    assert.equal(report.steps[0]?.name, 'suite');
    assert.equal(report.steps[0]?.status, 'fail');
    assert.match(
      report.steps[0]?.detail ?? '',
      /DEKKI_E2E_AUTH=identity-platform needs DEKKI_E2E_IDENTITY_API_KEY/,
    );
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});
