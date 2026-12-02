output "runtime_firestore_binding" {
  description = "ID of the Firestore runtime binding (project/role/member + condition)."
  value       = google_project_iam_member.runtime_firestore.id
}

output "runtime_firestore_production_binding" {
  description = "ID of the production Firestore runtime binding (project/role/member + condition)."
  value       = google_project_iam_member.runtime_firestore_production.id
}
