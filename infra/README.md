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
| Billing account | `01A109-24E28A-C1DE6A` (My Billing Account) | Linked by hand, 2026-11-28 (see below) |
| State bucket | `dekki-tfstate`, `us-central1` | Created by this root |
| GitHub repository | `markjen/dekki` | WIF condition |
| Operator | `markjen@gmail.com` | First apply, via `gcloud auth` |

The operator runs Terraform with `GOOGLE_OAUTH_ACCESS_TOKEN` from
`gcloud auth print-access-token` (there is no application-default
credential on the agent VM). The projects have no parent organization
or folder.

### What the root creates (per environment)

- The project itself is **imported**, not created (`imports.tf`);
  the apply only adds labels (`app=dekki`, `env`, `managed_by=terraform`)
  and sets `deletion_policy = "PREVENT"`. Billing linkage is declared
  in the resource and matches the hand-made linkage.
- 17 APIs per project: Service Usage, Cloud Resource Manager, IAM,
  IAM Credentials, STS, Storage, Cloud Run, Firestore, Artifact
  Registry, Secret Manager, KMS, Identity Platform, Cloud Tasks, Cloud
  Scheduler, DNS, Monitoring, Logging. Enabling an API does not create
  the resource (Firestore database, Identity Platform config, DNS zone);
  the application roots do that.
- One WIF pool `github` per project, each with two providers:
  `github-plan` (repository `markjen/dekki`, ref `refs/heads/main`, no
  environment — the credentialed plan workflow) and `github-apply`
  (same, plus `environment` equal to the matching GitHub environment).
- One plan and one apply service account per environment
  (`dekki-plan-<env>`, `dekki-apply-<env>`). Plan is read-only
  (`roles/viewer` on its own project; the production plan identity
  additionally has `roles/viewer` on staging and sandbox, because the
  bootstrap root spans all three projects). Apply holds the roles the
  application roots need on its own project: Cloud Run admin, Artifact
  Registry admin, Firestore (`roles/datastore.owner`), Secret Manager
  admin, KMS admin, Identity Platform admin, Service Usage admin,
  Cloud Scheduler admin, Cloud Tasks admin, Service Account User. The
  apply accounts do **not** hold project IAM or WIF administration:
  this root stays operator-applied (see below).
- WIF bindings: plan accounts accept `principalSet` on
  `attribute.repository/markjen/dekki`; apply accounts accept
  `principalSet` on `attribute.environment/<env>`. The provider
  conditions gate token issue; the bindings gate impersonation.

### State bucket

`dekki-tfstate` in `dekki-prod`, `us-central1`, holds every root's
state under its own prefix (`bootstrap` for this root). Versioning is
on; uniform bucket-level access and public access prevention are
enforced; a 30-day retention policy applies to state versions
(`is_locked = false`, so the policy can still be removed deliberately).
"Locked" here means access-locked plus retention, not an irreversible
retention lock. State IAM: the operator and all three apply accounts
hold `roles/storage.objectAdmin`; all three plan accounts hold
`roles/storage.objectViewer`.

### Workflows

- `.github/workflows/terraform.yml` — `terraform fmt -check` and
  `validate` on every root under `infra/` (roots are discovered, not
  hardcoded). No cloud credentials anywhere in this workflow, so
  untrusted PRs cannot reach Google Cloud.
- `.github/workflows/terraform-plan.yml` — credentialed plan of the
  bootstrap root as the production plan identity, inside the
  `production` GitHub environment, on `workflow_dispatch` from main
  only. It is a stub until the application root exists: it plans the
  bootstrap root only, and the plan artifact is kept one day.

### Apply record

First apply, 2026-11-29 ~05:01 UTC, operator `markjen@gmail.com`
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
files, plan files or `.terraform/`; note that the repo `.gitignore`
does not yet list them (see Open items).

### Non-automatable steps

- **Project creation and billing linkage.** The three projects were
  created by hand and linked to billing account
  `01A109-24E28A-C1DE6A` by Mark on 2026-11-28, before this root
  existed. Terraform imports the projects and declares the linkage;
  it cannot create the billing linkage itself without a billing
  account the operator already controls.
- **GitHub environments.** `staging`, `production` and `sandbox`
  environments were created via the GitHub API on 2026-11-29. They
  have no protection rules yet (no required reviewers, no wait timer):
  setting those needs the repository owner — see Open items.
- **First apply.** Runs by an authorized operator with billing and
  project permissions (this apply). Later bootstrap changes are also
  operator-applied until a dedicated bootstrap apply workflow exists;
  the per-environment apply accounts are for the application roots.

### Open items

- Add Terraform paths (`.terraform/`, `*.tfstate`, `*.tfstate.backup`,
  `*.tfplan`, `crash.log`) to the repo `.gitignore` (out of scope for
  #39; state files are currently kept out of Git by explicit `git add`
  only).
- Set protection rules on the `staging` and `production` GitHub
  environments (required reviewers, and a wait timer if wanted).
  Needs the repository owner.
- Prove `.github/workflows/terraform-plan.yml` after merge: it can
  only run from `main` (the WIF plan provider conditions on
  `ref == refs/heads/main`), so dispatch it with
  `gh workflow run terraform-plan.yml --ref main` once this PR lands.
- The application root (Artifact Registry, Cloud Run, Firestore,
  Identity Platform) is a separate issue; the apply accounts already
  hold its roles.
