# Web hosting for production (#61): Firebase Hosting for
# play.dekki.games + the apex dekki.games on the same site, plus a
# Cloud Run domain mapping for api.dekki.games -> the table
# service, with the DNS record sets for those hostnames in the
# apex zone.
#
# Enabled by default (var.enable_web): the apex zone IS delegated
# (#53, registrar step done Dec 4) and dekki-prod IS a Firebase
# project since Dec 5 (its default Hosting site dekki-prod already
# exists — import it into state before the first apply, see
# infra/modules/web/README.md). The remaining gates are the site
# import + the prod table service existing: do not apply this
# instantiation until the #304 prod-first-apply driver has created
# the service, and the operator import must land between this PR's
# merge and the next production apply (otherwise that apply fails
# creating the already-existing site). The api. domain mapping
# stays gated off (enable_api_mapping = false): dekki.games is not
# verified for dekki-prod yet (Search Console, once per project)
# and the mapping create fails without it — flip it in a follow-up
# once verification is done.
#
# CODE ONLY until the prod service exists — do not apply this
# instantiation yet: the apply waits for the prod service + the
# site import (see the operator sequence in
# infra/modules/web/README.md).

variable "enable_web" {
  description = "Whether to instantiate the web-hosting module (Firebase Hosting + api. domain mapping, #61). Default on: the apex zone is delegated (#53) and dekki-prod is a Firebase project since Dec 5 — the remaining gates are the site import (operator, right after this lands, before the next production apply) and the prod table service existing (#304). The api. mapping stays gated off separately (enable_api_mapping = false) until dekki.games is verified for dekki-prod — see infra/modules/web/README.md."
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
  subdomain       = ""
  zone_name       = module.dns.zone_name
  hosting_site_id = "dekki-prod"
  service_name    = module.app.service_name

  # The api. domain mapping stays off until dekki.games is verified
  # for dekki-prod (Search Console, once per project) — the
  # mapping create fails without it. play.dekki.games and the apex
  # dekki.games do not need that verification. Flip to true in a
  # follow-up once verification is done; see
  # infra/modules/web/README.md.
  enable_api_mapping = false
}
