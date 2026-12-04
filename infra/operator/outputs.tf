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
