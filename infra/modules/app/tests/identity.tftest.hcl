mock_provider "google" {}

variables {
  project_id     = "dekki-staging"
  env            = "staging"
  allowed_origin = "https://play.staging.dekki.games"
}

run "guest_only_by_default" {
  command = plan

  variables {
    identity_authorized_domains = ["play.staging.dekki.games"]
  }

  assert {
    condition = toset(google_identity_platform_config.default.authorized_domains) == toset([
      "dekki-staging.firebaseapp.com",
      "dekki-staging.web.app",
      "play.staging.dekki.games",
    ])
    error_message = "Authorized domains must keep the Firebase defaults and add the play host."
  }

  assert {
    condition     = google_identity_platform_config.default.sign_in[0].anonymous[0].enabled
    error_message = "Anonymous guest sign-in must stay enabled."
  }

  assert {
    condition = (
      length(google_identity_platform_default_supported_idp_config.google) == 0 &&
      length(google_identity_platform_default_supported_idp_config.apple) == 0
    )
    error_message = "Without provider credentials no IdP config may be created; guest play is unaffected."
  }
}

run "providers_when_credentials_supplied" {
  command = plan

  variables {
    identity_authorized_domains = ["play.staging.dekki.games"]
    google_sign_in = {
      client_id     = "example.apps.googleusercontent.com"
      client_secret = "test-only-not-a-real-secret"
    }
    apple_sign_in = {
      client_id     = "app.dekki.signin"
      client_secret = "test-only-not-a-real-secret"
    }
  }

  assert {
    condition = (
      length(google_identity_platform_default_supported_idp_config.google) == 1 &&
      google_identity_platform_default_supported_idp_config.google[0].idp_id == "google.com" &&
      google_identity_platform_default_supported_idp_config.google[0].enabled
    )
    error_message = "Supplying Google credentials must enable the google.com provider."
  }

  assert {
    condition = (
      length(google_identity_platform_default_supported_idp_config.apple) == 1 &&
      google_identity_platform_default_supported_idp_config.apple[0].idp_id == "apple.com" &&
      google_identity_platform_default_supported_idp_config.apple[0].enabled
    )
    error_message = "Supplying Apple credentials must enable the apple.com provider."
  }

  assert {
    condition = (
      google_identity_platform_default_supported_idp_config.google[0].client_id == "example.apps.googleusercontent.com" &&
      google_identity_platform_default_supported_idp_config.apple[0].client_id == "app.dekki.signin"
    )
    error_message = "Provider client IDs must pass through to the IdP configs."
  }

  assert {
    condition = (
      !google_identity_platform_config.default.sign_in[0].email[0].enabled &&
      !google_identity_platform_config.default.sign_in[0].phone_number[0].enabled &&
      !google_identity_platform_config.default.sign_in[0].allow_duplicate_emails
    )
    error_message = "Email/phone stay disabled and duplicate emails stay refused."
  }
}

run "empty_google_credentials_rejected" {
  command = plan

  variables {
    google_sign_in = {
      client_id     = ""
      client_secret = "test-only-not-a-real-secret"
    }
  }

  expect_failures = [var.google_sign_in]
}

run "empty_apple_credentials_rejected" {
  command = plan

  variables {
    apple_sign_in = {
      client_id     = "app.dekki.signin"
      client_secret = "  "
    }
  }

  expect_failures = [var.apple_sign_in]
}
