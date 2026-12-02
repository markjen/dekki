# Credential-free plan check for the app module (#289).
#
# `terraform validate` accepts self-referential blocks, but
# `terraform plan` rejects them — so plan the module against a mock
# provider. Any resource that refers to its own attributes fails
# this run, with no cloud credentials and no state. Run from the
# module directory (`terraform test`) or via the `terraform-test`
# job in .github/workflows/terraform.yml.

mock_provider "google" {}

variables {
  project_id     = "dekki-staging"
  env            = "staging"
  allowed_origin = "https://play.staging.dekki.games"
}

run "plan_with_service_url" {
  command = plan

  variables {
    service_url = "https://dekki-table-service-zimr2y22fa-uc.a.run.app"
  }

  assert {
    condition     = output.timer_callback_url == "https://dekki-table-service-zimr2y22fa-uc.a.run.app/internal/timers/deliver"
    error_message = "Timer callback URL must be the service URL plus /internal/timers/deliver."
  }
}

run "plan_without_service_url" {
  command = plan

  assert {
    condition     = output.timer_callback_url == ""
    error_message = "Timer callback URL must be empty while service_url is unset (timers disabled)."
  }
}
