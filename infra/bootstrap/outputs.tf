output "state_bucket" {
  description = "GCS bucket holding Terraform state for all roots."
  value       = google_storage_bucket.tfstate.name
}

output "workload_identity_providers" {
  description = "Full resource names of the WIF providers, per environment and purpose, for the GitHub workflows."
  value = {
    for env, pool in google_iam_workload_identity_pool.github : env => {
      plan  = google_iam_workload_identity_pool_provider.github_plan[env].name
      apply = google_iam_workload_identity_pool_provider.github_apply[env].name
    }
  }
}

output "plan_service_accounts" {
  description = "Plan service account emails per environment."
  value       = { for env, sa in google_service_account.plan : env => sa.email }
}

output "apply_service_accounts" {
  description = "Apply service account emails per environment."
  value       = { for env, sa in google_service_account.apply : env => sa.email }
}
