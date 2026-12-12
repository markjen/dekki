# Dekki bootstrap root.
#
# Owns, per environment (staging, production, sandbox):
#   - the GCP project itself (imported, never created by this root)
#   - the APIs the application roots need
#   - one Workload Identity Federation pool with separate plan and apply
#     providers, and narrow plan/apply service accounts
# Plus, in production only: the GCS bucket holding all Terraform state.
#
# The bootstrap root itself is applied by an authorized operator (see
# ../README.md). The per-environment apply service accounts are for the
# application roots that follow; they do not apply this root.

provider "google" {
  project = var.project_ids["production"]
  region  = var.region
}

locals {
  envs = {
    for env in ["staging", "production", "sandbox"] : env => {
      project_id     = var.project_ids[env]
      project_number = var.project_numbers[env]
      display_name   = var.project_names[env]
      github_env     = env
    }
  }

  # APIs every environment needs. serviceusage, storage, logging and
  # monitoring are already enabled on new projects; listing them keeps
  # this root the source of truth. firestore.googleapis.com is the
  # canonical Firestore API (datastore.googleapis.com is its alias).
  # Enabling an API here does not create the resource (Firestore database,
  # Identity Platform config, DNS zone); the application roots do that.
  apis = [
    "serviceusage.googleapis.com",
    "cloudresourcemanager.googleapis.com",
    "iam.googleapis.com",
    "iamcredentials.googleapis.com",
    "sts.googleapis.com",
    "storage.googleapis.com",
    "run.googleapis.com",
    "firestore.googleapis.com",
    "artifactregistry.googleapis.com",
    "secretmanager.googleapis.com",
    "cloudkms.googleapis.com",
    "identitytoolkit.googleapis.com",
    "cloudtasks.googleapis.com",
    "cloudscheduler.googleapis.com",
    "dns.googleapis.com",
    "monitoring.googleapis.com",
    "logging.googleapis.com",
    # #101: the observability module creates one billing budget per
    # project; without this API the staging apply fails creating
    # google_billing_budget.dekki with 403 SERVICE_DISABLED (first
    # deploy, Dec 4 2026, run 47384509400).
    "billingbudgets.googleapis.com",
    # #61/#62: Firebase project management and Hosting APIs for the web
    # hosting (play.dekki.games) and info site (dekki.games). Identity
    # Platform (#69) already uses identitytoolkit.googleapis.com above;
    # firebase.googleapis.com comes in with Hosting, not sign-in.
    "firebase.googleapis.com",
    "firebasehosting.googleapis.com",
  ]

  # Roles the per-environment apply service accounts hold on their own
  # project, unconditionally. One-line justification per role; the three
  # IAM-adjacent grants (projectIamAdmin, serviceAccountAdmin,
  # storage.admin) are NOT here — they live in the conditional bindings
  # below, so the apply identities still cannot change WIF, the state
  # bucket, or their own IAM. The bootstrap root itself stays
  # operator-applied.
  apply_roles = [
    # #52: Cloud Run services and their IAM.
    "roles/run.admin",
    # #52: Artifact Registry repositories and images.
    "roles/artifactregistry.admin",
    # #52: Firestore database, indexes and documents.
    "roles/datastore.owner",
    # #52: Secret Manager containers and access for the runtime identity.
    "roles/secretmanager.admin",
    # #52: KMS keys and their IAM for the runtime identity.
    "roles/cloudkms.admin",
    # #69: Identity Platform providers and authorized domains.
    "roles/identityplatform.admin",
    # #52: enable/disable the APIs the application roots need.
    "roles/serviceusage.serviceUsageAdmin",
    # #94: Cloud Scheduler jobs (timers).
    "roles/cloudscheduler.admin",
    # #94: Cloud Tasks queues and their IAM (invoker identity creation
    # itself is covered by the conditional serviceAccountAdmin below).
    "roles/cloudtasks.admin",
    # #52: attach the Cloud Run runtime service account to services.
    "roles/iam.serviceAccountUser",
    # #53: Cloud DNS zones and records for dekki.games.
    "roles/dns.admin",
    # #61/#62: Firebase Hosting sites, releases and custom domains.
    "roles/firebasehosting.admin",
    # #101: dashboards, alert policies and uptime checks.
    "roles/monitoring.admin",
    # #101: log sinks. Budgets stay operator-held: billing-account-level
    # roles/billing.costsManager is deliberately NOT granted here.
    "roles/logging.configWriter",
  ]

  # Roles the apply identities may grant project-wide, via the
  # conditional projectIamAdmin binding below. Only write-only
  # telemetry roles, which are inherently project-scoped and harmless
  # to grant widely: an outsider with logWriter can spam logs, not
  # read data. Everything else the runtime identity needs is granted
  # at RESOURCE level by #52, using admin roles the apply identity
  # already holds — secretAccessor per secret (secretmanager.admin),
  # cryptoKeyDecrypter per key (cloudkms.admin), datastore.user on the
  # Firestore database (datastore.owner), storage roles per bucket
  # (storage.admin), artifactregistry.reader per repository
  # (artifactregistry.admin), run.invoker per service (run.admin),
  # cloudtasks.enqueuer per queue (cloudtasks.admin).
  #
  # There is deliberately NO member restriction here. The first
  # version tried one (modifiedGrantsByMember hasOnly), but a live
  # negative test proved it vacuous: as dekki-apply-staging, granting
  # roles/run.invoker to a `user:` principal (the operator's account)
  # SUCCEEDED, so IAM does
  # not populate iam.googleapis.com/modifiedGrantsByMember (getAttribute
  # returns [] and hasOnly([]) is true). Restricting members is
  # therefore impossible in this condition; the protection is the
  # role list itself. Do not re-add a member clause without re-running
  # the live negative test.
  #
  # The list is capped at 10 because IAM Conditions' hasOnly()
  # rejects more than 10 elements (ListLengthCheck, verified against
  # the API). #52 may extend this list in its own PR if the runtime
  # identity needs another harmless project-wide role.
  grantable_roles = [
    "roles/logging.logWriter",
    "roles/monitoring.metricWriter",
    "roles/cloudtrace.agent",
  ]

  # Roles the per-environment deploy service accounts hold on their
  # own project (#93). Narrow by design: the deploy workflow builds
  # and pushes the image, fetches JWKS into Secret Manager, and
  # verifies the staging revision — it never applies Terraform
  # (the apply workflow does that as the apply identity) and never
  # creates revisions or deploys as the runtime identity, so it holds
  # no run.admin, no serviceAccountUser on the runtime identity, and
  # no Firestore/KMS/IAM grants. The one broad grant is
  # secretmanager.admin: creating a JWKS secret container is a
  # project-level operation, so it cannot be scoped to the two secret
  # names; the account is single-purpose (deploy.yml on main only)
  # and per-environment, and the only secrets in these projects are
  # the JWKS ones. If a finer split ever matters, the create can move
  # to an operator step and this can drop to secret-level admin.
  deploy_roles = [
    # #93: push the built image to the env's Artifact Registry repo.
    # Project-level because the repo is created by the app module in
    # another root; the env's only repository is `dekki`.
    "roles/artifactregistry.writer",
    # #93: describe the Cloud Run service to verify the serving
    # revision carries the deployed digest. Read-only; revisions are
    # created by the apply identity, not here.
    "roles/run.viewer",
    # #93: create the JWKS secret containers and add key versions.
    "roles/secretmanager.admin",
    # #61: deploy the Flutter web build with `firebase deploy --only
    # hosting` (web-deploy.yml). Project-level: the hosting site is
    # per-project, and the deploy identity is single-purpose
    # (deploy.yml / web-deploy.yml on main only).
    "roles/firebasehosting.admin",
  ]
}

