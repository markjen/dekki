# DNS for staging (#53): the staging.dekki.games managed zone in
# the dekki-staging project, with CAA + restrictive mail records
# from the module defaults (no mail provider chosen yet).
#
# This zone is delegated from the apex zone, not from the registrar:
# the production env root (once it exists) publishes NS records for
# staging. in dekki.games from this root's dns_name_servers output,
# plus this zone's DS records for the DNSSEC chain. The registrar
# step points dekki.games at the APEX zone's nameservers only.
# Applied by the apply identity (dekki-apply-staging holds
# roles/dns.admin, bootstrap) once this PR lands — no operator-only
# grant is needed, unlike #196.

module "dns" {
  source = "../../modules/dns"

  project_id = var.project_id
  env        = var.env
  domain     = var.domain
  subdomain  = "staging"
}
