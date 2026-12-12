mock_provider "google-beta" {}

variables {
  project_id           = "dekki-staging"
  display_name         = "Dekki Staging"
  android_package_name = "app.dekki.staging"
  apple_bundle_id      = "app.dekki.staging"
}

run "registers_all_three_platforms" {
  command = plan

  assert {
    condition = (
      google_firebase_android_app.default.package_name == "app.dekki.staging" &&
      google_firebase_apple_app.default.bundle_id == "app.dekki.staging" &&
      google_firebase_web_app.default.display_name == "Dekki Staging"
    )
    error_message = "Android, Apple and web apps must register with the flavor IDs."
  }

  assert {
    condition = (
      google_firebase_android_app.default.project == "dekki-staging" &&
      google_firebase_apple_app.default.project == "dekki-staging" &&
      google_firebase_web_app.default.project == "dekki-staging"
    )
    error_message = "All registrations must land in the environment's project."
  }

  assert {
    condition = (
      google_firebase_android_app.default.deletion_policy == "ABANDON" &&
      google_firebase_apple_app.default.deletion_policy == "ABANDON" &&
      google_firebase_web_app.default.deletion_policy == "ABANDON"
    )
    error_message = "Terraform must never unregister a Firebase app on destroy."
  }

  assert {
    condition     = length(google_firebase_android_app.default.sha1_hashes) == 0
    error_message = "No SHA-1 fingerprints until the operator supplies them."
  }
}

run "operator_supplied_fingerprints_and_team" {
  command = plan

  variables {
    android_sha1_hashes = ["AA:BB:CC:DD:EE:FF:00:11:22:33:44:55:66:77:88:99:AA:BB:CC:DD"]
    apple_team_id       = "ABCDE12345"
  }

  assert {
    condition     = contains(google_firebase_android_app.default.sha1_hashes, "AA:BB:CC:DD:EE:FF:00:11:22:33:44:55:66:77:88:99:AA:BB:CC:DD")
    error_message = "Supplied SHA-1 fingerprints must reach the Android registration."
  }

  assert {
    condition     = google_firebase_apple_app.default.team_id == "ABCDE12345"
    error_message = "Supplied Apple Team ID must reach the Apple registration."
  }
}

run "bad_package_name_rejected" {
  command = plan

  variables {
    android_package_name = "App.Dekki"
  }

  expect_failures = [var.android_package_name]
}

run "bad_sha1_rejected" {
  command = plan

  variables {
    android_sha1_hashes = ["not-a-fingerprint"]
  }

  expect_failures = [var.android_sha1_hashes]
}

run "bad_team_id_rejected" {
  command = plan

  variables {
    apple_team_id = "short"
  }

  expect_failures = [var.apple_team_id]
}