# ---------------------------------------------------------------- projects
# Imported from the projects created by hand on 2026-11-28 (see
# imports.tf). billing_account is managed here; the linkage itself was
# done by hand first and is recorded in ../README.md.

resource "google_project" "env" {
  for_each = local.envs

  project_id      = each.value.project_id
  name            = each.value.display_name
  billing_account = var.billing_account_id

  # Projects are never deleted by Terraform.
  deletion_policy = "PREVENT"

  labels = {
    app        = "dekki"
    env        = each.key
    managed_by = "terraform"
  }
}

# -------------------------------------------------------------------- APIs

resource "google_project_service" "apis" {
  for_each = {
    for pair in setproduct(keys(local.envs), local.apis) :
    "${pair[0]}-${pair[1]}" => { env = pair[0], api = pair[1] }
  }

  project = local.envs[each.value.env].project_id
  service = each.value.api

  # Destroying this root must never disable APIs out from under a live
  # environment.
  disable_on_destroy         = false
  disable_dependent_services = false
}

# ------------------------------------------------------- Terraform state
# One bucket, in production, holding every root's state under its own
# prefix (this root: "bootstrap"). Versioned, access-locked
# (uniform bucket-level access, public access prevention, IAM-only
# access) and retention-locked for 30 days per version; the retention
# policy is not irreversibly locked so the bucket can still be removed
# deliberately (see ../README.md).

resource "google_storage_bucket" "tfstate" {
  project                     = local.envs["production"].project_id
  name                        = var.state_bucket_name
  location                    = var.region
  storage_class               = "STANDARD"
  uniform_bucket_level_access = true
  public_access_prevention    = "enforced"

  versioning {
    enabled = true
  }

  retention_policy {
    retention_period = 2592000 # 30 days, in seconds
    is_locked        = false
  }

  labels = {
    app     = "dekki"
    env     = "production"
    purpose = "terraform-state"
  }
}

resource "google_storage_bucket_iam_member" "tfstate_operator" {
  bucket = google_storage_bucket.tfstate.name
  role   = "roles/storage.objectAdmin"
  member = "user:${var.operator_email}"
}

resource "google_storage_bucket_iam_member" "tfstate_plan" {
  for_each = google_service_account.plan

  bucket = google_storage_bucket.tfstate.name
  role   = "roles/storage.objectViewer"
  member = "serviceAccount:${each.value.email}"
}

# Refreshing a bucket IAM member resource requires
# storage.buckets.getIamPolicy on the bucket, which neither
# roles/viewer (plan) nor roles/storage.objectAdmin (apply — object
# permissions only, no bucket permissions at all) includes. The plan
# workflow proof (run 46233245203) failed on exactly this after the
# lock fix. A minimal custom role covers the read-only bucket
# metadata Terraform needs to refresh these bindings — no
# setIamPolicy, no delete — so the identities stay unable to change
# the bucket. Granted to plan and apply identities alike: the future
# apply workflow (#93) refreshes the same resources.
resource "google_project_iam_custom_role" "tfstate_reader" {
  project     = local.envs["production"].project_id
  role_id     = "dekki_tfstate_reader"
  title       = "Dekki Terraform state bucket reader"
  description = "Read-only bucket metadata (get, getIamPolicy) on dekki-tfstate so Terraform plan/apply can refresh the state-bucket IAM bindings."
  permissions = [
    "storage.buckets.get",
    "storage.buckets.getIamPolicy",
  ]
}

