# Web hosting for staging (#61): Firebase Hosting for
# play.staging.dekki.games + a Cloud Run domain mapping for
# api.staging.dekki.games -> the table service, with the DNS record
# sets for both hostnames in the staging zone.
#
# The Firebase Hosting site (dekki-staging) already exists — it is
# the project's default site, so import it into state before the
# first apply (see infra/modules/web/README.md). Do not apply the
# production root from here; it is code-only until #53's apex zone
# and the release issue land.

module "web" {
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
