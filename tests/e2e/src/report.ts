// The step ledger for the #191 suite.
//
// Every step ends `pass`, `skip` or `fail`:
//
// - `pass`: the behavior held against the endpoint under test.
// - `skip`: the behavior is not shipped yet. The `blockedBy` names the
//   issue/slice (e.g. `#73 game-flow slice`), so a green gate run still
//   shows exactly what it did not cover. A skipped step never fails the run.
// - `fail`: the behavior is shipped (or the endpoint is unreachable) and
//   did not hold. Any failure fails the run and blocks promotion.
// - `failSuite`: an exception outside any step (between steps, or after
//   the last step finished). It records a failed `suite` entry so the run
//   still writes a failed report carrying the original message (#463);
//   unlike `fail` it never throws, so it cannot mask the original error.
//
// Network-bound steps retry once (#191 flakiness budget); a retried pass is
// reported as such (`retried: true`).
import { appendFileSync, mkdirSync, writeFileSync } from 'node:fs';
import { dirname } from 'node:path';

export type StepStatus = 'pass' | 'skip' | 'fail';

export interface StepResult {
  name: string;
  status: StepStatus;
  /** Human-readable outcome; never contains a token. */
  detail: string;
  /** Issue/slice blocking a skipped step, e.g. `#73 game-flow slice`. */
  blockedBy?: string;
  /** True when the step passed only after the one allowed retry. */
  retried?: boolean;
  durationMs: number;
}

export interface RunReport {
  runId: string;
  url: string;
  imageDigest: string | undefined;
  startedAt: string;
  finishedAt: string;
  verdict: 'pass' | 'fail';
  steps: StepResult[];
  cleanup: string[];
}

export class StepLedger {
  private readonly steps: StepResult[] = [];
  private readonly cleanupNotes: string[] = [];
  private current: { name: string; started: number } | undefined;

  constructor(
    private readonly runId: string,
    private readonly url: string,
    private readonly imageDigest: string | undefined,
    private readonly startedAt: Date = new Date(),
  ) {}

  start(name: string): void {
    this.current = { name, started: Date.now() };
  }

  private finish(status: StepStatus, detail: string, extra: Partial<StepResult> = {}): void {
    if (!this.current) {
      throw new Error('StepLedger.finish called with no step started');
    }
    this.steps.push({
      name: this.current.name,
      status,
      detail,
      durationMs: Date.now() - this.current.started,
      ...extra,
    });
    this.current = undefined;
  }

  pass(detail: string, extra: Partial<StepResult> = {}): void {
    this.finish('pass', detail, extra);
  }

  skip(detail: string, blockedBy: string): void {
    this.finish('skip', detail, { blockedBy });
  }

  fail(detail: string): void {
    this.finish('fail', detail);
  }

  /**
   * Record a failure that happened outside any step — an exception
   * between steps, or after the last step finished (#463). Unlike `fail`,
   * this never throws when no step is active: the runner's outer handler
   * calls it after catching an unexpected error, and throwing there would
   * mask the original error and skip writing the report. The entry is a
   * failed `suite` step, so the verdict flips to `fail` through the
   * existing `failed` check and the report still carries the message.
   */
  failSuite(detail: string): void {
    this.steps.push({
      name: 'suite',
      status: 'fail',
      detail,
      durationMs: 0,
    });
  }

  cleanupNote(note: string): void {
    this.cleanupNotes.push(note);
  }

  get failed(): boolean {
    return this.steps.some((step) => step.status === 'fail');
  }

  get failedSteps(): StepResult[] {
    return this.steps.filter((step) => step.status === 'fail');
  }

  report(): RunReport {
    return {
      runId: this.runId,
      url: this.url,
      imageDigest: this.imageDigest,
      startedAt: this.startedAt.toISOString(),
      finishedAt: new Date().toISOString(),
      verdict: this.failed ? 'fail' : 'pass',
      steps: this.steps,
      cleanup: this.cleanupNotes,
    };
  }

