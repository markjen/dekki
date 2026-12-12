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
  description = "Cloud DNS managed zone name for staging.dekki.games."
  value       = module.dns.zone_name
}

output "play_url" {
  description = "HTTPS URL of the staging web app (Firebase Hosting, #61). Null while var.enable_web is false."
  value       = length(module.web) > 0 ? module.web[0].play_url : null
}

output "api_url" {
  description = "HTTPS URL of the table service's staging custom domain (Cloud Run domain mapping, #61). Null while var.enable_web is false."
  value       = length(module.web) > 0 ? module.web[0].api_url : null
}

output "hosting_site_id" {
  description = "Firebase Hosting site ID serving the staging web app. Null while var.enable_web is false."
  value       = length(module.web) > 0 ? module.web[0].hosting_site_id : null
}

output "dns_name" {
  description = "DNS name the staging zone is authoritative for."
  value       = module.dns.dns_name
}

output "dns_name_servers" {
  description = "Nameservers of the staging zone. These go into the apex zone as the staging. delegation (production root), not to the registrar."
  value       = module.dns.name_servers
}

output "dnssec_ds_records" {
  description = "DS records for the staging zone's key-signing key. These go into the apex zone as delegation_ds_records for staging. (production root)."
  value       = module.dns.dnssec_ds_records
}

output "firebase_app_ids" {
  description = "Firebase app IDs by platform (#69); input to scripts/fetch-firebase-configs.sh. Null while var.enable_firebase_apps is false."
  value       = length(module.firebase_apps) > 0 ? module.firebase_apps[0].app_ids : null
}
