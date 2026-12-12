output "runtime_service_account" {
  description = "Email of the Cloud Run table service identity. The operator-held Firestore grant (infra/operator) names this identity."
  value       = module.app.runtime_service_account
}

output "service_uri" {
  description = "HTTPS URL of the Cloud Run service (its run.app URL). After the first apply, this is the value to set as the app module's service_url input to enable timers."
  value       = module.app.service_uri
}

output "api_url" {
  description = "HTTPS URL of the sandbox API custom domain (Cloud Run domain mapping). Null while var.enable_api_mapping is false."
  value       = var.enable_api_mapping ? "https://api.sandbox.${var.domain}" : null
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

output "timer_invoker_service_account" {
  description = "Email of the Cloud Tasks OIDC identity that invokes the timer callback."
  value       = module.app.timer_invoker_service_account
}

output "timer_callback_url" {
  description = "HTTPS URL of the timer callback; also the OIDC audience for task tokens. Empty until service_url is set after the first apply."
  value       = module.app.timer_callback_url
}

output "dns_zone_name" {
  description = "Cloud DNS managed zone name for sandbox.dekki.games."
  value       = module.dns.zone_name
}

output "dns_name" {
  description = "DNS name the sandbox zone is authoritative for."
  value       = module.dns.dns_name
}

output "dns_name_servers" {
  description = "Nameservers of the sandbox zone. These go into the apex zone as the sandbox. delegation (production root), not to the registrar."
  value       = module.dns.name_servers
}

output "dnssec_ds_records" {
  description = "DS records for the sandbox zone's key-signing key. These go into the apex zone as delegation_ds_records for sandbox. (production root)."
  value       = module.dns.dnssec_ds_records
}