  writeReport(path: string): RunReport {
    const report = this.report();
    mkdirSync(dirname(path), { recursive: true });
    writeFileSync(path, `${JSON.stringify(report, null, 2)}\n`);
    return report;
  }

  printSummary(): void {
    const report = this.report();
    const rows = report.steps.map(
      (step) =>
        `${step.status === 'pass' ? 'PASS' : step.status === 'skip' ? 'SKIP' : 'FAIL'}  ${step.name} — ${step.detail}${step.blockedBy ? ` (blocked: ${step.blockedBy})` : ''}${step.retried ? ' [retried]' : ''}`,
    );
    console.log(rows.join('\n'));
    console.log(`Verdict: ${report.verdict.toUpperCase()} (${report.steps.length} steps, ${report.steps.filter((s) => s.status === 'skip').length} skipped)`);
    const summaryPath = process.env.GITHUB_STEP_SUMMARY;
    if (summaryPath) {
      const lines = [
        `## E2E against staging — ${report.verdict.toUpperCase()}`,
        '',
        `Endpoint: \`${report.url}\`${report.imageDigest ? ` · digest: \`${report.imageDigest}\`` : ''}`,
        '',
        '| Step | Result | Detail |',
        '| --- | --- | --- |',
        ...report.steps.map(
          (step) =>
            `| ${step.name} | ${step.status}${step.retried ? ' (retried)' : ''} | ${step.detail}${step.blockedBy ? ` — blocked: ${step.blockedBy}` : ''} |`,
        ),
      ];
      appendFileSync(summaryPath, `${lines.join('\n')}\n`);
    }
  }
}

/** Preserve the HTTP status of a direct-fetch probe for the retry policy. */
export class ProbeHttpError extends Error {
  constructor(probe: string, readonly httpStatus: number) {
    super(`${probe} answered HTTP ${httpStatus}`);
  }
}

/** True when the error looks like a transient network failure worth one retry. */
export function isRetryable(error: unknown): boolean {
  if (error instanceof TypeError) {
    return true; // fetch failed: connection refused, reset, DNS, ...
  }
  if (typeof error === 'object' && error !== null && 'httpStatus' in error) {
    const status = (error as { httpStatus: unknown }).httpStatus;
    return status === 502 || status === 503 || status === 504;
  }
  return false;
}

/**
 * Run `fn` once, retrying a single time when it fails with a retryable
 * (network-bound) error. Returns whether the retry was used.
 */
export async function withOneRetry<T>(
  fn: () => Promise<T>,
  networkBound: boolean,
): Promise<{ value: T; retried: boolean }> {
  try {
    return { value: await fn(), retried: false };
  } catch (error) {
    if (networkBound && isRetryable(error)) {
      await new Promise((resolve) => setTimeout(resolve, 1000));
      return { value: await fn(), retried: true };
    }
    throw error;
  }
}

/**
 * Run one idempotent call, retrying a transient failure (a dropped
 * connection or a 502/503/504, such as a Firestore `UNAVAILABLE` the
 * service answers as 503) up to `attempts` times in all, with a
 * doubling backoff from `delayMs` (#745). A scripted hand makes about a
 * hundred calls, so the step-level single retry cannot absorb one blip
 * mid-hand: each call retries on its own instead. Callers keep the
 * request ID fixed across attempts, so a command that committed before
 * the failure replays its receipt instead of applying twice. `onRetry`
 * is told about each retry so the run can report it.
 */
export async function retryTransient<T>(
  fn: () => Promise<T>,
  options: { attempts?: number; delayMs?: number; onRetry?: (error: unknown) => void } = {},
): Promise<T> {
  const attempts = options.attempts ?? 3;
  let delay = options.delayMs ?? 500;
  for (let attempt = 1; ; attempt++) {
    try {
      return await fn();
    } catch (error) {
      if (attempt >= attempts || !isRetryable(error)) throw error;
      options.onRetry?.(error);
      await new Promise((resolve) => setTimeout(resolve, delay));
      delay *= 2;
    }
  }
}
