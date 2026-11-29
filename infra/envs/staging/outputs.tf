output "runtime_service_account" {
  description = "Email of the Cloud Run table service identity."
  value       = module.app.runtime_service_account
}

output "service_uri" {
  description = "HTTPS URL of the Cloud Run service."
  value       = module.app.service_uri
}

output "firestore_database" {
  description = "Firestore database ID."
  value       = module.app.firestore_database
}

output "kms_keys" {
  description = "KMS key IDs by purpose."
  value       = module.app.kms_keys
}

output "audit_bucket" {
  description = "Restricted audit bucket name."
  value       = module.app.audit_bucket
}

output "artifact_registry_repository" {
  description = "Artifact Registry repository ID for service images."
  value       = module.app.artifact_registry_repository
}

output "tasks_queue" {
  description = "Cloud Tasks timer queue name."
  value       = module.app.tasks_queue
}
