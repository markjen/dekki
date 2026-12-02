# Web hosting for production (#61): Firebase Hosting for
# play.dekki.games + a Cloud Run domain mapping for api.dekki.games
# -> the table service, with the DNS record sets for both hostnames
# in the apex zone.
#
# GATED OFF by default (var.enable_web): the apex zone is not
# delegated (#53, registrar step pending), dekki-prod is not a
# Firebase project yet (no hosting site can exist), and Cloud Run
# domain mappings are a preview feature Google states is not
# production-ready (see infra/modules/web/README.md). A first
# production app apply under #304, or a later service promotion,
# runs a full-root plan, so an unconditional module would try to
# create hosting and domain resources ahead of the web release.
# Flip enable_web to true in a follow-up once the prerequisites
# are ready, then apply.
#
# CODE ONLY while the gate is off — do not apply this instantiation
# yet: the apply waits for the release issue.

variable "enable_web" {
  description = "Whether to instantiate the web-hosting module (Firebase Hosting + api. domain mapping, #61). Default off: the apex zone is not delegated (#53), dekki-prod is not a Firebase project yet, and Cloud Run domain mappings are a preview feature not production-ready — see infra/modules/web/README.md. Flip to true in a follow-up once the prerequisites are ready."
  type        = bool
  default     = false
}

module "web" {
  count = var.enable_web ? 1 : 0

  source = "../../modules/web"

  project_id      = var.project_id
  region          = var.region
  env             = var.env
  domain          = var.domain
  subdomain       = ""
  zone_name       = module.dns.zone_name
  hosting_site_id = "dekki-prod"
  service_name    = module.app.service_name
}