resource "google_storage_bucket_iam_member" "tfstate_reader" {
  for_each = merge(
    { for k, sa in google_service_account.plan : "plan-${k}" => sa },
    { for k, sa in google_service_account.apply : "apply-${k}" => sa },
  )

  bucket = google_storage_bucket.tfstate.name
  role   = google_project_iam_custom_role.tfstate_reader.id
  member = "serviceAccount:${each.value.email}"
}

# Plan needs to write and delete the state lock object
# (<prefix>/default.tflock) or `terraform plan` fails acquiring the
# lock (403 storage.objects.create; proof run 46231961386). Chosen over
# `-lock=false` in the plan workflow: dropping the lock would let a
# plan read state mid-apply. Lock objects carry no sensitive data
# (lock metadata only), so a *.tflock-scoped objectAdmin is the
# minimal grant that keeps locking.
resource "google_storage_bucket_iam_member" "tfstate_plan_lock" {
  for_each = google_service_account.plan

  bucket = google_storage_bucket.tfstate.name
  role   = "roles/storage.objectAdmin"
  member = "serviceAccount:${each.value.email}"

  condition {
    title       = "Terraform state lock objects only"
    description = "Plan identities may create/delete only *.tflock lock objects, never state objects or the bucket."
    expression  = "resource.name.endsWith(\".tflock\")"
  }
}

resource "google_storage_bucket_iam_member" "tfstate_apply" {
  for_each = google_service_account.apply

  bucket = google_storage_bucket.tfstate.name
  role   = "roles/storage.objectAdmin"
  member = "serviceAccount:${each.value.email}"
}

# ------------------------------------------- Workload Identity Federation
# One pool per environment project, each with three providers:
#   github-plan  — plan + drift workflows, run on main, no GitHub
#                   environment (both are read-only; drift.yml needs
#                   the same plan identities to run
#                   `terraform plan -detailed-exitcode`, #93)
#   github-apply — apply workflow, runs on main inside the matching
#                   GitHub environment (staging / production / sandbox)
#   github-deploy — deploy workflow, runs on main, no GitHub
#                   environment (the deploy job declares the staging
#                   environment for secret scoping, but the provider
#                   carries no environment claim: the promotion path
#                   must not be gated by a human approval, #93 §4)
# Plan, apply and deploy identities are separated by WHICH WORKFLOW
# runs, not only by environment: the providers map
# attribute.workflow_ref from the token, the provider conditions
# require the matching workflow file, and the service-account IAM
# bindings below accept only that workflow's principal set. A plan
# token therefore cannot match an apply or deploy binding even though
# it runs on main. (An earlier comment claimed plan tokens never
# carry an environment claim; that was wrong — the plan workflow used
# to declare `environment: production` and its token did carry it.
# The plan job now declares no environment, so its token carries no
# environment claim either.)

resource "google_iam_workload_identity_pool" "github" {
  for_each = local.envs

  project                   = each.value.project_id
  workload_identity_pool_id = "github"
  display_name              = "GitHub Actions"
  description               = "Federates GitHub Actions OIDC tokens for ${var.github_repo} (${each.key})."
}

resource "google_iam_workload_identity_pool_provider" "github_plan" {
  for_each = local.envs

  project                            = each.value.project_id
  workload_identity_pool_id          = google_iam_workload_identity_pool.github[each.key].workload_identity_pool_id
  workload_identity_pool_provider_id = "github-plan"
  display_name                       = "GitHub plan"
  description                        = "OIDC provider for the credentialed Terraform plan and drift workflows (main, no environment)."

  attribute_mapping = {
    "google.subject"        = "assertion.sub"
    "attribute.repository"  = "assertion.repository"
    "attribute.ref"         = "assertion.ref"
    "attribute.environment" = "assertion.environment"
    # Top-level workflow file (assertion.workflow_ref), not
    # assertion.job_workflow_ref: the binding must keep matching if
    # the workflow is later refactored to call a reusable workflow.
    "attribute.workflow_ref" = "assertion.workflow_ref"
  }

  # Both the plan workflow and the drift workflow (#93) are read-only
  # and run only from main; they share the plan identities, so the
  # condition names both workflow files. Neither may impersonate an
  # apply or deploy identity: those providers name their own files.
  attribute_condition = "assertion.repository == \"${var.github_repo}\" && assertion.ref == \"refs/heads/main\" && (assertion.workflow_ref == \"${var.github_repo}/.github/workflows/terraform-plan.yml@refs/heads/main\" || assertion.workflow_ref == \"${var.github_repo}/.github/workflows/drift.yml@refs/heads/main\")"

  oidc {
    issuer_uri = "https://token.actions.githubusercontent.com"
  }
}

resource "google_iam_workload_identity_pool_provider" "github_apply" {
  for_each = local.envs

  project                            = each.value.project_id
  workload_identity_pool_id          = google_iam_workload_identity_pool.github[each.key].workload_identity_pool_id
  workload_identity_pool_provider_id = "github-apply"
  display_name                       = "GitHub apply"
  description                        = "OIDC provider for the Terraform apply workflow (main, ${each.value.github_env} environment)."

  attribute_mapping = {
    "google.subject"         = "assertion.sub"
    "attribute.repository"   = "assertion.repository"
    "attribute.ref"          = "assertion.ref"
    "attribute.environment"  = "assertion.environment"
    "attribute.workflow_ref" = "assertion.workflow_ref"
  }

  # The apply workflow file is added by #93 alongside this provider;
  # the condition and binding below are already correct for it.
  attribute_condition = "assertion.repository == \"${var.github_repo}\" && assertion.ref == \"refs/heads/main\" && assertion.environment == \"${each.value.github_env}\" && assertion.workflow_ref == \"${var.github_repo}/.github/workflows/terraform-apply.yml@refs/heads/main\""

  oidc {
    issuer_uri = "https://token.actions.githubusercontent.com"
  }
}

