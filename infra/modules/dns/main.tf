# Cloud DNS managed zone + policy records for one environment (#53).
#
# One zone per environment: the apex zone in dekki-prod, staging. in
# dekki-staging, sandbox. in dekki-sandbox. The apex instantiation
# also carries the NS (+DS) delegations of the child zones; child
# instantiations pass no delegations.

locals {
  # Trailing dot: Cloud DNS wants the fully qualified zone name.
  dns_name = var.subdomain == "" ? "${var.domain}." : "${var.subdomain}.${var.domain}."

  # Zone names are DNS-safe: staging.dekki.games -> staging-dekki-games.
  zone_name = replace(trimsuffix(local.dns_name, "."), ".", "-")

  # Policy records change rarely and a wrong one is cheap to fix at
  # this TTL; delegations change almost never.
  policy_ttl     = 300
  delegation_ttl = 3600

  caa_rrdatas = flatten([
    for issuer in var.caa_issuers : [
      "0 issue \"${issuer}\"",
      "0 issuewild \"${issuer}\"",
    ]
  ])

  dmarc_rrdata = var.dmarc_rua != "" ? format("v=DMARC1; p=%s; rua=mailto:%s", var.dmarc_policy, var.dmarc_rua) : format("v=DMARC1; p=%s", var.dmarc_policy)
}

resource "google_dns_managed_zone" "zone" {
  project     = var.project_id
  name        = local.zone_name
  dns_name    = local.dns_name
  description = "Dekki ${var.env} DNS zone for ${local.dns_name} (#53)."

  labels = {
    app        = "dekki"
    env        = var.env
    managed_by = "terraform"
  }

  # DNSSEC signing. With no DS record in the parent this is safe, not
  # breaking: validators treat the zone as unsigned until the parent
  # publishes the DS (apex: at the registrar; child: via
  # delegation_ds_records on the apex instantiation). Key specs are
  # Google's defaults; only the on/off state is managed here.
  dynamic "dnssec_config" {
    for_each = var.enable_dnssec ? [1] : []

    content {
      state         = "on"
      non_existence = "nsec3"
    }
  }
}

# DS records for this zone's key-signing key, for the manual registrar
# step (apex zone) and the parent zone's delegation_ds_records (child
# zones). Read from the live zone, so it is only populated after the
# zone exists with DNSSEC on.
data "google_dns_keys" "dnssec" {
  count = var.enable_dnssec ? 1 : 0

  project      = var.project_id
  managed_zone = google_dns_managed_zone.zone.name
}

# CAA: only the listed CAs may issue for this zone (and its
# wildcards). If the list is empty no record is published.
resource "google_dns_record_set" "caa" {
  count = length(var.caa_issuers) > 0 ? 1 : 0

  project      = var.project_id
  managed_zone = google_dns_managed_zone.zone.name
  name         = local.dns_name
  type         = "CAA"
  ttl          = local.policy_ttl
  rrdatas      = local.caa_rrdatas
}

# MX: none until a mail provider is chosen (see versions.tf).
resource "google_dns_record_set" "mx" {
  count = length(var.mx_records) > 0 ? 1 : 0

  project      = var.project_id
  managed_zone = google_dns_managed_zone.zone.name
  name         = local.dns_name
  type         = "MX"
  ttl          = local.policy_ttl
  rrdatas      = [for mx in var.mx_records : "${mx.preference} ${mx.exchange}"]
}

# SPF at the zone apex. Default "v=spf1 -all" (no sender yet).
# Extra apex TXT strings (var.extra_apex_txt_records) ride in the
# same record set — one TXT record set per name.
resource "google_dns_record_set" "spf" {
  count = var.spf_record != "" || length(var.extra_apex_txt_records) > 0 ? 1 : 0

  project      = var.project_id
  managed_zone = google_dns_managed_zone.zone.name
  name         = local.dns_name
  type         = "TXT"
  ttl          = local.policy_ttl
  rrdatas = concat(
    var.spf_record != "" ? ["\"${var.spf_record}\""] : [],
    [for r in var.extra_apex_txt_records : "\"${r}\""],
  )
}

# DMARC at _dmarc. Default p=none, no rua mailbox yet.
resource "google_dns_record_set" "dmarc" {
  count = var.dmarc_policy != "" ? 1 : 0

  project      = var.project_id
  managed_zone = google_dns_managed_zone.zone.name
  name         = "_dmarc.${local.dns_name}"
  type         = "TXT"
  ttl          = local.policy_ttl
  rrdatas      = ["\"${local.dmarc_rrdata}\""]
}

# DKIM: one TXT record per selector, under _domainkey.
# A single TXT character-string is capped at 255 bytes, and a 2048-bit
# DKIM key is ~400 characters, so split the value into 255-byte chunks,
# each quoted, joined with spaces. Values may arrive with surrounding
# quotes (the documented contract); strip those first so each chunk
# carries exactly one pair of quotes.
resource "google_dns_record_set" "dkim" {
  for_each = var.dkim_records

  project      = var.project_id
  managed_zone = google_dns_managed_zone.zone.name
  name         = "${each.key}._domainkey.${local.dns_name}"
  type         = "TXT"
  ttl          = local.policy_ttl
  rrdatas      = [join(" ", [for c in regexall(".{1,255}", trim(each.value, "\"")) : "\"${c}\""])]
}

# Subdomain delegations (apex instantiation only): NS records in this
# zone pointing at the child zone's nameservers.
resource "google_dns_record_set" "delegation_ns" {
  for_each = var.delegations

  project      = var.project_id
  managed_zone = google_dns_managed_zone.zone.name
  name         = "${each.key}.${local.dns_name}"
  type         = "NS"
  ttl          = local.delegation_ttl
  rrdatas      = each.value
}

# DS records for delegated child zones, completing the DNSSEC chain.
resource "google_dns_record_set" "delegation_ds" {
  for_each = var.delegation_ds_records

  project      = var.project_id
  managed_zone = google_dns_managed_zone.zone.name
  name         = "${each.key}.${local.dns_name}"
  type         = "DS"
  ttl          = local.delegation_ttl
  rrdatas      = each.value
}
