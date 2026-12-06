output "hosting_site_id" {
  description = "Firebase Hosting site ID serving the play. host."
  value       = google_firebase_hosting_site.site.site_id
}

output "play_hostname" {
  description = "Hostname of the web app (play.<subdomain>.<domain>, or play.<domain> at the apex)."
  value       = local.play_hostname
}

output "play_url" {
  description = "HTTPS URL of the web app."
  value       = "https://${local.play_hostname}"
}

output "api_hostname" {
  description = "Hostname of the table service's custom domain (api.<subdomain>.<domain>, or api.<domain> at the apex)."
  value       = local.api_hostname
}

output "api_url" {
  description = "HTTPS URL of the table service's custom domain."
  value       = "https://${local.api_hostname}"
}

output "custom_domain_required_dns_updates" {
  description = "DNS updates Firebase Hosting requires for the play. custom domain, as reported by the custom-domain resource after apply (e.g. an ownership TXT record). Empty once Firebase is satisfied; read it after the first apply and add anything it lists."
  value       = google_firebase_hosting_custom_domain.play.required_dns_updates
}

# Same, for the apex custom domain (apex instantiations only) —
# the apex verification response lives here instead of the
# Firebase console, so a missing ownership TXT shows up in the
# apply output. Empty list when the module has no apex domain.
output "apex_custom_domain_required_dns_updates" {
  description = "DNS updates Firebase Hosting requires for the apex custom domain, as reported by the custom-domain resource after apply. Empty once Firebase is satisfied; read it after the first apply and add anything it lists."
  value       = length(google_firebase_hosting_custom_domain.apex) > 0 ? google_firebase_hosting_custom_domain.apex[0].required_dns_updates : []
}