# #93: the deploy workflow's provider. One per project, like plan and
# apply. No environment claim: the deploy workflow authenticates once
# as the staging deploy identity for the build/push/JWKS/verify steps
# (the staging deploy job declares `environment: staging` for secret
# scoping, but the token needs no environment claim to impersonate
# the staging deploy SA), and promotion dispatches the apply workflow
# rather than touching production GCP directly — so no production
# deploy credential is exercised on the promotion path at all. The
# production and sandbox deploy SAs below exist for symmetry and for
# a future direct-prod path; only staging's is used today.
#
# #61: the production web-deploy workflow (web-deploy-prod.yml)
# authenticates the same way, against the production pool as
# dekki-deploy-production. It is the one direct-prod path: it deploys
# the Flutter web build to the dekki-prod Hosting site, and nothing
# else. The condition admits it alongside deploy.yml and
# web-deploy.yml; the binding below admits its principal set.
#
# #62: the production landing-site deploy workflow
# (site-deploy-prod.yml) authenticates the same way, against the
# production pool as dekki-deploy-production. It deploys the Eleventy
# info site to the dekki-landing Hosting site, and nothing else. The
# condition admits it alongside the web-deploy workflows; the binding
# below admits its principal set.
#
# #62: the site preview workflow (site-preview.yml) authenticates the
# same way, against the production pool as dekki-deploy-production.
# It runs as pull_request_target, so its token carries ref ==
# refs/heads/main and workflow_ref ==
# markjen/dekki/.github/workflows/site-preview.yml@refs/heads/main.
# It deploys the PR's prebuilt site to a throwaway preview channel
# on dekki-landing, and nothing else. The condition admits it
# alongside the site-deploy-prod workflow; the binding below admits
# its principal set.
resource "google_iam_workload_identity_pool_provider" "github_deploy" {
  for_each = local.envs

  project                            = each.value.project_id
  workload_identity_pool_id          = google_iam_workload_identity_pool.github[each.key].workload_identity_pool_id
  workload_identity_pool_provider_id = "github-deploy"
  display_name                       = "GitHub deploy"
  description                        = "OIDC provider for the deploy workflow (main, no environment)."

  attribute_mapping = {
    "google.subject"         = "assertion.sub"
    "attribute.repository"   = "assertion.repository"
    "attribute.ref"          = "assertion.ref"
    "attribute.environment"  = "assertion.environment"
    "attribute.workflow_ref" = "assertion.workflow_ref"
  }

  attribute_condition = "assertion.repository == \"${var.github_repo}\" && assertion.ref == \"refs/heads/main\" && (assertion.workflow_ref == \"${var.github_repo}/.github/workflows/deploy.yml@refs/heads/main\" || assertion.workflow_ref == \"${var.github_repo}/.github/workflows/web-deploy.yml@refs/heads/main\" || assertion.workflow_ref == \"${var.github_repo}/.github/workflows/web-deploy-prod.yml@refs/heads/main\" || assertion.workflow_ref == \"${var.github_repo}/.github/workflows/site-deploy-prod.yml@refs/heads/main\" || assertion.workflow_ref == \"${var.github_repo}/.github/workflows/site-preview.yml@refs/heads/main\")"

  oidc {
    issuer_uri = "https://token.actions.githubusercontent.com"
  }
}

# ------------------------------------------------- plan / apply identities
# One pair per environment, in that environment's project. Plan is
# read-only; apply holds the roles the application roots need on their
# own project (see local.apply_roles). Deploy (#93) is a third
# identity per environment: it builds/pushes the image, fetches JWKS
# into Secret Manager and verifies the staging revision, and holds
# only local.deploy_roles.

resource "google_service_account" "plan" {
  for_each = local.envs

  project      = each.value.project_id
  account_id   = "dekki-plan-${each.key}"
  display_name = "dekki ${each.key} Terraform plan"
  description  = "Read-only Terraform plan identity for dekki ${each.key}, assumed by GitHub Actions via Workload Identity Federation."
}

resource "google_service_account" "apply" {
  for_each = local.envs

  project      = each.value.project_id
  account_id   = "dekki-apply-${each.key}"
  display_name = "dekki ${each.key} Terraform apply"
  description  = "Terraform apply identity for dekki ${each.key}, assumed by GitHub Actions via Workload Identity Federation from the ${each.value.github_env} environment."
}

resource "google_service_account" "deploy" {
  for_each = local.envs

  project      = each.value.project_id
  account_id   = "dekki-deploy-${each.key}"
  display_name = "dekki ${each.key} deploy"
  description  = "Deploy identity for dekki ${each.key}: builds/pushes the service image, fetches JWKS, verifies staging, deploys the web app and the landing site. WIF from deploy.yml, web-deploy.yml, web-deploy-prod.yml, site-deploy-prod.yml, site-preview.yml on main."
}

resource "google_project_iam_member" "plan_viewer" {
  for_each = local.envs

  project = each.value.project_id
  role    = "roles/viewer"
  member  = "serviceAccount:${google_service_account.plan[each.key].email}"
}

# The bootstrap root spans all three projects, so its credentialed plan
# runs as the production plan identity, which needs read on the other
# two projects as well. Staging and sandbox plan identities stay scoped
# to their own project for the application roots.
resource "google_project_iam_member" "plan_production_cross_project_viewer" {
  for_each = { for k, v in local.envs : k => v if k != "production" }

  project = each.value.project_id
  role    = "roles/viewer"
  member  = "serviceAccount:${google_service_account.plan["production"].email}"
}

