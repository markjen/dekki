# Sandbox

> **Defined in code, not live.** The sandbox environment root
> (`infra/envs/sandbox`, issue #106) and its scheduled smoke job
> (`.github/workflows/sandbox-smoke.yml`) exist, but nothing has
> been applied: there is no sandbox endpoint yet. This page
> documents what the code defines, what is still missing, and what
> to use in the meantime. Treat any sandbox URL you see elsewhere
> as unconfirmed until this banner changes.

## What it will be

`api.sandbox.dekki.games` will run the current release in the
`dekki-sandbox` project (GCP project `1058726932536`), isolated by
the project boundary:

- its own Firestore database and its own Identity Platform config
  (anonymous sign-in only, as in the other environments) — sandbox
  accounts, tables and chips are entirely separate from staging and
  production, and a sandbox token does not authenticate against
  either, or vice versa;
- its own KMS keys, audit bucket, timer queue and runtime identity,
  created by the same application module as staging and production;
- no production data, credential or secret, ever: the root pins
  `project_id` to `dekki-sandbox` by validation, so it cannot be
  applied into another environment's project.

The API host is `api.sandbox.dekki.games`, not the zone apex
`sandbox.dekki.games`: the apex of the sandbox DNS zone cannot hold
the CNAME a Cloud Run domain mapping needs, and `api.sandbox.`
mirrors `api.staging.dekki.games`. The mapping is gated off
(`enable_api_mapping`) until the domain is verified for the
`dekki-sandbox` project and the apex zone delegates `sandbox.` to
this root's zone; until then an applied sandbox answers on its
`run.app` URL only.

## Limits

What the code enforces today, and what it does not yet:

| Limit | Value |
| --- | --- |
| Instance cap | At most 2 Cloud Run instances by default, never more than 3 (validated in the root), scaling to zero when idle. This bounds public-endpoint cost; it is not a per-caller quota. |
| Budget alerts | A sandbox billing budget is defined in `infra/operator/` ($25/month placeholder, alerts at 50/90/100% of current spend, tighter than staging/production). It only alerts, it does not cap spend, and it takes effect at an operator apply of that root. |
| Invite guessing | The service-wide limits apply unchanged: at most 10 failed guesses per code and 50 per client IP per rolling hour, then a 1-hour lockout (see [invites](invites.md)). |
| Per-principal / per-IP API quotas | **Not implemented.** Beyond invite guessing, the service has no general request quota in any environment. Tight sandbox quotas need a service or edge design (and, for durable counters, a model) before numbers can be promised here. |
| Table lifetime | **Not implemented.** Tables are not auto-archived after inactivity in any environment yet. |
| State lifetime | **No periodic reset yet.** Sandbox state will be disposable once a reset exists; do not store anything in the sandbox you need to keep, and do not assume a table persists. |
| Backups | Daily Firestore backups kept 1 day (the shortest retention), against staging's 7 and production's 35. |
| Data | No production data; sandbox tables, members and chips are not portable to production. |
| Browser origins | No first-party web app is served for the sandbox, and CORS allows no third-party browser origin. Native and server-to-server clients are unaffected. |

The root's pins — project, environment name, domain, instance
cap, and uptime checks staying off (the observability module
would otherwise page on the sandbox apex, which serves no web
app) — are validated in the root and plan-tested credential-free
in CI (`.github/workflows/terraform.yml`, `terraform-test` job)
on every infrastructure change.

## Smoke test

`.github/workflows/sandbox-smoke.yml` runs the TypeScript and Dart
starter-client examples (#96) against the sandbox as four fresh
anonymous principals. Scheduled runs stay skipped until the
operator sets the `SANDBOX_SMOKE_ENABLED` repository variable to
`true` after the first apply; manual dispatch always attempts the
run and names any missing configuration.

## What remains before it is live

Operator and follow-up steps, in dependency order. None of these
happen by merging code:

1. An operator apply of the bootstrap root, which now defines the
   sandbox grants in code: the `dekki_app_iam_reader` custom role
   in `dekki-sandbox` and staging-repository image-pull reader for
   the sandbox Cloud Run service agent and `dekki-apply-sandbox`
   (mirroring production). The audit-bucket/timer-queue reader
   members are defined in the same root but gated off
   (`enable_sandbox_iam_reader_members`): the bucket and queue do
   not exist until the first sandbox apply creates them, and an
   IAM member on a nonexistent bucket or queue would fail a
   bootstrap apply.
2. ~~The JWKS secret containers~~ — no longer a manual step:
   `terraform-apply.yml` seeds `dekki-idp-jwks` and
   `dekki-task-jwks` in `dekki-sandbox` itself (creating the
   containers if missing, writing a fresh version of the public
   key sets) before planning a sandbox apply, as
   `dekki-apply-sandbox`, which holds `secretmanager.admin` from
   the bootstrap root in step 1. The deploy pipeline still creates
   the staging pair; nothing deploys to the sandbox, so the apply
   workflow carries this instead.
3. An operator apply of `infra/operator/`, which now defines the
   sandbox billing budget in code ($25/month placeholder, 50/90/100%
   alerts; it needs nothing from the sandbox root, so it can be in
   place before the first sandbox apply). The operator-held
   Firestore grant for `dekki-runtime-sandbox` is defined in the
   same root but gated off (`enable_sandbox_firestore_binding`):
   GCP rejects an IAM binding for a service account that does not
   exist yet, and the sandbox root has never been applied.
4. A first apply through `terraform-apply.yml` with an exact image
   digest, then the operator flips
   `enable_sandbox_firestore_binding` and re-applies
   `infra/operator/` so the runtime identity the first apply
   created can access Firestore, flips
   `enable_sandbox_iam_reader_members` — setting both
   `enable_sandbox_iam_reader_members = true` in the operator's
   bootstrap `terraform.tfvars` and the
   `TF_VAR_ENABLE_SANDBOX_IAM_READER_MEMBERS` repository variable
   to `true` (the CI bootstrap plans read the gate from that
   variable, defaulting false; without it they would plan to
   destroy the sandbox members and report drift) — and re-applies
   the bootstrap root so plan/apply can refresh the sandbox
   audit-bucket/timer-queue IAM bindings, `service_url` set from the
   `service_uri` output and a re-apply to enable timers, and
   sandbox-only invite keys seeded before invite joins can work.
5. Domain verification for `dekki-sandbox`, the `sandbox.`
   delegation (NS + DS) in the production root, then
   `enable_api_mapping = true` and a re-apply.
6. The `sandbox` GitHub environment configured (service URL,
   Identity Platform web API key, main-branch restriction) and the
   smoke schedule enabled.
7. Per-principal/per-IP quotas, table auto-archive and the periodic
   reset, designed and implemented; this page updated with the
   enforced numbers in the same change.

## What to use until then

Follow the [local test-token setup](authentication.md#local-development-test-tokens)
to start the server on loopback. Then try the [quick start](README.md#quick-start)
with the `test:alice` token. The local server keeps state in memory and
clears it on restart.

## When the sandbox lands

- Sign in anonymously with the sandbox project's Identity Platform
  config — see [authentication](authentication.md).
- Point the starter clients at `https://api.sandbox.dekki.games`
  instead of the local server. No code changes are needed: the
  RPCs, the Connect mapping, the error model and the idempotency
  rules are identical.
- Expect tables to disappear: build your client to re-create a table
  and re-join from a saved join code rather than assuming a sandbox
  table persists.
