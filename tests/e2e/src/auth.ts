// Test-principal sign-in for the #191 suite.
//
// Two modes, both through the normal sign-in flow — never a service-account
// key (#191 Credentials):
//
// - `test`: the local test verifier (`DEKKI_AUTH_MODE=test`, feature
//   `test-principal`) accepts `test:<subject>` tokens. Used for loopback
//   runs against a local server.
// - `identity-platform`: anonymous sign-up through the Identity Toolkit
//   REST endpoint with the public web API key. The returned ID token is
//   what the service verifies (#173). The API key is a public client key,
//   not a credential: it only identifies the Firebase project.
//
// Tokens are never logged; only the subject (`localId` / test subject) is
// recorded in the report.
export interface TestPrincipal {
  /** Bearer <redacted> for the service. */
  token: string;
  /** Stable subject for this principal (test subject or Identity Platform localId). */
  subject: string;
}

export function testPrincipalToken(runId: string, role: 'owner' | 'joiner'): TestPrincipal {
  const subject = `e2e-${runId}-${role}`;
  return { token: `test:${subject}`, subject };
}

interface SignUpResponse {
  idToken?: string;
  localId?: string;
  error?: { message?: string };
}

/** Anonymous sign-in: one fresh Identity Platform user per call. */
export async function signInAnonymous(
  apiKey: string,
  baseUrl: string,
  fetchImpl: typeof fetch = fetch,
): Promise<TestPrincipal> {
  const endpoint = `${baseUrl.replace(/\/+$/, '')}/v1/accounts:signUp?key=${encodeURIComponent(apiKey)}`;
  const response = await fetchImpl(endpoint, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ returnSecureToken: true }),
  });
  const body = (await response.json()) as SignUpResponse;
  if (!response.ok) {
    throw new Error(
      `anonymous sign-in failed: HTTP ${response.status} ${body.error?.message ?? 'unknown error'}`,
    );
  }
  if (!body.idToken || !body.localId) {
    throw new Error('anonymous sign-in failed: response carried no idToken/localId');
  }
  return { token: body.idToken, subject: body.localId };
}
