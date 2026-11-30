output "zone_name" {
  description = "Cloud DNS managed zone name."
  value       = google_dns_managed_zone.zone.name
}

output "dns_name" {
  description = "DNS name this zone is authoritative for (with trailing dot)."
  value       = google_dns_managed_zone.zone.dns_name
}

output "name_servers" {
  description = "Nameservers assigned to this zone. The apex zone's nameservers go to the registrar (Squarespace custom nameservers); a child zone's nameservers go to the apex instantiation as delegations (and the child zone's dnssec_ds_records as delegation_ds_records)."
  value       = google_dns_managed_zone.zone.name_servers
}

output "dnssec_ds_records" {
  description = "DS records for this zone's key-signing key (empty when DNSSEC is off). The apex zone's DS records are added by hand at the registrar; a child zone's DS records go to the apex instantiation as delegation_ds_records."
  value       = var.enable_dnssec ? flatten(data.google_dns_keys.dnssec[0].key_signing_keys[*].ds_record) : []
}
