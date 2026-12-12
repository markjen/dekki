# Credential-free plan checks for the bootstrap root.
#
# `terraform validate` accepts unchecked variable values and
# miswired references; plan against a mock provider catches both,
# with no cloud credentials and no state. The runs pin the sandbox
# IAM-reader members (#106): the dekki_app_iam_reader role exists in
# all three projects, but the sandbox audit-bucket/timer-queue
# members stay absent until their gate is flipped (the bucket and
# queue do not exist until the first sandbox apply creates them,
# and an IAM member on a nonexistent bucket or queue would fail a
# bootstrap apply), and flipping the gate plans exactly the sandbox
# own-environment pair plus the production cross-project pair. CI
# runs this file from .github/workflows/terraform.yml
# (terraform-test job). Run locally from this directory:
# `terraform init -backend=false && terraform test`.

mock_provider "google" {}

# imports.tf imports the three hand-created projects; mock providers
# cannot import, so override those instances for the plan.
override_resource {
  target = google_project.env["staging"]
}

override_resource {
  target = google_project.env["production"]
}

override_resource {
  target = google_project.env["sandbox"]
}

variables {
  # Dummy values for the mock-provider plan only: the real billing
  # account ID and operator email are operator-supplied and never
  # committed.
  billing_account_id = "000000-000000-000000"
  operator_email     = "operator@example.com"
}

run "plan_defaults" {
  command = plan

  assert {
    condition     = length(google_project_iam_custom_role.app_iam_reader) == 3
    error_message = "The dekki_app_iam_reader role must be defined in all three projects, sandbox included."
  }

  assert {
    condition     = !contains(keys(google_storage_bucket_iam_member.audit_iam_reader), "plan-sandbox") && !contains(keys(google_storage_bucket_iam_member.audit_iam_reader), "apply-sandbox") && !contains(keys(google_storage_bucket_iam_member.audit_iam_reader), "plan-production-sandbox") && !contains(keys(google_storage_bucket_iam_member.audit_iam_reader), "apply-production-sandbox")
    error_message = "Sandbox audit-bucket IAM-reader members must stay gated off until the first sandbox apply creates dekki-audit-sandbox."
  }

  assert {
    condition     = !contains(keys(google_cloud_tasks_queue_iam_member.timers_iam_reader), "plan-sandbox") && !contains(keys(google_cloud_tasks_queue_iam_member.timers_iam_reader), "apply-sandbox") && !contains(keys(google_cloud_tasks_queue_iam_member.timers_iam_reader), "plan-production-sandbox") && !contains(keys(google_cloud_tasks_queue_iam_member.timers_iam_reader), "apply-production-sandbox")
    error_message = "Sandbox timer-queue IAM-reader members must stay gated off until the first sandbox apply creates dekki-timers-sandbox."
  }

  assert {
    condition     = length(google_storage_bucket_iam_member.audit_iam_reader) == 6 && length(google_cloud_tasks_queue_iam_member.timers_iam_reader) == 6
    error_message = "With the sandbox gate off, each IAM-reader resource must keep exactly the staging/production members (own plan/apply plus the production cross-project pair on staging)."
  }

  # #787: the runtime identity may delete Identity Platform users and
  # nothing else, in staging and production only.
  assert {
    condition     = length(google_project_iam_custom_role.identity_user_deleter) == 2 && !contains(keys(google_project_iam_custom_role.identity_user_deleter), "sandbox")
    error_message = "The dekki_identity_user_deleter role must exist in staging and production only."
  }

  assert {
    condition     = alltrue([for r in google_project_iam_custom_role.identity_user_deleter : r.permissions == toset(["firebaseauth.users.delete"])])
    error_message = "The dekki_identity_user_deleter role must carry exactly firebaseauth.users.delete."
  }

  assert {
    condition     = google_project_iam_member.runtime_identity_user_deleter["staging"].member == "serviceAccount:dekki-runtime-staging@dekki-staging.iam.gserviceaccount.com" && google_project_iam_member.runtime_identity_user_deleter["production"].member == "serviceAccount:dekki-runtime-production@dekki-prod.iam.gserviceaccount.com" && length(google_project_iam_member.runtime_identity_user_deleter) == 2
    error_message = "The user-deleter role must be granted to exactly the staging and production runtime identities."
  }
}

run "plan_sandbox_members_enabled" {
  command = plan

  variables {
    enable_sandbox_iam_reader_members = true
  }

  assert {
    condition     = length(google_storage_bucket_iam_member.audit_iam_reader) == 10 && length(google_cloud_tasks_queue_iam_member.timers_iam_reader) == 10
    error_message = "Flipping the gate must add exactly the four sandbox members to each IAM-reader resource."
  }

  assert {
    condition     = google_storage_bucket_iam_member.audit_iam_reader["plan-sandbox"].bucket == "dekki-audit-sandbox" && google_storage_bucket_iam_member.audit_iam_reader["plan-production-sandbox"].bucket == "dekki-audit-sandbox"
    error_message = "The gated sandbox audit members must target the dekki-audit-sandbox bucket."
  }

  assert {
    condition     = google_cloud_tasks_queue_iam_member.timers_iam_reader["apply-sandbox"].name == "dekki-timers-sandbox" && google_cloud_tasks_queue_iam_member.timers_iam_reader["apply-sandbox"].project == "dekki-sandbox" && google_cloud_tasks_queue_iam_member.timers_iam_reader["apply-production-sandbox"].name == "dekki-timers-sandbox"
    error_message = "The gated sandbox timer members must target the dekki-timers-sandbox queue in the dekki-sandbox project."
  }
}