# #198: roles/viewer does not include serviceusage.services.use, so a
# plan refresh of any resource that consumes a Google API fails with a
# 403 (plan-staging proof run 46294624760 failed reading the audit
# bucket). serviceUsageConsumer is read-only in effect — it lets the
# identity consume enabled APIs, not enable or disable them (that
# stays with the apply identities' serviceUsageAdmin) — so plan stays
# read-only.
resource "google_project_iam_member" "plan_service_usage_consumer" {
  for_each = local.envs

  project = each.value.project_id
  role    = "roles/serviceusage.serviceUsageConsumer"
  member  = "serviceAccount:${google_service_account.plan[each.key].email}"
}

# The bootstrap root plan runs as the production plan identity and
# refreshes resources in all three projects, so it needs the same
# grant cross-project (mirrors plan_production_cross_project_viewer).
resource "google_project_iam_member" "plan_production_cross_project_service_usage_consumer" {
  for_each = { for k, v in local.envs : k => v if k != "production" }

  project = each.value.project_id
  role    = "roles/serviceusage.serviceUsageConsumer"
  member  = "serviceAccount:${google_service_account.plan["production"].email}"
}

# #504: refreshing an IAM member resource requires getIamPolicy on the
# resource, which roles/viewer (plan) does not include — the Dec 6
# drift run (47663055968) failed refreshing
# module.app.google_storage_bucket_iam_member.audit_writer
# (storage.buckets.getIamPolicy on dekki-audit-staging) and
# module.app.google_cloud_tasks_queue_iam_member.timers_enqueuer
# (cloudtasks.queues.getIamPolicy on dekki-timers-staging), both as
# dekki-plan-staging, after the plan itself computed "0 to add, 2 to
# change, 0 to destroy". The same gap exists in production: the
# terraform-plan.yml production job runs as dekki-plan-production
# and refreshes the same two bindings there. A minimal custom role
# covers exactly the two read-only permissions Terraform needs to
# refresh these bindings — no setIamPolicy, so the identities stay
# unable to change them. One role per environment, sandbox included
# (#106): the sandbox application root now exists in code
# (infra/envs/sandbox), and the role itself is project-level, so it
# can be created before the first sandbox apply. The bucket/queue
# members below include the sandbox only behind
# var.enable_sandbox_iam_reader_members (default false, #106):
# dekki-audit-sandbox and dekki-timers-sandbox do not exist until
# that first apply creates them, and an IAM member on a nonexistent
# bucket or queue would fail a bootstrap apply; the operator flips
# the gate and re-applies this root after the first sandbox apply,
# mirroring the operator root's sandbox Firestore gate. Lives in
# bootstrap (not the application roots) because the application
# roots have no grant to the plan identities, and the apply
# identities cannot create custom
# roles; the grant lands via the operator bootstrap apply after
# merge, like #199.
resource "google_project_iam_custom_role" "app_iam_reader" {
  for_each = local.envs

  project     = each.value.project_id
  role_id     = "dekki_app_iam_reader"
  title       = "Dekki application IAM reader"
  description = "Read-only IAM-policy reads (getIamPolicy) on the audit bucket and timer queue so Terraform plan can refresh the application roots' IAM bindings."
  permissions = [
    "storage.buckets.getIamPolicy",
    "cloudtasks.queues.getIamPolicy",
  ]
}

# Granted to the plan and apply identities alike, mirroring the
# dekki_tfstate_reader grant above: the bootstrap root is
# operator-applied today, but a future bootstrap apply workflow
# would refresh these bindings as the apply identity. Own-environment
# apply identities already hold storage.admin / cloudtasks.admin on
# their own projects, so their grant here is redundant but harmless
# and keeps the pattern uniform. The production plan/apply identities
# get the cross-project grant on staging (mirrors
# plan_production_cross_project_viewer): the bootstrap root plan runs
# as the production plan identity and refreshes these bindings in
# every project. Sandbox members (own plan/apply plus the production
# cross-project pair) are gated off until the first sandbox apply
# creates the bucket and queue (see the role above).
locals {
  iam_reader_members = merge(
    { for k, sa in google_service_account.plan : "plan-${k}" => { env = k, sa = sa } if k != "sandbox" || var.enable_sandbox_iam_reader_members },
    { for k, sa in google_service_account.apply : "apply-${k}" => { env = k, sa = sa } if k != "sandbox" || var.enable_sandbox_iam_reader_members },
    { for k, v in local.envs : "plan-production-${k}" => { env = k, sa = google_service_account.plan["production"] } if k != "production" && (k != "sandbox" || var.enable_sandbox_iam_reader_members) },
    { for k, v in local.envs : "apply-production-${k}" => { env = k, sa = google_service_account.apply["production"] } if k != "production" && (k != "sandbox" || var.enable_sandbox_iam_reader_members) },
  )
}

resource "google_storage_bucket_iam_member" "audit_iam_reader" {
  for_each = local.iam_reader_members

  bucket = "dekki-audit-${each.value.env}"
  role   = google_project_iam_custom_role.app_iam_reader[each.value.env].id
  member = "serviceAccount:${each.value.sa.email}"
}

# Queue location is us-central1 in every application root
# (infra/envs/* default var.region to us-central1); update this if
# an environment moves regions.
resource "google_cloud_tasks_queue_iam_member" "timers_iam_reader" {
  for_each = local.iam_reader_members

  project  = local.envs[each.value.env].project_id
  location = "us-central1"
  name     = "dekki-timers-${each.value.env}"
  role     = google_project_iam_custom_role.app_iam_reader[each.value.env].id
  member   = "serviceAccount:${each.value.sa.email}"
}

