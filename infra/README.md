# Cloud infrastructure as code

Every Google Cloud resource for Dekki is defined in versioned Terraform before it is provisioned or changed. Every environment has a reviewed plan and an attributable apply. This directory documents the delivery contract for the first cloud slice.

| Scope | Terraform ownership |
| --- | --- |
| Bootstrap | Project and billing linkage where supported, API enablement, remote state bucket, state IAM, Workload Identity Federation and GitHub deploy identities. |
| Application | Artifact Registry, Cloud Run services and identities, Firestore database and indexes, Identity Platform configuration and authorized domains. |
| Data and security | Audit and archive buckets, KMS where required, Secret Manager containers and access, service IAM, and retention rules. Keep secret values out of Git, plan output and Terraform state wherever the provider supports separate value delivery. |
| Operations | Alerts, dashboards, log sinks, timer queues, DNS and network resources when introduced. Billing budgets live in the operator root (below), not here — the CI apply identities hold no billing roles by design. |

Separate bootstrap and per-environment Terraform roots. Pin Terraform and provider versions and commit provider lockfiles. Bootstrap by applying a checked-in root with an authorized operator and migrate the initial state to the versioned, locked GCS state backend. Document approved actions whose APIs cannot be automated alongside the code. Record their inputs and operator and import any supported resource into state. Use separate state and narrow identities for staging and production.

Run format, validate and plan checks on GitHub-hosted runners. Use Workload Identity Federation for short-lived Google credentials with repository, ref and environment conditions. Untrusted PR workflows run without cloud credentials. Use a reviewed, permissioned workflow for credentialed plans and keep sensitive plan artifacts restricted. Apply from a protected environment after review against the expected commit, and run drift detection through the same Terraform roots. Fix drift in code and reconcile through the pipeline. Emergency recovery changes still need a matching IaC update and reconciliation.

See [architecture](../docs/architecture.md) for the service choices and rollout order.

## Bootstrap root (`infra/bootstrap/`)

Terraform 1.9.8, `hashicorp/google` `~> 8.0` (locked to 8.12.0 in
`.terraform.lock.hcl`). The root manages the three environments and the
shared state bucket; per-environment application roots follow later.

### Operator inputs

