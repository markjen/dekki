# Operator-only grants. Applied by an authorized operator with a
# user token only — never by CI (see versions.tf and
# infra/README.md). The runtime service account itself is created
# by the app root (infra/modules/app); this root references it by
# email. The staging binding is order-free in practice because the
# staging runtime service account already exists; the production
# binding is not — GCP rejects a binding for a service account
# that does not exist yet (400, Dec 4 2026), so it waits for the
# production app root to create dekki-runtime-production (#304).
# The sandbox binding (#106) is gated off for the same reason:
# dekki-runtime-sandbox does not exist until the first sandbox
# apply, so it is defined here but only created once the operator
# flips enable_sandbox_firestore_binding after that apply.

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

# Sandbox binding (#106): same grant for dekki-runtime-sandbox on
# dekki-sandbox, with sandbox values pinned like the production
# binding above. Unlike production, it is gated off by default
# (enable_sandbox_firestore_binding): the sandbox app root has
# never been applied, so the runtime service account does not
# exist and an ungated binding would fail every operator apply
# with the 400 above — including an apply that only wants the
# sandbox budget below — and would show as a pending create in
# every operator plan until the first sandbox apply. The operator
# flips the gate in their tfvars and re-applies this root after
# the first sandbox apply creates dekki-runtime-sandbox; until
# then the sandbox service has no Firestore access, which is one
# of the reasons the endpoint is not live (docs/api/sandbox.md).
resource "google_project_iam_member" "runtime_firestore_sandbox" {
  count = var.enable_sandbox_firestore_binding ? 1 : 0

  project = "dekki-sandbox"
  role    = "roles/datastore.user"
  member  = "serviceAccount:dekki-runtime-sandbox@dekki-sandbox.iam.gserviceaccount.com"

  condition {
    title       = "dekki-runtime-sandbox Firestore access"
    description = "Restrict dekki-runtime-sandbox datastore.user to the (default) Firestore database."
    expression  = "resource.name == \"projects/dekki-sandbox/databases/(default)\""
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

# Sandbox budget (#106): the third per-project budget, for the
# public sandbox endpoint. Its amount is a separate, tighter
# placeholder than staging/production (sandbox_monthly_budget_usd):
# the sandbox is publicly reachable (anonymous sign-in only)
# and scales to zero with a 2-instance cap, so its spend should stay far below the other
# environments, and a budget alert is the cost signal that fires
# if it does not. Like the budgets above it only alerts — it does
# not cap spend — and it is created by an operator apply of this
# root, which needs nothing from the sandbox app root, so it can
# be in place before the first sandbox apply.
resource "google_billing_budget" "dekki_sandbox" {
  billing_account = var.billing_account_id
  display_name    = "Dekki sandbox"

  budget_filter {
    # Project NUMBER, not ID (see the staging budget above).
    projects = ["projects/1058726932536"]
  }

  amount {
    specified_amount {
      currency_code = "USD"
      units         = tostring(var.sandbox_monthly_budget_usd)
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

  # No all_updates_rule block (see the staging budget above).
}
