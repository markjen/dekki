output "runtime_firestore_binding" {
  description = "ID of the Firestore runtime binding (project/role/member + condition)."
  value       = google_project_iam_member.runtime_firestore.id
}
