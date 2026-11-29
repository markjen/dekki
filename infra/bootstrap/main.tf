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
  ]

  # Roles the per-environment apply service accounts hold on their own
  # project. These are the roles the application roots need to manage
  # Cloud Run, Artifact Registry, Firestore, Secret Manager, KMS,
  # Identity Platform, timers and APIs. They do not include project IAM
  # administration or WIF management: the bootstrap root stays
  # operator-applied.
  apply_roles = [
    "roles/run.admin",
    "roles/artifactregistry.admin",
    "roles/datastore.owner",
    "roles/secretmanager.admin",
    "roles/cloudkms.admin",
    "roles/identityplatform.admin",
    "roles/serviceusage.serviceUsageAdmin",
    "roles/cloudscheduler.admin",
    "roles/cloudtasks.admin",
    "roles/iam.serviceAccountUser",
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

resource "google_storage_bucket_iam_member" "tfstate_apply" {
  for_each = google_service_account.apply

  bucket = google_storage_bucket.tfstate.name
  role   = "roles/storage.objectAdmin"
  member = "serviceAccount:${each.value.email}"
}

# ------------------------------------------- Workload Identity Federation
# One pool per environment project, each with two providers:
#   github-plan  — plan workflow, runs on main, no GitHub environment
#   github-apply — apply workflow, runs on main inside the matching
#                   GitHub environment (staging / production / sandbox)
# The provider conditions are the first gate; the service-account IAM
# bindings below are the second. Plan tokens never carry an environment
# claim, so they cannot match the apply bindings.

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
  description                        = "OIDC provider for the credentialed Terraform plan workflow (main, no environment)."

  attribute_mapping = {
    "google.subject"        = "assertion.sub"
    "attribute.repository"  = "assertion.repository"
    "attribute.ref"         = "assertion.ref"
    "attribute.environment" = "assertion.environment"
  }

  attribute_condition = "assertion.repository == \"${var.github_repo}\" && assertion.ref == \"refs/heads/main\""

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
    "google.subject"        = "assertion.sub"
    "attribute.repository"  = "assertion.repository"
    "attribute.ref"         = "assertion.ref"
    "attribute.environment" = "assertion.environment"
  }

  attribute_condition = "assertion.repository == \"${var.github_repo}\" && assertion.ref == \"refs/heads/main\" && assertion.environment == \"${each.value.github_env}\""

  oidc {
    issuer_uri = "https://token.actions.githubusercontent.com"
  }
}

# ------------------------------------------------- plan / apply identities
# One pair per environment, in that environment's project. Plan is
# read-only; apply holds the roles the application roots need on their
# own project (see local.apply_roles).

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

resource "google_project_iam_member" "apply_roles" {
  for_each = {
    for pair in setproduct(keys(local.envs), local.apply_roles) :
    "${pair[0]}-${pair[1]}" => { env = pair[0], role = pair[1] }
  }

  project = local.envs[each.value.env].project_id
  role    = each.value.role
  member  = "serviceAccount:${google_service_account.apply[each.value.env].email}"
}

# Only tokens from this repository on main may assume the plan identity;
# only tokens from this repository on main inside the matching GitHub
# environment may assume the apply identity. The provider conditions
# above enforce the same rules at token issue time.
resource "google_service_account_iam_member" "plan_wif" {
  for_each = local.envs

  service_account_id = google_service_account.plan[each.key].name
  role               = "roles/iam.workloadIdentityUser"
  member             = "principalSet://iam.googleapis.com/projects/${each.value.project_number}/locations/global/workloadIdentityPools/github/attribute.repository/${var.github_repo}"
}

resource "google_service_account_iam_member" "apply_wif" {
  for_each = local.envs

  service_account_id = google_service_account.apply[each.key].name
  role               = "roles/iam.workloadIdentityUser"
  member             = "principalSet://iam.googleapis.com/projects/${each.value.project_number}/locations/global/workloadIdentityPools/github/attribute.environment/${each.value.github_env}"
}
