# Deploy runbook

How a merge to `main` reaches staging and production, and what to do
when any step of that chain is red (#93). The pipeline is declared
in `.github/workflows/deploy.yml`, `terraform-apply.yml`,
`drift.yml` and `terraform-plan.yml`; the infrastructure is in
`infra/` (see `infra/README.md` for the identity and state layout).

## Pipeline map

```
push to main (server paths) ──> Deploy workflow ──> build + push image
                                                          │
                                                          ├─> fetch JWKS into Secret Manager
                                                          ├─> dispatch terraform-apply.yml (staging, digest)
                                                          │     └─> plan → apply → no-drift check
                                                          ├─> verify staging serves the digest
                                                          └─> upload staging-deploy artifact
                                                                     │
                                                              E2E against staging runs
                                                                     │ green
                                                              Deploy promote job ──> dispatch
                                                              terraform-apply.yml (production, same digest)
```

- **Image:** `us-central1-docker.pkg.dev/dekki-staging/dekki/dekki-server:<sha>`,
  always referenced downstream by digest (`...@sha256:…`), never `latest`.
- **Staging service:** `dekki-table-service` in `dekki-staging`,
  `https://dekki-table-service-zimr2y22fa-uc.a.run.app`.
- **Artifacts:** the `staging-deploy` artifact on a Deploy run holds
  `{"service_url", "image_digest"}` (7-day retention); the
  `terraform-apply-plan-<env>` artifacts hold plan files (1-day
  retention, never printed to logs — plans can carry sensitive
  values).
- **Identities:** the deploy workflow runs as `dekki-deploy-staging`
  (build/push, JWKS, verify); applies run as `dekki-apply-<env>`
  via `terraform-apply.yml`; plans run as `dekki-plan-<env>`. All
  three are short-lived WIF tokens, main-only, bound to their own
  workflow file. There are no long-lived keys anywhere.

## What "green" looks like

1. The Deploy run is green: image pushed, JWKS versions written,
   staging apply green (its post-apply plan is clean), staging
   serves the digest, `/health` and `/readyz` answer 200.
2. The "E2E against staging" run triggered by that deploy is green.
3. The Deploy promote job records the dispatched production apply's
   run ID and goes green only when that run succeeds. Verify that the
   production revision's image digest equals the staging digest:
   `gcloud run services describe dekki-table-service --project dekki-prod --region us-central1 --format='value(spec.template.spec.containers[0].image)'`

The promote job waits up to 25 minutes for the protected apply. A
just-dispatched run can answer 404 for a few seconds before the API
shows it, so both apply waiters (staging and production) treat a 404
as still pending and keep polling. Any other lookup error fails the
step at once. If the apply fails or the wait times out, open the exact
apply run from the promotion log. A run awaiting approval or still
executing may continue after a timeout, so check its status before
dispatching again.

Until the production app root lands (separate issue — the prod root
is DNS-only today), the promote job is expected to fail at the
"Check the production app root exists" step with that blocker named.
That failure is expected, not an incident: staging is still deployed
and gated, and production is untouched.

## Normal deploy

Nothing to do by hand: push to `main` (or merge a PR) and the chain
runs. The Deploy workflow only triggers on server paths
(`Dockerfile`, `Cargo.*`, `crates/service/**`, `crates/auth/**`,
`crates/store/**`, `crates/table/**`, `crates/proto/**`); other
changes do not deploy. To re-run a deploy without a new commit,
dispatch it: `gh workflow run deploy.yml --ref main`.

## First deploy after #93 merges (one-time bootstrap)

The deploy workflow creates the JWKS secret containers
(`dekki-idp-jwks`, `dekki-task-jwks`) and writes the first key
versions before it dispatches the staging apply — the app module
only wires them as secret env vars and grants the runtime identity
access (Cloud Run refuses a revision referencing a secret with no
versions, so Terraform-owned containers would deadlock the first
apply). Therefore:

1. The operator applies the bootstrap change from this PR first
   (new `github-deploy` provider + `dekki-deploy-<env>` service
   accounts — see `infra/README.md`). Until that apply lands,
   `deploy.yml` cannot authenticate and fails at the auth step.
2. The merge push's Deploy run then succeeds end to end. **Do not
   dispatch `terraform-apply.yml` for staging before that first
   deploy**: the apply fails on the missing JWKS secrets.
3. After the first successful deploy, dispatch
   `terraform-apply.yml` for staging once more with the serving
   digest and record the no-drift post-apply plan in
   `infra/README.md` — this closes the #137 acceptance item (first
   app root plans and applies with the apply identity alone) and
   proves the queue `getIamPolicy`/`setIamPolicy` calls succeed
   from GitHub Actions (#194).

## Invite keys before deploying live invites

The staging and production app roots initially set `invite_keys = {}`.
Their first reviewed apply provisions `dekki-invite-index-keys` and
`dekki-invite-wrap-key` and gives the Cloud Run runtime identity access.
Use the currently serving digest when applying to an existing service.

1. Seed both secret versions in the corresponding project through the
   approved Secret Manager process. The index secret contains the
   service's versioned index key list. The wrap secret contains its
   separate wrapping key. Keep both values out of Git, Terraform input,
   logs and workflow output.
2. Set `index_version` and `wrap_version` in that root's `invite_keys`
   object through a reviewed change. These are the two numeric Secret
   Manager version IDs, independent of the key versions inside the
   index secret. Cloud Run binds both references together at revision
   creation.
3. Attach the references before deploying an image that requires them
   (#361). In staging, confirm `/readyz` on the replacement revision and
   record the staging E2E result. Provision and attach production's own
   versions before allowing promotion of the invite-enabled image.

## Red e2e: production stays put

A red "E2E against staging" run blocks promotion by construction:
the promote job only runs when that run concludes `success`, and it
re-reads the gated digest and verifies staging still serves it
before dispatching anything. Production stays on its current
revision; there is no "promote anyway" path.

The e2e workflow opens or updates a tracking issue titled
`[e2e-staging] staging gate failure` with the failed steps. Fix the
cause, push the fix to `main` — the whole chain (build → staging →
e2e → promote) re-runs from the new commit. Never promote by hand.

### Workflow handoff event fixtures

These are the expected job decisions for the workflow conditions in
`e2e-staging.yml` and `deploy.yml`. The upstream event and conclusion
are fields of `github.event.workflow_run`.

| Job | Trigger | Upstream event | Upstream conclusion | Decision |
| --- | --- | --- | --- | --- |
| Staging E2E | `workflow_run` | `push` | `success` | Run |
| Staging E2E | `workflow_run` | `workflow_dispatch` | `success` | Run |
| Staging E2E | `workflow_run` | `workflow_run` | `success` | Skip |
| Staging E2E | `workflow_run` | `push` | `failure` | Skip |
| Staging E2E | `workflow_run` | `push` | `cancelled` | Skip |
| Staging E2E | `workflow_dispatch` | — | — | Run |
| Staging E2E | `pull_request` | — | — | Skip |
| Promote | `workflow_run` | `workflow_run` | `success` | Run |
| Promote | `workflow_run` | `workflow_run` | `failure` | Skip |
| Promote | `workflow_run` | `workflow_run` | `cancelled` | Skip |
| Promote | `workflow_run` | `workflow_dispatch` | `success` | Skip |
| Promote | `workflow_run` | `pull_request` | `success` | Skip |
| Promote | `push` | — | — | Skip |
| Promote | `workflow_dispatch` | — | — | Skip |

## Rollback

The immediate step is a traffic shift to the previous revision —
no apply, no rebuild:

```sh
# List revisions, newest first; pick the previous good one.
gcloud run revisions list --service dekki-table-service \
  --project dekki-staging --region us-central1
gcloud run services update-traffic dekki-table-service \
  --project dekki-staging --region us-central1 \
  --to-revisions <previous-revision>=100
```

Then reconcile through the pipeline so Terraform stops reporting
drift: revert `service_image` (or the offending commit) and let a
push to `main` redeploy, or dispatch `terraform-apply.yml` with the
previous good digest. Do not leave the traffic shift unreconciled —
the next deploy would otherwise re-apply the bad revision, and
`drift.yml` will file a drift issue in the meantime.

Tables live in the environment's Firestore database
(`DEKKI_STORE=firestore:<project>`, #290), so a rollback keeps live
tables: the revision shift and the redeploy restart the service, and
the next request reads the table back from Firestore. A rollback across
a change to the stored JSON codec (`dekki_service::storage`, #276) can
still fail to read tables the newer revision wrote; check the change
before rolling back past it.

## JWKS rotation

The deploy workflow fetches fresh keys on every deploy (Identity
Platform JWKS from
`https://www.googleapis.com/service_accounts/v1/jwk/securetoken@system.gserviceaccount.com`,
task OIDC certs from `https://www.googleapis.com/oauth2/v3/certs`)
and writes a new Secret Manager version each time, so rotation is a
redeploy: dispatch `deploy.yml` (or push a commit) and the new
revision reads `latest` at instance start. If keys go stale, every
authenticated RPC 401s (the verifier logs `idp_keys_missing` /
`UnknownKey`) and timer deliveries stop (the callback is not served
without keys). In-process refresh — keys reloaded without a restart
— is issue #291, not this pipeline.

## Drift

`drift.yml` runs daily at 06:00 UTC (staggered from staging-verify
at 07:00 UTC) plus on dispatch. It plans the bootstrap and staging
roots and files or updates one `[drift] <root>` issue per root with
change counts and resource addresses only — never the full plan.
When a later run is clean it closes the issue.

A drift issue means live state differs from the code. Fix it in
code and reconcile through the pipeline (push the fix, let the
deploy/apply chain run). Never fix live by hand without a matching
IaC update, and never hand-edit the Cloud Run service, the secrets,
or the IAM bindings — the next apply would revert them and the
drift issue would come back.

## Emergency: break-glass operator apply

If GitHub Actions is unavailable, an authorized operator may apply
a root by hand with user credentials (the same shape as the
bootstrap applies in `infra/README.md`): `terraform init` + `plan`
+ `apply` from the reviewed commit, passing
`-var service_image=<digest>` when the root declares it. Record the
run in `infra/README.md` (apply record) and reconcile immediately
afterwards: the next pipeline apply must show a clean post-apply
plan, and any hand-made change needs its IaC update in the same
change window.

## Known limitations

- **In-memory store.** The first staging deploys serve real RPCs
  but lose tables on rollout/restart (#74 open). `staging-verify`'s
  restart scenario is expected to fail until #74 lands.
- **SQLite, catalog.** The SQLite leg of the integration matrix is open,
  and `GetRuleCatalog` still serves the #54 fixture — remainder work that
  lands later through this same pipeline. Invites
  (`ResolveInvite`/`JoinSession`) are live (#73).
- **Staging-verify identity.** `dekki-staging-verify@` does not
  exist yet (operator task, noted in `infra/README.md`); until it
  is created, `staging-verify.yml` cannot run against the real
  staging service.