# #69: Firebase app registrations (infra/modules/firebase_apps).
# The apply identities' predefined roles do not cover creating
# Firebase apps: identityplatform.admin is firebaseauth/
# identitytoolkit only and firebasehosting.admin only reads
# clients (firebase.clients.get/list). Of the predefined roles
# only roles/firebase.admin carries firebase.clients.create/
# update, which is far broader than registering three apps. This
# narrow custom role covers exactly the registration lifecycle:
# create/read/update the Android/Apple/web apps (SHA-1 and Team
# ID updates ride firebase.clients.update) plus the OAuth client
# records Google mints for them (clientauthconfig.clients.*).
# No delete: module deletion_policy is ABANDON, unregistering is
# a console operation. Staging and production only — the sandbox
# registers no apps and stays anonymous-only, so it gets neither
# the role nor the grant (local.apply_roles is shared by all
# envs, which is why this is not a line there). Sequencing: this
# grant lands via the operator bootstrap apply; the env roots
# gate the module behind var.enable_firebase_apps (default
# false) so no routine deploy apply can 403 before the grant
# exists. The operator flips the GitHub environment variable
# ENABLE_FIREBASE_APPS (and repo variables
# STAGING_/PRODUCTION_ENABLE_FIREBASE_APPS for plan/drift) only
# after the bootstrap apply.
resource "google_project_iam_custom_role" "firebase_app_registrar" {
  for_each = { for k, v in local.envs : k => v if k != "sandbox" }

  project     = each.value.project_id
  role_id     = "dekki_firebase_app_registrar"
  title       = "Dekki Firebase app registrar"
  description = "Create/read/update Firebase Android/Apple/web app registrations and their OAuth client records for sign-in (#69). No delete."
  permissions = [
    "firebase.clients.create",
    "firebase.clients.get",
    "firebase.clients.list",
    "firebase.clients.update",
    "clientauthconfig.clients.create",
    "clientauthconfig.clients.get",
    "clientauthconfig.clients.list",
    "clientauthconfig.clients.update",
  ]
}

resource "google_project_iam_member" "apply_firebase_app_registrar" {
  for_each = { for k, v in local.envs : k => v if k != "sandbox" }

  project = each.value.project_id
  role    = google_project_iam_custom_role.firebase_app_registrar[each.key].id
  member  = "serviceAccount:${google_service_account.apply[each.key].email}"
}

# #787: account deletion (#97) ends by deleting the Identity Platform
# user through the Identity Toolkit admin API (accounts:delete,
# authorized as the runtime identity), which needs
# firebaseauth.users.delete. The predefined roles that carry it
# (roles/firebaseauth.admin, roles/identityplatform.admin) also
# create, read and update every user, so this custom role carries
# that one permission only. Both the role and the binding live in
# this operator-applied root: the apply identities cannot create
# custom roles, and their conditional projectIamAdmin may grant only
# local.grantable_roles project-wide. That list is deliberately not
# extended, because its condition cannot restrict members (see
# grantable_roles), so CI could then grant user deletion to anyone.
# The runtime identity is created by the app root
# (infra/modules/app) and referenced here by email; staging and
# production runtime identities exist, so the binding is
# order-free. Staging and production only: the sandbox runs no
# account deletion against real users, and dekki-runtime-sandbox
# does not exist until the first sandbox apply.
resource "google_project_iam_custom_role" "identity_user_deleter" {
  for_each = { for k, v in local.envs : k => v if k != "sandbox" }

  project     = each.value.project_id
  role_id     = "dekki_identity_user_deleter"
  title       = "Dekki Identity Platform user deleter"
  description = "Delete one Identity Platform user by ID, the last step of account deletion (#97). No create, read or update."
  permissions = [
    "firebaseauth.users.delete",
  ]
}

resource "google_project_iam_member" "runtime_identity_user_deleter" {
  for_each = { for k, v in local.envs : k => v if k != "sandbox" }

  project = each.value.project_id
  role    = google_project_iam_custom_role.identity_user_deleter[each.key].id
  member  = "serviceAccount:dekki-runtime-${each.key}@${each.value.project_id}.iam.gserviceaccount.com"
}

# #93/#304: promotion deploys the staging-built image digest into
# production, so the production Cloud Run service agent must be able
# to pull from the staging `dekki` repository. The first production
# apply (Dec 5 2026, run 47543834328) failed creating the service
# with 403 artifactregistry.repositories.downloadArtifacts denied on
# the staging repo — no prod principal had any Artifact Registry
# grant there. Repo-level reader is the narrowest grant that unblocks
# the pull; the runtime identity never pulls images (see
# modules/app), so it gets no grant here. Lives in bootstrap (not the
# production root) because the production apply identity holds
# artifactregistry.admin only on dekki-prod and cannot grant on the
# staging repo.
resource "google_artifact_registry_repository_iam_member" "prod_service_agent_staging_repo_reader" {
  project    = local.envs["staging"].project_id
  location   = var.region
  repository = "dekki"
  role       = "roles/artifactregistry.reader"
  member     = "serviceAccount:service-${local.envs["production"].project_number}@serverless-robot-prod.iam.gserviceaccount.com"
}

# The production apply identity creates the Cloud Run service, and the
# Cloud Run API checks image access as the caller: the second
# production apply (Dec 5 2026, run 47546856135) failed with the same
# 403 after the service-agent grant above landed, and the
# dekki-staging audit log names dekki-apply-production as the denied
# principal. Same repo-level reader, same narrow scope. The
# service-agent grant stays: the service agent pulls the image when
# the revision is created, so both grants are needed.
resource "google_artifact_registry_repository_iam_member" "prod_apply_staging_repo_reader" {
  project    = local.envs["staging"].project_id
  location   = var.region
  repository = "dekki"
  role       = "roles/artifactregistry.reader"
  member     = "serviceAccount:${google_service_account.apply["production"].email}"
}

