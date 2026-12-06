# Inputs for the Dekki DNS module. The per-environment root
# (infra/envs/<env>/dns.tf) supplies these; the defaults are the
# apex zone of dekki.games with restrictive mail records (see
# versions.tf: no mail provider is chosen yet).

variable "project_id" {
  description = "GCP project ID that owns this zone (dekki-prod for the apex zone, dekki-staging for staging., dekki-sandbox for sandbox.)."
  type        = string
}

variable "env" {
  description = "Environment name (staging, production, sandbox). Used in the zone name and labels."
  type        = string

  validation {
    condition     = contains(["staging", "production", "sandbox"], var.env)
    error_message = "env must be one of staging, production, sandbox."
  }
}

variable "domain" {
  description = "Apex domain this zone belongs to (no trailing dot)."
  type        = string
  default     = "dekki.games"

  validation {
    condition     = can(regex("^[a-z0-9-]+(\\.[a-z0-9-]+)+$", var.domain))
    error_message = "domain must be a bare domain name, e.g. dekki.games."
  }
}

variable "subdomain" {
  description = "Single-label subdomain this zone is authoritative for, or \"\" for the apex zone. Staging passes \"staging\" (zone staging.dekki.games); the production apex passes \"\"."
  type        = string
  default     = ""

  validation {
    condition     = var.subdomain == "" || can(regex("^[a-z0-9-]+$", var.subdomain))
    error_message = "subdomain must be empty or a single DNS label, e.g. staging."
  }
}

variable "enable_dnssec" {
  description = "Enable DNSSEC signing on the zone. Safe on a child zone without a DS record in the parent (validators treat it as unsigned, not bogus); on the apex zone the DS record must be added at the registrar — see the module output dnssec_ds_records and infra/README.md."
  type        = bool
  default     = true
}

variable "caa_issuers" {
  description = "Certificate authorities allowed to issue for this zone (CAA issue + issuewild). letsencrypt.org covers Firebase Hosting managed certificates; pki.goog covers Cloud Run / Google-managed certificates. Empty disables the CAA record."
  type        = list(string)
  default     = ["letsencrypt.org", "pki.goog"]
}

variable "mx_records" {
  description = "Mail exchangers for this zone, as preference + exchange pairs. Empty (default) publishes no MX record: no mail provider is chosen yet. The exchange must be a fully qualified domain name with a trailing dot."
  type = list(object({
    preference = number
    exchange   = string
  }))
  default = []
}

variable "spf_record" {
  description = "SPF policy published as a TXT record at the zone apex, without surrounding quotes. Default \"v=spf1 -all\": no host may send mail as this zone (no sender is chosen yet). Set to \"\" to publish no SPF record; update it when a mail provider is chosen."
  type        = string
  default     = "v=spf1 -all"
}

# Extra TXT strings published at the zone apex alongside the SPF
# record, without surrounding quotes. A TXT record set holds all
# its values, so anything else that must live at the apex — e.g.
# Firebase Hosting's `hosting-site=<site>` ownership verification
# for the apex custom domain (#61) — goes here, not in a second
# record set for the same name (Cloud DNS allows exactly one TXT
# record set per name). Empty (default): SPF alone.
variable "extra_apex_txt_records" {
  description = "Extra TXT strings published at the zone apex alongside the SPF record, without surrounding quotes. Empty (default): SPF alone."
  type        = list(string)
  default     = []
}

variable "dmarc_policy" {
  description = "DMARC policy (none, quarantine, reject) published as a TXT record at _dmarc. Default \"none\": monitoring only. Set to \"\" to publish no DMARC record."
  type        = string
  default     = "none"

  validation {
    condition     = contains(["", "none", "quarantine", "reject"], var.dmarc_policy)
    error_message = "dmarc_policy must be empty, none, quarantine, or reject."
  }
}

variable "dmarc_rua" {
  description = "Mailbox (without the mailto: prefix) receiving DMARC aggregate reports, e.g. dmarc@dekki.games. Empty (default) omits rua: no reporting mailbox exists yet."
  type        = string
  default     = ""
}

variable "dkim_records" {
  description = "DKIM public keys by selector, e.g. { google = \"\\\"v=DKIM1; k=rsa; p=...\\\"\" }. The value is the full TXT record content; surrounding double quotes are accepted and stripped. Values longer than 255 bytes are split into quoted 255-byte chunks by the module (a single TXT character-string is capped at 255 bytes; a 2048-bit DKIM key is ~400 characters). Empty (default): no DKIM records until a mail provider supplies selectors."
  type        = map(string)
  default     = {}
}

variable "delegations" {
  description = "Child zones delegated from this zone: subdomain label -> child zone nameservers, e.g. { staging = [\"ns-cloud-a1.googledomains.com.\", ...] }. Consumed by the apex instantiation only: the nameservers come from the child root's dns_name_servers output. Empty (default) publishes no delegation NS records."
  type        = map(list(string))
  default     = {}
}

variable "delegation_ds_records" {
  description = "DNSSEC DS records for delegated child zones: subdomain label -> DS record strings (\"<key tag> <algorithm> <digest type> <digest>\"), from the child root's dnssec_ds_records output. Publishes the DS alongside the NS delegation so the chain of trust reaches the child zone. Empty (default) publishes no DS records."
  type        = map(list(string))
  default     = {}
}
