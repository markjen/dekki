# Reusable Dekki web-hosting module (#61).
#
# One instantiation per environment (staging, production, sandbox).
# Each creates a Firebase Hosting site for play.<subdomain>.dekki.games,
# a Cloud Run domain mapping for api.<subdomain>.dekki.games pointing
# at the table service, and the DNS record sets for both hostnames in
# the environment's zone (see infra/README.md, Web hosting). The apex
# instantiation (subdomain == "") additionally puts the apex domain
# on the same site, with A/AAAA records at Firebase Hosting's
# documented anycast addresses (199.36.158.100 / 2620:0:890::100) —
# a CNAME cannot live at the apex.
#
# Firebase Hosting DNS: a subdomain is verified from its CNAME to
# <site-id>.web.app — the anycast A/AAAA records did NOT satisfy
# ownership for play.staging.dekki.games (Dec 5 2026); apex
# ownership is verified via a TXT record, kept permanently, while
# the A/AAAA records route traffic. Confirm both against the custom-domain
# verification response at first apply and update the records if
# Firebase shows different values. The play. custom domain's
# required_dns_updates output (module output
# custom_domain_required_dns_updates) lists whatever Firebase still
# requires after apply, e.g. an ownership TXT record; the apex
# domain's updates are read from the Firebase console.
#
# Cloud Run domain mapping: the base domain (dekki.games) must be
# verified for the project before the first mapping can be created
# (Search Console verification, once per project — see the module
# README). The mapping is a preview feature; Google states domain
# mappings are not production-ready, so the production api. mapping
# stays gated off (enable_api_mapping = false) until the team
# confirms the mapping approach for prod (load balancer is the
# documented alternative) and the domain is verified for dekki-prod.
#
# Staging uses the project's existing default Firebase Hosting site
# (dekki-staging): import it into state before the first apply, do
# not let Terraform try to create it — see the module README.
# Production is the same story since Dec 5 2026: dekki-prod is a
# Firebase project and its default site dekki-prod already exists,
# so import it too.

terraform {
  required_version = "1.9.8"

  required_providers {
    google = {
      source  = "hashicorp/google"
      version = "~> 8.0"
    }
    # Firebase Hosting resources only (see the provider note above).
    google-beta = {
      source  = "hashicorp/google-beta"
      version = "~> 8.0"
    }
  }
}
