# End-to-end suite against staging (#191)

Runs the table service end to end from the outside, the way a player would:
health probes, the Connect catalog in binary and ProtoJSON (reusing the #181
Node client), anonymous sign-in through Identity Platform (#61, token verified
by the service, #173), table create / join-by-invite / seat / play, and
restart resume from the event cursor. Steps whose features have not landed
yet record `skip` with the blocking issue instead of failing the gate; a
served step that misbehaves fails the run and blocks promotion.

## Running it

```sh
npm --prefix clients/ts ci   # the suite imports the #181 Node client
npm --prefix tests/e2e ci
```

Local server (test verifier, in-memory store, and throwaway invite keys):

```sh
DEKKI_AUTH_MODE=test \
DEKKI_INVITE_INDEX_KEYS="1:$(printf '%064d' 1)" \
DEKKI_INVITE_WRAP_KEY="$(printf '%064d' 2)" \
cargo run --locked -p dekki-service --features test-principal
DEKKI_E2E_URL=http://127.0.0.1:8080 npm --prefix tests/e2e run run
```

Staging (anonymous Identity Platform sign-in, no service-account keys):

```sh
DEKKI_E2E_URL=https://<staging-service-url> \
DEKKI_E2E_AUTH=identity-platform \
DEKKI_E2E_IDENTITY_API_KEY=<firebase-web-api-key> \
npm --prefix tests/e2e run run
```

The report is written to `e2e-report.json` (`DEKKI_E2E_REPORT` overrides the
path) and a summary table is printed to stdout. Exit 0 means every served
step passed; exit 1 means a step failed. Skipped steps never fail the run.
An exception outside any step is recorded as a failed `suite` entry, so the
report is still written with the original message (#463).

## Environment

| Variable | Default | Meaning |
| --- | --- | --- |
| `DEKKI_E2E_URL` | `http://127.0.0.1:8080` | Service base URL under test. |
| `DEKKI_E2E_AUTH` | `test` on loopback, else `identity-platform` | How test principals sign in. |
| `DEKKI_E2E_IDENTITY_API_KEY` | — | Identity Platform web API key (public client key) for anonymous sign-in. Required in `identity-platform` mode. |
| `DEKKI_E2E_IDENTITY_BASE_URL` | `https://identitytoolkit.googleapis.com` | Identity Toolkit base URL; point at the Auth emulator to test the sign-in shape locally. |
| `DEKKI_E2E_IMAGE_DIGEST` | — | Image digest under test; recorded in the report. |
| `DEKKI_E2E_REVISION` | — | Expected Cloud Run revision. Staging deployment supplies it, and every table-service response must identify that revision. |
| `DEKKI_E2E_RUN_ID` | random | Run id; every table and display name is `e2e-<runId>…`. |
| `DEKKI_E2E_REPORT` | `e2e-report.json` | Report path. |

## Checks

```sh
npm --prefix tests/e2e run check   # tsc --noEmit
npm --prefix tests/e2e test        # auth request-shape and step-ledger unit tests
```

## What the suite does not cover yet

- **Staging run.** There is no staging endpoint to run against yet: the
  deploy pipeline (#93) is open, `deploy.yml` does not exist, and no Cloud
  Run revision URL is published anywhere in the repo. The workflow
  (`.github/workflows/e2e-staging.yml`) runs the suite on demand
  (`workflow_dispatch`) and is wired for `workflow_run` once #93 lands; the
  first real staging run is a remainder of this PR.
- **Real Firestore.** The local server runs the in-memory store
  (`dekki-server` builds `Service::new(MemoryStore::default(), …)`); the
  Firestore store (`crates/store-firestore`) is not wired into the binary
  yet, so the suite exercises the service over its public endpoint either
  way. When the staging deploy wires Firestore, the same suite covers it
  with no suite changes.
- **Anonymous sign-in against real Identity Platform.** The sign-in code
  path is unit-tested against a stub (see `test/auth.test.ts`), but no
  staging project, API key, or JWKS refresh exists yet (the JWKS refresh
  lands with #93). Until the staging run happens, the live verification of
  the ID token by the service is unproven.
- **Join / play.** With invites configured, three guests join the owner,
  take their seats after Hearts is selected, and play and settle a full
  Hearts hand — then do the same for one Euchre hand, one Big Two hand, and one Hold'em
  hand. An unimplemented RPC still records a skip for older revisions.
  A refusal to start with all four players seated fails the check.
- **Promotion.** This suite only reports the verdict. Promoting the exact
  digest to production stays with #93 (manual, protected promotion); this
  workflow never deploys anything.