# #106: the same pair for the sandbox. A sandbox apply deploys the
# staging-built digest (terraform-apply.yml takes an exact digest,
# and the deploy pipeline builds into the staging repository), so
# the sandbox Cloud Run service agent and dekki-apply-sandbox need
# the same repo-level reader on the staging `dekki` repository or
# the first sandbox apply fails creating the service with the same
# 403 production hit. Both principals already exist (the apply
# account from this root; the service agent from the enabled Cloud
# Run API), so these grants can land in a bootstrap apply before
# the first sandbox apply. Separate resources rather than a
# for_each over production+sandbox: generalizing would change the
# production resources' state addresses for no functional gain.
resource "google_artifact_registry_repository_iam_member" "sandbox_service_agent_staging_repo_reader" {
  project    = local.envs["staging"].project_id
  location   = var.region
  repository = "dekki"
  role       = "roles/artifactregistry.reader"
  member     = "serviceAccount:service-${local.envs["sandbox"].project_number}@serverless-robot-prod.iam.gserviceaccount.com"
}

resource "google_artifact_registry_repository_iam_member" "sandbox_apply_staging_repo_reader" {
  project    = local.envs["staging"].project_id
  location   = var.region
  repository = "dekki"
  role       = "roles/artifactregistry.reader"
  member     = "serviceAccount:${google_service_account.apply["sandbox"].email}"
}

resource "google_project_iam_member" "apply_roles" {
  for_each = {
    for pair in setproduct(keys(local.envs), local.apply_roles) :
    "${pair[0]}-${pair[1]}" => { env = pair[0], role = pair[1] }
  }

  project = local.envs[each.value.env].project_id
  role    = each.value.role
  member  = "serviceAccount:${google_service_account.apply[each.value.env].email}"
}

# #93: the deploy identities' narrow roles (see local.deploy_roles).
resource "google_project_iam_member" "deploy_roles" {
  for_each = {
    for pair in setproduct(keys(local.envs), local.deploy_roles) :
    "${pair[0]}-${pair[1]}" => { env = pair[0], role = pair[1] }
  }

  project = local.envs[each.value.env].project_id
  role    = each.value.role
  member  = "serviceAccount:${google_service_account.deploy[each.value.env].email}"
}

# IAM-adjacent grants, each with a condition (see #137). None of
# them can change WIF, the state bucket, or the identities' own IAM:
# projectIamAdmin can only grant the write-only telemetry roles in
# local.grantable_roles (no member restriction is expressible — see
# that local); serviceAccountAdmin cannot touch the bootstrap
# plan/apply identities; storage.admin cannot touch dekki-tfstate.
# The application roots name their service accounts
# dekki-runtime-<env> (#52) and dekki-invoker-<env> (#94) by
# convention; grants to them happen at resource level, not here.
resource "google_project_iam_member" "apply_project_iam_admin" {
  for_each = local.envs

  project = each.value.project_id
  # #52: scoped IAM grants for the Cloud Run runtime service account,
  # KMS key IAM and audit-bucket IAM — restricted by the condition.
  role   = "roles/resourcemanager.projectIamAdmin"
  member = "serviceAccount:${google_service_account.apply[each.key].email}"

  condition {
    title       = "Grant write-only telemetry roles only"
    description = "The apply identity may only grant the write-only telemetry roles in local.grantable_roles — never owner/editor/IAM roles, never WIF roles, never secretAccessor, KMS decrypt, or any data-reading role. There is no member restriction: modifiedGrantsByMember is not populated by IAM (live negative test proved a member clause vacuous), so sensitive grants must happen at resource level instead — see local.grantable_roles."
    # jsonencode would emit double quotes that terminate this HCL
    # string, so the role list is joined with single-quoted CEL
    # strings instead.
    expression = "api.getAttribute('iam.googleapis.com/modifiedGrantsByRole', []).hasOnly([${join(", ", [for r in local.grantable_roles : "'${r}'"])}])"
  }
}

resource "google_project_iam_member" "apply_service_account_admin" {
  for_each = local.envs

  project = each.value.project_id
  # #52: create the Cloud Run runtime service account; #94: create the
  # Cloud Tasks invoker identity. The condition keeps the bootstrap
  # plan/apply identities out of reach (no setIamPolicy on them, so
  # the apply identity cannot change its own IAM or persist access).
  role   = "roles/iam.serviceAccountAdmin"
  member = "serviceAccount:${google_service_account.apply[each.key].email}"

  condition {
    title       = "Never manage the bootstrap plan/apply identities"
    description = "The apply identity may manage service accounts it creates, but never the bootstrap plan or apply service accounts (matched by email and by numeric unique ID, covering both resource-name forms)."
    expression  = "!resource.name.endsWith(\"dekki-plan-${each.key}@${each.value.project_id}.iam.gserviceaccount.com\") && !resource.name.endsWith(\"dekki-apply-${each.key}@${each.value.project_id}.iam.gserviceaccount.com\") && !resource.name.endsWith(\"${google_service_account.plan[each.key].unique_id}\") && !resource.name.endsWith(\"${google_service_account.apply[each.key].unique_id}\")"
  }
}

resource "google_project_iam_member" "apply_storage_admin" {
  for_each = local.envs

  project = each.value.project_id
  # #52: create and manage the audit bucket (and any other application
  # buckets). The condition excludes the Terraform state bucket, so
  # the apply identity cannot delete it, change its IAM, or change
  # its retention/versioning; state-object access stays governed by
  # the separate tfstate_apply objectAdmin binding.
  role   = "roles/storage.admin"
  member = "serviceAccount:${google_service_account.apply[each.key].email}"

  condition {
    title       = "Never touch the Terraform state bucket"
    description = "The apply identity may administer any bucket except dekki-tfstate (matched by resource name prefix, covering the bucket and its objects)."
    expression  = "!resource.name.startsWith(\"projects/_/buckets/${var.state_bucket_name}\")"
  }
}

