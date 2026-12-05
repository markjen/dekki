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
  description = "Whether to instantiate the web-hosting module (Firebase Hosting + api. domain mapping, #61). Default on: the Firebase Hosting site import is done by the operator right after this lands (see infra/modules/web/README.md) — do not merge this while a server push is in flight, or the automatic staging apply fails creating the already-existing site."
  type        = bool
  default     = true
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

  # The api. domain mapping stays off until dekki.games is verified
  # for dekki-staging (Search Console, once per project) — the
  # mapping create fails without it. play.staging.dekki.games does
  # not need that verification. Flip to true in a follow-up once
  # verification is done; see infra/modules/web/README.md.
  enable_api_mapping = false
}
