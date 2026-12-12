# Credential-free plan checks for the sandbox root (#106).
#
# `terraform validate` accepts self-referential blocks and unchecked
# variable values; plan against a mock provider catches both, with
# no cloud credentials and no state. The guardrail runs pin the
# sandbox isolation contract: this root must refuse another
# environment's project or name, a domain its delegation and CORS
# origin do not describe, an uncapped instance count, and uptime
# checks that would page on the sandbox apex. CI runs this file
# from .github/workflows/terraform.yml (terraform-test job). Run
# locally from this directory:
# `terraform init -backend=false && terraform test`.

mock_provider "google" {}

run "plan_defaults" {
  command = plan

  assert {
    condition     = output.firestore_database == "(default)"
    error_message = "The sandbox must use its own project's (default) Firestore database."
  }

  assert {
    condition     = output.dns_name == "sandbox.dekki.games."
    error_message = "The sandbox DNS zone must be authoritative for sandbox.dekki.games."
  }

  assert {
    condition     = output.api_url == null
    error_message = "The api.sandbox domain mapping must stay gated off by default (domain verification and apex delegation are operator steps)."
  }

  assert {
    condition     = output.timer_callback_url == ""
    error_message = "Timers must stay disabled until service_url is set from the first apply's service_uri output."
  }
}

run "plan_with_api_mapping" {
  command = plan

  variables {
    enable_api_mapping = true
  }

  assert {
    condition     = output.api_url == "https://api.sandbox.dekki.games"
    error_message = "Enabling the mapping must publish the api.sandbox.dekki.games API URL."
  }
}

run "refuses_production_project" {
  command = plan

  variables {
    project_id = "dekki-prod"
  }

  expect_failures = [
    var.project_id,
  ]
}

run "refuses_uncapped_instances" {
  command = plan

  variables {
    max_instances = 10
  }

  expect_failures = [
    var.max_instances,
  ]
}

run "refuses_other_environment_name" {
  command = plan

  variables {
    env = "production"
  }

  expect_failures = [
    var.env,
  ]
}

run "refuses_other_domain" {
  command = plan

  variables {
    domain = "example.com"
  }

  expect_failures = [
    var.domain,
  ]
}

run "refuses_uptime_checks" {
  command = plan

  variables {
    observability_enable_uptime_checks = true
  }

  expect_failures = [
    var.observability_enable_uptime_checks,
  ]
}
