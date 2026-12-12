# Credential-free plan check for KMS destruction protection (#102).
#
# Every key declares destroy_scheduled_duration — the window to
# notice and cancel a scheduled key-version destruction. The
# default is the 30-day value the existing keys were created with
# (Cloud KMS fixes it at creation), and validation refuses anything
# shorter. Plan against a mock provider: no cloud credentials, no
# state. Run from the module directory (`terraform test`) or via
# the `terraform-test` job in .github/workflows/terraform.yml.

mock_provider "google" {}

variables {
  project_id     = "dekki-staging"
  env            = "staging"
  allowed_origin = "https://play.staging.dekki.games"
}

run "all_keys_declare_default_destruction_window" {
  command = plan

  assert {
    condition     = google_kms_crypto_key.invite_hmac.destroy_scheduled_duration == "2592000s"
    error_message = "The invite HMAC key must declare the 30-day destruction window (#102)."
  }

  assert {
    condition     = google_kms_crypto_key.invite_code_envelope.destroy_scheduled_duration == "2592000s"
    error_message = "The invite-code envelope key must declare the 30-day destruction window (#102)."
  }

  assert {
    condition     = google_kms_crypto_key.audit_envelope.destroy_scheduled_duration == "2592000s"
    error_message = "The audit envelope key must declare the 30-day destruction window (#102)."
  }
}

run "longer_window_for_new_keys_passthrough" {
  command = plan

  variables {
    kms_destroy_scheduled_duration = "7776000s"
  }

  assert {
    condition     = google_kms_crypto_key.audit_envelope.destroy_scheduled_duration == "7776000s"
    error_message = "A root-supplied destruction window must reach the keys unchanged."
  }
}

run "window_must_not_be_shorter_than_30_days" {
  command = plan

  variables {
    kms_destroy_scheduled_duration = "604800s"
  }

  expect_failures = [
    var.kms_destroy_scheduled_duration,
  ]
}

run "window_must_be_whole_days_within_cap" {
  command = plan

  variables {
    kms_destroy_scheduled_duration = "2592001s"
  }

  expect_failures = [
    var.kms_destroy_scheduled_duration,
  ]
}

run "window_must_be_a_seconds_duration" {
  command = plan

  variables {
    kms_destroy_scheduled_duration = "30d"
  }

  expect_failures = [
    var.kms_destroy_scheduled_duration,
  ]
}

run "window_must_not_exceed_120_day_cap" {
  command = plan

  variables {
    kms_destroy_scheduled_duration = "11232000s"
  }

  expect_failures = [
    var.kms_destroy_scheduled_duration,
  ]
}
