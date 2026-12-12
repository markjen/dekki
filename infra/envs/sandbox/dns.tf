# DNS for the sandbox (#106, #53): the sandbox.dekki.games managed
# zone in the dekki-sandbox project, with CAA + restrictive mail
# records from the module defaults (no mail provider chosen).
#
# This zone is delegated from the apex zone, not from the registrar:
# the production env root publishes NS records for sandbox. in
# dekki.games from this root's dns_name_servers output, plus this
# zone's DS records for the DNSSEC chain. That delegation is a
# production-root change and is not in this slice; until it lands
# the zone exists but does not resolve publicly.
#
# The API host is api.sandbox.dekki.games (the issue allows
# sandbox. or api.sandbox.): sandbox.dekki.games is this zone's
# apex, where a CNAME to Google's Cloud Run host cannot live, while
# api.sandbox. mirrors api.staging.dekki.games exactly.

module "dns" {
  source = "../../modules/dns"

  project_id = var.project_id
  env        = var.env
  domain     = var.domain
  subdomain  = "sandbox"
}

variable "enable_api_mapping" {
  description = "Whether to create the api.sandbox.dekki.games Cloud Run domain mapping and its CNAME (#106). Default off: the mapping create fails until dekki.games is verified for the dekki-sandbox project (Search Console, once per project) and the apex delegation resolves. Flip to true in a follow-up once both are done, then apply; until then the service answers on its run.app URL only."
  type        = bool
  default     = false
}

# api.sandbox.dekki.games -> the table service. Google-managed
# certificate is automatic (pki.goog is in the zone's CAA). The
# mapping is created only after the CNAME exists: the mapping API
# requires the domain's DNS to point at Google first, and the base
# domain must be verified for the project. Same pattern as the web
# module's api. mapping, without its Firebase Hosting site: the
# sandbox serves no web app.
resource "google_cloud_run_domain_mapping" "api" {
  count = var.enable_api_mapping ? 1 : 0

  location = var.region
  name     = "api.sandbox.${var.domain}"

  metadata {
    namespace = var.project_id
  }

  spec {
    route_name = module.app.service_name
  }

  depends_on = [google_dns_record_set.api_cname]
}

# api.sandbox. CNAME to Google's Cloud Run host, per the
# domain-mapping convention (the mapping's certificate provisioning
# reads it). Gated with the mapping: without a mapping the hostname
# would resolve to Google's frontend with no service behind it.
resource "google_dns_record_set" "api_cname" {
  count = var.enable_api_mapping ? 1 : 0

  project      = var.project_id
  managed_zone = module.dns.zone_name
  name         = "api.sandbox.${var.domain}."
  type         = "CNAME"
  ttl          = 300
  rrdatas      = ["ghs.googlehosted.com."]
}
