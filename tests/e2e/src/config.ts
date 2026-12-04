// Configuration for the #191 end-to-end suite.
//
// The suite talks to one deployed (or local) service endpoint and nothing
// else. It never reads service-account keys: staging auth is anonymous
// sign-in through Identity Platform (#61/#173) with the public web API key,
// and local runs use the test verifier's `test:` tokens.
export interface E2EConfig {
  /** Service base URL, e.g. https://dekki-table-service-abc-uc.a.run.app. */
  url: string;
  /** How test principals sign in. Defaults to `test` for loopback URLs, else `identity-platform`. */
  authMode: 'test' | 'identity-platform';
  /** Identity Platform web API key (public client key, CI secret). Only for `identity-platform` mode. */
  identityApiKey: string | undefined;
  /** Identity Toolkit base URL. Defaults to the public endpoint; override for the Auth emulator. */
  identityBaseUrl: string;
  /** Image digest under test, recorded in the report when the workflow supplies one. */
  imageDigest: string | undefined;
  /** Short run id; every table and display name is prefixed `e2e-<runId>`. */
  runId: string;
  /** Where the JSON report is written. */
  reportPath: string;
}

function isLoopback(url: string): boolean {
  try {
    const host = new URL(url).hostname;
    return host === 'localhost' || host === '127.0.0.1' || host === '[::1]';
  } catch {
    return false;
  }
}

function randomRunId(): string {
  const suffix = Math.random().toString(36).slice(2, 8);
  return `${Date.now().toString(36)}-${suffix}`;
}

export function loadConfig(env: NodeJS.ProcessEnv = process.env): E2EConfig {
  const url = env.DEKKI_E2E_URL ?? 'http://127.0.0.1:8080';
  const authMode =
    env.DEKKI_E2E_AUTH === 'test' || env.DEKKI_E2E_AUTH === 'identity-platform'
      ? env.DEKKI_E2E_AUTH
      : isLoopback(url)
        ? 'test'
        : 'identity-platform';
  return {
    url: url.replace(/\/+$/, ''),
    authMode,
    identityApiKey: env.DEKKI_E2E_IDENTITY_API_KEY,
    identityBaseUrl:
      env.DEKKI_E2E_IDENTITY_BASE_URL ?? 'https://identitytoolkit.googleapis.com',
    imageDigest: env.DEKKI_E2E_IMAGE_DIGEST,
    runId: env.DEKKI_E2E_RUN_ID ?? randomRunId(),
    reportPath: env.DEKKI_E2E_REPORT ?? 'e2e-report.json',
  };
}

export function validateConfig(config: E2EConfig): void {
  if (config.authMode === 'identity-platform' && !config.identityApiKey) {
    throw new Error(
      'DEKKI_E2E_AUTH=identity-platform needs DEKKI_E2E_IDENTITY_API_KEY ' +
        '(the Identity Platform web API key, provisioned as the DEKKI_STAGING_IDENTITY_API_KEY secret; see tests/e2e/README.md).',
    );
  }
}
