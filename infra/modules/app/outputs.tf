output "runtime_service_account" {
  description = "Email of the Cloud Run table service identity."
  value       = google_service_account.runtime.email
}

output "service_name" {
  description = "Cloud Run service name."
  value       = google_cloud_run_v2_service.table.name
}

output "service_uri" {
  description = "HTTPS URL of the Cloud Run service."
  value       = google_cloud_run_v2_service.table.uri
}

output "firestore_database" {
  description = "Firestore database ID."
  value       = google_firestore_database.default.name
}

output "artifact_registry_repository" {
  description = "Artifact Registry repository ID for service images."
  value       = google_artifact_registry_repository.dekki.repository_id
}

output "kms_keyring" {
  description = "KMS key ring ID."
  value       = google_kms_key_ring.app.id
}

output "kms_keys" {
  description = "KMS key IDs by purpose."
  value = {
    invite_hmac          = google_kms_crypto_key.invite_hmac.id
    invite_code_envelope = google_kms_crypto_key.invite_code_envelope.id
    audit_envelope       = google_kms_crypto_key.audit_envelope.id
  }
}

output "audit_bucket" {
  description = "Restricted audit bucket name."
  value       = google_storage_bucket.audit.name
}

output "tasks_queue" {
  description = "Cloud Tasks timer queue name."
  value       = google_cloud_tasks_queue.timers.name
}

output "secrets" {
  description = "Secret Manager container names created (values are out of band)."
  value       = sort(local.managed_secrets)
}