| Input | Value | Source |
| --- | --- | --- |
| Projects | `dekki-prod` (72223511323), `dekki-staging` (633758633000), `dekki-sandbox` (1058726932536) | Created by hand by Mark, 2026-11-28 |
| Billing account | (operator's `terraform.tfvars`; plan workflow: repo variable `TF_VAR_BILLING_ACCOUNT_ID`) | Linked by hand, 2026-11-28 (see below). The ID is deliberately not a committed Terraform default — see `infra/bootstrap/variables.tf`. |
| State bucket | `dekki-tfstate`, `us-central1` | Created by this root |
| GitHub repository | `markjen/dekki` | WIF condition |
| Operator | (operator's `terraform.tfvars`; plan workflow: repo variable `TF_VAR_OPERATOR_EMAIL`) | First apply, via `gcloud auth`. The email is deliberately not a committed Terraform default — see `infra/bootstrap/variables.tf`. |

The operator runs Terraform with `GOOGLE_OAUTH_ACCESS_TOKEN` from
`gcloud auth print-access-token` (there is no application-default
credential on the agent VM). The projects have no parent organization
or folder.

### What the root creates (per environment)

- The project itself is **imported**, not created (`imports.tf`);
  the apply only adds labels (`app=dekki`, `env`, `managed_by=terraform`)
  and sets `deletion_policy = "PREVENT"`. Billing linkage is declared
  in the resource and matches the hand-made linkage.
- 19 APIs per project: Service Usage, Cloud Resource Manager, IAM,
  IAM Credentials, STS, Storage, Cloud Run, Firestore, Artifact
  Registry, Secret Manager, KMS, Identity Platform, Cloud Tasks, Cloud
  Scheduler, DNS, Monitoring, Logging, Firebase, Firebase Hosting.
  Enabling an API does not create the resource (Firestore database,
  Identity Platform config, DNS zone); the application roots do that.
- One WIF pool `github` per project, each with three providers:
  `github-plan` (repository `markjen/dekki`, ref `refs/heads/main`,
  workflow files `.github/workflows/terraform-plan.yml` and
  `.github/workflows/drift.yml`, no environment — the credentialed
  plan workflow and the read-only drift workflow share the plan
  identities, #93) and `github-apply` (same, plus `environment`
  equal to the matching GitHub environment, workflow file
  `.github/workflows/terraform-apply.yml` — the apply workflow added
  by #93), and `github-deploy` (same repository/ref, workflow file
  `.github/workflows/deploy.yml`, no environment claim — the deploy
  workflow, #93; the deploy job declares the staging environment
  for secret scoping, but the promotion path must not be gated by a
  human approval, so the provider carries no environment claim).
- One plan, one apply and one deploy service account per environment
  (`dekki-plan-<env>`, `dekki-apply-<env>`, `dekki-deploy-<env>`).
  Plan is read-only
  (`roles/viewer` plus `roles/serviceusage.serviceUsageConsumer` on
  its own project — #198: `roles/viewer` lacks
  `serviceusage.services.use`, so plan refreshes of API-backed
  resources failed with 403; the consumer role only lets the
  identity consume enabled APIs, not enable/disable them. The
  production plan identity additionally holds both roles on staging
  and sandbox, because the bootstrap root spans all three projects).
  Plan (and apply, for a future bootstrap apply workflow) also holds
  the custom role `dekki_app_iam_reader`
  (`storage.buckets.getIamPolicy` +
  `cloudtasks.queues.getIamPolicy` only) on the audit bucket and
  timer queue of each application environment, so Terraform can
  refresh the application roots' IAM bindings — `roles/viewer`
  includes neither `getIamPolicy` (#504: the Dec 6 drift run
  47663055968 failed refreshing both bindings as the plan identity).
  The production plan identity holds it cross-project on staging,
  because the bootstrap root plan runs as that identity. The role
  itself is defined in all three projects (sandbox included, #106);
  the sandbox bucket/queue members (own plan/apply plus the
  production cross-project pair) are defined in code but gated off
  (`enable_sandbox_iam_reader_members`, default false) until the
  first sandbox apply creates `dekki-audit-sandbox` and
  `dekki-timers-sandbox` — an IAM member on a nonexistent bucket or
  queue would fail a bootstrap apply, so the operator flips the
  gate after that first apply: set
  `enable_sandbox_iam_reader_members = true` in the local
  `terraform.tfvars` and the
  `TF_VAR_ENABLE_SANDBOX_IAM_READER_MEMBERS` repository variable
  to `true` (the CI bootstrap plans in `terraform-plan.yml` and
  `drift.yml` read the gate from that variable, defaulting false,
  and would otherwise plan to destroy the members), then re-apply
  the bootstrap root.
  The sandbox Cloud Run service agent and `dekki-apply-sandbox`
  likewise hold `roles/artifactregistry.reader` on the staging
  `dekki` repository (mirroring production), so a sandbox apply can
  pull the staging-built digest; both grants take effect at the
  next operator bootstrap apply. Apply holds the roles the
  application roots need on its own project: Cloud Run admin, Artifact
  Registry admin, Firestore (`roles/datastore.owner`), Secret Manager
  admin, KMS admin, Identity Platform admin, Service Usage admin,
  Cloud Scheduler admin, Cloud Tasks admin, Service Account User, DNS
  admin, Firebase Hosting admin, Monitoring admin, Logging config
  writer — plus three conditional grants (see below). Deploy holds
  only the narrow roles the deploy workflow needs on its own
  project: Artifact Registry writer (push the image), Cloud Run
  viewer (verify the serving revision), Secret Manager admin
  (create the JWKS secret containers and add key versions) — no
  run.admin, no serviceAccountUser on the runtime identity, no
  Firestore/KMS/IAM grants. Only the staging deploy account is
  exercised today: promotion dispatches the apply workflow rather
  than touching production GCP directly, so the production and
  sandbox deploy accounts exist for symmetry and a future
  direct-prod path. The apply
  accounts do **not** hold WIF administration, and their IAM-adjacent
  grants are conditioned so they cannot change the state bucket or
  their own IAM: this root stays operator-applied (see below).
- WIF bindings: plan accounts accept `principalSet` on
  `attribute.workflow_ref/markjen/dekki/.github/workflows/terraform-plan.yml@refs/heads/main`
  and on `.../drift.yml@refs/heads/main`; apply accounts accept
  `principalSet` on
  `attribute.workflow_ref/markjen/dekki/.github/workflows/terraform-apply.yml@refs/heads/main`;
  deploy accounts accept `principalSet` on
  `attribute.workflow_ref/markjen/dekki/.github/workflows/deploy.yml@refs/heads/main`.
  The provider conditions gate token issue; the bindings gate
  impersonation. Plan, apply and deploy are separated by which
  workflow runs, not only by environment (#136, extended by #93).
- Conditional apply grants (#137), each with an IAM condition:
  `roles/resourcemanager.projectIamAdmin` (may only grant the
  write-only telemetry roles in `local.grantable_roles` —
  `logging.logWriter`, `monitoring.metricWriter`,
  `cloudtrace.agent` — for the #52 runtime identity's project-level
  telemetry; `hasOnly()` caps at 10 elements). There is NO member
  restriction on this grant, because none is expressible: a live
  negative test proved `iam.googleapis.com/modifiedGrantsByMember`
  is not populated by IAM (as `dekki-apply-staging`, granting
  `roles/run.invoker` to a `user:` principal succeeded), so a member
  clause would be vacuous. Sensitive grants therefore happen at
  RESOURCE level in #52, using admin roles the apply identity
  already holds — `secretAccessor` per secret, `cryptoKeyDecrypter`
  per key, `datastore.user` on the Firestore database, storage roles
  per bucket, `artifactregistry.reader` per repository,
  `run.invoker` per service, `cloudtasks.enqueuer` per queue.
  `roles/iam.serviceAccountAdmin` (may manage service accounts it
  creates, but never the bootstrap plan/apply identities — for the
  #52 runtime (`dekki-runtime-<env>`) and #94 invoker
  (`dekki-invoker-<env>`) identities);
  `roles/storage.admin` (may administer any bucket except the
  `dekki-tfstate` state bucket — for the #52 audit bucket). Budgets
  stay operator-held: no billing roles are granted.
- Runtime user deletion (#787): the custom role
  `dekki_identity_user_deleter` carries only
  `firebaseauth.users.delete` and is granted to
  `dekki-runtime-staging` and `dekki-runtime-production`, so account
  deletion (#97) can delete the Identity Platform user through the
  Identity Toolkit admin API. It lives in this root because the apply
  identities cannot create custom roles, and `local.grantable_roles`
  is not extended: without a member restriction, CI could then grant
  user deletion to anyone. It takes effect with the next operator
  bootstrap apply; until then the admin call answers 403 and deletion
  stays `Retired` and retry-safe.

### State bucket

`dekki-tfstate` in `dekki-prod`, `us-central1`, holds every root's
state under its own prefix (`bootstrap` for this root). Versioning is
on; uniform bucket-level access and public access prevention are
enforced; a 30-day retention policy applies to state versions
(`is_locked = false`, so the policy can still be removed deliberately).
"Locked" here means access-locked plus retention, not an irreversible
retention lock. State IAM: the operator and all three apply accounts
hold `roles/storage.objectAdmin`; all three plan accounts hold
`roles/storage.objectViewer`, plus a `*.tflock`-scoped
`roles/storage.objectAdmin` so `terraform plan` can write and delete
the state lock object (the lock fix for proof run 46231961386;
`-lock=false` was rejected because it would let a plan read state
mid-apply). All six plan/apply identities also hold the custom role
`dekki_tfstate_reader` (`storage.buckets.get` + `getIamPolicy`
only) on the bucket, so Terraform can refresh the bucket IAM
bindings — neither `roles/viewer` nor `roles/storage.objectAdmin`
includes `getIamPolicy` (proof run 46233245203).

### Workflows

- `.github/workflows/terraform.yml` — `terraform fmt -check` and
  `validate` on every root under `infra/` (roots are discovered, not
  hardcoded). No cloud credentials anywhere in this workflow, so
  untrusted PRs cannot reach Google Cloud.
- `.github/workflows/terraform-plan.yml` — credentialed plan of the
  bootstrap root as the production plan identity, plus the staging
  and production application roots as their own plan identities, on
  `workflow_dispatch` from main only, with NO GitHub environment (the
  plan token carries no environment claim, #136). It reads
  `billing_account_id` / `operator_email` from the repo variables
  `TF_VAR_BILLING_ACCOUNT_ID` / `TF_VAR_OPERATOR_EMAIL`, and the
  staging/production observability billing account from the same
  `TF_VAR_BILLING_ACCOUNT_ID`. The plan artifact is kept one day. The same file has an opt-in
  `negative_test_impersonation` input that attempts to authenticate as
  the production apply identity — expected to fail, proving a plan
  token cannot impersonate an apply identity (#136); run it with
  `gh workflow run terraform-plan.yml --ref main -f negative_test_impersonation=true`.
  Plan output is redirected to a file, never printed (#93): a plan
  can carry sensitive values. The production app-root plan job
  (`plan-production`) landed with #304 (PR #308).
- `.github/workflows/deploy.yml` ("Deploy", #93) — push to main
  builds and pushes the `dekki-server` image, fetches fresh JWKS
  into Secret Manager, dispatches `terraform-apply.yml` for staging
  with the exact digest, verifies staging serves it, and uploads the
  `staging-deploy` artifact (`{"service_url", "image_digest"}`) that
  `e2e-staging.yml` reads. A second trigger on the "E2E against
  staging" run promotes the gated digest to production by
  dispatching `terraform-apply.yml` for production — no human gate;
  the gates are the reviewed PR to main and the green e2e run
  (Mark, Nov 29). Runs as `dekki-deploy-staging` via the
  `github-deploy` provider. See `docs/runbooks/deploy.md`.
- `.github/workflows/terraform-apply.yml` (#93) — dispatch-only
  apply of one environment root as `dekki-apply-<env>` via the
  `github-apply` provider. Inputs: `environment`
  (staging|production|sandbox) and `image_digest` (required when the
  root declares `service_image` — applying without one would revert
  the service to the hello placeholder). Plans, uploads the plan as
  a 1-day artifact, applies, then verifies a clean post-apply plan.
  For `sandbox` only, it first seeds the JWKS secret containers in
  `dekki-sandbox` (public key sets, mirroring deploy.yml's staging
  fetch), since no deploy workflow targets the sandbox (#106).
  The bootstrap and operator roots stay operator-applied and are
  never applied by this workflow.
- `.github/workflows/drift.yml` (#93) — daily (06:00 UTC) full
  `terraform plan -detailed-exitcode` of the bootstrap and staging
  roots as the plan identities (the `github-plan` provider accepts
  this workflow's tokens too). Files or updates one `[drift] <root>`
  issue per root with change counts and addresses only, uploads the
  plan as a 1-day artifact, and closes the issue when a later run is
  clean. The operator root is excluded (operator-only).

### Apply record

First apply, 2026-11-29 ~05:01 UTC, operator (repository owner)
(agent `rosie/dekki-bootstrap`, claim
`e0bf8612fa274fe7600b617f66236e754bdb9fa9`, issue #39, base main
`5d6cf0b`). Plan: 3 projects imported, 115 resources added, 3
projects changed (labels only), 0 destroyed. The apply created:
the state bucket; 51 API enablements; 3 WIF pools and 6 providers;
6 service accounts; 35 project IAM bindings; 6 service-account IAM
bindings; 7 state-bucket IAM bindings. A post-apply plan against the
migrated remote state reports no changes.

State migration, 2026-11-29 ~05:05 UTC: the root was first applied
against local state, then the `backend "gcs"` block in
`infra/bootstrap/versions.tf` was enabled and the state migrated with
`terraform init -migrate-state` to
`gs://dekki-tfstate/bootstrap/default.tfstate` (104,812 bytes). The
local `terraform.tfstate`, `terraform.tfstate.backup` and `tfplan`
were deleted after verifying the remote copy. Never commit state
files, plan files, `.terraform/` or `*.tfvars`; the repo `.gitignore`
now lists them.

Second apply, 2026-11-29 ~06:22 UTC, operator (repository owner)
(agent `rosie/dekki-bootstrap`, claims
`880117d5c545c5f86707856fa9c46056d9297d8e` (#136) and
`00b5f829076eb2cc28d7e01fb31945f3e4218f32` (#137), issues #136/#137,
base main `ad9037e`, PR #150). Applied from branch
`infra/wif-and-apply-roles` against the migrated remote state, with
`terraform.tfvars` supplying the operator values. Plan: 36 to add,
6 to change, 6 to destroy — 6 Firebase API enablements, 12 new
apply-role bindings, 9 conditional bindings, 3 plan lock bindings,
6 WIF provider updates, 6 WIF binding replacements; everything else
no-op. The first apply attempt failed on the projectIamAdmin
condition: IAM Conditions CEL has no list macros (`.all()` does not
compile — verified with `gcloud alpha iam policies lint-condition`),
and `hasOnly()` caps at 10 elements. Fixed in the same session: the
member restriction is an explicit `hasOnly` list (the named service
accounts in `local.grantable_member_names`, defining the
`dekki-runtime-<env>` / `dekki-invoker-<env>` naming convention for
#52/#94), and `grantable_roles` is trimmed to 10. Re-applied;
post-apply plan reports no changes. Plan files deleted after the
apply.

Third apply, 2026-11-29 ~06:30 UTC, same operator/agent/claims/PR:
custom role `dekki_tfstate_reader` (`storage.buckets.get` +
`getIamPolicy` only) plus 6 bucket bindings, after the plan-workflow
proof (run 46233245203) failed refreshing the bucket IAM bindings —
neither `roles/viewer` nor `roles/storage.objectAdmin` includes
`getIamPolicy`. The first attempt failed because the role had not
propagated yet ("does not exist in the resource's hierarchy");
re-applied after the role existed: 6 added, post-apply plan reports
no changes.

Fourth apply, 2026-11-29 ~06:45 UTC, same operator/agent/claims/PR:
the projectIamAdmin redesign after the live negative test proved
the member clause vacuous (see below): `grantable_roles` is now
only the three write-only telemetry roles, the member clause is
gone. 3 added, 3 destroyed (condition replacements); post-apply
plan reports no changes.

Negative test of the condition (recorded on #137), run as
`dekki-apply-staging` via a temporary operator TokenCreator grant
(revoked afterwards; the SA policy is back to the WIF binding
only): granting `roles/run.invoker` to a `user:` principal (the operator's account)
SUCCEEDED under the old member clause, proving
`iam.googleapis.com/modifiedGrantsByMember` is not populated by IAM
(`getAttribute` returns `[]`, `hasOnly([])` is true). After the
redesign, granting `roles/secretmanager.secretAccessor` to the same
user was denied (`setIamPolicy` access denied), while granting
`roles/logging.logWriter` to `dekki-plan-staging` succeeded — so
the role half of the condition is real and enforced. Both test
bindings were removed again immediately; the staging project policy
was verified clean afterwards, and a final operator plan reports
no drift.

Fifth apply — deploy identity (#93), PENDING at merge time: this
PR adds the `github-deploy` provider per project, the
`dekki-deploy-<env>` service accounts with their narrow roles
(`local.deploy_roles`), and the deploy WIF bindings, plus the
`drift.yml` principal sets on the plan bindings. An authorized
operator applies the bootstrap root after merge (before the first
`deploy.yml` run can authenticate) and records the run here: plan
(additions only — 3 providers, 3 SAs, 9 role bindings, 3 deploy
WIF bindings, and the 3 plan WIF bindings replaced by 6, one per
env per workflow file) and the no-drift post-apply plan.

## Staging environment root (`infra/envs/staging/`)

Module `infra/modules/app` + root `infra/envs/staging`: Artifact
Registry, Cloud Run `dekki-table-service` (hello placeholder image
until #93), Firestore `(default)` + indexes + receipts TTL +
events-payload field exemption, KMS key ring + 3 keys, audit bucket,
runtime service account, Identity Platform (anonymous sign-in),
Cloud Tasks timer queue. State at
`gs://dekki-tfstate/envs/staging/default.tfstate`. Applied by an
authorized operator until the apply workflow (#93) exists.

### Apply record (staging)

First apply, 2026-11-29 ~08:24–08:45 UTC, operator (repository
owner) (agent `rosie/dekki-bootstrap`, claim
`492594022ef71e8bbc3baecc69bac35fde0aa28d`, issue #52, base main
`c315031`, PR #178): 16 of 27 resources applied, then the operator
access token expired mid-apply and the process exited holding a
stale state lock (lock ID `1795940689690354`,
`gs://dekki-tfstate/envs/staging/default.tflock`).

Finish, 2026-11-29 ~14:15 UTC, same operator/agent/claim/PR (Mark
approved the force-unlock + re-apply): the lock was verified stale
(created 08:24:48 UTC, holder `root@htch-runtime`, no apply
running) and force-unlocked after a dry-run confirmation; a fresh
plan showed 11 to add + 1 to destroy (the tainted
`terraform_data.firestore_db_iam`). The apply completed 3 of them
(field exemption, conditional Firestore binding, provisioner
destroyed) and then failed on three resources:
- KMS key ring + Cloud Tasks queue IAM: the provider's calls carry
  an empty body and the Google frontends answer 411 (Length
  Required) for empty-body POSTs through this VM's egress path —
  proven live (curl with `Content-Length: 0` also 411s, while
  chunked encoding and a 2-byte body succeed). Worked around: the
  key ring was created with `gcloud kms keyrings create` and
  imported into state (`terraform import`); the queue-level IAM
  member was replaced in the module by a project-level conditional
  binding (same pattern as the Firestore binding), and the
  gcloud-created queue-level binding was removed to avoid
  duplication.
- Identity Platform config: 403 SERVICE_DISABLED — user
  credentials carry no quota project; fixed by setting
  `billing_project` + `user_project_override` in the staging
  root's provider block.
- KMS `invite-hmac` key: 400 — Cloud KMS forbids rotation
  schedules on MAC keys; removed `rotation_period` from that key
  (the two envelope keys keep 90-day rotation).
- Identity Platform config also needed its `email`/`phone_number`
  blocks declared explicitly (all disabled) or every plan shows a
  perpetual diff.
Final apply: all 27 resources in state; post-apply plan reports no
changes. Plan files deleted after the apply.

Closed: #137's acceptance item "the first application root plans
and applies with the apply identity alone" — the blocker is removed
by #196 (see Operator root below): the conditional Firestore
binding, the one grant the apply identity cannot create, moved out
of this root into the operator-only root, so the app root now
contains only grants the apply identity can create. The remaining
proof — an actual plan/apply run with `dekki-apply-staging` alone
— is a #93 step (the apply workflow does not exist yet). This
root's first apply was operator-run (the operator path was also
needed for the 411 workarounds above).

Open: Claude's re-review of PR #178 asked for the timer-queue grant
at resource level (`google_cloud_tasks_queue_iam_member`) instead of
the project-level conditional binding. Switched in PR #254 (#194):
the module now grants `roles/cloudtasks.enqueuer` on the timer queue
itself, replacing the project-level conditional binding (which the
#93 WIF apply identity cannot create — its conditional
projectIamAdmin allows only the three telemetry roles — and which
widened the open owner question beyond datastore.user). Verified
from GitHub Actions, 2026-12-04–06 (#194, agent
`rosie/dekki-194-verify`, claim
`830fcb8e77564e697282da19a1321ad93a15aca1`): the provider's queue
`getIamPolicy`/`setIamPolicy` calls succeed from the GitHub Actions
egress path — no HTTP 411 in any apply run since Dec 1. Terraform
apply run 47384509400 (Dec 4, 17:12 UTC, staging, head `87c9f3de`)
created the queue-level binding
(`module.app.google_cloud_tasks_queue_iam_member.timers_enqueuer:
Creation complete after 4s`, `roles/cloudtasks.enqueuer` for
`dekki-runtime-staging` on `dekki-timers-staging`), exercising queue
`setIamPolicy` from GitHub Actions; every apply since refreshes it
(queue `getIamPolicy`) with no error. The same run's attempt to
destroy the old project-level binding failed with 403 `Policy update
access denied` — as expected, the apply identity's conditional
`projectIamAdmin` allows only the three telemetry roles, so it
cannot set the project IAM policy for `roles/cloudtasks.enqueuer`;
the project binding was removed by an operator step (out of state
by the Dec 4 18:22 plan, run 47397082615) whose path is not recorded
in this repo. No-drift post-apply plan: terraform-apply run
47634917485 (Dec 6, 09:46 UTC, staging, head `f6c89d5b`, success)
applied 0 added / 2 changed (Cloud Run service + monitoring
dashboard only) and its `Verify no drift after apply` step refreshed
the queue binding and reported `Post-apply plan is clean.` The
production apply run 47635161673 (Dec 6, 09:49 UTC, same head) shows
the same for `dekki-timers-production`, and the Dec 5 drift run
(47532651926) is green on the staging app root. This closes #194.
(The revisit note on `timers_enqueuer` in `infra/modules/app/main.tf`
still says the GitHub Actions confirmation is pending; updating it
is follow-up, not part of this README-only change.)

Note on the live service's env vars (#93): as of 2026-12-01 the
staging Cloud Run service has ZERO env vars although the module
declares `DEKKI_TIMER_*` blocks. That is not drift vs state — the
timer env vars landed in the module with #94 (PR #239, Nov 30),
after this root's only apply (Nov 29), and the root has never been
re-applied since. The first apply-identity plan will show them as
additions, plus the #93 env vars (the JWKS secret refs) and the
image change. (#290, merged Dec 1, now sets the Identity Platform
project and origin in the module too.)

### Non-automatable steps

- **Project creation and billing linkage.** The three projects were
  created by hand and linked to the billing account (in the
  operator's `terraform.tfvars`) by Mark on 2026-11-28, before this
  root existed. Terraform imports the projects and declares the
  linkage; it cannot create the billing linkage itself without a
  billing account the operator already controls.
- **GitHub environments.** `staging`, `production` and `sandbox`
  environments were created via the GitHub API on 2026-11-29. They
  have no protection rules yet (no required reviewers, no wait timer):
  setting those needs the repository owner — see Open items.
- **First apply.** Runs by an authorized operator with billing and
  project permissions (this apply). Later bootstrap changes are also
  operator-applied until a dedicated bootstrap apply workflow exists;
  the per-environment apply accounts are for the application roots.

### Open items

- Set protection rules on the GitHub environments (required reviewers,
  and a wait timer if wanted). Needs the repository owner to name WHO
  the required reviewers are — do not invent them. Prepared values
  (apply once Mark names the reviewers):
  - `production`: required reviewers = the named reviewer(s),
    wait timer 0. Call: `gh api repos/markjen/dekki/environments/production -X PUT -f 'reviewers[][type]=User' -f 'reviewers[][id]=<user-id>'`
    (reviewer user IDs via `gh api users/<login> --jq .id`).
  - `staging` / `sandbox`: no required reviewers proposed (they are
    non-production); Mark to confirm, or name reviewers for them too.
  - Until this is set, the apply workflow (#93) is gated only by the
    WIF workflow binding, not by a human approval.
- Prove `.github/workflows/terraform-plan.yml` after the operator
  re-apply: it can only run from `main` (the WIF plan provider
  conditions on `ref == refs/heads/main`), so dispatch it with
  `gh workflow run terraform-plan.yml --ref main` once this PR's
  apply is done — the pre-merge dispatch exercises the old workflow
  file on main against the new bindings and the state-lock fix. After
  this PR merges, dispatch it again plus the negative test
  (`-f negative_test_impersonation=true`, expected auth failure).
- The application root (#52) is applied (operator-run; see the
  staging apply record above). Its first plan/apply with the apply
  identity alone (#137 acceptance) is still owed as a proof run —
  the blocker is removed by #196 (see Operator root below), and
  the run itself is a #93 step.

## Production environment root (`infra/envs/production/`)

The apex `dekki.games` zone + the `staging.` delegation (NS + DS
from the staging root's outputs, pinned in `dns.tf`), plus the app
module instantiation (#304) — the same shape as the staging root,
with production values. State at
`gs://dekki-tfstate/envs/production/default.tfstate`. The DNS first
apply was operator-run; the app root is applied through
`terraform-apply.yml` (#93) as `dekki-apply-production` — see the
apply records below. The apply identity
(`dekki-apply-production`) holds `roles/dns.admin`
on `dekki-prod` (bootstrap), so no operator-only grant is needed
for this root — except the Firestore runtime binding, which lives
in the operator root (#196, #304).

### Apply record (production DNS)

First apply, 2026-12-01 ~19:24–19:30 PT (2026-12-02 03:24–03:30 UTC),
operator (repository owner) (agent `rosie/dekki-53-apply`, claims
`c7576a642d2e8497618aa0e8f1cd7a63bf1560f5` then
`9a9e84c62e9e0d1de836d4b296d7cca4ac4f7246` after main moved to
`4c8a39c` mid-apply, issue #53, base main `4c8a39c`). Plan: 16 to
add, 0 to change, 0 to destroy. Applied with
`GOOGLE_OAUTH_ACCESS_TOKEN` from `gcloud auth print-access-token`
and `-var observability_billing_account_id=01A109-24E28A-C1DE6A`
(the billing account is deliberately not a committed default).
Plan files deleted after the apply.

The apply ran in three passes: the first created 14 of 16
resources, then failed on two alert policies
(`invite_lockouts`, `rpc_latency` — a log-metric propagation
race; both succeeded on the immediate retry) and on the billing
budget (403: `billingbudgets.googleapis.com` not enabled in
`dekki-prod` — it is not among the bootstrap root's 19 APIs).
Workaround, operator action: enabled the API with
`gcloud services enable billingbudgets.googleapis.com
--project=dekki-prod`, then re-applied. Follow-up: add
`billingbudgets.googleapis.com` to the bootstrap root's API list
so the enablement is codified in Terraform instead of a one-off
operator enable. The budget was created on the third pass
(`billingAccounts/01A109-24E28A-C1DE6A/budgets/b2dcbef2-1ded-4090-832f-6927c8e44030`).

All 16 resources live in state
(`gs://dekki-tfstate/envs/production/default.tfstate`): the apex
zone `dekki-games` (DNSSEC on) + CAA, SPF (`v=spf1 -all`), DMARC
(`p=none`), the `staging.` NS + DS delegations, and the
observability set (5 log-based metrics, 3 alert policies, the
dashboard, the $100 placeholder billing budget).

Outputs for the registrar step (also verified live with
`gcloud dns managed-zones describe` and
`gcloud dns record-sets list`):

- Nameservers: `ns-cloud-e1.googledomains.com.`,
  `ns-cloud-e2.googledomains.com.`,
  `ns-cloud-e3.googledomains.com.`,
  `ns-cloud-e4.googledomains.com.`
- DS record: `56515 8 2 9ADD17E03BBE9A0C9D2DB1C000E45842F0BA71BA73C54610A64CAE9DA0554D4F`

Live zone check: `staging.dekki.games.` NS points at the staging
zone's `ns-cloud-b1..b4.googledomains.com.` and its DS is
`14924 8 2 B6122C50285C6AD4A6C7535DFF0294A8E7537B6067D7C07687F0B58C73FB35DB`,
matching the values pinned in `dns.tf`.

Post-apply plan reports 0 to add, 2 to change — both are
perpetual provider/API normalization diffs, not drift, and the
DNS zone itself shows no diff:
- the budget's `budget_filter.projects` flips between the
  configured `projects/dekki-prod` and the API-stored
  `projects/72223511323` (project number);
- the dashboard's `dashboard_json` is server-normalized (the
  `etag` is dropped, empty `style: {}` removed, default
  `targetAxis: "Y1"` and `xPos`/`yPos` 0 added).
Neither is chased in this PR; the budget one is fixed by passing
the project number — done when the budgets moved to the operator
root (Dec 4 2026, see the Operator root section).

Registrar steps done (owner, Squarespace) and verified propagated,
2026-12-04 ~17:01 PST via Google DNS-over-HTTPS, re-checked
2026-12-04 ~21:30 PST with the same results:

- `NS dekki.games` returns `ns-cloud-e1..e4.googledomains.com`
  (TTL 21600) — the Squarespace → Google nameserver switch has
  propagated.
- `DS dekki.games` returns
  `56515 8 2 9ADD17E03BBE9A0C9D2DB1C000E45842F0BA71BA73C54610A64CAE9DA0554D4F`
  — matches the apex zone's DS record above; the old DS 46676 is
  no longer returned.
- `NS staging.dekki.games` returns
  `ns-cloud-b1..b4.googledomains.com` — the apex delegation of
  staging resolves from the public resolver.
- All three responses carry the AD (authenticated data) flag, i.e.
  DNSSEC validation succeeds at Google's resolver.

That completes the #53 acceptance criteria for the Terraform +
delegation half: `infra/modules/dns` + env wiring applied through
the reviewed path (#206, #215, #305), `dig NS` shows Cloud DNS,
DNSSEC on. Still open on #53: the mail provider choice and the
Squarespace Domain Lock / auto-renew dashboard confirmation — see
Open items below.

### Apply record (production app root)

The [Firestore disaster-recovery runbook](../docs/runbooks/dr.md) covers
staging restore verification, PITR, and key availability. PITR and a
daily backup schedule (7-day retention in staging, 35 days in
production) are declared in `infra/modules/app/`; the protected apply
and the staging restore drill are tracked in
[#102](https://github.com/markjen/dekki/issues/102).

First apply, 2026-12-05 22:23 UTC (14:23 PST), production apply
run 47576630680 (success, `terraform-apply.yml` as
`dekki-apply-production`, head `040e3c1`), image digest
`us-central1-docker.pkg.dev/dekki-staging/dekki/dekki-server@sha256:0ea7634ad2593abdd3ce88e7fe2e258d3d8c647ed9d393df4a205a0f63d554b7`
(the gated staging digest). Plan: 2 to add, 4 to change, 0 to
destroy — the bulk of the app-module resources were already in
state from the earlier attempts (see the path below), so this run
completed the root: 2 adds (the `timer_invoker` and
`table_public_invoker` IAM members on the service) and 4 changes
(the table service update in place to the gated digest plus the
`invite_lockouts` log metric, alert policy and dashboard updates).

Path to the first apply (from Mark's comments on #304): AR reader
grants for the prod service agent + apply identity (PRs #508/#509,
bootstrap re-applied); invite secrets seeded v1 in dekki-prod and
attached via PR #510 — apply #3 had failed on the missing
`DEKKI_INVITE_*` env vars; the tainted service resource was
untainted after the failed create. The operator sequence from the
pre-apply plan ran as written except step 3: the operator root was
re-applied after this root created `dekki-runtime-production`, and
the `roles/datastore.user` binding for it now exists (verified live
in the dekki-prod IAM policy, Dec 6 2026); the DNS +
observability resources from the #53 apply were already in state.

Result: service
`https://dekki-table-service-ciwh7g7n7q-uc.a.run.app`, revision
`dekki-table-service-00002-tz6`, serving the gated staging digest
`0ea7634a` (matched staging revision `00008-qjq`). `/health` 200
(`{"status":"ok"}`), `/readyz` 200.

Post-apply plan: 0 to add, 1 to change, 0 to destroy. The one
change is `module.observability.google_monitoring_dashboard.dekki`
update in place — the Monitoring API drops the `name` field from
`dashboard_json`, so every plan re-proposes removing it. That is a
perpetual provider/API normalization diff, not drift: the dashboard
content is unchanged, and it is the same diff already documented
in the #53 DNS apply record above. The apply workflow's "Verify no
drift after apply" step reports "Post-apply plan is clean." and
the run succeeds. The same single dashboard change reappears on
every later production post-apply plan (runs 47591182425,
47635161673). `drift.yml` covers only the bootstrap and staging
roots, so this production-root item is tracked here, not by the
drift workflow.

Operator sequence, step 3, completed: `service_url` is set in
`infra/envs/production/main.tf` to the `module.app.service_uri`
output (`https://dekki-table-service-ciwh7g7n7q-uc.a.run.app`,
PR #560, merge `e8f75cb`), so the module sets
`DEKKI_TIMER_CALLBACK_URL` on the service and timers are enabled.
The re-apply landed with the next promotion: production apply run
47694236157, 2026-12-06 19:53 UTC, head `e994052` (contains the
#560 merge), success. If the service is ever recreated under a
different project, update `service_url` from the new
`module.app.service_uri` output and re-apply — do not guess the
run.app hash.

Later production applies. Run 47591182425, 2026-12-05 17:04 PST
(Dec 6 01:04 UTC): the hosting resources after PRs #512/#514 —
plan 0 to add, 2 to change (the SPF record set and the dashboard
updates in place), 1 to destroy (the `apex_aaaa` record set);
post-apply plan again only the dashboard change; go-live proof
(`dekki.games` + `play.dekki.games` 200) is in Mark's Dec 5
comment on #304.

Full-chain proof (the #304 acceptance criterion). The automatic
promotion chain has now run end-to-end on its own — push to main
→ staging deploy → green e2e → production revision digest matches
the staging digest, via the `deploy.yml` promote job, with no
manual dispatch — twice:

- 2026-12-05 22:30 PST: push #520 (`019a1d1`) → deploy → E2E run
  47618169024 pass → promote run 47618235392, gated digest
  `a6dc055d` → production apply run 47618283086 success.
- 2026-12-06 01:49 PST: push #521 (`f6c89d5`) → deploy run
  47634606206 → E2E run 47635019329 pass → promote run 47635113411,
  gated digest
  `sha256:bd7ae9da683a8ad8167c2c2c12418994d413834e4b353c7c1e38f02223ccb359`
  → production apply run 47635161673 success.

Live state verified read-only, Dec 6 2026 ~02:45 PST: production
revision `dekki-table-service-00004-nt4` serves `bd7ae9da` (100%
traffic) and staging revision `dekki-table-service-00012-m2r`
serves the same digest; `/health` 200, `/readyz` 200;
`dekki.games` + `play.dekki.games` 200. Note: #531 (`e34c1d1`)
itself touched only `app/**` Dart files, so it triggered no Deploy
run — the chain proves per deployable push, and #531's tree has no
server change to promote.

## DNS (#53)

Module `infra/modules/dns` + per-environment wiring
(`infra/envs/<env>/dns.tf`): one public Cloud DNS managed zone per
environment, CAA, SPF/DKIM/DMARC, and delegation of the child zones
from the apex zone. Host records (A/AAAA for the apex info site,
`play.`, `api.`) are NOT here — they come with Firebase Hosting
(#61/#62) and the Cloud Run custom-domain wiring.

### Registrar record — dekki.games

| Item | Value | Source |
| --- | --- | --- |
| Registered | 2026-11-28, Squarespace, 1 year | Squarespace order confirmation (order ID kept with the account owner) |
| Auto-renew | ON (recorded at purchase; verify in the dashboard) | Renews 2027-11-13 at $40 + tax; virtual card left on the Squarespace account for renewal |
| Transfer lock | 60-day registration lock expected until ~2027-01-27 (Squarespace places a 60-day lock on newly registered gTLDs; the Domain Lock toggle state itself is dashboard-only — it was to be confirmed in the nameserver visit, which happened Dec 4, 2026, but whether it was confirmed in that visit is not recorded; see Open items) | Squarespace Help Center, "Domain locks" (updated 2026-04-23) |
| DNSSEC at the registrar | Supported via DS records: Squarespace auto-enables DNSSEC on its own nameservers, but switching to custom nameservers disables it; third-party DNSSEC is then added as DS records in DNS > DNSSEC > Add record | Squarespace Help Center, "DNSSEC for Squarespace domains" (updated 2026-09-11) |
| Live state before delegation | Squarespace "Coming Soon" page; nothing deployed | 2026-11-29 |

No registrar setting is changed by Terraform. Do not change
registrar settings from this repo.

### Zone layout

| Zone | Project | Root | Status |
| --- | --- | --- | --- |
| `dekki.games` (apex) | `dekki-prod` | `infra/envs/production/dns.tf` | Live — applied Dec 1, 2026 (#305); registrar delegation verified Dec 4, 2026 (see the production apply record). |
| `staging.dekki.games` | `dekki-staging` | `infra/envs/staging/dns.tf` | Live — applied Nov 29, 2026 (#206); delegated from the apex zone (#215). |
| `sandbox.dekki.games` | `dekki-sandbox` | `infra/envs/sandbox/dns.tf` | With the sandbox env root, when it exists. |

The apex instantiation also carries the child delegations: NS
records for `staging.` / `sandbox.` from the child roots'
`dns_name_servers` outputs, plus the child zones' DS records (child
roots' `dnssec_ds_records` outputs) as `delegation_ds_records`, so
the DNSSEC chain reaches the child zones. The staging zone has
DNSSEC on; that was safe before the parent published its DS —
validators treated the zone as unsigned, not bogus — and the
parent DS is now in place (see the production apply record).

The DNS API (`dns.googleapis.com`) is enabled in all three projects
by the bootstrap root, and each apply identity holds
`roles/dns.admin` on its own project, so these roots are applied by
the apply identity (or the operator until #93 exists) — no
operator-only grant is needed, unlike #196.

### Mail records: no provider chosen yet

The support mailbox is still a placeholder
(`docs/legal/support.md`) and no mail provider is chosen, so every
zone publishes restrictive records from the module defaults: SPF
`v=spf1 -all` (no host may send as the zone), DMARC `p=none` with
no `rua` (monitoring only, no reporting mailbox), no MX, no DKIM.
Identity Platform auth emails send from the Firebase sender domain,
not from `dekki.games`, so they need no records here. Choosing a
provider means setting `mx_records`, `spf_record`, `dkim_records`
and `dmarc_rua` on the apex instantiation — a variable change, not
a code change.

### Manual steps — done (owner / device browser, not Terraform)

All five steps are done; kept here as the record of what was done.

1. **Apex zone first.** The production env root's DNS
   instantiation is applied (see the production apply record
   above). Its `dns_name_servers` output is
   the four nameservers the registrar must point at; its
   `dnssec_ds_records` output is the DS record for step 3.
2. **Apex delegation of staging.** The apex
   instantiation passes the
   staging root's `dns_name_servers` and `dnssec_ds_records`
   outputs (recorded from the staging apply, #206, and verified
   live against Cloud DNS) as its `delegations` /
   `delegation_ds_records` for
   `staging`.
3. **Registrar nameservers (Squarespace).** Domains > `dekki.games`
   > DNS > Domain Nameservers > Use Custom Nameservers: replace the
   Squarespace nameservers with the four apex-zone nameservers from
   step 1. Do NOT put the staging zone's nameservers here — staging
   is delegated inside the apex zone (step 2). Squarespace will
   prompt to disable its own DNSSEC when custom nameservers are
   set; that is expected — Cloud DNS signs the zone instead.
   Done by the owner; propagated by 2026-12-04 ~17:01 PST.
4. **Registrar DS record (Squarespace).** After step 3, DNS > DNSSEC
   > Add record: add the apex zone's DS record from step 1 (key tag,
   algorithm, digest type, digest). Until the DS is in place the
   apex zone resolves unsigned; adding it completes the chain.
   Done by the owner; the DS returned by the public resolver
   matches the apex zone's record (see the production apply record).
5. **Verify.** `dig NS dekki.games` shows the four Cloud DNS
   nameservers; `dig NS staging.dekki.games` shows the staging
   zone's nameservers; `dig DS dekki.games` returns the DS record.
   Verified 2026-12-04 ~17:01 PST via Google DNS-over-HTTPS
   (the agent VM cannot run `dig` against public resolvers:
   8.8.8.8 answers REFUSED and the default resolver returns proxy
   addresses, so the check ran over HTTPS instead of UDP/53) and
   re-checked with the same results 2026-12-04 ~21:30 PST. All
   three answers carry the AD flag.

### Open items

- Mail provider choice (support mailbox + auth-email sender): sets
  the apex `mx_records` / `spf_record` / `dkim_records` /
  `dmarc_rua`. Until then the restrictive defaults stand.
- Confirm the Domain Lock toggle + auto-renew in the Squarespace
  dashboard (see the registrar record above). The nameserver visit
  happened (steps 3–4 above, Dec 4, 2026), but whether the lock
  toggle and auto-renew were confirmed in that visit is not
  recorded — still open for the owner to confirm.

## Web hosting (#61)

Module `infra/modules/web` + per-environment wiring
(`infra/envs/<env>/web.tf`): one Firebase Hosting site for the
`play.` host, a Cloud Run domain mapping for the `api.` host, and
the DNS record sets for both hostnames in the environment's zone
(the zone itself lives in `infra/modules/dns`, #53). The Flutter
web app deploys from `firebase.json` at the repo root
(`flutter build web` output in `build/web`, SPA rewrite so direct
loads of `/j/<code>` serve `index.html`, CSP + HSTS headers, and
`Content-Type: application/json` for the app-link association
files once they exist).

Cache policy (#590): no URL in the Flutter web build output is
content-hashed (`main.dart.js`, `flutter_bootstrap.js`, `index.html`
at SPA routes, asset manifests), so the catch-all header rule in
`firebase.json` sets `Cache-Control: public, max-age=0,
s-maxage=3600, must-revalidate` instead of Hosting's default
`max-age=3600`. Browsers revalidate every file on load (the ETag
keeps unchanged files a 304), so a new deploy reaches a client that
cached the previous build without a hard refresh; the CDN keeps
caching between deploys (`s-maxage=3600`, and Hosting purges the CDN
on every deploy). `scripts/ci-checks.py --web-cache-headers` pins
the policy in CI, and both web deploy workflows verify the
`main.dart.js` header after deploying. A client that cached a build
from before this policy landed can still hold it for the remainder
of that response's hour — no header change reaches an already
cached response.

Provider note: the Firebase Hosting resources (`google_firebase_hosting_site`,
`google_firebase_hosting_custom_domain`) exist only in the
`hashicorp/google-beta` provider in 8.x — the GA `google` provider
has no `firebase_hosting_*` resources (verified against the 8.12.0
schemas). The DNS record sets and the Cloud Run domain mapping stay
on the GA provider; each environment root configures a `google-beta`
provider block with the same project/quota settings as its `google`
block.

### Host layout

| Host | Staging | Production |
| --- | --- | --- |
| Web app | `play.staging.dekki.games` → Firebase Hosting site `dekki-staging` | `play.dekki.games` → Firebase Hosting site `dekki-prod` |
| Landing (apex) | — | `dekki.games` → Firebase Hosting site `dekki-landing` (own site, `infra/envs/production/landing.tf`, #62; moved off `dekki-prod` Dec 5 2026) |
| API | `api.staging.dekki.games` → Cloud Run domain mapping to `dekki-table-service` | `api.dekki.games` → same, once the prod service exists |

The staging web app calls the staging API origin
(`https://api.staging.dekki.games` — the default in
`app/lib/app_config.dart`); the entrypoints also honor a
`DEKKI_API_BASE_URL` dart-define override
(`AppConfig.environmentApiBaseUrlOverride()`). The staging table
service allows exactly that origin for CORS (`allowed_origin` on
the app module, `infra/envs/staging/main.tf`, #290).

### Apply record

Landing Dec 4 2026 as the #61 hosting driver (PR landing the
`enable_web` flip + `web-deploy.yml`); apply pending the operator
steps below — site import by the operator right after merge,
staging apply through `terraform-apply.yml`. The `api.` domain mapping stays gated
off (`enable_api_mapping = false` in
`infra/envs/staging/web.tf`) until dekki.games is verified for
dekki-staging (Search Console, browser step — see step 2 below);
`play.staging.dekki.games` does not need that verification.
Apply record: site imported by the operator Dec 5 2026 (right after
PR #500 landed as 843711f); staging apply run 47496198995
completed/success with the serving digest; web-deploy run
47497341087 completed/success (after PR #501, 274dd13, fixed the
build output path). `https://dekki-staging.web.app/` serves the
Flutter app with HSTS + CSP. `play.staging.dekki.games` answered
404 with ownership `OWNERSHIP_MISSING`: Firebase's verification
response required a CNAME to `dekki-staging.web.app` (the anycast
A/AAAA records did not satisfy it) — fixed by the CNAME follow-up
PR; re-verify `play.` after that apply (see step 3).

First-apply steps for staging (see also
`infra/modules/web/README.md`):

1. Import the existing default Firebase Hosting site — the staging
   project is already a Firebase project, so `dekki-staging`
   already exists as a site:
   `terraform -chdir=infra/envs/staging import
   'module.web[0].google_firebase_hosting_site.site'
   'projects/dekki-staging/sites/dekki-staging'`.
2. Verify ownership of the base domain `dekki.games` for the
   staging project (Search Console, once per project) — the
   `api.` domain-mapping create fails until that is in place.
3. Confirm the `play.` CNAME against Firebase's
   custom-domain verification response (module output
   `custom_domain_required_dns_updates`); the first apply's A/AAAA
   anycast records did not satisfy ownership — Firebase required
   the CNAME (see `infra/modules/web/README.md`).
4. Verify: `curl -sI https://play.staging.dekki.games/` serves the
   Flutter app with HSTS + CSP headers; `/j/TEST-CODE` returns
   200 serving `index.html`; a CORS preflight from the staging
   origin to `https://api.staging.dekki.games` returns
   `access-control-allow-origin: https://play.staging.dekki.games`.

The production web module was gated off by default
(`var.enable_web = false` in `infra/envs/production/web.tf`,
#320) until Dec 5 2026, so an ordinary production app apply
(#304) ran with no web resources created — the release
prerequisites applied to *enabling* web hosting, not to the root
apply. The flip is the section below; the release issue's
remaining open question is whether `api.dekki.games` stays on a
domain mapping or moves to a load balancer.

### Production flip (Dec 5 2026, #61 — gates met, apply next)

The `enable_web` flip landed as draft PR #507 (Dec 5 2026): the apex
zone is delegated (#53, Dec 4) and dekki-prod is a Firebase
project since Dec 5, so the flip is in — the prod table service
exists and is healthy, and the operator site import is done
(Dec 5 2026); the production apply for the hosting resources is
next. The `api.` mapping stays
gated off (`enable_api_mapping = false` in
`infra/envs/production/web.tf`) until dekki.games is verified for
dekki-prod (Search Console, browser step — see step 2 below);
`play.dekki.games` and the apex `dekki.games` do not need that
verification. The apex serves the same Firebase Hosting site as
`play.` until #62's info site lands.

First-apply steps for production (see also
`infra/modules/web/README.md`):

1. Import the existing default Firebase Hosting site — dekki-prod
   is a Firebase project since Dec 5 2026, so `dekki-prod`
   already exists as a site (verified Dec 5 via the Firebase
   Management API: project state ACTIVE, site type
   DEFAULT_SITE, `https://dekki-prod.web.app`):
   `terraform -chdir=infra/envs/production import
   'module.web[0].google_firebase_hosting_site.site'
   'projects/dekki-prod/sites/dekki-prod'`. Run this right after
   the flip PR merges and before the next production apply.
2. Verify ownership of the base domain `dekki.games` for the
   production project (Search Console, once per project) — the
   `api.` domain-mapping create fails until that is in place.
   Status Dec 5 2026: NOT verified for dekki-prod (`gcloud
   domains list-user-verified` has no dekki.games entry).
3. Confirm the `play.` CNAME and the apex A/AAAA against
   Firebase's custom-domain verification responses (module output
   `custom_domain_required_dns_updates` for play.; the Firebase
   console for the apex domain). The apex uses A/AAAA to
   Firebase Hosting's anycast addresses — a CNAME cannot live at
   the apex, and apex ownership is verified via a TXT record
   (the staging CNAME lesson applies to subdomains only).
4. Verify: `curl -sI https://dekki.games/` and
   `curl -sI https://play.dekki.games/` serve the Flutter app
   with HSTS + CSP headers; `/j/TEST-CODE` on either host returns
   200 serving `index.html`.

### What is deferred (see #61 scope comment)

- The `api.dekki.games` domain mapping — gated off
  (`enable_api_mapping = false`) until dekki.games is verified
  for dekki-prod in Search Console (browser step). Flip it in a
  follow-up once verification is done, then re-apply. (The
  load-balancer alternative is still an open question for prod.)
- The production web-deploy job — LANDED as
  `.github/workflows/web-deploy-prod.yml` (PR #512): builds the
  prod flavor and deploys to the dekki-prod Hosting site on merge
  to main. It deploys from a generated firebase.json (site id
  swapped to dekki-prod); the repo firebase.json stays the staging
  site.

- The `api.staging.dekki.games` domain mapping — gated off
  (`enable_api_mapping = false`) until dekki.games is verified
  for dekki-staging in Search Console (browser step; the operator
  token lacks the verification scopes and impersonation is denied).
  Flip it in a follow-up once verification is done, then re-apply.
- `app/web/.well-known/assetlinks.json` — blocked: no pinned
  staging signing key, so no SHA-256 fingerprint exists to put in
  it. Do not invent one.
- `app/web/.well-known/apple-app-site-association` (+ the copy at
  `app/web/apple-app-site-association`) — blocked: the Apple Team
  ID is unknown (#69/#107).
- Native app-link wiring (Android `autoVerify` intent-filter, iOS
  associated-domains entitlement, Dart initial-link handler) — a
  mobile follow-up; until it lands, a `play.` link opens the web
  join screen, not the installed app.
- The staging apply itself and the device verification. (The
  production root already gets a credentialed plan:
  `terraform-plan.yml` has a "Plan production root" job.)

## Operator root (`infra/operator/`)

Holds the resources the CI apply identity can never create: the
Firestore runtime binding (`google_project_iam_member.runtime_firestore`,
`roles/datastore.user` for `dekki-runtime-<env>`, project-level with
an IAM condition on the `(default)` database) and the billing
budgets (`google_billing_budget.dekki_staging` /
`dekki_production` / `dekki_sandbox`, one per project, 50/90/100%
of current spend). State at
`gs://dekki-tfstate/operator/default.tfstate`. Applied by an
authorized operator with a user token only — never by CI, and never
by the `terraform-plan.yml` workflow (it has no plan job for this
root; credential-free plan tests for it run in `terraform.yml`).
The staging binding follows the root's variables; the production
binding (#304) is a second static resource with production values
pinned, because this root holds one state file. The sandbox
binding (#106) is pinned the same way but gated off
(`enable_sandbox_firestore_binding`, default false) until the
first sandbox apply creates `dekki-runtime-sandbox`.

Why operator-only (#196, owner decision Nov 29, 2026): there is no
database-level IAM policy, so the binding is project-level, and the
apply identity's conditional `projectIamAdmin` can grant only the
three write-only telemetry roles. Extending its grantable roles
with `roles/datastore.user` was rejected: the member restriction
does not work (IAM never populates `modifiedGrantsByMember`, #137),
so CI could then grant full Firestore read/write to any member.
The binding is static (one per environment, for the runtime
identity), so the cost of a separate root is small.

Two-apply setup: bringing up an environment applies the operator
root and the app root. The staging binding is order-free because
the staging runtime service account already exists (its binding
applied successfully). The production binding is NOT order-free:
GCP rejects an IAM binding for a service account that does not
exist yet (400, proven Dec 4 2026 — see the apply record below),
so the production binding can only be created after the
production app root creates `dekki-runtime-production` (#304).
Apply the operator root again after the production app root
lands; until then the operator plan shows the one pending create,
which is expected, not drift. The sandbox binding avoids that
pending create by staying gated off: the sandbox budget in this
root can be applied before the first sandbox apply, and the
operator flips `enable_sandbox_firestore_binding` in their
tfvars and re-applies this root after that apply creates
`dekki-runtime-sandbox` (#106).

Budgets moved here from `infra/modules/observability` (Dec 4 2026):
budgets live on the billing account, and the apply identities hold
no billing roles by design, so a CI staging apply failed at plan
time refreshing the budget resource with 403 (deploy run
47397082615) — the same reason the Firestore binding lives here
(#196). The budget resources were moved with `terraform state mv`
from the staging and production env-root states (no
destroy/recreate); the staging/production amounts are the $100
placeholders from the module. The sandbox budget (#106) was
defined directly in this root with a separate, tighter $25
placeholder (`sandbox_monthly_budget_usd`, validated to at most
the $100 staging/production placeholder): the sandbox is a public
endpoint that scales to zero under a 2-instance cap, so its
alert threshold should fire well before the other environments'.
The budget's `budget_filter.projects` uses the project NUMBER,
not the ID: the API stores the number, so the ID form
showed a perpetual diff on every plan (seen on the #53 prod
apply, Dec 1 2026). There is no `all_updates_rule` block: the API
drops an all-defaults block (live describe shows `allUpdatesRule`
null), so including one shows a perpetual diff; default IAM
recipients stay enabled and no notification channels are
configured.

## Operations (#101)

Observability lives in `infra/modules/observability`, instantiated
per environment by `infra/envs/<env>/observability.tf`. It only
observes: the Cloud Run table service, Firestore and the public
hosts. What it creates:

- **Log-based metrics** over the service's structured JSON logs:
  `dekki_rpc_total`, `dekki_rpc_errors`, `dekki_rpc_latency_ms`
  (distribution), `dekki_hands_started` (committed hand starts only),
  `dekki_invite_lockouts` (code and IP lockouts that start),
  `dekki_create_session_errors` (CreateSession failures excluding
  `invalid_argument`, #587), `dekki_commit_latency_ms` (distribution,
  successful store commits only), `dekki_table_liveness_idle` and
  `dekki_table_liveness_playing` (authorized table views by lifecycle
  phase; the idle rate is the cost-per-idle-table-hour denominator),
  `dekki_poll_latency_ms` (distribution, successful `GetSession`
  polls only; its p95 is the active-wait series).
- **Operations dashboard** per environment: RPC rate/errors, latency
  p95 (Cloud Run, RPC log, store commit and active-wait poll),
  Firestore reads/writes,
  hands started and invite lockouts, table liveness by phase,
  plus the cost-metric formulas (dollars per 1,000 hands, cost per
  idle table-hour) as a text tile. No cost figure on it is measured
  until staging traffic produces one — see the cost metrics section
  in `docs/architecture.md`.
- **Alerts**: RPC errors above threshold in 5 minutes, CreateSession
  errors above threshold in 5 minutes (excluding `invalid_argument`,
  #587), RPC p95 latency above threshold, invite-lockout spikes,
  uptime-check failures. Thresholds are placeholders tuned from staging
  traffic.
- **Billing budget**: one per project, 50/90/100% of current spend,
  managed by the operator-only root (see above) — not by this
  module, because the CI apply identity holds no billing roles.
  The amount is a placeholder until staging measures it.
- **Uptime checks** for play., api. and the info site — disabled by
  default (`enable_uptime_checks = false`) until those hosts answer
  (#53/#61).

### Enabling per environment

The env root's `observability.tf` declares its own variables; pass
them with `-var` or a tfvars file (never commit a real value):

| Variable | Meaning |
| --- | --- |
| `observability_alert_email` | Email for alert notifications; empty means alerts have no recipient. |
| `observability_enable_uptime_checks` | `true` only once play., api. and the info site answer. |

### Reading the logs

The service emits one JSON line per RPC (`event="rpc"`, `method`,
`code`, `latency_ms`, hashed `table`), one per filed report
(`event="report_filed"`) and one per started hand
(`event="hand_started"`). Filter in Cloud Logging on
`jsonPayload.event`. Table IDs appear only as truncated hashes and
free text is scrubbed of cards, invite codes, bearer tokens and JWTs
(`crates/service/src/logging.rs`); the redaction test in CI
(`crates/service/tests/redaction.rs`) runs a hand and greps the
emitted logs and crash payloads for card and code patterns. Client
crash reports go through the scrubbing reporter
(`app/lib/core/crash_reporting.dart`); the Crashlytics backend lands
as a follow-up once the Firebase app configuration exists.

### Apply record (operator root)

State move, 2026-11-29 ~17:58 UTC, operator (repository owner)
(agent `rosie/dekki-operator-root`, claim
`0b79cf26e5b1b0697c13d9920bad914a9a25b013`, issue #196, base main
`ba7dd52`, PR to follow): the live binding was never
destroyed/recreated. `terraform state rm
module.app.google_project_iam_member.runtime_firestore` in the app
root, then `terraform import` into this root — import ID format is
`"<project> roles/datastore.user serviceAccount:<email> <condition
title>"` (space-separated; the `projects/<id>/...` form stores
`project` as `projects/<id>` verbatim and shows a diff, so use the
bare project ID). A first config draft had `(${var.firestore_database})`
in the condition description, which rendered `((default))` — fixed
to `${var.firestore_database}` before the final import. The app
root's plan also showed the merged-but-unapplied `deletion_policy`
DELETE→ABANDON change from #178 (client-side only, no live change);
applied it in the same session. Fresh plans in both roots after
the move: no changes. Live binding confirmed via `gcloud projects
get-iam-policy dekki-staging`.

Budget state move + apply, 2026-12-04 ~19:00–19:20 UTC, operator
(repository owner) (agent `rosie/dekki-deploy`, issue #93, base
main `ec3c065`, PR #495 already landed). State backups in
`~/workspace/goals/dekki-repo-maintenance/hidden_files/state-backups-2026-12-04/`:
`terraform state mv` moved `module.observability.google_billing_budget.dekki`
from the staging and production env-root states to
`google_billing_budget.dekki_staging` / `dekki_production` in this
root (no destroy/recreate; the live budgets were never touched).
The operator apply then updated both budgets in place (the
`all_updates_rule` explicit block, matching the module config)
and failed only on the production Firestore binding: GCP returns
400 `Service account dekki-runtime-production@dekki-prod.iam.gserviceaccount.com
does not exist` — a binding for a not-yet-created service account
is rejected, so the earlier "order is free" note above was wrong
and is corrected in this PR. The binding waits for the production
app root (#304) to create the runtime service account; the
operator plan shows that one pending create until then. The
`all_updates_rule` block was then removed in this PR (the API
drops it — live describe shows `allUpdatesRule` null — so it
showed a perpetual diff); a fresh operator plan after that
removal shows only the pending binding create.
