# Cloud infrastructure as code

Every Google Cloud resource for Dekki is defined in versioned Terraform before it is provisioned or changed. Every environment has a reviewed plan and an attributable apply. This directory documents the delivery contract for the first cloud slice.

| Scope | Terraform ownership |
| --- | --- |
| Bootstrap | Project and billing linkage where supported, API enablement, remote state bucket, state IAM, Workload Identity Federation and GitHub deploy identities. |
| Application | Artifact Registry, Cloud Run services and identities, Firestore database and indexes, Identity Platform configuration and authorized domains. |
| Data and security | Audit and archive buckets, KMS where required, Secret Manager containers and access, service IAM, and retention rules. Keep secret values out of Git, plan output and Terraform state wherever the provider supports separate value delivery. |
| Operations | Alerts, dashboards, budgets, log sinks, timer queues, DNS and network resources when introduced. |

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
- One WIF pool `github` per project, each with two providers:
  `github-plan` (repository `markjen/dekki`, ref `refs/heads/main`,
  workflow file `.github/workflows/terraform-plan.yml`, no environment
  — the credentialed plan workflow) and `github-apply` (same, plus
  `environment` equal to the matching GitHub environment, workflow
  file `.github/workflows/terraform-apply.yml` — the file is added by
  #93; the provider and binding are already correct for it).
- One plan and one apply service account per environment
  (`dekki-plan-<env>`, `dekki-apply-<env>`). Plan is read-only
  (`roles/viewer` plus `roles/serviceusage.serviceUsageConsumer` on
  its own project — #198: `roles/viewer` lacks
  `serviceusage.services.use`, so plan refreshes of API-backed
  resources failed with 403; the consumer role only lets the
  identity consume enabled APIs, not enable/disable them. The
  production plan identity additionally holds both roles on staging
  and sandbox, because the bootstrap root spans all three projects). Apply holds the roles the
  application roots need on its own project: Cloud Run admin, Artifact
  Registry admin, Firestore (`roles/datastore.owner`), Secret Manager
  admin, KMS admin, Identity Platform admin, Service Usage admin,
  Cloud Scheduler admin, Cloud Tasks admin, Service Account User, DNS
  admin, Firebase Hosting admin, Monitoring admin, Logging config
  writer — plus three conditional grants (see below). The apply
  accounts do **not** hold WIF administration, and their IAM-adjacent
  grants are conditioned so they cannot change the state bucket or
  their own IAM: this root stays operator-applied (see below).
- WIF bindings: plan accounts accept `principalSet` on
  `attribute.workflow_ref/markjen/dekki/.github/workflows/terraform-plan.yml@refs/heads/main`;
  apply accounts accept `principalSet` on
  `attribute.workflow_ref/markjen/dekki/.github/workflows/terraform-apply.yml@refs/heads/main`.
  The provider conditions gate token issue; the bindings gate
  impersonation. Plan and apply are separated by which workflow runs,
  not only by environment (#136).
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
  bootstrap root as the production plan identity, on
  `workflow_dispatch` from main only, with NO GitHub environment (the
  plan token carries no environment claim, #136). It reads
  `billing_account_id` / `operator_email` from the repo variables
  `TF_VAR_BILLING_ACCOUNT_ID` / `TF_VAR_OPERATOR_EMAIL`. It is a stub
  until the application root exists: it plans the bootstrap root only,
  and the plan artifact is kept one day. The same file has an opt-in
  `negative_test_impersonation` input that attempts to authenticate as
  the production apply identity — expected to fail, proving a plan
  token cannot impersonate an apply identity (#136); run it with
  `gh workflow run terraform-plan.yml --ref main -f negative_test_impersonation=true`.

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
the project-level conditional binding. NOT switched: the provider's
queue `getIamPolicy` is an empty-body POST and 411s through this
VM's egress path (evidence above), so the operator apply — the only
apply path until #93 exists — cannot create or import the
resource-level grant. The binding stays project-level conditional
until the apply runs from an environment where the provider call
succeeds (e.g. the #93 GitHub Actions apply); revisit then, per the
note on `timers_enqueuer` in `infra/modules/app/main.tf`.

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

## Operator root (`infra/operator/`)

Holds the one grant the CI apply identity can never create: the
Firestore runtime binding (`google_project_iam_member.runtime_firestore`,
`roles/datastore.user` for `dekki-runtime-<env>`, project-level with
an IAM condition on the `(default)` database). State at
`gs://dekki-tfstate/operator/default.tfstate`. Applied by an
authorized operator with a user token only — never by CI, and never
by the `terraform-plan.yml` workflow (it has no plan job for this
root). Per-environment via variables; only staging is applied today
(prod and sandbox app roots do not exist yet).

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
root and the app root. Order is free — the operator root references
the runtime service account by email (IAM allows a binding to a
not-yet-created member), and the app root no longer contains the
binding at all. Verify with a fresh `terraform plan` in each root:
both must show no changes. Drift on the binding is this root's
plan to catch, not the app root's.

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
