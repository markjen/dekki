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
