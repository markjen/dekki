mock_provider "google" {}

variables {
  project_id     = "dekki-staging"
  env            = "staging"
  allowed_origin = "https://play.staging.dekki.games"
}

run "provision_invite_keys" {
  command = plan

  variables {
    invite_keys = {}
  }

  assert {
    condition = toset(keys(google_secret_manager_secret.secrets)) == toset([
      "dekki-invite-index-keys", "dekki-invite-wrap-key",
    ])
    error_message = "The initial plan must create both secret containers."
  }

  assert {
    condition = length([
      for env in google_cloud_run_v2_service.table.template[0].containers[0].env :
      env.name if startswith(env.name, "DEKKI_INVITE_")
    ]) == 0
    error_message = "Cloud Run must start without invite references until both values exist."
  }
}

run "attach_invite_versions" {
  # Resolve the mock runtime identity email to verify the IAM principal.
  command = apply

  variables {
    invite_keys = { index_version = 2, wrap_version = 7 }
  }

  assert {
    condition = tomap({
      for env in google_cloud_run_v2_service.table.template[0].containers[0].env :
      env.name => {
        name    = env.value_source[0].secret_key_ref[0].secret
        version = env.value_source[0].secret_key_ref[0].version
      } if startswith(env.name, "DEKKI_INVITE_")
      }) == tomap({
      DEKKI_INVITE_INDEX_KEYS = { name = "dekki-invite-index-keys", version = "2" }
      DEKKI_INVITE_WRAP_KEY   = { name = "dekki-invite-wrap-key", version = "7" }
    })
    error_message = "Both invite settings must reference their pinned secret versions."
  }

  assert {
    condition = alltrue([
      for grant in google_secret_manager_secret_iam_member.secrets_accessor :
      grant.role == "roles/secretmanager.secretAccessor" &&
      grant.member == "serviceAccount:${google_service_account.runtime.email}"
    ])
    error_message = "Only the runtime identity needs read access to the invite keys."
  }
}

run "reject_a_partial_pair" {
  command = plan

  variables {
    invite_keys = { index_version = 2 }
  }

  expect_failures = [var.invite_keys]
}

run "reject_non_integer_versions" {
  command = plan

  variables {
    invite_keys = { index_version = 2, wrap_version = 1.5 }
  }

  expect_failures = [var.invite_keys]
}
