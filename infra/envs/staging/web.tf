# Web hosting for staging (#61): Firebase Hosting for
# play.staging.dekki.games + a Cloud Run domain mapping for
# api.staging.dekki.games -> the table service, with the DNS record
# sets for both hostnames in the staging zone.
#
# GATED OFF by default (var.enable_web): the automatic staging
# apply (deploy.yml dispatches terraform-apply.yml on every server
# push to main, full-root apply, no -target) would otherwise try
# to create the Firebase Hosting site that already exists (the
# project's default site — import it first, see
# infra/modules/web/README.md) and the api. domain mapping, which
# fails until dekki.games is verified for dekki-staging. Either
# failure turns the next server deploy red. Flip enable_web to true
# in a follow-up once the import and the domain verification are
# done, then apply. Do not apply the production root from here; it
# is code-only until #53's apex zone and the release issue land.

variable "enable_web" {
  description = "Whether to instantiate the web-hosting module (Firebase Hosting + api. domain mapping, #61). Default off: the site import and the dekki.games domain verification for dekki-staging must be done first — see infra/modules/web/README.md. Flip to true in a follow-up once both are done."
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
  subdomain       = "staging"
  zone_name       = module.dns.zone_name
  hosting_site_id = "dekki-staging"
  service_name    = module.app.service_name
}
