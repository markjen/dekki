output "runtime_firestore_binding" {
  description = "ID of the Firestore runtime binding (project/role/member + condition)."
  value       = google_project_iam_member.runtime_firestore.id
}

output "runtime_firestore_production_binding" {
  description = "ID of the production Firestore runtime binding (project/role/member + condition)."
  value       = google_project_iam_member.runtime_firestore_production.id
}

output "billing_budget_staging" {
  description = "Billing budget resource name for staging."
  value       = google_billing_budget.dekki_staging.name
}

output "billing_budget_production" {
  description = "Billing budget resource name for production."
  value       = google_billing_budget.dekki_production.name
}

output "runtime_firestore_sandbox_binding" {
  description = "ID of the sandbox Firestore runtime binding, or null while enable_sandbox_firestore_binding is false (the sandbox runtime service account does not exist yet)."
  value       = try(google_project_iam_member.runtime_firestore_sandbox[0].id, null)
}

output "billing_budget_sandbox" {
  description = "Billing budget resource name for the sandbox."
  value       = google_billing_budget.dekki_sandbox.name
}