# Only tokens from the plan workflow file on main may assume the plan
# identity; only tokens from the apply workflow file on main inside
# the matching GitHub environment may assume the apply identity; only
# tokens from the deploy workflow file on main may assume the deploy
# identity. The provider conditions above enforce the same rules at
# token issue time; these bindings enforce them at impersonation time.
# The plan binding covers both the plan and drift workflows (#93):
# both are read-only and run only from main, and they share the plan
# identities.
resource "google_service_account_iam_member" "plan_wif" {
  for_each = {
    for pair in setproduct(keys(local.envs), ["terraform-plan.yml", "drift.yml"]) :
    "${pair[0]}-${pair[1]}" => { env = pair[0], workflow = pair[1] }
  }

  service_account_id = google_service_account.plan[each.value.env].name
  role               = "roles/iam.workloadIdentityUser"
  member             = "principalSet://iam.googleapis.com/projects/${local.envs[each.value.env].project_number}/locations/global/workloadIdentityPools/github/attribute.workflow_ref/${var.github_repo}/.github/workflows/${each.value.workflow}@refs/heads/main"
}

resource "google_service_account_iam_member" "apply_wif" {
  for_each = local.envs

  service_account_id = google_service_account.apply[each.key].name
  role               = "roles/iam.workloadIdentityUser"
  member             = "principalSet://iam.googleapis.com/projects/${each.value.project_number}/locations/global/workloadIdentityPools/github/attribute.workflow_ref/${var.github_repo}/.github/workflows/terraform-apply.yml@refs/heads/main"
}

resource "google_service_account_iam_member" "deploy_wif" {
  for_each = local.envs

  service_account_id = google_service_account.deploy[each.key].name
  role               = "roles/iam.workloadIdentityUser"
  member             = "principalSet://iam.googleapis.com/projects/${each.value.project_number}/locations/global/workloadIdentityPools/github/attribute.workflow_ref/${var.github_repo}/.github/workflows/deploy.yml@refs/heads/main"
}

# #61: the web-deploy workflow authenticates as the same deploy
# identity (same SA, same provider) — the provider condition above
# accepts both workflow_refs, and this binding admits the
# web-deploy.yml principal set. No new identity, no long-lived token.
resource "google_service_account_iam_member" "deploy_web_wif" {
  for_each = local.envs

  service_account_id = google_service_account.deploy[each.key].name
  role               = "roles/iam.workloadIdentityUser"
  member             = "principalSet://iam.googleapis.com/projects/${each.value.project_number}/locations/global/workloadIdentityPools/github/attribute.workflow_ref/${var.github_repo}/.github/workflows/web-deploy.yml@refs/heads/main"
}

# #61: the production web-deploy workflow (web-deploy-prod.yml)
# authenticates as the deploy identity the same way — the provider
# condition above accepts its workflow_ref, and this binding admits
# its principal set. Only production's is exercised: the workflow
# authenticates against the dekki-prod pool as
# dekki-deploy-production (firebasehosting.admin, already in
# local.deploy_roles for every env). The staging/sandbox bindings
# exist for symmetry, like deploy_web_wif above. No new identity,
# no long-lived token.
resource "google_service_account_iam_member" "deploy_web_prod_wif" {
  for_each = local.envs

  service_account_id = google_service_account.deploy[each.key].name
  role               = "roles/iam.workloadIdentityUser"
  member             = "principalSet://iam.googleapis.com/projects/${each.value.project_number}/locations/global/workloadIdentityPools/github/attribute.workflow_ref/${var.github_repo}/.github/workflows/web-deploy-prod.yml@refs/heads/main"
}

# #62: the production landing-site deploy workflow
# (site-deploy-prod.yml) authenticates as the deploy identity the
# same way — the provider condition above accepts its workflow_ref,
# and this binding admits its principal set. Only production's is
# exercised: the workflow authenticates against the dekki-prod pool
# as dekki-deploy-production (firebasehosting.admin, already in
# local.deploy_roles for every env). The staging/sandbox bindings
# exist for symmetry, like deploy_web_prod_wif above. No new
# identity, no long-lived token.
resource "google_service_account_iam_member" "deploy_site_prod_wif" {
  for_each = local.envs

  service_account_id = google_service_account.deploy[each.key].name
  role               = "roles/iam.workloadIdentityUser"
  member             = "principalSet://iam.googleapis.com/projects/${each.value.project_number}/locations/global/workloadIdentityPools/github/attribute.workflow_ref/${var.github_repo}/.github/workflows/site-deploy-prod.yml@refs/heads/main"
}

# #62: the site preview workflow (site-preview.yml) authenticates as
# the deploy identity the same way — the provider condition above
# accepts its workflow_ref, and this binding admits its principal
# set. Only production's is exercised: the workflow runs as
# pull_request_target, so its token carries ref == refs/heads/main,
# and it authenticates against the dekki-prod pool as
# dekki-deploy-production (firebasehosting.admin, already in
# local.deploy_roles for every env). The staging/sandbox bindings
# exist for symmetry, like deploy_site_prod_wif above. No new
# identity, no long-lived token.
resource "google_service_account_iam_member" "deploy_site_preview_wif" {
  for_each = local.envs

  service_account_id = google_service_account.deploy[each.key].name
  role               = "roles/iam.workloadIdentityUser"
  member             = "principalSet://iam.googleapis.com/projects/${each.value.project_number}/locations/global/workloadIdentityPools/github/attribute.workflow_ref/${var.github_repo}/.github/workflows/site-preview.yml@refs/heads/main"
}
