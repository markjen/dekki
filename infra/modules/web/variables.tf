# Inputs for the Dekki web-hosting module. The per-environment root
# (infra/envs/<env>/web.tf) supplies these; the defaults are the
# staging values so a bare instantiation is a staging environment.

variable "project_id" {
  description = "GCP project ID that owns this environment's Firebase Hosting site, domain mapping and DNS records (dekki-staging for staging, dekki-prod for production)."
  type        = string
}

variable "region" {
  description = "Region for regional resources (the Cloud Run domain mapping lives in the table service's region)."
  type        = string
  default     = "us-central1"
}

variable "env" {
  description = "Environment name (staging, production, sandbox). Used in resource descriptions and labels."
  type        = string

  validation {
    condition     = contains(["staging", "production", "sandbox"], var.env)
    error_message = "env must be one of staging, production, sandbox."
  }
}

variable "domain" {
  description = "Apex domain this environment's hosts belong to (no trailing dot)."
  type        = string
  default     = "dekki.games"

  validation {
    condition     = can(regex("^[a-z0-9-]+(\\.[a-z0-9-]+)+$", var.domain))
    error_message = "domain must be a bare domain name, e.g. dekki.games."
  }
}

variable "subdomain" {
  description = "Single-label subdomain this environment's hosts live under, or \"\" for the apex domain. Staging passes \"staging\" (play.staging.dekki.games / api.staging.dekki.games); the production apex passes \"\"."
  type        = string
  default     = ""

  validation {
    condition     = var.subdomain == "" || can(regex("^[a-z0-9-]+$", var.subdomain))
    error_message = "subdomain must be empty or a single DNS label, e.g. staging."
  }
}

variable "zone_name" {
  description = "Cloud DNS managed zone name that owns the play. and api. record sets (e.g. staging-dekki-games for staging, dekki-games for the apex zone). The zone itself lives in the dns module — this module only adds the host records."
  type        = string
}

variable "hosting_site_id" {
  description = "Firebase Hosting site ID for the play. host. Staging uses the project's existing default site (dekki-staging) — import it into state before the first apply, see the module README. Production uses dekki-prod (its Firebase project does not exist yet, so the production instantiation is code-only until the release issue creates it)."
  type        = string
}

variable "service_name" {
  description = "Cloud Run service name the api. domain mapping points at."
  type        = string
  default     = "dekki-table-service"
}

variable "enable_api_mapping" {
  description = "Whether to create the api. Cloud Run domain mapping and its CNAME. Default true. Set false where the base domain is not yet verified for the project (Search Console, once per project) — the mapping create fails until verification is in place, while the play. Hosting site and custom domain do not need it. Flip to true in a follow-up once verification is done."
  type        = bool
  default     = true
}

variable "firebase_hosting_ipv4_addresses" {
  description = "IPv4 addresses the play. A records point at. Default is Firebase Hosting's documented anycast address (199.36.158.100). Confirm against the custom-domain verification response at first apply and update if Firebase shows different values."
  type        = list(string)
  default     = ["199.36.158.100"]
}

variable "firebase_hosting_ipv6_addresses" {
  description = "IPv6 addresses the play. AAAA records point at. Default is Firebase Hosting's documented anycast address (2620:0:890::100). Confirm against the custom-domain verification response at first apply and update if Firebase shows different values. Empty disables the AAAA record."
  type        = list(string)
  default     = ["2620:0:890::100"]
}

variable "dns_ttl" {
  description = "TTL (seconds) for the play. and api. record sets."
  type        = number
  default     = 300
}
