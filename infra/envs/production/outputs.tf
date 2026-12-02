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

output "timer_invoker_service_account" {
  description = "Email of the Cloud Tasks OIDC identity that invokes the timer callback."
  value       = module.app.timer_invoker_service_account
}

output "timer_callback_url" {
  description = "HTTPS URL of the timer callback; also the OIDC audience for task tokens."
  value       = module.app.timer_callback_url
}

output "dns_zone_name" {
  description = "Cloud DNS managed zone name for dekki.games."
  value       = module.dns.zone_name
}

output "dns_name" {
  description = "DNS name the apex zone is authoritative for."
  value       = module.dns.dns_name
}

output "dns_name_servers" {
  description = "Nameservers of the apex zone. These go to the registrar (Squarespace custom nameservers) — never a child zone's nameservers."
  value       = module.dns.name_servers
}

output "dnssec_ds_records" {
  description = "DS records for the apex zone's key-signing key. These go to the registrar as the DS record (Squarespace DNS > DNSSEC) after the nameserver switch."
  value       = module.dns.dnssec_ds_records
}

output "play_url" {
  description = "HTTPS URL of the production web app (Firebase Hosting, #61). Code-only until the release issue applies this root."
  value       = module.web.play_url
}

output "api_url" {
  description = "HTTPS URL of the table service's production custom domain (Cloud Run domain mapping, #61). Code-only until the release issue applies this root."
  value       = module.web.api_url
}

output "hosting_site_id" {
  description = "Firebase Hosting site ID serving the production web app."
  value       = module.web.hosting_site_id
}
