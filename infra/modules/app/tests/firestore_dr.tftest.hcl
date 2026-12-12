# Credential-free plan check for Firestore disaster recovery (#102).
#
# PITR and the daily backup schedule are declared in the module for
# every environment; only the backup retention differs per root.
# Plan against a mock provider: no cloud credentials, no state. Run
# from the module directory (`terraform test`) or via the
# `terraform-test` job in .github/workflows/terraform.yml.

mock_provider "google" {}

variables {
  project_id     = "dekki-staging"
  env            = "staging"
  allowed_origin = "https://play.staging.dekki.games"
}

run "pitr_and_daily_backups_default_retention" {
  command = plan

  assert {
    condition     = google_firestore_database.default.point_in_time_recovery_enablement == "POINT_IN_TIME_RECOVERY_ENABLED"
    error_message = "Firestore point-in-time recovery must be enabled (#102)."
  }

  assert {
    condition     = google_firestore_backup_schedule.daily.database == "(default)"
    error_message = "The backup schedule must target the (default) database."
  }

  assert {
    condition     = length(google_firestore_backup_schedule.daily.daily_recurrence) == 1
    error_message = "The backup schedule must recur daily."
  }

  assert {
    condition     = google_firestore_backup_schedule.daily.retention == "604800s"
    error_message = "Default backup retention must be 7 days (604800s), the staging value."
  }
}

run "production_retention_passthrough" {
  command = plan

  variables {
    firestore_backup_retention = "3024000s"
  }

  assert {
    condition     = google_firestore_backup_schedule.daily.retention == "3024000s"
    error_message = "A root-supplied backup retention must reach the schedule unchanged."
  }
}

run "retention_must_be_whole_days_within_cap" {
  command = plan

  variables {
    firestore_backup_retention = "90000s"
  }

  expect_failures = [
    var.firestore_backup_retention,
  ]
}

run "retention_must_be_a_seconds_duration" {
  command = plan

  variables {
    firestore_backup_retention = "7d"
  }

  expect_failures = [
    var.firestore_backup_retention,
  ]
}
