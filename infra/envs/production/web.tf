# Web hosting for production (#61): Firebase Hosting for
# play.dekki.games + a Cloud Run domain mapping for api.dekki.games
# -> the table service, with the DNS record sets for both hostnames
# in the apex zone.
#
# CODE ONLY — do not apply this instantiation yet: the apex zone is
# not delegated (#53, registrar step pending), dekki-prod is not a
# Firebase project yet (no hosting site can exist), and Cloud Run
# domain mappings are a preview feature Google states is not
# production-ready (see infra/modules/web/README.md). The apply
# waits for the release issue.

module "web" {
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
