# Operator-only grants. Applied by an authorized operator with a
# user token only — never by CI (see versions.tf and
# infra/README.md). The runtime service account itself is created
# by the app root (infra/modules/app); this root references it by
# email. The staging binding is order-free in practice because the
# staging runtime service account already exists; the production
# binding is not — GCP rejects a binding for a service account
# that does not exist yet (400, Dec 4 2026), so it waits for the
# production app root to create dekki-runtime-production (#304).

provider "google" {
  project = var.project_id

  # Operator applies use user credentials, which have no quota project
  # of their own: without this, Identity Platform calls fail with 403
  # SERVICE_DISABLED ("requires a quota project"). This root makes no
  # Identity Platform calls today, but attributing quota to the
  # managed project keeps operator applies working if it ever does
  # (same note as the staging root's provider block).
  billing_project       = var.project_id
  user_project_override = true
}

# Firestore runtime binding — the one grant the CI apply identity
# can never create. There is no database-level IAM policy (the
# Firestore Admin API does not implement get/setIamPolicy on a
# database — 404/501, verified live Nov 29, 2026), so per-database
# access is a PROJECT-level binding with an IAM condition on the
# database resource name — the narrowest grant the platform offers
# for one database. Moved here from infra/modules/app (#196): the
# apply identity's conditional projectIamAdmin can grant only the
# three write-only telemetry roles, and the member restriction does
# not work (IAM never populates modifiedGrantsByMember, #137), so
# extending its grantable roles with roles/datastore.user would let
# CI grant full Firestore read/write to any member. This binding is
# static (one per environment, for the runtime identity) and is
# applied by the operator only.
resource "google_project_iam_member" "runtime_firestore" {
  project = var.project_id
  role    = "roles/datastore.user"
  member  = "serviceAccount:dekki-runtime-${var.env}@${var.project_id}.iam.gserviceaccount.com"

  condition {
    title       = "dekki-runtime-${var.env} Firestore access"
    description = "Restrict dekki-runtime-${var.env} datastore.user to the ${var.firestore_database} Firestore database."
    expression  = "resource.name == \"projects/${var.project_id}/databases/${var.firestore_database}\""
  }
}

# Production binding (#304): same grant for dekki-runtime-production
# on dekki-prod. A second static resource (not a second apply of
# this root with -var overrides): this root holds one state file,
# so re-applying it with production variables would replace the
# staging binding above instead of adding one. The operator applies
# this root once with the defaults and gets the staging binding;
# the production binding is created by a re-apply after the
# production app root creates the runtime identity itself (a
# binding for a nonexistent service account is rejected, 400).
resource "google_project_iam_member" "runtime_firestore_production" {
  project = "dekki-prod"
  role    = "roles/datastore.user"
  member  = "serviceAccount:dekki-runtime-production@dekki-prod.iam.gserviceaccount.com"

  condition {
    title       = "dekki-runtime-production Firestore access"
    description = "Restrict dekki-runtime-production datastore.user to the (default) Firestore database."
    expression  = "resource.name == \"projects/dekki-prod/databases/(default)\""
  }
}

# Billing budgets (#101) — one per project, 50/90/100% of current
# spend. Moved here from infra/modules/observability (Dec 4 2026):
# budgets live on the billing account, and the CI apply identities
# hold no billing roles by design ("Budgets stay operator-held", see
# the bootstrap root) — the apply identity cannot even refresh the
# budget resource, so a staging apply failed at plan time with 403
# (deploy run 47397082615). Same pattern as the Firestore binding
# above (#196): the resource the CI identity can never touch lives
# in this operator-only root. The amounts are placeholders (see the
# variable): replace them with staging-measured figures before
# treating the budgets as real guardrails. Notifications use the
# default IAM recipients; no notification channels are configured
# (alert_email is empty in both environments today).
resource "google_billing_budget" "dekki_staging" {
  billing_account = var.billing_account_id
  display_name    = "Dekki staging"

  budget_filter {
    # Project NUMBER, not ID: the API stores the number, so the ID
    # form shows a perpetual diff on every plan (seen on the #53
    # prod apply, Dec 1 2026).
    projects = ["projects/633758633000"]
  }

  amount {
    specified_amount {
      currency_code = "USD"
      units         = tostring(var.monthly_budget_usd)
    }
  }

  threshold_rules {
    threshold_percent = 0.5
    spend_basis       = "CURRENT_SPEND"
  }

  threshold_rules {
    threshold_percent = 0.9
    spend_basis       = "CURRENT_SPEND"
  }

  threshold_rules {
    threshold_percent = 1
    spend_basis       = "CURRENT_SPEND"
  }

  # No all_updates_rule block: the API drops an all-defaults block
  # (live describe shows allUpdatesRule null), so including one
  # shows a perpetual diff. Default IAM recipients stay enabled and
  # no notification channels are configured.
}

resource "google_billing_budget" "dekki_production" {
  billing_account = var.billing_account_id
  display_name    = "Dekki production"

  budget_filter {
    # Project NUMBER, not ID (see the staging budget above).
    projects = ["projects/72223511323"]
  }

  amount {
    specified_amount {
      currency_code = "USD"
      units         = tostring(var.monthly_budget_usd)
    }
  }

  threshold_rules {
    threshold_percent = 0.5
    spend_basis       = "CURRENT_SPEND"
  }

  threshold_rules {
    threshold_percent = 0.9
    spend_basis       = "CURRENT_SPEND"
  }

  threshold_rules {
    threshold_percent = 1
    spend_basis       = "CURRENT_SPEND"
  }

  # No all_updates_rule block: the API drops an all-defaults block
  # (live describe shows allUpdatesRule null), so including one
  # shows a perpetual diff. Default IAM recipients stay enabled and
  # no notification channels are configured.
}
