# Credential-free plan checks for the operator root.
#
# `terraform validate` accepts unchecked variable values and
# miswired references; plan against a mock provider catches both,
# with no cloud credentials and no state. The runs pin the sandbox
# pieces (#106): the budget is scoped to the sandbox project
# number with the tight placeholder amount, the Firestore binding
# stays absent until its gate is flipped (the sandbox runtime
# service account does not exist yet, and GCP rejects a binding
# for it), and the budget amount cannot be loosened past the
# staging/production placeholder by a stray -var. CI runs this
# file from .github/workflows/terraform.yml (terraform-test job).
# Run locally from this directory:
# `terraform init -backend=false && terraform test`.

mock_provider "google" {}

variables {
  # Dummy value for the mock-provider plan only: the real billing
  # account ID is operator-supplied and never committed.
  billing_account_id = "000000-000000-000000"
}

run "plan_defaults" {
  command = plan

  assert {
    condition     = length(google_project_iam_member.runtime_firestore_sandbox) == 0
    error_message = "The sandbox Firestore binding must stay gated off until the first sandbox apply creates dekki-runtime-sandbox."
  }

  assert {
    condition     = output.runtime_firestore_sandbox_binding == null
    error_message = "The sandbox binding output must be null while the binding is gated off."
  }

  assert {
    condition     = google_billing_budget.dekki_sandbox.display_name == "Dekki sandbox"
    error_message = "The sandbox budget must be the Dekki sandbox budget."
  }

  assert {
    condition     = contains(tolist(google_billing_budget.dekki_sandbox.budget_filter[0].projects), "projects/1058726932536")
    error_message = "The sandbox budget must be scoped to the dekki-sandbox project number (1058726932536), not another project."
  }

  assert {
    condition     = google_billing_budget.dekki_sandbox.amount[0].specified_amount[0].units == "25"
    error_message = "The sandbox budget amount must default to the tight $25 placeholder, separate from staging/production."
  }

  assert {
    condition     = google_billing_budget.dekki_sandbox.amount[0].specified_amount[0].currency_code == "USD"
    error_message = "The sandbox budget must be denominated in USD like the other budgets."
  }

  assert {
    condition     = [for rule in google_billing_budget.dekki_sandbox.threshold_rules : rule.threshold_percent] == [0.5, 0.9, 1]
    error_message = "The sandbox budget must alert at 50/90/100% of current spend like the other budgets."
  }

  assert {
    condition     = google_billing_budget.dekki_staging.amount[0].specified_amount[0].units == "100" && google_billing_budget.dekki_production.amount[0].specified_amount[0].units == "100"
    error_message = "The staging and production budgets must keep the shared $100 placeholder amount."
  }
}

run "plan_sandbox_binding_enabled" {
  command = plan

  variables {
    enable_sandbox_firestore_binding = true
  }

  assert {
    condition     = length(google_project_iam_member.runtime_firestore_sandbox) == 1
    error_message = "Flipping the gate must plan exactly one sandbox Firestore binding."
  }

  assert {
    condition     = google_project_iam_member.runtime_firestore_sandbox[0].project == "dekki-sandbox"
    error_message = "The sandbox Firestore binding must be in the dekki-sandbox project."
  }

  assert {
    condition     = google_project_iam_member.runtime_firestore_sandbox[0].role == "roles/datastore.user"
    error_message = "The sandbox Firestore binding must grant roles/datastore.user, like the other environments."
  }

  assert {
    condition     = google_project_iam_member.runtime_firestore_sandbox[0].member == "serviceAccount:dekki-runtime-sandbox@dekki-sandbox.iam.gserviceaccount.com"
    error_message = "The sandbox Firestore binding must name only the dekki-runtime-sandbox service account."
  }

  assert {
    condition     = google_project_iam_member.runtime_firestore_sandbox[0].condition[0].expression == "resource.name == \"projects/dekki-sandbox/databases/(default)\""
    error_message = "The sandbox Firestore binding must be conditioned on the dekki-sandbox (default) database only."
  }
}

run "refuses_loose_sandbox_budget" {
  command = plan

  variables {
    sandbox_monthly_budget_usd = 101
  }

  expect_failures = [
    var.sandbox_monthly_budget_usd,
  ]
}

run "refuses_nonpositive_sandbox_budget" {
  command = plan

  variables {
    sandbox_monthly_budget_usd = 0
  }

  expect_failures = [
    var.sandbox_monthly_budget_usd,
  ]
}
