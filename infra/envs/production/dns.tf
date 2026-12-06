# DNS for production (#53): the apex dekki.games managed zone in
# the dekki-prod project, with CAA + restrictive mail records from
# the module defaults (no mail provider chosen yet).
#
# This zone also carries the staging. delegation: NS records pointing
# at the staging zone's nameservers, plus the staging zone's DS
# record, so the DNSSEC chain reaches staging.dekki.games. Both
# values are the staging root's dns_name_servers /
# dnssec_ds_records outputs, read from the live staging zone
# (gcloud dns managed-zones describe / dns-keys list, 2026-11-29)
# and recorded in #53 — they change only if the staging zone is
# recreated, so they are pinned here rather than read across roots.
# The registrar step points dekki.games at THIS zone's nameservers
# (the dns_name_servers output) only — never the staging ones.

module "dns" {
  source = "../../modules/dns"

  project_id = var.project_id
  env        = var.env
  domain     = var.domain
  subdomain  = ""

  # Firebase Hosting's apex ownership verification (#61, #62): the
  # apex custom domain reports OWNERSHIP_MISSING until this TXT
  # exists — the live verification response (Dec 5 2026) wants
  # `hosting-site=dekki-landing` ADDED at the apex, alongside the SPF
  # record. Kept permanently; without it the apex answers Firebase's
  # "Site Not Found" instead of the landing page. It named
  # dekki-prod until the apex moved to the landing site (#62, Dec 5
  # 2026); the A record is unchanged.
  #
  # Search Console domain-property verification for dekki.games (#61):
  # the google-site-verification TXT at the apex. Kept permanently;
  # removing it unverifies the domain, and the api. mappings (#519)
  # cannot be created for an unverified domain.
  extra_apex_txt_records = [
    "hosting-site=dekki-landing",
    "google-site-verification=W8lHkGi2NPvi-_ne8Om69a8Uxb1wpP5lepLkuiJIFbo",
  ]

  delegations = {
    staging = [
      "ns-cloud-b1.googledomains.com.",
      "ns-cloud-b2.googledomains.com.",
      "ns-cloud-b3.googledomains.com.",
      "ns-cloud-b4.googledomains.com.",
    ]
  }

  delegation_ds_records = {
    staging = [
      "14924 8 2 B6122C50285C6AD4A6C7535DFF0294A8E7537B6067D7C07687F0B58C73FB35DB",
    ]
  }
}
